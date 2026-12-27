Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type 'using System; using System.Runtime.InteropServices; public static class U { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e); }'
$installed = "$env:LOCALAPPDATA\Programs\GearDot"
$data = "$env:LOCALAPPDATA\GearDot"

function Save-Screen($name) {
    $area = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $shot = New-Object Drawing.Bitmap $area.Width, $area.Height
    [Drawing.Graphics]::FromImage($shot).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
    $stream = New-Object IO.MemoryStream
    $shot.Save($stream, [Drawing.Imaging.ImageFormat]::Jpeg)
    "SHOT $name " + [Convert]::ToBase64String($stream.ToArray())
}

function Get-Window { Get-Process GearDot -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | Select-Object -First 1 }

function Press($name, $seconds = 10) {
    $is = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty, $name)
    $found = $null
    foreach ($try in 1..($seconds * 4)) {
        $window = Get-Window
        if ($window) {
            $root = [Windows.Automation.AutomationElement]::FromHandle($window.MainWindowHandle)
            $found = $root.FindFirst([Windows.Automation.TreeScope]::Descendants, $is)
            # About is called "About: GearDot 1.3.0 is available" while a new version is waiting.
            if (-not $found) {
                $found = $root.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like "${name}: *" } | Select-Object -First 1
            }
            if ($found) { break }
        }
        Start-Sleep -Milliseconds 250
    }
    if (-not $found) { "PRESS '$name' not found"; return }
    $box = $found.Current.BoundingRectangle
    [void][U]::SetCursorPos([int]($box.X + $box.Width / 2), [int]($box.Y + $box.Height / 2))
    Start-Sleep -Milliseconds 300
    [U]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [U]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
    "PRESS '$name' at $box"
}

function Show-State($label) {
    $version = (Get-Item "$installed\GearDot.exe").VersionInfo.ProductVersion
    $processes = Get-Process GearDot, GearDot-Setup-x64 -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name):$($_.Id)" }
    "STATE $label version=$version processes=$($processes -join ' ') download=$(Test-Path "$data\update\GearDot-Setup-x64.exe") $(Get-Content "$data\update-check.json" -Raw -ErrorAction SilentlyContinue | ForEach-Object { $_ -replace '\s+', ' ' })"
}

function Get-Ready($build) {
    ./quiet.ps1
    & "$env:RUNNER_TEMP\old\GearDot-Setup-x64.exe" /S | Out-Null
    gh release download -R pal1000/mesa-dist-win -p '*release-msvc.7z' -D "$env:RUNNER_TEMP/mesa"
    7z x (Get-ChildItem "$env:RUNNER_TEMP/mesa/*.7z").FullName "-o$env:RUNNER_TEMP/mesa/out" 'x64/*.dll' -y | Out-Null
    Copy-Item "$env:RUNNER_TEMP/mesa/out/x64/*.dll" $installed
    New-Item 'HKLM:/SOFTWARE/Policies/Microsoft/Edge' -Force | Out-Null
    Set-ItemProperty 'HKLM:/SOFTWARE/Policies/Microsoft/Edge' HideFirstRunExperience 1 -Type DWord
}

function Show-Installed {
    $windows = New-Object -ComObject WindowsInstaller.Installer
    foreach ($product in $windows.RelatedProducts('{82CA2FD7-A4D0-4832-A922-4233A2C5DB34}')) {
        "LISTED $($windows.ProductInfo($product, 'InstalledProductName')) $($windows.ProductInfo($product, 'VersionString'))"
    }
}

function Show-Logs {
    python notice.py
    Get-Content "$data\monitor.log" -ErrorAction SilentlyContinue | Where-Object { $_ -notmatch 'responded' } | ForEach-Object { "MONITOR $_" }
    Get-Content "$data\ui.log" -ErrorAction SilentlyContinue | ForEach-Object { "UILOG $_" }
    Get-ChildItem $data -Recurse -File | ForEach-Object { "FILE $($_.FullName.Substring($data.Length)) $($_.Length)" }
}
