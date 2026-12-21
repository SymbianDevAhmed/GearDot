# 🔋 GearDot

<p align="center">
  <img src="assets/geardot.svg" width="96" alt="GearDot logo">
</p>

<p align="center">See the battery level and connection type of your devices from the Windows taskbar.</p>

<p align="center">
  <a href="https://github.com/SymbianDevAhmed/GearDot/releases/latest"><strong>Download for Windows</strong></a>
  · <a href="docs/device-support.md">Device compatibility</a>
  · <a href="docs/user-guide.md">User guide</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D4?style=for-the-badge" alt="Windows 10 and 11 x64">
  <img src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue?style=for-the-badge" alt="GPL 3.0 or later">
</p>

---

## 🚀 Quick start

Choose a package for **Windows 10 or 11 (64-bit)**.

| Download | How to use it |
|---|---|
| [**EXE installer**](https://github.com/SymbianDevAhmed/GearDot/releases/latest/download/GearDot-Setup-x64.exe) | Run the setup wizard. |
| [**Portable ZIP**](https://github.com/SymbianDevAhmed/GearDot/releases/latest/download/GearDot-Portable.zip) | Extract the whole ZIP to a folder and run `GearDot.exe` from that folder. |
| [**MSI installer**](https://github.com/SymbianDevAhmed/GearDot/releases/latest/download/GearDot-Setup-x64.msi) | Open the package with Windows Installer. |

Connect a compatible device, then click the **GearDot icon** in the Windows notification area near the clock to see its battery and connection status.

---

## 📸 Screenshots

| Devices | Earbuds |
|:---:|:---:|
| <img src="docs/images/geardot-connected-devices.png" width="360" alt="GearDot Devices with a VXE mouse, Logitech G435 and Akko keyboard"> | <img src="docs/images/geardot-earbuds.png" width="360" alt="GearDot Earbuds showing separate Huawei left, case and right levels and a Soundcore overall battery"> |
| Connected peripherals and their battery readings. | Separate component readings and an overall battery fallback. |

| Taskbar indicator | Charging marker |
|:---:|:---:|
| <img src="docs/images/geardot-taskbar.png" alt="GearDot taskbar with headset and earbud battery percentages"> | <img src="docs/images/geardot-charging.png" alt="GearDot taskbar battery percentage with a bright blue charging bolt"> |

Screenshots are from GearDot development builds. Available readings and controls vary with the connected hardware.

---

## ✨ Features

- **Devices and earbuds.** View battery and connection status, pin devices and see separate left, right and case levels when reported.
- **Taskbar and edge slider.** Keep battery readings visible with taskbar widgets or an edge slider. Configure each display independently.
- **Alerts and history.** Set battery alerts and optionally record up to seven days of battery history locally.
- **Profiles and diagnostics.** Rename and organise devices, link alternate connections, export a diagnostic report and calibrate battery readings for compatible devices.

**First use:** Open **Devices** from the notification-area icon. Pin a peripheral to keep it at the top, or open **Earbuds** to see which battery readings your model reports. Use **Settings** to change the tray and edge displays and select **Save settings** to apply your changes.

If a device is missing or its reading looks wrong, rescan in **Diagnostics**, then copy the report with the device model and connection type. The [user guide](docs/user-guide.md) covers settings, calibration, backups and troubleshooting.

---

## 🔌 Supported devices

GearDot reads compatible mice, keyboards, headsets, earbuds and controllers over USB, wireless receivers or Bluetooth. Battery readings depend on the model and connection. A reading prefixed with `~` is an estimate based on device data.

**Experimental earbud noise controls** are available for Huawei FreeBuds 6i, Pro 4 and Pro 5. The Pro 4 and Pro 5 implementations still need direct verification on Windows.

- [Device compatibility](docs/device-support.md)
- [Device registry](docs/device-registry.md): every catalogued USB ID with its verification status
- [Report a device](../../issues/new?template=device-report.yml)
- [Earbud battery and control support](docs/earbud-support.md)
- [Device reference audit](docs/device-reference-audit.md)

---

## 🛠️ Build from source

| Path | Contents |
|---|---|
| [`src/`](src/) | Windows app, device detection, reader integration, and diagnostics |
| [`vendor/`](vendor/) | Device-reader sources and integration notes |
| [`installer/`](installer/) | EXE, MSI, and Portable packaging files |
| [`tests/`](tests/) | Protocol fixtures and automated checks |

To build from source on Windows, install Rust 1.99 or newer, Visual Studio Build Tools with the C++ workload, and MinGW-w64 on your PATH. Run [`BUILD.cmd`](BUILD.cmd) from the repository root. The script runs Cargo tests and builds the release binaries and device probe. See [contributing notes](CONTRIBUTING.md), [packaging instructions](installer/README.md), and the [changelog](CHANGELOG.md).

---

## 📄 Licence and credits

GearDot is released under the [GNU General Public License v3 or later](LICENSE). Many device readers come from the open-source BatteryHub projects in [Rust](https://github.com/ferloom/Wireless-Device-Battery-Monitor) and [C++](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor) and from [HeadsetControl](https://github.com/Sapd/HeadsetControl); GearDot adds its own readers, the device registry, connection detection and the Windows interface. See the [security policy](SECURITY.md), the [code signing policy](CODE_SIGNING.md), the [third-party notices](THIRD-PARTY-NOTICES.txt) and [vendored source revisions](vendor/README.md) for the bundled components.

> [!NOTE]
> GearDot is an independent project. Device models and manufacturer names are listed for compatibility reference. All trademarks belong to their respective owners.

---

## 👨‍💻 Developer

**[Ahmed Gaber](https://github.com/SymbianDevAhmed)** · Creator of GearDot
