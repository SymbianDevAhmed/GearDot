# Installs the published 1.1.0, changes settings, then installs the published 1.2.0 over it.
# Every check throws, so a green job means every line below held.
param(
    [Parameter(Mandatory)][ValidateSet('exe', 'msi')][string]$Kind,
    [Parameter(Mandatory)][ValidateSet('closed', 'running')][string]$State
)
$ErrorActionPreference = 'Stop'

$work = Join-Path $env:RUNNER_TEMP 'upgrade'
$installed = Join-Path $env:LOCALAPPDATA 'Programs\GearDot'
$geardot = Join-Path $installed 'GearDot.exe'
$data = Join-Path $env:LOCALAPPDATA 'GearDot'
$settingsFile = Join-Path $data 'settings.json'
$monitorLog = Join-Path $data 'monitor.log'
$liveStatus = Join-Path $data 'runtime\live-status.json'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$upgradeCode = '{82CA2FD7-A4D0-4832-A922-4233A2C5DB34}'

function Assert($Condition, [string]$Message) {
    if (-not $Condition) { throw "FAIL: $Message" }
    Write-Host "OK: $Message"
}

function Get-Release([string]$Tag, [string[]]$Names) {
    $folder = Join-Path $work $Tag
    $patterns = ($Names + 'SHA256SUMS.txt') | ForEach-Object { '-p', $_ }
    gh release download $Tag -R $env:GITHUB_REPOSITORY -D $folder @patterns
    if ($LASTEXITCODE -ne 0) { throw "Download failed: $Tag" }
    $sums = Get-Content (Join-Path $folder 'SHA256SUMS.txt')
    foreach ($name in $Names) {
        $hash = (Get-FileHash (Join-Path $folder $name)).Hash.ToLower()
        Assert ($sums -contains "$hash  $name") "$Tag $name matches SHA256SUMS.txt"
    }
    $folder
}

function Invoke-Setup([string]$Folder, [string]$Label) {
    if ($Kind -eq 'exe') {
        $program = Join-Path $Folder 'GearDot-Setup-x64.exe'
        $arguments = '/S'
    } else {
        $program = Join-Path $env:SystemRoot 'System32\msiexec.exe'
        $msi = Join-Path $Folder 'GearDot-Setup-x64.msi'
        $arguments = "/i `"$msi`" /qn /norestart /L*v `"$work\$Label.log`""
    }
    $process = Start-Process -FilePath $program -ArgumentList $arguments -PassThru
    if (-not $process.WaitForExit(180000)) { throw "FAIL: $Label setup timed out" }
    Assert ($process.ExitCode -eq 0) "$Label setup exit code is 0 (was $($process.ExitCode))"
}

function Get-Products {
    $msi = New-Object -ComObject WindowsInstaller.Installer
    $type = $msi.GetType()
    foreach ($code in @($type.InvokeMember('RelatedProducts', 'GetProperty', $null, $msi, @($upgradeCode)))) {
        $type.InvokeMember('ProductInfo', 'GetProperty', $null, $msi, @($code, 'VersionString'))
    }
}

function Stop-GearDot {
    Get-Process GearDot, GearDot-DeviceProbe, HeadsetControl -ErrorAction SilentlyContinue |
        Stop-Process -Force
    Start-Sleep 3
}

function Start-Monitor([string]$Version) {
    Remove-Item $liveStatus -ErrorAction SilentlyContinue
    # Only this start's lines count: a runner has no OpenGL, so a window opened
    # earlier by the test logs that it could not be drawn.
    $seen = if (Test-Path $monitorLog) { @(Get-Content $monitorLog).Count } else { 0 }
    $monitor = Start-Process $geardot -ArgumentList '--background' -PassThru
    Start-Sleep 40
    Assert (-not $monitor.HasExited) "$Version is still running after 40 seconds"
    $log = (Get-Content $monitorLog | Select-Object -Skip $seen) -join "`n"
    Get-Content $monitorLog | Where-Object { $_ -match '\[(panic|runtime-error|lifecycle)\]' } |
        ForEach-Object { Write-Host "INFO: monitor.log: $_" }
    Assert ($log -match "\[lifecycle\] Started v$([regex]::Escape($Version))") "monitor.log says $Version started"
    Assert ($log -notmatch '\[(panic|runtime-error)\]') "$Version logged no panic or runtime error"
    $live = Get-Content $liveStatus -Raw | ConvertFrom-Json
    Assert ($live.refresh_seconds -eq 120) "$Version loaded the changed refresh interval"
}

function Assert-Settings([string]$When) {
    $now = Get-Content $settingsFile -Raw | ConvertFrom-Json
    Assert ($now.refresh_seconds -eq 120) "$When refresh_seconds is 120"
    Assert ($now.low_threshold -eq 35) "$When low_threshold is 35"
    Assert ($now.compact_device_cards -eq $true) "$When compact cards stay on"
    Assert ($now.headset_name -eq 'Upgrade test headset') "$When the headset name is kept"
}

New-Item $work -ItemType Directory -Force | Out-Null
Assert (-not (Test-Path 'HKCU:\Software\GearDot')) 'this machine has no GearDot yet'

$old = Get-Release 'geardot-1.1.0' @('GearDot-Setup-x64.exe', 'GearDot-Setup-x64.msi')
$new = Get-Release 'geardot-1.2.0' @('GearDot-Setup-x64.exe', 'GearDot-Setup-x64.msi', 'GearDot-Portable.zip')
Expand-Archive (Join-Path $new 'GearDot-Portable.zip') "$work\portable"
$expected = (Get-FileHash "$work\portable\GearDot.exe").Hash

New-Item $data -ItemType Directory -Force | Out-Null
@{
    settings_version     = 3
    start_with_windows   = $true
    check_for_updates    = $false
    low_threshold        = 35
    refresh_seconds      = 120
    compact_device_cards = $true
    headset_name         = 'Upgrade test headset'
} | ConvertTo-Json | Set-Content $settingsFile -Encoding utf8NoBOM

Write-Host '--- 1.1.0'
Invoke-Setup $old 'old'
Assert ((Get-Item $geardot).VersionInfo.FileVersion -like '1.1.0*') 'GearDot.exe is 1.1.0'
Assert ((@(Get-Products) -join ',') -eq '1.1.0') 'Windows Installer lists only 1.1.0'
# The value Settings writes for Start with Windows.
$startup = "`"$geardot`" --background"
# A fresh runner may not have the key yet.
if (-not (Test-Path $runKey)) { New-Item $runKey | Out-Null }
Set-ItemProperty $runKey -Name WirelessBatteryMonitor -Value $startup
Start-Monitor '1.1.0'
if ($State -eq 'closed') { Stop-GearDot }
$before = @(Get-Process GearDot -ErrorAction SilentlyContinue)
Write-Host "GearDot processes when 1.2.0 setup starts: $($before.Count)"
if ($State -eq 'running') { Assert ($before.Count -gt 0) '1.1.0 is running while 1.2.0 installs' }

Write-Host '--- 1.2.0 over it'
$upgradeStarted = Get-Date
Invoke-Setup $new 'new'
Start-Sleep 5
function Get-Old { @(Get-Process GearDot -ErrorAction SilentlyContinue | Where-Object StartTime -lt $upgradeStarted) }
function Show-Processes([string]$When) {
    $all = @(Get-Process GearDot -ErrorAction SilentlyContinue)
    Write-Host "INFO: $When there are $($all.Count) GearDot processes"
    foreach ($p in $all) {
        $line = (Get-CimInstance Win32_Process -Filter "ProcessId=$($p.Id)").CommandLine
        Write-Host "INFO:   pid $($p.Id) started $($p.StartTime.ToString('HH:mm:ss')) path $($p.Path) command $line"
    }
}
$problem = $null
Show-Processes 'right after setup'
if ((Get-Old).Count -gt 0) {
    Start-Sleep 60
    Show-Processes '60 seconds later'
    $problem = if ((Get-Old).Count -gt 0) { '1.1.0 keeps running after 1.2.0 was installed' }
    else { '1.1.0 took more than 5 seconds to close' }
    $setupLog = if ($Kind -eq 'exe') { "$env:TEMP\GearDot-Setup.log" } else { "$work\new.log" }
    Select-String $setupLog -Pattern 'in use|RestartManager|Info 1603|RMFilesInUse|reboot' |
        Select-Object -First 25 | ForEach-Object { Write-Host "INFO: log: $($_.Line.Trim())" }
    # What a user would do next: open GearDot from the Start menu.
    $logLines = @(Get-Content $monitorLog).Count
    Start-Process $geardot
    Start-Sleep 15
    Show-Processes 'after opening GearDot again'
    Get-Content $monitorLog | Select-Object -Skip $logLines |
        Where-Object { $_ -match '\[lifecycle\]' } | ForEach-Object { Write-Host "INFO: monitor.log: $_" }
    $window = Get-Process GearDot -ErrorAction SilentlyContinue | Where-Object MainWindowTitle
    Write-Host "INFO: a GearDot window is open: $([bool]$window)"
}
Assert ((Get-Item $geardot).VersionInfo.FileVersion -like '1.2.0*') 'GearDot.exe is 1.2.0'
Assert ((Get-FileHash $geardot).Hash -eq $expected) 'GearDot.exe is the published file'
Assert ((@(Get-Products) -join ',') -eq '1.2.0') 'Windows Installer lists only 1.2.0'
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\GearDot\GearDot.lnk'
Assert ((New-Object -ComObject WScript.Shell).CreateShortcut($shortcut).TargetPath -eq $geardot) 'the Start menu shortcut points to GearDot'
Assert ((Get-ItemProperty $runKey).WirelessBatteryMonitor -eq $startup) 'Start with Windows is still registered'
Assert-Settings 'after setup'

Stop-GearDot
Start-Monitor '1.2.0'
Assert-Settings 'after 1.2.0 ran'
$odd = @(Get-ChildItem $data -Filter 'settings*' | Where-Object Name -ne 'settings.json')
Assert ($odd.Count -eq 0) "no settings file was set aside ($($odd.Name -join ', '))"
Stop-GearDot
if ($problem) { throw "FAIL: $problem" }
Write-Host "PASS: $Kind upgrade with 1.1.0 $State"
