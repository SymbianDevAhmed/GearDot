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
        // Actions in one row under the title.
        ui.horizontal(|ui| {
            let scanning = self.pending_scan.is_some();
            if ui
                .add_enabled(
                    !scanning,
                    egui::Button::new(if scanning { "Scanning…" } else { "Rescan" }),
                )
                .on_hover_text("Rescan connected devices")
                .clicked()
            {
                let id = new_monitor_session();
                self.checks_feedback = match request_diagnostic_scan(&id) {
                    Ok(()) => {
                        self.pending_scan = Some((id, Instant::now()));
                        None
                    }
                    Err(error) => Some((false, format!("Could not start scan: {error}"))),
                };
            }
            if ui
                .button("Copy report")
                .on_hover_text("Copy the diagnostic report to the clipboard")
                .clicked()
            {
                ui.ctx()
                    .copy_text(wireless_battery_monitor::diagnostics::report(
                        &snapshot, now,
                    ));
                self.checks_feedback = Some((true, "Report copied.".into()));
            }
            if ui
                .button("Open logs")
                .on_hover_text("Open the GearDot data and logs folder")
                .clicked()
            {
                self.checks_feedback = Self::open_data_folder()
                    .err()
                    .map(|error| (false, format!("Cannot open folder: {error}")));
            }
            if scanning {
                ui.spinner();
            }
        });

        // One summary line for both scans, and any scan errors under it.
        let palette = self.palette(ui);
        let scan_age =
            |timestamp: u64, expiry: u64| match (timestamp, now.saturating_sub(timestamp)) {
                (0, _) => "waiting".to_owned(),
                (_, seconds) if seconds > expiry => format!("{seconds} s ago, stale"),
                (_, seconds) => format!("{seconds} s ago"),
            };
        ui.label(
            egui::RichText::new(format!(
                "Bluetooth {} · USB, audio and XInput {} · Last scans {} and {}",
                snapshot.connected_bluetooth(now).count(),
                snapshot.preferred_inputs(now).count(),
                scan_age(snapshot.bluetooth_checked_at, 45),
                scan_age(snapshot.inputs_checked_at, 60),
            ))
            .size(CAPTION_SIZE)
            .color(colour(palette.muted)),
        );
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
        let cards = self.device_cards(palette, &snapshot, now);
        section_card(ui, "Detected devices", |ui| {
            if cards.is_empty() {
                ui.weak("No devices detected. Connect a device, then select Rescan.");
            }
            for card in &cards {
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
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(egui::RichText::new(&card.name).strong()).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{} · {battery}", card.connection.label()))
                                .color(colour(palette.muted)),
                        );
                    });
                });
            }
        });

        // A specialist tool: folded away until needed.
        settings_group(ui, "HID battery calibration (advanced)", |ui| {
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
