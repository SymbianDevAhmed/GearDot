# Code signing policy

GearDot's Windows release files are prepared for free code signing through the [SignPath Foundation](https://signpath.org) open-source program. Until that application is approved, releases are unsigned and Windows SmartScreen may warn when they are first run.

Once approved: free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## Scope

Signed files are built by GitHub Actions from this public repository:

- `GearDot.exe`
- `GearDot-DeviceProbe.exe`
- `GearDot-Setup-x64.exe`
- `GearDot-Setup-x64.msi`

The bundled `HeadsetControl.exe` is a third-party component and is not signed with GearDot's certificate.

## Team roles

| Role | Person |
|---|---|
| Author and reviewer | [Ahmed Gaber (@SymbianDevAhmed)](https://github.com/SymbianDevAhmed) |
| Approver | [Ahmed Gaber (@SymbianDevAhmed)](https://github.com/SymbianDevAhmed) |

Every signing request is approved manually. All team members use multi-factor authentication on GitHub and SignPath.

## Privacy

GearDot asks GitHub for the latest release version every 6 hours, which can be turned off in About. When you choose **Update now**, it also downloads the installer of that release from GitHub. It sends no device data or usage data anywhere.
