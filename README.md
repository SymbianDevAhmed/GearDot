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

> [!NOTE]
> Windows may show **Windows protected your PC** the first time you run GearDot, because it is [not signed yet](CODE_SIGNING.md). If you downloaded it from this page or from [GitHub Releases](https://github.com/SymbianDevAhmed/GearDot/releases/latest), choose **More info**, then **Run anyway**. Do not run a copy from any other site.

Connect a compatible device, then click the **GearDot icon** in the Windows notification area near the clock to see its battery and connection status.

---

## 📸 Screenshots

| Devices | Earbuds |
|:---:|:---:|
| <img src="docs/images/geardot-connected-devices.png" width="360" alt="GearDot Devices with Huawei earbuds, a phone, HUAWEI MOUSE CD23 and VXE MAD R mice and a Logitech G435 headset"> | <img src="docs/images/geardot-earbuds.png" width="360" alt="GearDot Earbuds showing left, case and right levels of HUAWEI FreeBuds 6i and FreeArc, with the noise modes Off, Awareness and Noise canceling"> |
| Connected peripherals and their battery readings. | The level of each side and the case, and the noise modes. |

| Taskbar indicator | Charging marker | One icon per type |
|:---:|:---:|:---:|
| <img src="docs/images/geardot-taskbar.png" alt="GearDot taskbar icons for earbuds at 90%, a headset at about 94% and a mouse at 65%"> | <img src="docs/images/geardot-charging.png" alt="GearDot taskbar battery percentage with a charging bolt"> | <img src="docs/images/geardot-taskbar-hover.png" width="200" alt="Pointing at the earbuds icon lists four earbuds with their levels"> |

Screenshots are from GearDot 1.2.0; the taskbar ones are from 1.1.0. Available readings and controls vary with the connected hardware.

---

## ✨ Features

- **Devices and earbuds.** View battery and connection status, pin devices and see separate left, right and case levels when reported.
- **Noise control.** Change the noise mode of [supported Huawei and Samsung earbuds](#-supported-devices) from the Earbuds page or the right-click menu.
- **Taskbar and edge slider.** Keep battery readings visible on the taskbar, with one icon per device type, or in an optional slider at the screen edge. Configure each display independently.
- **Time left and alerts.** See the time left or the time until full on each card, get low-battery alerts, and mute them for an hour from the right-click menu. Battery history stays on your PC.
- **Updates.** GearDot tells you about a new version, and **Update now** in **About** installs it without a browser. The Portable edition links to the download instead.
- **Profiles and diagnostics.** Rename, pin and hide devices, link one device's two connections, send a filled-in report about a device with a form or on GitHub, and calibrate readings for compatible devices.

**First use:** Open **Devices** from the GearDot icon near the clock. Pin a peripheral to keep it at the top, or open **Earbuds** for left, right and case levels. Right-click the icon or the taskbar indicator for quick options such as **Mute alerts**. Settings save as soon as you change them; point at an ⓘ to see what a setting does.

If a device is missing, connect it and choose **My device isn't listed…** in Devices. If its reading looks wrong, choose **Send report…** in its menu. The [user guide](docs/user-guide.md) covers settings, calibration, backups and troubleshooting.

---

## 🔌 Supported devices

GearDot reads compatible mice, keyboards, headsets, earbuds and controllers over USB, wireless receivers or Bluetooth. Battery readings depend on the model and connection. A reading prefixed with `~` is an estimate based on device data.

**Experimental earbud noise controls** are available for Huawei FreeBuds 6i, Pro 4 and Pro 5, and for Samsung Galaxy Buds2, Buds2 Pro, Buds FE, Buds3, Buds3 FE, Buds3 Pro, Buds4 and Buds4 Pro. FreeBuds 6i and Buds3 Pro have been confirmed with GearDot so far; the others still need direct verification on Windows.

- [Device compatibility](docs/device-support.md)
- [Device registry](docs/device-registry.md): every catalogued USB ID with its verification status
- Report a device: [with the form](https://docs.google.com/forms/d/e/1FAIpQLSdIEZWjJ_rYy5hBWz_jQ4XjDXOyW87xjW5zNgtkze037EfXrw/viewform) (no GitHub account needed) or [on GitHub](../../issues/new?template=device-report.yml)
- [Earbud battery and control support](docs/earbud-support.md)
- [Device reference audit](docs/device-reference-audit.md)

---

## 🔢 Version numbers

A version has three numbers, such as **1.2.0**, based on [Semantic Versioning](https://semver.org/):

| Number | Goes up when | Example |
|---|---|---|
| **1**.2.0 | there is a big change, for example when older settings can no longer be used | 2.0.0 |
| 1.**2**.0 | there are new features; your settings carry over | 1.1.0 → 1.2.0 added noise control for Samsung earbuds, the report form and updates from inside GearDot |
| 1.2.**0** | there are only fixes | 1.2.0 → 1.2.1 keeps the level of a sleeping mouse on screen, and Setup closes GearDot itself |

When one number goes up, the numbers after it start again at 0. The [changelog](CHANGELOG.md) lists what changed in each version, and GearDot tells you when a newer one is out.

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
