param([Parameter(Mandatory)][string]$Build, [Parameter(Mandatory)][string]$Previous)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public struct R { public int L, T, Rt, B; }
public static class U {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("kernel32.dll")] public static extern IntPtr GetConsoleWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
}
'@
[void][U]::SetProcessDPIAware()
function Shot($name) {
  $a = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $s = New-Object Drawing.Bitmap $a.Width, $a.Height
  [Drawing.Graphics]::FromImage($s).CopyFromScreen($a.Location, [Drawing.Point]::Empty, $a.Size)
  $m = New-Object IO.MemoryStream; $s.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg)
  "SHOT $name " + [Convert]::ToBase64String($m.ToArray())
}
function Place($name) {
  $w = Get-Process GearDot -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | Select-Object -First 1
  if (-not $w) { "INFO $name no window"; return }
  $r = New-Object R; [void][U]::GetWindowRect($w.MainWindowHandle, [ref]$r)
  $k = [Windows.Forms.SystemInformation]::WorkingArea
  "INFO $name window $($r.L),$($r.T)-$($r.Rt),$($r.B) work area $($k.Left),$($k.Top)-$($k.Right),$($k.Bottom) inside=$($r.T -ge $k.Top -and $r.B -le $k.Bottom -and $r.L -ge $k.Left -and $r.Rt -le $k.Right)"
}
function Stop-All { Get-Process GearDot, GearDot-DeviceProbe, HeadsetControl -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2 }
(New-Object -ComObject Shell.Application).MinimizeAll()
$app = "$env:RUNNER_TEMP\app"
Expand-Archive "$Build\GearDot-Portable.zip" $app
Copy-Item "$env:RUNNER_TEMP\mesa\x64\*.dll" $app
"INFO GearDot.exe $((Get-FileHash $app\GearDot.exe).Hash.ToLower())"
Start-Process "$app\GearDot.exe" '--details'; Start-Sleep 25; Place devices; Shot devices; Stop-All
Start-Process "$app\GearDot.exe" '--settings'; Start-Sleep 12; Place settings; Shot settings; Stop-All
Rename-Item "$app\HeadsetControl.exe" HeadsetControl.off
Start-Process "$app\GearDot.exe" '--details'; Start-Sleep 12; Place missing; Shot missing; Stop-All
Rename-Item "$app\HeadsetControl.off" HeadsetControl.exe
try { Set-DisplayResolution -Width 800 -Height 600 -Force; Start-Sleep 4 } catch { "INFO resolution: $_" }
Start-Process "$app\GearDot.exe" '--settings'; Start-Sleep 12; Place small; Shot small; Stop-All
try { Set-DisplayResolution -Width 1024 -Height 768 -Force; Start-Sleep 4 } catch { "INFO resolution: $_" }

"INFO --- wizard over a running $(Split-Path $Previous -Leaf)"
$exe = "$env:LOCALAPPDATA\Programs\GearDot\GearDot.exe"
Start-Process "$Previous\GearDot-Setup-x64.exe" '/S' -Wait
$old = Start-Process $exe '--background' -PassThru; Start-Sleep 12
"INFO old version $((Get-Item $exe).VersionInfo.FileVersion) running=$(-not $old.HasExited)"
$setup = Start-Process "$Build\GearDot-Setup-x64.exe" -PassThru; Start-Sleep 4
function Next { $setup.Refresh(); [void][U]::PostMessage($setup.MainWindowHandle, 0x111, [IntPtr]1, [IntPtr]::Zero) }
$setup.Refresh(); "INFO setup window '$($setup.MainWindowTitle)'"
Next; Start-Sleep 2; Next; Start-Sleep 25; Shot wizard-installed
Next; Start-Sleep 3; [void][U]::SetForegroundWindow($setup.MainWindowHandle); Shot wizard-complete
"INFO old GearDot closed=$($old.HasExited) new file=$((Get-FileHash $exe).Hash.ToLower())"
Next; Start-Sleep 12
$now = @(Get-Process GearDot -ErrorAction SilentlyContinue)
"INFO after Finish: setup closed=$($setup.HasExited), GearDot processes=$($now.Count)"
Get-Content "$env:LOCALAPPDATA\GearDot\monitor.log" | Where-Object { $_ -match 'lifecycle|update|panic|runtime-error' } | ForEach-Object { "INFO log $_" }
Stop-All
