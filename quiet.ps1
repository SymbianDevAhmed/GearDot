# Build machines start in "Do not disturb". Turn it off, so that notifications show.
Add-Type @'
using System; using System.Runtime.InteropServices;
[ComImport, Guid("6bff4732-81ec-4ffb-ae67-b6c1bc29631f"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IQuiet {
  [return: MarshalAs(UnmanagedType.LPWStr)] string GetProfile();
  void SetProfile([MarshalAs(UnmanagedType.LPWStr)] string id);
}
[ComImport, Guid("f53321fa-34f8-4b7f-b9a3-361877cb94cf")] public class QuietClass { }
public static class Quiet {
  public static string Get() { return ((IQuiet)new QuietClass()).GetProfile(); }
  public static void Set(string id) { ((IQuiet)new QuietClass()).SetProfile(id); }
}
public static class K { [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e); }
'@
"QUIET before $([Quiet]::Get())"
[Quiet]::Set('Microsoft.QuietHoursProfile.Unrestricted')
"QUIET after $([Quiet]::Get())"
