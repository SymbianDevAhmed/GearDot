# Changelog

## 1.0.1 — 2026-12-21

- Add **Report this device on GitHub…** to each device card. It opens a device report with the model, connection, version and the device's diagnostic report already filled in.
- Version the settings file. Before an upgrade changes it, GearDot keeps a copy (`settings-v1-before-upgrade.json`). An unreadable file, or one from a newer GearDot, is also kept aside instead of being overwritten.
- Move the data folder from `%LOCALAPPDATA%\G435Battery` to `%LOCALAPPDATA%\GearDot` on first start. If the old folder is in use, GearDot keeps using it and retries at the next start.
- Turn on screen reader support (AccessKit) in the GearDot window.
- Add headless tests for device cards and settings switches.
- Add a bug report form, a security policy and a code signing policy.

- Show the time left or the time until full on device cards when battery history is on.
- Earbuds that report one overall level no longer show empty left, case and right tiles.
- Fold devices without a battery reading, such as wired keyboards, into a compact list at the bottom of Devices.
- Reorganise the sidebar: Devices, Earbuds and Diagnostics at the top, and Settings and About below a divider. The Controls page is gone: its toggles were already in Settings, per-display settings moved to Settings → Display settings, and temporary mute moved to the right-click menu (**Mute alerts**) of the notification-area icon, the taskbar indicator and the slider.
- Simpler Settings (48 options down to 38, and 8 per device instead of 13): settings save as soon as they change (no Save button; Restore defaults asks first); CPU, GPU and RAM readings are removed; the slider keeps only its hover delay among the timing options; per-device settings drop Show in Devices, Pin, Name and the per-device refresh interval (Pin and Rename stay on the card); a device is hidden from its card menu (**Hide device**) and brought back from Settings → Device profiles.
- New: a short first-start tip on Devices explains the taskbar indicator and the right-click menus; when one device shows up on two connections, GearDot offers to link them into one card; battery history is on by default (it powers the time left on cards); the screen-edge slider is off for new installs.
- Consistent names: **Devices** in the right-click menus (was Battery details), **Taskbar indicator** (was Widget), and **Open folder** in Diagnostics and Settings backup.
- Shorter labels across the app, with an ⓘ beside settings that explains them when you point at it, and buttons that share a row in equal widths (Settings backup, Diagnostics, dialogs).
- Settings fixes from a full pass over every control: **Show device** is now one switch at the top of each device profile (the places below it are greyed while it is off); options that stay global (one icon per type, tray icon battery, animation) stay visible with independent display settings; alerts are greyed while muted and **Test notification** says why it is unavailable; animation options are greyed while **Reduce motion** is on; the two animation options have distinct names; **Restore defaults** keeps Start with Windows and HID calibrations; portable copies no longer show an unsaved Start with Windows change.
- Tidy Diagnostics: actions in one row, one scan summary line, one list of detected devices with the source of each level, and HID calibration folded away. Battery history moved to Settings → General.
- Move backup into Settings: one card with the time of the last backup and three buttons: **Backup**, **Restore…** (any backup file, from this PC or another one) and **Open backup folder**.
- Shorten the About page to one card with the version and edition, and a one-row update status.
- Show one taskbar icon per device type with the lowest level; hovering lists every device. Turn it off in Settings → Taskbar indicator.
- Give look-alike icons, such as two pairs of earbuds of one brand, different colours when they are shown separately.
- Check GitHub for a newer release once a day, with one notification per version, a **Check now** button and a switch under About → Updates.

- Skip a MAD R reply with an out-of-range voltage and keep waiting for a valid reply, instead of ending the read with an error.
- Write the battery history file through a temporary file, so a crash or power loss mid-write cannot truncate it.
- Give each CSV export its own file name, so two exports in the same second no longer overwrite each other.
- Add edge-case tests for the voltage curve, G435 and MAD R reports, HID calibration and battery forecasts.
- Remove the obsolete v0.1.0 publish workflow and the unused `BatteryReading::is_low`.
- Rename the contributor guide to `docs/adding-devices.md` and link it to the device compatibility list.
- Add a device registry: model codes, verification status and evidence in `assets/devices/catalog.json`, and a generated [device registry](docs/device-registry.md) page.
- Show the registry name instead of a generic Windows name such as "USB Receiver".
- Check that every USB ID in the device documentation has a reader or registry entry.
- Add a device report issue template.
- Update `serde_json` to 1.0.157 for RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.
- Run CI on pull requests and audit dependencies with `cargo audit`.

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
