# 🔋 GearDot – Windows Battery Monitor

<p align="center">
  <img src="assets/geardot.svg" width="96" alt="GearDot logo">
</p>

<p align="center">
  Battery readings for connected mice, keyboards, headsets, earbuds, and controllers on Windows.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D4?style=for-the-badge" alt="Windows 10 and 11 x64">
  <img src="https://img.shields.io/badge/Rust-Desktop_App-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue?style=for-the-badge" alt="GPL 3.0 or later">
  <a href="https://github.com/SymbianDevAhmed/GearDot/releases/latest"><img src="https://img.shields.io/badge/GitHub-Download-181717?style=for-the-badge&logo=github&logoColor=white" alt="Download from GitHub"></a>
</p>

## What GearDot does

GearDot shows battery and connection information for compatible mice, keyboards, headsets, earbuds and controllers on Windows. Readings are collected locally with Windows APIs and bundled device readers.

| Feature | What you can do |
|---|---|
| **Devices** | See connected devices and current battery readings. Drag to reorder, pin as many devices as you like, rename devices, and choose where they appear. |
| **Earbuds** | See Left, Case and Right batteries when reported. Pin earbuds, disconnect supported Bluetooth devices while preserving their pairing, and change supported noise modes. |
| **Taskbar and tray** | Choose the standard strip, compact rings, native Windows tray icons, or automatic layout. Pick which devices, connection icons and CPU, GPU or RAM readings appear. A coloured bolt shows charging. |
| **Screen-edge slider** | Show battery rings along a screen edge. Hover over a device to open its animated detail card. Set the animation duration and hover delay, or preview the motion. |
| **Independent displays** | Set the taskbar indicator and edge slider separately per display under **Controls → Display settings**. |
| **Device matching** | Combine duplicate records when GearDot can identify the same device. Use **Link another connection** in the pencil menu for alternate connections with different Windows identities. |
| **Alerts and history** | Configure low-battery, full-charge and reconnect alerts. Mute alerts temporarily or for the session. Optionally keep up to seven days of local battery history and get a discharge estimate when enough samples are available. |
| **Diagnostics and calibration** | Rescan, copy a diagnostic report and open logs. Calibrate a compatible vendor-defined HID battery field using two reference percentage readings. |
| **Appearance and backup** | Choose a theme, transparency, Devices background, compact cards and reduced motion. Export settings or review a loaded backup before restoring it. |

## Screenshots

| Devices | Earbuds |
|:---:|:---:|
| <img src="docs/images/geardot-connected-devices.png" width="360" alt="GearDot Devices with a VXE mouse, Logitech G435 and Akko keyboard"> | <img src="docs/images/geardot-earbuds.png" width="360" alt="GearDot Earbuds showing separate Huawei left, case and right levels and a Soundcore overall battery"> |
| Connected peripherals and their battery readings. | Separate component readings and an overall battery fallback. |

| Taskbar indicator | Charging marker |
|:---:|:---:|
| <img src="docs/images/geardot-taskbar.png" alt="GearDot taskbar with headset and earbud battery percentages"> | <img src="docs/images/geardot-charging.png" alt="GearDot taskbar battery percentage with a bright blue charging bolt"> |

Screenshots are from GearDot development builds. Available readings and controls vary with the connected hardware.

## Supported devices

| Added or expanded coverage | Models and connections |
|---|---|
| **VXE MAD R series** | MAD R, MAD R+, MAD R Major and MAD R Major+. Matching 1K or 8K receivers and USB. A shared hardware ID may need manual variant selection in the device profile. |
| **Mice** | ELECOM BlueLED (Bluetooth), Ninjutso Sora V3, Corsair SABRE v3 PRO, Rapoo VT9 PRO 1K, VT9 Air, VT3SE, and additional endpoints for Pulsar Fusion2, LAMZU, MCHOSE and ATK Holtek/NearLink. |
| **Keyboards** | Selected VGN V98 Pro V3, V87 V2, N75 V2 and V108 endpoints. Additional compatible HID catalogue and Rongyuan receiver entries. |
| **Headsets** | Sony Gold, Platinum and PULSE 3D receivers, Logitech G325 LIGHTSPEED, and the Razer BlackShark V2 Pro PlayStation fallback. The Logitech G435 receiver provides a voltage-based estimate. |
| **Controllers** | Nintendo Joy-Con L/R via Bluetooth HID and compatible NVIDIA SHIELD Controller HID endpoints. |
| **Earbuds** | Huawei FreeArc and FreeBuds 6i, Pro 4 and Pro 5, Soundcore Life P2 Mini and K20i, Motorola Moto Buds family, Baseus Eli 10i Fit, and compatible Apple, Beats, Samsung, Nothing, CMF, Sony, SteelSeries and Fast Pair models. |

See the [device compatibility guide](docs/device-support.md) for models, USB IDs and connection requirements, the [earbud guide](docs/earbud-support.md) for component coverage, and the [device reference audit](docs/device-reference-audit.md) for catalogue comparisons.

| Reading | Meaning |
|---|---|
| **72%** | A percentage from Windows, the device or a supported reader. |
| **~70%** | An estimate from device data, such as stepped Apple or Soundcore telemetry or the G435 receiver voltage. |
| **Low / Medium / Full** | The device reports a qualitative level. |
| **Overall battery** | A combined earbud reading when individual readings are unavailable. |
| **No reading / Battery unavailable** | GearDot has no supported reading for that component or device. |

**USB**, **Dongle**, **Bluetooth** and **Wireless** describe the detected connection. A device can expose different readings over different connections. Wired-only devices appear without a battery level.

### Earbud controls

GearDot implements experimental **Off**, **Transparency** and **Noise cancelling** controls for FreeBuds 6i, FreeBuds Pro 4 and Pro 5. The app updates the selected mode after the device confirms it. The Pro 4 and Pro 5 implementations still need live GearDot verification on Windows. [OpenFreebuds Pro 4 Windows notes](https://github.com/melianmiko/OpenFreebuds/blob/main/docs/devices/HUAWEI_FreeBuds_Pro_4.md) · [HuaweiPods protocol reference](https://github.com/Nshpiter/HuaweiPods/blob/main/app/src/main/java/moe/chenxy/huaweipods/pods/DeviceCapabilities.kt)

## 📥 Download and Run

Download a Windows 10 or 11 x64 package from [GitHub Releases](https://github.com/SymbianDevAhmed/GearDot/releases/latest).

| Package | How to use it |
|---|---|
| **EXE installer** | Run `GearDot-Setup-x64.exe` and choose the installation folder in the wizard |
| **MSI installer** | Run `GearDot-Setup-x64.msi` to install through Windows Installer |
| **Portable ZIP** | Extract the full ZIP to a writable folder and run `GearDot.exe` |

Choose one installer. The EXE opens a classic setup wizard. Both installers let you choose the installation folder and select **Launch GearDot** at the end. Run the same installer again to **Repair** or **Uninstall**.

For Portable, keep `portable.flag`, `GearDot-DeviceProbe.exe`, and `HeadsetControl.exe` alongside `GearDot.exe`. Right-click the notification-area icon and choose **Exit** before installing an update. If you installed a preview with a higher version number, uninstall it in **Settings → Apps** before installing the stable release.

---

## Using GearDot

1. Connect a peripheral by USB, receiver or Bluetooth. Click the notification-area icon to open **Devices**. GearDot scans when connections change. Use the refresh button to scan manually.
2. Use the **pin** button to keep a device at the top. Use the **pencil** menu to rename it, link another connection, copy its device report, or open battery history when available.
3. Open **Earbuds** for component batteries, Pin, Disconnect and supported noise modes. Right-click the notification-area icon or taskbar strip for Battery details, Settings, Refresh now, Widget and Exit.
4. For a missing device or incorrect reading, open **Diagnostics** and copy the report. Include the model, connection type and expected reading when [opening a GitHub issue](https://github.com/SymbianDevAhmed/GearDot/issues).

| Where | Options |
|---|---|
| **Controls** | Toggle widgets, mute alerts, enable independent displays and open HID battery calibration. To calibrate, capture reference percentages at least five points apart. GearDot saves the mapping if both point to one matching HID field. |
| **Settings → Appearance** | Theme, transparency, Devices background, compact cards, reduced motion, last-known battery and optional system readings in Devices. |
| **Settings → General** | Refresh interval from 15 to 300 seconds. Start with Windows in installed packages. |
| **Settings → Device profiles** | Rename, pin, hide, or choose widget visibility. Configure per-device alerts and custom polling for compatible built-in readers. |
| **Settings → Taskbar indicator** | Layout, size, placement, background, connection icons, system readings, charging animation and tray battery selection. |
| **Settings → Screen-edge slider** | Display, edge, size, position, accent, charging animation, hover delay and detail animation timing. |
| **Settings → Notifications** | Low-battery threshold, notification types, sounds and a test notification. |
| **Diagnostics** | Rescan, copy a report, open logs, inspect device readers and enable local battery history. |
| **Backup** | Export, open the backup folder, load a backup and confirm the restore. |

Use **Save settings** to apply changes in Settings. **Restore defaults** loads the defaults for review. GearDot prompts you to save or discard pending changes when leaving Settings.

## 🛠️ Technologies & Tools

<p align="center">
  <img src="https://img.shields.io/badge/Rust-Cargo-8B4513?style=for-the-badge&logo=rust&logoColor=white" alt="Rust and Cargo">
  <img src="https://img.shields.io/badge/C%2B%2B-Device_Readers-00599C?style=for-the-badge&logo=cplusplus&logoColor=white" alt="C++ device readers">
  <img src="https://img.shields.io/badge/Windows-PnP%20%2F%20HID%20%2F%20Bluetooth-0078D4?style=for-the-badge" alt="Windows PnP, HID, and Bluetooth">
  <img src="https://img.shields.io/badge/GitHub_Actions-CI-2088FF?style=for-the-badge&logo=githubactions&logoColor=white" alt="GitHub Actions">
</p>

| Path | Contents |
|---|---|
| [`src/`](src/) | Windows app, device detection, reader integration, and diagnostics |
| [`vendor/`](vendor/) | Device-reader sources and integration notes |
| [`installer/`](installer/) | EXE, MSI, and Portable packaging files |
| [`tests/`](tests/) | Protocol fixtures and automated checks |

To build from source on Windows, install Rust 1.99 or newer, Visual Studio Build Tools with the C++ workload, and MinGW-w64 on your PATH. Run `BUILD.cmd` from the repository root. See [contributing notes](CONTRIBUTING.md), [packaging instructions](installer/README.md), and the [changelog](CHANGELOG.md).

---

## 📄 Licence and Credits

GearDot is released under the [GNU General Public License v3 or later](LICENSE). See the [third-party notices](THIRD-PARTY-NOTICES.txt) and [vendored source revisions](vendor/README.md) for the bundled components.

> [!NOTE]
> GearDot is an independent project. Device models and manufacturer names are listed for compatibility reference. All trademarks belong to their respective owners.

---

## 👨‍💻 Author

**Ahmed Gaber**
