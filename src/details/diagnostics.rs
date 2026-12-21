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
                        "Scan finished with warnings. See Windows device detection.".into(),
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
        section_card(ui, "Device checks", |ui| {
            let scanning = self.pending_scan.is_some();
            ui.columns(3, |columns| {
                columns[0].add_enabled_ui(!scanning, |ui| {
                    if action_button(ui, if scanning { "Scanning…" } else { "Rescan" }, true)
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
                });
                if action_button(&mut columns[1], "Copy report", false)
                    .on_hover_text("Copy the diagnostic report to the clipboard")
                    .clicked()
                {
                    columns[1]
                        .ctx()
                        .copy_text(wireless_battery_monitor::diagnostics::report(
                            &snapshot, now,
                        ));
                    self.checks_feedback = Some((true, "Report copied.".into()));
                }
                if action_button(&mut columns[2], "Open logs", false)
                    .on_hover_text("Open the GearDot data and logs folder")
                    .clicked()
                {
                    self.checks_feedback = Self::open_data_folder()
                        .err()
                        .map(|error| (false, format!("Cannot open folder: {error}")));
                }
            });
            if self.pending_scan.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak("Checking connected devices…");
                });
            }
            self.show_feedback(ui, &self.checks_feedback);
        });
        section_card(ui, "Battery history", |ui| {
            let mut recording = self.original.battery_history;
            if check(ui, &mut recording, "Record battery history on this PC")
                .on_hover_text(
                    "Keep up to seven days of readings. Turning this off stops recording.",
                )
                .changed()
            {
                let mut updated = self.original.clone();
                updated.battery_history = recording;
                self.history_feedback = Some(match updated.save() {
                    Ok(()) => {
                        self.original = updated;
                        self.settings.battery_history = recording;
                        (
                            true,
                            if recording {
                                "Battery history enabled."
                            } else {
                                "Battery history recording stopped."
                            }
                            .into(),
                        )
                    }
                    Err(error) => (
                        false,
                        format!("Could not save battery history setting: {error}"),
                    ),
                });
            }
            self.show_feedback(ui, &self.history_feedback);
        });
        let cards = self.device_cards(self.palette(ui), &snapshot, now);
        section_card(ui, "HID battery calibration", |ui| {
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
        section_card(ui, "Windows device detection", |ui| {
            let scan_status = |timestamp, expiry| {
                let elapsed = now.saturating_sub(timestamp);
                match (timestamp, elapsed) {
                    (0, _) => "Waiting for first scan".into(),
                    (_, seconds) if seconds > expiry => format!("Last scan {seconds}s ago · stale"),
                    (_, seconds) => format!("Scanned {seconds}s ago"),
                }
            };
            let bluetooth = snapshot.connected_bluetooth(now).count();
            let inputs = snapshot.preferred_inputs(now).count();
            ui.label(format!(
                "Bluetooth · {bluetooth} detected · {}",
                scan_status(snapshot.bluetooth_checked_at, 45)
            ));
            if let Some(error) = &snapshot.bluetooth_error {
                ui.colored_label(
                    colour(self.palette(ui).low),
                    format!("Bluetooth scan failed: {error}"),
                );
            }
            ui.label(format!(
                "USB / Audio / XInput · {inputs} detected · {}",
                scan_status(snapshot.inputs_checked_at, 60)
            ));
            if let Some(error) = &snapshot.inputs_hid_error {
                ui.colored_label(
                    colour(self.palette(ui).low),
                    format!("USB HID scan failed: {error}"),
                );
            }
            if let Some(error) = &snapshot.audio_error {
                ui.colored_label(
                    colour(self.palette(ui).low),
                    format!("Windows Audio scan failed: {error}"),
                );
            }
            for card in cards
                .iter()
                .filter(|card| matches!(card.profile, ProfileKey::Detected(_)))
            {
                let source = match &card.profile {
                    _ if card.connection == Connection::Bluetooth => "Windows Bluetooth",
                    ProfileKey::Detected(id) if id.starts_with("xinput-") => "Windows XInput",
                    ProfileKey::Detected(id) if id.starts_with("audio-") => "Windows Audio",
                    _ => "Windows USB HID",
                };
                let battery = match (card.level, card.coarse) {
                    (Some(level), _) => format!("{level}% · {source}"),
                    (_, Some(level)) => format!("{level} · no percentage provided"),
                    _ => "Battery level unavailable".into(),
                };
                ui.separator();
                ui.label(egui::RichText::new(&card.name).strong());
                ui.label(
                    egui::RichText::new(format!("{source} · {}", card.connection.label())).weak(),
                );
                ui.label(battery);
            }
        });
        let readers = DeviceKind::ALL.map(|kind| (kind, snapshot.reading(kind, now)));
        if readers.iter().any(|(_, reading)| reading.online()) {
            section_card(ui, "Device battery readers", |ui| {
                for (kind, reading) in readers {
                    let Some(level) = reading.level.filter(|_| reading.online()) else {
                        continue;
                    };
                    ui.separator();
                    ui.label(egui::RichText::new(kind.name()).strong());
                    let battery = if reading.estimated {
                        format!("~{level}% estimated from voltage")
                    } else {
                        format!("{level}% reported by the device")
                    };
                    ui.label(format!("{} · {battery}", reading.connection.label()));
                }
            });
        }
    }
}
