# Installs earlier releases, then the new packages over them while GearDot runs. Settings must
# stay, no old copy may keep running, and uninstalling must also work while GearDot runs.
param(
    [Parameter(Mandatory)][string]$PackageDirectory,
    [Parameter(Mandatory)][string[]]$PreviousDirectory,
    # The GearDot.exe inside the new packages.
    [Parameter(Mandatory)][string]$Program
)
$ErrorActionPreference = 'Stop'
$packages = (Resolve-Path -LiteralPath $PackageDirectory).Path
$expected = (Get-FileHash -LiteralPath $Program).Hash
$work = New-Item (Join-Path $env:RUNNER_TEMP 'geardot-upgrade-test') -ItemType Directory -Force
$geardot = Join-Path $env:LOCALAPPDATA 'Programs\GearDot\GearDot.exe'
$data = Join-Path $env:LOCALAPPDATA 'GearDot'
$log = Join-Path $data 'monitor.log'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$startup = "`"$geardot`" --background"

function Assert($Condition, [string]$Message) {
    if (-not $Condition) { throw "FAIL: $Message" }
    Write-Host "  ok: $Message"
}

function Invoke-Setup([string]$Folder, [string]$Kind, [switch]$Remove) {
    $msi = Join-Path $Folder 'GearDot-Setup-x64.msi'
    $setupLog = Join-Path $work 'setup.log'
    $process = if ($Remove) {
        Start-Process msiexec.exe "/x `"$msi`" /qn /norestart /L*v `"$setupLog`"" -PassThru
    } elseif ($Kind -eq 'exe') {
        Start-Process (Join-Path $Folder 'GearDot-Setup-x64.exe') '/S' -PassThru
    } else {
        Start-Process msiexec.exe "/i `"$msi`" /qn /norestart /L*v `"$setupLog`"" -PassThru
    }
    if (-not $process.WaitForExit(180000)) { throw 'FAIL: setup timed out' }
    Assert ($process.ExitCode -eq 0) "setup exit code is 0 (was $($process.ExitCode))"
}

function Get-InstalledVersions {
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $type = $installer.GetType()
    $upgradeCode = '{82CA2FD7-A4D0-4832-A922-4233A2C5DB34}'
    foreach ($code in @($type.InvokeMember('RelatedProducts', 'GetProperty', $null, $installer, @($upgradeCode)))) {
        $type.InvokeMember('ProductInfo', 'GetProperty', $null, $installer, @($code, 'VersionString'))
    }
}

function Start-Monitor {
    $monitor = Start-Process $geardot '--background' -PassThru
    Start-Sleep 12
    Assert (-not $monitor.HasExited) 'GearDot runs before setup starts'
    $monitor
}

function Test-Upgrade([string]$Previous, [string]$Kind) {
    Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
    New-Item $data -ItemType Directory -Force | Out-Null
    @{ settings_version = 3; check_for_updates = $false; low_threshold = 35; refresh_seconds = 120 } |
        ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding utf8NoBOM

    Invoke-Setup $Previous $Kind
    $version = [version](Get-Item $geardot).VersionInfo.FileVersion
    Write-Host "  installed $version"
    # What Start with Windows writes.
    if (-not (Test-Path $runKey)) { New-Item $runKey | Out-Null }
    Set-ItemProperty $runKey WirelessBatteryMonitor $startup
    $old = Start-Monitor

    Invoke-Setup $packages $Kind
    Assert ($old.WaitForExit(2000)) 'the old GearDot is closed'
    Assert ((Get-FileHash $geardot).Hash -eq $expected) 'GearDot.exe is the new file'
    Assert (@(Get-InstalledVersions).Count -eq 1) 'Windows lists GearDot once'
    Assert ((Get-ItemProperty $runKey).WirelessBatteryMonitor -eq $startup) 'Start with Windows stays'
    if ($Kind -eq 'exe') {
        if ($version -ge [version]'1.2.0') {
            Assert ((Get-Content $log -Raw) -match '\[lifecycle\] Exited') 'the old GearDot exited by itself'
        }
        Start-Sleep 5
        Assert (@(Get-Process GearDot -ErrorAction SilentlyContinue).Count -gt 0) 'GearDot runs again after a silent setup'
        Get-Process GearDot -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep 1
    }

    $new = Start-Monitor
    $settings = Get-Content (Join-Path $data 'settings.json') -Raw | ConvertFrom-Json
    Assert ($settings.low_threshold -eq 35 -and $settings.refresh_seconds -eq 120) 'settings stay'
    $live = Get-Content (Join-Path $data 'runtime\live-status.json') -Raw | ConvertFrom-Json
    Assert ($live.refresh_seconds -eq 120) 'the new GearDot uses them'
    Assert ((Get-Content $log -Raw) -notmatch '\[(panic|runtime-error)\]') 'no panic or runtime error'

    Invoke-Setup $packages $Kind -Remove
    Assert ($new.WaitForExit(2000)) 'uninstalling closes GearDot'
    Assert (-not (Test-Path $geardot)) 'uninstalling removes GearDot.exe'
    Assert (Test-Path (Join-Path $data 'settings.json')) 'uninstalling keeps the settings'
}

foreach ($previous in $PreviousDirectory) {
    foreach ($kind in 'exe', 'msi') {
        Write-Host "$kind over $(Split-Path $previous -Leaf)"
        try {
            Test-Upgrade (Resolve-Path -LiteralPath $previous).Path $kind
        } catch {
            foreach ($file in $log, (Join-Path $env:TEMP 'GearDot-Setup.log'), (Join-Path $work 'setup.log')) {
                if (Test-Path $file) {
                    Write-Host "--- $file"
                    Select-String $file -Pattern 'lifecycle', 'update\]', 'CloseGearDot', 'QuietExec', 'Return value 3', 'RESTART MANAGER', 'must reboot' |
                        Select-Object -Last 25 | ForEach-Object { Write-Host $_.Line }
                }
            }
            throw
        }
    }
}
Write-Host 'Upgraded every earlier release while GearDot was running.'
