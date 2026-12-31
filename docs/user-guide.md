# GearDot user guide

## Download and run

Download a Windows 10 or 11 x64 package from [GitHub Releases](https://github.com/SymbianDevAhmed/GearDot/releases/latest).

| Package | How to use it |
|---|---|
| **EXE installer** | Run `GearDot-Setup-x64.exe` and choose the installation folder in the wizard |
| **MSI installer** | Run `GearDot-Setup-x64.msi` to install through Windows Installer |
| **Portable ZIP** | Extract the full ZIP to a writable folder and run `GearDot.exe` |

Choose one installer. The EXE opens a classic setup wizard. Both installers let you choose the installation folder and select **Launch GearDot** at the end. Run the same installer again to **Repair** or **Uninstall**.

For Portable, keep `portable.flag`, `GearDot-DeviceProbe.exe`, and `HeadsetControl.exe` alongside `GearDot.exe`. Right-click the notification-area icon and choose **Exit** before you install an update by hand or replace a Portable copy. From version 1.2.1, Setup closes a running GearDot itself. An installed copy can update itself from **About**. If you installed a preview with a higher version number, uninstall it in **Settings → Apps** before installing the stable release.

## Using GearDot

1. Opening GearDot shows **Devices**, with a short tip the first time. Connect a peripheral by USB, receiver or Bluetooth. Click the notification-area icon to open **Devices**. GearDot scans when connections change. Use the refresh button to scan manually.
2. Use the **pin** button to keep a device at the top. Use the **pencil** menu to rename it, hide it, link another connection, copy its device report, or open battery history. A card shows the time left or the time until full, such as "About 6 h left", once GearDot has a few readings. When one device shows up twice, such as a headset on its receiver and on Bluetooth, GearDot asks whether to link the two into one card.
3. Open **Earbuds** for component batteries, Pin, Disconnect and supported noise modes. In Devices, devices without a battery reading, such as wired keyboards, are grouped at the bottom. Right-click the notification-area icon or the taskbar indicator for Devices, Settings, Refresh now, Noise control (with supported earbuds connected), Taskbar indicator, Mute alerts and Exit.
4. To confirm that a device works, or to report a problem with it, choose **Send report…** in its card menu. For a missing device, connect it and choose **My device isn't listed…** under your devices. Both show the report first, so you can name the device, say what is wrong and delete anything you do not want to share. **Open form** and **GitHub** then open it filled in, in your browser, where you submit it. The form needs no GitHub account, but Google may ask you to sign in. **Copy** puts the report on the clipboard. The report for a missing device lists the names of your connected USB and Bluetooth devices and the model IDs of the USB ones, without serial numbers or Bluetooth addresses.

| Where | Options |
|---|---|
| **Settings → Appearance** | Theme, transparency, Devices background, compact cards, reduced motion and last reading. A mouse or keyboard that goes to sleep keeps its last level, dimmed, for up to 15 minutes. One that you switch off does too, because GearDot cannot tell the two apart. **Last reading** does the same for other devices. |
| **Settings → General** | Refresh interval from 15 to 300 seconds, battery history (on by default; up to seven days on this PC, needed for the time left on cards), and Start with Windows in installed packages. |
| **Settings, in general** | Point at the ⓘ beside a setting to see what it does. |
| **Settings → Display settings** | Separate taskbar and slider settings for each display. |
| **Right-click menu → Mute alerts** | Pause alerts for 1 hour or until GearDot exits, and resume them. Right-click the GearDot icon next to the clock (it may be under the ^ arrow), the taskbar indicator or the screen-edge slider. |
| **Right-click menu → Noise control** | Change the noise mode of connected FreeBuds 6i, Pro 4 or Pro 5, or Galaxy Buds2 and later, without opening the window. The menu does not mark the current mode; the Earbuds page shows it. |
| **Settings → Device profiles** | Taskbar and slider visibility, icon, colour, MAD R model and per-device alerts. A hidden device shows **Show device** here to bring it back. |
| **Settings → Taskbar indicator** | Layout, size, placement, background, connection icons, one icon per device type (the lowest level shows; hover to see each device), charging animation and tray battery selection. |
| **Settings → Screen-edge slider** | Off by default. Display, edge, size, position, accent, charging animation and hover delay. |
| **Settings → Notifications** | Low-battery threshold, notification types, sounds and a test notification. Earbuds that report each part get a separate low battery alert for the left side, the right side and the charging case. |
| **Diagnostics** | Rescan, copy a report and open the logs folder. One list shows every detected device with its connection, level and where the level comes from (the device, an estimate, Windows, XInput or HID). HID battery calibration is folded under it: capture reference percentages at least five points apart, and GearDot saves the mapping if both point to one matching HID field. |
| **Settings → Settings backup** | **Backup** saves your settings and shows when the last backup was made. **Restore…** applies any GearDot backup, from this PC or another one. Backups hold settings, not battery history. |
| **About → Updates** | GearDot checks GitHub for a newer release every 6 hours and shows one notification per new version. A dot stays on **About** in the sidebar until you update. **Update now** downloads it, closes GearDot, installs it and opens GearDot again; your settings stay. The portable edition links to the download page instead. Turn off **Check automatically** to stop the check, or use **Check now**. |

Settings save as soon as you change them. **Restore defaults** asks first, and keeps Start with Windows, HID calibrations and linked devices.

## Supported devices

| Added or expanded coverage | Models and connections |
|---|---|
| **VXE MAD R series** | MAD R, MAD R+, MAD R Major and MAD R Major+. Matching 1K or 8K receivers and USB. A shared hardware ID may need manual variant selection in the device profile. |
| **Mice** | ELECOM BlueLED (Bluetooth), Ninjutso Sora V3, Corsair SABRE v3 PRO, Rapoo VT9 PRO 1K, VT9 Air, VT3SE, and additional endpoints for Pulsar Fusion2, LAMZU, MCHOSE and ATK Holtek/NearLink. |
| **Keyboards** | Selected VGN V98 Pro V3, V87 V2, N75 V2 and V108 endpoints. Additional compatible HID catalogue and Rongyuan receiver entries. |
| **Headsets** | Sony Gold, Platinum and PULSE 3D receivers, Logitech G325 LIGHTSPEED, and the Razer BlackShark V2 Pro PlayStation fallback. The Logitech G435 receiver provides a voltage-based estimate. |
| **Controllers** | Nintendo Joy-Con L/R via Bluetooth HID and compatible NVIDIA SHIELD Controller HID endpoints. |
| **Earbuds** | Huawei FreeArc and FreeBuds 6i, Pro 4 and Pro 5, Soundcore Life P2 Mini and K20i, Motorola Moto Buds family, Baseus Eli 10i Fit, and compatible Apple, Beats, Samsung, Nothing, CMF, Sony, SteelSeries and Fast Pair models. |

See the [device compatibility guide](device-support.md) for models, USB IDs and connection requirements, the [earbud guide](earbud-support.md) for component coverage, and the [device reference audit](device-reference-audit.md) for catalogue comparisons.

| Reading | Meaning |
|---|---|
| **72%** | A percentage from Windows, the device or a supported reader. |
| **~70%** | An estimate from device data, such as stepped Apple or Soundcore telemetry or the G435 receiver voltage. |
| **Low / Medium / Full** | The device reports a qualitative level. |
| **Overall battery** | A combined earbud reading when individual readings are unavailable. |
| **No reading / Battery unavailable** | GearDot has no supported reading for that component or device. |

**USB**, **Dongle**, **Bluetooth** and **Wireless** describe the detected connection. A device can expose different readings over different connections. Wired-only devices appear without a battery level.

### Earbud controls

GearDot implements experimental **Off**, **Awareness** and **Noise canceling** controls for FreeBuds 6i, FreeBuds Pro 4 and Pro 5. The app updates the selected mode after the device confirms it, and follows changes made on the phone or the earbuds while the page is open. The Pro 4 and Pro 5 implementations still need live GearDot verification on Windows. Samsung Galaxy Buds2, Buds2 Pro, Buds FE, Buds3, Buds3 FE, Buds3 Pro, Buds4 and Buds4 Pro have **Off**, **Ambient sound** and **Noise canceling**, plus **Adaptive** on Buds3 Pro, Buds4 and Buds4 Pro; so far a user confirmed them on Buds3 Pro. The modes are also in the right-click menu while one such pair is connected. See the [earbud guide](earbud-support.md) for details. [OpenFreebuds Pro 4 Windows notes](https://github.com/melianmiko/OpenFreebuds/blob/main/docs/devices/HUAWEI_FreeBuds_Pro_4.md) · [HuaweiPods protocol reference](https://github.com/Nshpiter/HuaweiPods/blob/main/app/src/main/java/moe/chenxy/huaweipods/pods/DeviceCapabilities.kt)

## Where GearDot keeps its data

Installed copies keep settings, logs and battery history in `%LOCALAPPDATA%\GearDot`. Portable keeps settings in the `data` folder next to `GearDot.exe`. Copies before 1.0.1 used `%LOCALAPPDATA%\G435Battery`; GearDot moves it on first start.

When an update changes the settings format, GearDot first saves the old file as `settings-v1-before-upgrade.json` in the same folder. To go back to an older version, restore that file as `settings.json`.

