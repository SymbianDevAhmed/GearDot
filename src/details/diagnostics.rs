//! Diagnostics page.
use super::*;

impl DetailsCard {
    pub(super) fn diagnostics_page(&mut self, ui: &mut egui::Ui) {
        let snapshot = current_snapshot();
        let now = unix_now();
        page_heading(ui, "Diagnostics");
        if let Some((id, started)) = &self.pending_scan {
            if let Some(warnings) = snapshot.diagnostic_scan_warnings(id) {
                self.checks_feedback = Some(if warnings {
                    (
                        false,
                        "Scan finished with warnings. See the errors above.".into(),
                    )
                } else {
                    (true, "Scan complete.".into())
                });
                self.pending_scan = None;
            } else if started.elapsed() >= Duration::from_secs(60) {
                self.checks_feedback = Some((false, "Scan timed out. Try rescanning.".into()));
                self.pending_scan = None;
            }
        }
        // Actions sharing one row in equal widths.
        let scanning = self.pending_scan.is_some();
        let clicked = button_row(
            ui,
            [
                (
                    if scanning { "Scanning…" } else { "Rescan" },
                    "Check connected devices again.",
                    !scanning,
                ),
                (
                    "Copy report",
                    "Copy a diagnostic report to paste in a GitHub issue.",
                    true,
                ),
                (
                    "Open folder",
                    "Open the folder that holds GearDot logs and backups.",
                    true,
                ),
            ],
        );
        match clicked {
            Some(0) => {
                let id = new_monitor_session();
                self.checks_feedback = match request_diagnostic_scan(&id) {
                    Ok(()) => {
                        self.pending_scan = Some((id, Instant::now()));
                        None
                    }
                    Err(error) => Some((false, format!("Could not start scan: {error}"))),
                };
            }
            Some(1) => {
                ui.ctx()
                    .copy_text(wireless_battery_monitor::diagnostics::report(
                        &snapshot, now,
                    ));
                self.checks_feedback = Some((true, "Report copied.".into()));
            }
            Some(_) => {
                self.checks_feedback = Self::open_data_folder()
                    .err()
                    .map(|error| (false, format!("Cannot open folder: {error}")));
            }
            None => {}
        }
        if scanning {
            // Also keeps the page repainting until the scan result arrives.
            ui.spinner();
        }

        // One summary line for both scans, and any scan errors under it.
        let palette = self.palette(ui);
        let scan_age =
            |timestamp: u64, expiry: u64| match (timestamp, now.saturating_sub(timestamp)) {
                (0, _) => "not yet".to_owned(),
                (_, seconds) if seconds > expiry => format!("{seconds} s ago, stale"),
                (_, seconds) => format!("{seconds} s ago"),
            };
        // Counted from the list below, by how each device is connected. (The raw Bluetooth
        // scan only counts devices without another reader, so it showed 0 beside a list of
        // Bluetooth earbuds read through Windows.)
        let cards = self.device_cards(palette, &snapshot, now);
        let bluetooth = cards
            .iter()
            .filter(|card| card.connection == Connection::Bluetooth)
            .count();
        let wired = cards.len() - bluetooth;
        ui.label(
            egui::RichText::new(format!(
                "Bluetooth {bluetooth} · USB {wired} · Last scan: {}",
                scan_age(snapshot.inputs_checked_at, 60)
            ))
            .size(CAPTION_SIZE)
            .color(colour(palette.muted)),
        )
        .on_hover_text(format!(
            "Bluetooth: {bluetooth} devices, last scan: {}.\nUSB and receivers: {wired} \
             devices, last scan: {}.",
            scan_age(snapshot.bluetooth_checked_at, 45),
            scan_age(snapshot.inputs_checked_at, 60)
        ));
        for (source, error) in [
            ("Bluetooth", &snapshot.bluetooth_error),
            ("USB HID", &snapshot.inputs_hid_error),
            ("Windows Audio", &snapshot.audio_error),
        ] {
            if let Some(error) = error {
                ui.colored_label(
                    colour(palette.low),
                    format!("{source} scan failed: {error}"),
                );
            }
        }
        self.show_feedback(ui, &self.checks_feedback);
        ui.add_space(4.0);

        // Every detected device in one list: connection, level and where the level comes from.
        section_card(ui, "Detected devices", |ui| {
            if cards.is_empty() {
                ui.weak("No devices detected. Connect a device, then select Rescan.");
            }
            for (index, card) in cards.iter().enumerate() {
                let source = match &card.profile {
                    ProfileKey::BuiltIn(kind) => {
                        if snapshot.reading(*kind, now).estimated {
                            "Estimated"
                        } else {
                            "Device"
                        }
                    }
                    _ if card.connection == Connection::Bluetooth => "Windows",
                    ProfileKey::Detected(id) if id.starts_with("xinput-") => "XInput",
                    ProfileKey::Detected(id) if id.starts_with("audio-") => "Windows Audio",
                    ProfileKey::Detected(_) => "HID",
                };
                let battery = match (card.level, card.coarse) {
                    (Some(level), _) => format!("{level}% · {source}"),
                    (_, Some(level)) => format!("{level} · {source}"),
                    _ => "No battery".to_owned(),
                };
                if index > 0 {
                    ui.separator();
                }
                ui.label(egui::RichText::new(&card.name).strong());
                ui.label(
                    egui::RichText::new(format!("{} · {battery}", card.connection.label()))
                        .color(colour(palette.muted)),
                );
            }
        });

        // A specialist tool: folded away until needed.
        settings_group(ui, "Advanced: HID calibration", |ui| {
            if let Some((id, rule)) = self.hid_discovery.show(
                ui,
                snapshot.connected_inputs(now),
                &self.original.hid_calibrations,
            ) {
                let mut updated = Settings::load();
                if let Some(rule) = rule {
                    updated.hid_calibrations.insert(id, rule);
                } else {
                    updated.hid_calibrations.remove(&id);
                }
                match updated.save() {
                    Ok(()) => {
                        self.original
                            .hid_calibrations
                            .clone_from(&updated.hid_calibrations);
                        self.settings.hid_calibrations = updated.hid_calibrations;
                        if rule.is_some() {
                            self.hid_discovery.clear_capture();
                        }
                        self.hid_discovery.feedback = Some(
                            if rule.is_some() {
                                "Calibration saved."
                            } else {
                                "Calibration removed."
                            }
                            .into(),
                        );
                    }
                    Err(error) => {
                        self.hid_discovery.feedback =
                            Some(format!("Could not save calibration · {error}"))
                    }
                }
            }
        });
    }
}
