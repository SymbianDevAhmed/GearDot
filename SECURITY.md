# Security policy

## Supported versions

Security fixes are made for the latest release only. Update to the [latest release](https://github.com/SymbianDevAhmed/GearDot/releases/latest) before reporting.

## Reporting a vulnerability

Do not open a public issue. Report it privately on GitHub: open the repository's **Security** tab and choose **Report a vulnerability**.

Include the GearDot version, the package (installer or Portable), the steps to reproduce and the impact you expect. You will get a first reply within 7 days, and a fix or a decision within 30 days.

## Scope

GearDot runs as the signed-in user and needs no administrator rights. It reads device data over USB HID and Bluetooth, starts its bundled helpers (`GearDot-DeviceProbe.exe` and `HeadsetControl.exe`) from its own folder, and asks GitHub for the latest release version every 6 hours, which can be turned off in About. **Update now** downloads the installer of that release from GitHub over HTTPS, compares it with the SHA-256 that GitHub gives for it, and starts it only if they match. The installer is not signed yet; see the [code signing policy](CODE_SIGNING.md).

Problems in the bundled BatteryHub or HeadsetControl components are in scope when GearDot exposes them; they are also reported to those projects.
