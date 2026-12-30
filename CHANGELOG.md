# Changelog

What the numbers mean: [version numbers](README.md#-version-numbers).

## 1.2.1 — not released yet

### Fixed

- Setup closes a running GearDot before it installs. Installing by hand while GearDot was open reported success but left the old version running until you chose Exit or restarted Windows. Uninstalling closes it too.
- The Settings window opens beside the clock like Devices, and the window gets shorter on a small display. Part of it could open below the screen.
- Devices says when files that belong to GearDot are missing, names them and tells you how to bring them back. Some battery levels were just absent.
- A mouse or keyboard that goes to sleep keeps its last level for up to 15 minutes, dimmed and with its age, on Devices, the taskbar indicator and the slider. It used to disappear until you moved it. **Last reading** in Settings does the same for other devices; it kept them for one minute, and never worked for the VXE MAD R and the Logitech G435.
- **Reconnect alerts** no longer shows "Device connected" each time a mouse or keyboard wakes up, only when it was away for more than 15 minutes or its receiver was unplugged.
- Earbuds no longer keeps showing "Reading the current mode…" after a noise control change failed, or when the earbuds do not report their mode.

## 1.2.0 — 2026-12-27

**Why 1.2.0 and not 1.1.1:** a patch number (1.1.x) is for fixes only. This release also adds features, so it is a minor version. Settings from 1.1.0 stay as they are.

The 1.2.0 download was replaced on the evening of 27 December 2026 to add **Update now**. If you installed 1.2.0 before that, install it once more: GearDot can't tell the two apart by their number.

### New

- **Update now** in About installs a new version from inside GearDot. It downloads the installer from GitHub, checks it against the checksum GitHub gives for it, closes, installs and opens again. Settings stay. If anything fails, the version you have keeps working. The portable edition still links to the download page.
- A dot on **About** in the sidebar while a new version is waiting. The Windows notification is shown once and disappears after a few seconds.
- The low battery alert for earbuds names the side that is low, such as "right earbud 15%", and each side has its own alert. There is also an alert when the charging case is low.
- **Noise control** in the right-click menu of the GearDot icon and the taskbar indicator changes the mode of FreeBuds 6i, Pro 4 and Pro 5 without opening the window. It appears while one such pair is connected.
- **Noise control** for Samsung Galaxy Buds2, Buds2 Pro, Buds FE, Buds3, Buds3 FE, Buds3 Pro, Buds4 and Buds4 Pro, on the Earbuds page and in the right-click menu: Off, Ambient sound and Noise canceling, plus Adaptive on Buds3 Pro, Buds4 and Buds4 Pro. A user confirmed the modes on Buds3 Pro; the other models have not been tried with GearDot. When the earbuds miss a command, GearDot sends it once more, and `monitor.log` says why a change failed.
- **My device isn't listed…** in Devices makes a report with the names of your connected USB and Bluetooth devices and the model IDs of the USB ones, so support for a missing device can be added. Serial numbers and Bluetooth addresses are left out.
- Reports can be sent with a Google form, without a GitHub account. **My device isn't listed…** and **Send report…** show the report in GearDot first, where you name the device, choose what is wrong and delete anything you do not want to share. Then open it in the form or on GitHub, or copy it.
- **Read Logitech G435 battery** in Settings → Device profiles, for the older G435 receiver (`046D:0ACB`). It is off by default and appears only when that receiver is connected. Each read pauses the headset's sound and microphone for a second or two, so GearDot reads it at most every 15 minutes and only while no sound is playing. The level is an estimate from the battery voltage. Not yet tried on a real headset with GearDot.

### Changed

- GearDot looks for a new version every 6 hours instead of once a day. It still only asks GitHub for the latest version number, and **Check automatically** in About turns it off.
- Noise control for Huawei earbuds uses the names and symbols of the Huawei app: Off, Awareness and Noise canceling. The page now follows a mode changed on the phone or the earbuds within about 10 seconds, so **Check current mode** is gone. Only the symbol of the selected mode lights up, without a frame around it.
- **Send report…** in a device's menu replaces **Report on GitHub…**. It uses the detected device name instead of a name you gave the device, and long reports are shortened so the browser can open them. An owner's name in a device name, such as "Ahmed's Buds3 Pro", is left out.
- A laptop's own touchpad and keyboard, such as "HIDI2C Device", are no longer listed under **No battery reading**. GearDot leaves out the mice and keyboards that Windows says are part of the computer.

### Fixed

- About shows the result of the automatic update check while the window is open. It kept its old state until the window was opened again.
- Reading the battery, reading the noise mode and changing it now take turns on Huawei earbuds, which accept one connection at a time.
- GearDot no longer closes by itself about 20 seconds after it starts on some PCs, which made every device disappear. Reported with AirPods Pro on a laptop.
- AirPods and Beats keep their battery level between announcements. Each scan started from nothing, so the level, and the taskbar widget with it, vanished whenever the earbuds stayed quiet for a few seconds. The last level now stays for up to 5 minutes while Windows reports them connected.
- Earbuds that report each side show the weaker side as their main level, or the side in use while the other one charges. The main level came from Windows, which rounds it, so a card could say 100% with the right side at 92%, and a low battery alert could come late. Seen on FreeBuds 6i and FreeArc.
- **Copy report** in the menu of a Bluetooth device copies its report instead of saying "Device report unavailable."
- A Bluetooth name that Windows cut in the middle of a letter no longer ends in "�".
- Earbuds with "Buds" in their name, such as "Ahmed's Buds3 Pro", stay on the Earbuds page when a scan does not get the level of each side.
- A Bluetooth mouse or keyboard whose own name differs from its name in Windows is listed once. A Logitech Lift was shown as both "LIFT" and "Logitech LIFT VERTICAL ERGONOMIC MOUSE", then twice under the second name.
- GameSir Cyclone 2 (`3537:100B`) shows its own name instead of "Xbox 360 Controller for Windows".
- A device plugged into a USB hub no longer takes the hub's name, such as "USB2.1 Hub".
- A controller with keyboard or mouse interfaces is listed once.
- The Tezarre TK63 receiver (`25A7:FA17`) is listed as a keyboard instead of a mouse. The Keycool KC-84 uses the same receiver, so both names are shown. Its battery level is not supported yet.
- The RIG WX1 headset (`047F:C05F`) is recognised when Windows lists it as speakers. Its battery level is not supported yet.
- A device on a receiver that Windows only calls "2.4G Wireless Receiver" is listed once instead of twice. Reported with a Redragon M914 on `25A7:FA7C`.
- Mice on `25A7:FA7C` are shown as "Wireless gaming mouse", not "Fantech Helios Go XD5". Redragon, Fantech, Ardor Gaming and Lamzu mice all use this receiver ID, so GearDot cannot tell the model. Choose **Rename** in the device's menu to give it its own name.
- Mice on the `25A7:FA07`, `25A7:FA08` and `36A7:A880` receivers are no longer listed twice when the bundled readers call them by different names.

## 1.1.0 — 2026-12-22

**Why 1.1.0 and not 1.0.1:** a patch number (1.0.x) is for fixes only. This release adds features, removes the CPU, GPU and RAM readings and changes the settings file, so it is a minor version. Settings from 1.0.0 are upgraded automatically, and a copy of the old file is kept.

### New

- Device cards show the time left or the time until full, such as "About 6 h left". Battery history, which this needs, is now on by default and stays on this PC.
- When one device shows up on two connections, such as a headset on its receiver and on Bluetooth, GearDot offers to link them into one card.
- **Report on GitHub…** in each card menu opens a device report with the model, connection, version and diagnostic report filled in.
- **Hide device** in each card menu. Bring the device back from Settings → Device profiles.
- **Mute alerts** for 1 hour or until GearDot exits, from the right-click menu of the GearDot icon, the taskbar indicator or the slider.
- One taskbar icon per device type, showing the lowest level. Point at it to see each device.
- A daily update check with one notification per new version, and **Check now** in About.
- Settings backup inside Settings: **Backup**, **Restore…** (from this PC or another one) and **Open folder**.
- An ⓘ beside settings explains each one when you point at it.
- A short tip on Devices the first time GearDot opens.
- A clear message when the window cannot open, for example on a PC without OpenGL 2.0, instead of nothing appearing.
- Screen reader support in the GearDot window.
- Checked on real hardware: VXE MAD R (receiver and cable) matches the VXE app; Huawei FreeArc, FreeBuds 6i and Mouse CD23, and Soundcore K20i and Life P2 Mini match their vendors' apps; the Logitech G435 receiver estimate is within 5 points of the Bluetooth reading near full charge.

### Changed

- Settings save as soon as they change; there is no Save button. **Restore defaults** asks first and keeps Start with Windows, HID calibrations and linked devices.
- Simpler Settings: 38 options instead of 48, and 8 per device instead of 13, with shorter labels.
- Sidebar: Devices, Earbuds and Diagnostics, then Settings and About. The Controls page is gone: display settings moved to Settings and temporary mute to the right-click menu.
- Diagnostics: actions in one row, a one-line scan summary and one list of detected devices with where each level comes from. HID calibration is folded under **Advanced**.
- About: one card with the version and the update status.
- Devices without a battery reading, such as wired keyboards, fold into a compact list at the bottom of Devices.
- Earbuds that report one overall level no longer show empty left, case and right tiles.
- Earbuds without noise control no longer show a "not supported" note under each pair.
- Look-alike taskbar icons, such as two pairs of earbuds of one brand, get different colours.
- Device names come from a device registry instead of generic Windows names such as "USB Receiver".
- Menu names: **Devices** (was Battery details), **Taskbar indicator** (was Widget), and **Open folder** in Diagnostics and Settings backup.
- New installs start with the screen-edge slider off. Existing settings keep it as it was.
- The data folder moves from `%LOCALAPPDATA%\G435Battery` to `%LOCALAPPDATA%\GearDot` on first start. If the old folder is in use, GearDot keeps using it and tries again at the next start.
- The settings file now has a version number. Before an upgrade changes it, GearDot keeps a copy (`settings-v1-before-upgrade.json`). An unreadable file, or one from a newer GearDot, is kept aside instead of being overwritten.

### Removed

- CPU, GPU and RAM readings, on the taskbar, per display and on Devices. Old settings that turned them on still load.
- Slider timing options except **Hover delay**.
- The per-device refresh interval. Every device uses the refresh interval in Settings → General.
- **Show in Devices**, **Pin** and **Name** in device profiles. Pin and Rename stay on each card.

### Fixed

- GearDot no longer needs the Microsoft Visual C++ Redistributable. 1.0.0 could fail to start with a "VCRUNTIME140.dll was not found" message on a PC without it. The runtime is now built into `GearDot.exe` and `diagnostic.exe`.
- Windows no longer draws an old-style title bar and border around GearDot while a file picker is open.
- A MAD R reply with an out-of-range voltage no longer ends the read with an error.
- Battery history is written through a temporary file, so a crash or power loss cannot cut it short.
- Two CSV exports in the same second no longer overwrite each other.
- Portable copies no longer show an unsaved Start with Windows change.
- Options that still apply with per-display settings (one icon per type, tray icon, animation) are no longer hidden.
- `serde_json` 1.0.157 for RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.

### For contributors

- A device registry (`assets/devices/catalog.json`) with verification status and evidence, and a generated [device registry](https://github.com/SymbianDevAhmed/GearDot/blob/main/docs/device-registry.md) page. A test checks that every documented USB ID has a reader or registry entry.
- Device report and bug report forms, a [security policy](https://github.com/SymbianDevAhmed/GearDot/blob/main/SECURITY.md) and a [code signing policy](https://github.com/SymbianDevAhmed/GearDot/blob/main/CODE_SIGNING.md).
- CI runs on pull requests, audits dependencies with `cargo audit`, and runs UI tests and edge-case tests for the voltage curve, device reports, HID calibration and forecasts.
- The contributor guide is now `docs/adding-devices.md`. The obsolete v0.1.0 publish workflow and the unused `BatteryReading::is_low` are removed.

## 1.0.0 — first stable release

- Save settings without a success banner, move Restore defaults next to Save, and recognise the installed Windows startup path.
- Preserve separate device identities and report a confirmed USB receiver as a dongle.

- Add a dedicated Earbuds page with separate left, right and case levels, an overall fallback, shared pinning and Bluetooth disconnect.
- Add experimental FreeBuds Pro 4 and Pro 5 batteries and noise modes. Expand battery coverage for Huawei FreeArc, FreeBuds 6i, Soundcore Life P2 Mini and K20i. Label stepped Apple and Soundcore percentages as estimates.
- Expand the VXE MAD R series coverage and add readers and HID endpoints for the models listed in the compatibility guide.
- Combine verified duplicate device identities and support alternate connections through automatic matching or manual linking.
- Add independent display settings, optional CPU/GPU/RAM indicators and HID battery calibration.
- Add pin controls, improve charging visibility, compact Settings and add adjustable hover animation for the edge slider.
- Update the README, compatibility guides and app screenshots.

### Previous development build (1.0.11 test build)

- Make the notification-area battery badge easier to read and use larger, bolder device labels.
- Close the details window when leaving GearDot and stop waiting on unfinished battery probes.

### Previous development build (1.0.10 test build)

- Handle widget commands separately from left clicks and wait for notification menus to close before changing tray icons.
- Retry missing tray registration and device snapshot writes, and share battery freshness rules between the widget and Devices.

### Previous development build (1.0.9 test build)

- Open Devices or Settings as selected from the taskbar or tray, including when the window is already open.
- Keep a GearDot battery indicator on the taskbar while the monitor is waiting for readings. Keep Diagnostics accessible from the Devices empty state.

### Previous development build (1.0.8 test build)

- Put all three diagnostic actions on one row and show scan progress and results inside Device checks.
- Keep feedback with the page and section that produced it, including Backup export and restore.

### Previous development build (1.0.7 test build)

- Give the taskbar strip a continuous click area that resizes with the readings, and give battery tray icons the GearDot menu when the strip cannot fit.
- Separate taskbar and screen-edge slider display, size, and charging-animation settings.
- Match buttons across GearDot to the selected theme and group temporary-mute and diagnostic actions for easier scanning.

### Previous development build (1.0.6 test build)

- Change taskbar layouts, connection icons and the optional battery background from the tray Widget menu.
- Group Quick Controls, Diagnostics and Backup actions into readable sections. Move Backup between Settings and About.
- Show operation details and offer to open the installation log from the setup completion screen.

### Previous development build (1.0.5 test build)

- Draw a pencil icon for device actions.
- Move battery history recording and log access to Diagnostics.
- Add a Backup page with export and explicit restore controls.

### Previous development build (1.0.4 test build)

- Add automatic, compact-ring and native-tray taskbar modes.
- Link two recently detected connection profiles, and unlink them from the device menu.
- Show reported earbud and charging-case readings on device cards, in the edge hover, and in diagnostics.
- Record optional local battery history and display a discharge estimate after sufficient readings.
- Add 34 catalogue IDs and extend the read-only CompX and ROCCAT readers.

### Previous development build (1.0.3 test build)

- Expand the Windows device catalogue with 136 USB IDs for supported devices and receivers.
- Distinguish known wired USB IDs from receiver IDs and preserve descriptive Windows audio names.
- Use the earbuds glyph for recognised earbuds connected by Bluetooth or receiver.

### Previous development build (1.0.2 test build)

- Use Windows HID bus and parent devices to classify connections.
- Keep useful Windows names and leave ambiguous battery readings unassigned.
- Add verified connection metadata for selected cable and receiver IDs.

### Previous development build (1.0.1 test build)

- Do not publish unconfirmed gamepad battery reports as separate devices.
- Keep confirmed wired, Bluetooth and receiver connections distinct from generic wireless reports.
- Expand supported controller and peripheral readers, and detect the Redragon G821 Tophis by its reported model name.

### Previous development build (1.0.0)

- Show battery readings for supported mice, keyboards, headsets, earbuds, and controllers.
- Customise the Windows notification area, taskbar readings, and screen-edge battery slider.
- Configure low-battery and full-charge alerts, per-device visibility, and device profiles.
- Detect devices via Windows APIs and bundled BatteryHub, W.D.B.M, and HeadsetControl readers.
- Provide a copyable diagnostics report and Windows x64 Portable, EXE, and MSI packages.
- Use a classic setup wizard with folder selection, repair, uninstall, and the option to launch GearDot.
- Prompt to save or discard Settings changes before leaving, with an option to restore defaults.
- Keep the battery display attached to the Windows taskbar and follow the taskbar in full-screen mode.
