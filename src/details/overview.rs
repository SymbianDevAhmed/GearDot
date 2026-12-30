//! Overview page: device cards, ordering, pins, links, history and rename dialogs.
use super::*;

fn missing_files_message(files: &[&str], portable: bool) -> String {
    let fix = if portable {
        "extract the whole ZIP into this folder again"
    } else {
        "run GearDot Setup again"
    };
    format!(
        "Some battery levels can't be read without {}. To bring {} back, {fix}, then open \
         GearDot again.",
        files.join(" and "),
        if files.len() == 1 { "it" } else { "them" }
    )
}

impl DetailsCard {
    pub(super) fn device_cards(
        &self,
        palette: &Palette,
        snapshot: &LiveSnapshot,
        now: u64,
    ) -> Vec<DeviceCard> {
        let mut cards = Vec::new();
        for (index, kind) in DeviceKind::ALL.into_iter().enumerate() {
            let keep = self.original.keeps_last_level(kind.sleeps());
            let mut reading = snapshot
                .reading_or_last(kind, now)
                .filter(|reading| keep || !reading.stale);
            if self.demo {
                reading = Some(wireless_battery_monitor::preferences::LiveReading {
                    level: Some([18, 64][index]),
                    checked_at: now,
                    connection: [Connection::Dongle, Connection::Wired][index],
                    charging: (index == 1).then_some(true),
                    ..Default::default()
                });
            }
            let Some(reading) = reading else {
                continue;
            };
            let Some(level) = reading.level else {
                continue;
            };
            let age = now.saturating_sub(reading.checked_at);
            let low_threshold = self
                .original
                .battery_profile_for(kind.profile_id())
                .low_threshold;
            let is_low = reading.charging != Some(true) && level <= low_threshold;
            let status = if reading.stale {
                "Not answering; it may be asleep or switched off"
            } else if is_low {
                "Low battery"
            } else {
                reading.state_label()
            }
            .into();
            let battery_note = if reading.stale {
                Some("Last reading")
            } else if reading.confirmed_full() {
                Some("Full")
            } else if reading.charging == Some(true) {
                Some("Charging")
            } else if is_low {
                Some("Low battery")
            } else {
                None
            };
            let ink = if reading.stale {
                palette.muted
            } else {
                palette.battery_colour(
                    level,
                    low_threshold,
                    reading.charging == Some(true),
                    reading.confirmed_full(),
                )
            };
            cards.push(DeviceCard {
                earbuds: None,
                profile: ProfileKey::BuiltIn(kind),
                noise_control: NoiseControl::Unavailable,
                name: kind.name().into(),
                kind: if kind == DeviceKind::Headset {
                    DeviceGlyph::Headset
                } else {
                    DeviceGlyph::Mouse
                },
                level: Some(level),
                coarse: None,
                connection: reading.connection,
                status,
                battery_note,
                colour: colour(ink),
                approximate: reading.estimated,
                stale_age: reading.stale.then_some(age),
            });
        }
        for reading in snapshot.connected_bluetooth(now) {
            let id = snapshot.bluetooth_profile_id(reading, now, &self.original);
            let kind = DeviceGlyph::for_bluetooth(&reading.name, reading.kind);
            let threshold = self.original.battery_profile_for(&id).low_threshold;
            let battery_note = reading
                .percent
                .is_some_and(|percent| percent <= threshold)
                .then_some("Low battery");
            let battery_colour = reading.percent.map_or(palette.muted, |level| {
                palette.battery_level(level, threshold)
            });
            let status = if reading.percent.is_some() {
                "Bluetooth · Connected"
            } else {
                "Bluetooth · Battery unavailable"
            };
            cards.push(DeviceCard {
                earbuds: None,
                profile: ProfileKey::Detected(id.into_owned()),
                noise_control: NoiseControl::for_model(&reading.name),
                name: reading.name.clone(),
                kind,
                level: reading.percent,
                coarse: None,
                connection: Connection::Bluetooth,
                status: status.into(),
                battery_note,
                colour: colour(battery_colour),
                approximate: false,
                stale_age: None,
            });
        }
        if self.demo {
            cards.push(DeviceCard {
                earbuds: Some(wireless_battery_monitor::preferences::EarbudBatteries {
                    left: wireless_battery_monitor::preferences::PartBattery::from_report(
                        76, false,
                    ),
                    right: wireless_battery_monitor::preferences::PartBattery::from_report(
                        84, true,
                    ),
                    case: wireless_battery_monitor::preferences::PartBattery::from_report(
                        52, false,
                    ),
                }),
                profile: ProfileKey::Detected("demo-earbuds".into()),
                noise_control: NoiseControl::Unavailable,
                name: "Bluetooth earbuds (sample)".into(),
                kind: DeviceGlyph::Earbuds,
                level: Some(76),
                coarse: None,
                connection: Connection::Bluetooth,
                status: "Bluetooth · Sample reading".into(),
                battery_note: None,
                colour: colour(palette.battery_level(76, self.original.low_threshold)),
                approximate: false,
                stale_age: None,
            });
        }
        for input in snapshot.preferred_inputs(now) {
            let id = snapshot.input_profile_id(input, now, &self.original);
            let threshold = self.original.battery_profile_for(&id).low_threshold;
            let kind = if input.earbuds.is_some() {
                DeviceGlyph::Earbuds
            } else {
                DeviceGlyph::for_detected(&input.name, input.kind, input.connection())
            };
            let connection = input.connection();
            let coarse = input.status.level_label();
            let display_battery = input
                .battery
                .filter(|b| !b.stale || self.original.keeps_last_level(input.kind.sleeps()));
            let mut status = if coarse.is_some() {
                "Battery level".to_owned()
            } else {
                match input.status {
                    InputStatus::Wired | InputStatus::WiredOnly => "Wired".into(),
                    InputStatus::Receiver => "Peripheral status unavailable".into(),
                    InputStatus::Asleep => "Device asleep".into(),
                    _ => "Battery unavailable".into(),
                }
            };
            let mut ink = match coarse {
                Some("Empty" | "Low") => palette.low,
                Some("Medium") => palette.battery_level(60, threshold),
                Some("Full") => palette.full,
                _ => palette.muted,
            };
            let mut note = None;
            let mut stale_age = None;
            if let Some(battery) = display_battery {
                if battery.stale {
                    note = Some("Last reading");
                    stale_age = Some(now.saturating_sub(battery.checked_at));
                } else {
                    ink = palette.battery_colour(
                        battery.percent,
                        threshold,
                        battery.charge == InputCharge::Charging,
                        battery.charge == InputCharge::Full,
                    );
                    note = match battery.charge {
                        InputCharge::Full => Some("Full"),
                        InputCharge::Charging => Some("Charging"),
                        InputCharge::Discharging if battery.percent <= threshold => {
                            Some("Low battery")
                        }
                        InputCharge::Unknown | InputCharge::Discharging => None,
                    };
                }
                status = if input.status == InputStatus::Asleep {
                    "Device asleep".into()
                } else if battery.stale {
                    "Battery reading out of date".into()
                } else if battery.estimated {
                    "Estimated from device battery level".into()
                } else {
                    "Device-reported".into()
                };
            }
            cards.push(DeviceCard {
                earbuds: input.earbuds,
                profile: ProfileKey::Detected(id.into_owned()),
                noise_control: if connection == Connection::Bluetooth {
                    NoiseControl::for_model(&input.name)
                } else {
                    NoiseControl::Unavailable
                },
                name: input.name.clone(),
                kind,
                level: display_battery.map(|reading| reading.percent),
                coarse,
                connection,
                status,
                battery_note: note,
                colour: colour(ink),
                approximate: display_battery.is_some_and(|reading| reading.estimated),
                stale_age,
            });
        }
        cards.sort_by_key(|card| (card.connection, card.level.unwrap_or(u8::MAX)));
        cards
    }

    pub(super) fn overview_heading(
        &self,
        ui: &mut egui::Ui,
        title: egui::RichText,
        palette: &Palette,
    ) {
        let title = title.color(colour(palette.text));
        if (self.background_texture.is_some() && self.settings.background_opacity > 0)
            || self.settings.current_theme_transparency() > 0
        {
            egui::Frame::new()
                .fill(colour(palette.surface))
                .corner_radius(7)
                .inner_margin(egui::Margin::symmetric(7, 3))
                .show(ui, |ui| ui.label(title));
        } else {
            ui.label(title);
        }
    }

    pub(super) fn visible_cards(
        &self,
        palette: &Palette,
        snapshot: &LiveSnapshot,
        now: u64,
    ) -> Vec<DeviceCard> {
        let mut cards = self.device_cards(palette, snapshot, now);
        cards.retain_mut(|card| {
            if !self.demo
                && !self
                    .original
                    .placement(self.original.linked_profile(card.profile.id()))
                    .devices
            {
                return false;
            }
            match &card.profile {
                ProfileKey::BuiltIn(kind) => {
                    if !self.demo && !self.original.profile_visible(kind.profile_id()) {
                        return false;
                    }
                    card.name = self.original.device_name(*kind).to_owned();
                }
                ProfileKey::Detected(id) => {
                    if !self.demo && !self.original.profile_visible(id) {
                        return false;
                    }
                    card.name = self.original.detected_name(id, &card.name).to_owned();
                }
            }
            let original_id = card.profile.id();
            let primary = self.original.linked_profile(original_id);
            if primary != original_id {
                if let Some(kind) = DeviceKind::ALL
                    .into_iter()
                    .find(|kind| kind.profile_id() == primary)
                {
                    card.name = self.original.device_name(kind).to_owned();
                } else {
                    card.name = self.original.detected_name(primary, &card.name).to_owned();
                }
            }
            true
        });
        self.original.retain_preferred_links(
            &mut cards,
            |card| card.profile.id(),
            |card| {
                (
                    card.level.is_some() && card.stale_age.is_none(),
                    card.earbuds.is_some(),
                    card.level.is_some(),
                    card.coarse.is_some(),
                )
            },
        );
        cards.sort_by(|left, right| {
            let key = |card: &DeviceCard| {
                let placement = self
                    .original
                    .placement(self.original.linked_profile(card.profile.id()));
                (
                    !placement.pinned,
                    placement.order.unwrap_or(u16::MAX),
                    device_order(
                        placement.pinned,
                        card.battery_note == Some("Low battery")
                            || matches!(card.coarse, Some("Low" | "Empty")),
                        card.level,
                    ),
                )
            };
            key(left)
                .cmp(&key(right))
                .then_with(|| left.name.cmp(&right.name))
        });
        cards
    }

    pub(super) fn set_pin(&mut self, id: &str, pinned: bool, ctx: &egui::Context) {
        let mut updated = Settings::load();
        updated.set_device_pinned(id, pinned);
        self.messages[self.page as usize] = match updated.save() {
            Ok(()) => {
                self.original.set_device_pinned(id, pinned);
                self.settings.set_device_pinned(id, pinned);
                ctx.request_repaint();
                None
            }
            Err(error) => Some((false, format!("Could not save device pin: {error}"))),
        };
    }

    /// Reports a connected device that has no card, and so no card menu to report it from.
    fn unlisted_device(&mut self, ui: &mut egui::Ui, snapshot: &LiveSnapshot, now: u64) {
        use wireless_battery_monitor::{devices, diagnostics};
        if let Some(receiver) = &self.unlisted_request {
            match receiver.try_recv() {
                Ok(result) => {
                    self.unlisted_request = None;
                    self.messages[self.page as usize] = match result {
                        Ok(found) => {
                            let report = diagnostics::unlisted_report(snapshot, now, &found);
                            self.report_dialog = Some(diagnostics::ReportDraft::unlisted(report));
                            None
                        }
                        Err(error) => Some((false, format!("Could not list devices: {error}"))),
                    };
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.unlisted_request = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
            }
        }
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            if ui
                .add_enabled(
                    self.unlisted_request.is_none(),
                    egui::Button::new("My device isn't listed…"),
                )
                .on_hover_text(
                    "Connect the device first. Shows a report with the names of your connected \
                     USB and Bluetooth devices, for you to check before you send it.",
                )
                .clicked()
            {
                let (sender, receiver) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let _ = sender.send(devices::usb_devices());
                });
                self.unlisted_request = Some(receiver);
                self.messages[self.page as usize] = None;
            }
        });
    }

    pub(super) fn overview(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette(ui);
        let refresh = ui
            .horizontal(|ui| {
                self.overview_heading(
                    ui,
                    heading(if self.demo {
                        "Device preview"
                    } else {
                        "Devices"
                    }),
                    palette,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    !self.demo
                        && ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("↻")
                                        .size(17.0)
                                        .color(colour(palette.accent)),
                                )
                                .min_size(Vec2::splat(25.0))
                                .corner_radius(5)
                                .fill(colour(palette.selection))
                                .stroke(Stroke::new(1.0_f32, colour(palette.border))),
                            )
                            .on_hover_text("Refresh batteries")
                            .clicked()
                })
                .inner
            })
            .inner;
        if refresh {
            let _ = request_device_refresh();
        }
        let snapshot = if self.demo {
            LiveSnapshot::default()
        } else {
            current_snapshot()
        };
        let now = unix_now();
        let cards = self.visible_cards(palette, &snapshot, now);
        self.welcome_tip(ui, palette);
        if !self.missing_files.is_empty() {
            let portable = wireless_battery_monitor::preferences::is_portable();
            section_card(ui, "Some GearDot files are missing", |ui| {
                ui.weak(missing_files_message(&self.missing_files, portable));
            });
            ui.add_space(6.0);
        }
        self.link_suggestion(ui, &cards);
        if cards.is_empty() {
            let scanning = !snapshot.monitor_session.is_empty()
                && (snapshot.bluetooth_checked_at == 0 || snapshot.inputs_checked_at == 0);
            section_card(
                ui,
                if scanning {
                    "Looking for devices"
                } else {
                    "No devices to show"
                },
                |ui| {
                    if scanning {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.weak("GearDot is checking connected devices.");
                        });
                    } else {
                        ui.weak("Connect a device by USB, Bluetooth or its wireless receiver.");
                    }
                    if ui.button("Open Diagnostics").clicked() {
                        self.request_destination(
                            Destination::Page(Page::Diagnostics),
                            ui.ctx(),
                            Instant::now(),
                        );
                    }
                },
            );
        }
        ui.add_space(9.0);
        let mut reordered: Option<(String, String)> = None;
        let many_cards = cards.len() > 1;
        let (with_battery, without_battery): (Vec<_>, Vec<_>) = cards.iter().partition(|card| {
            card.level.is_some() || card.coarse.is_some() || card.earbuds.is_some()
        });
        for card in with_battery {
            self.device_card_row(
                ui,
                card,
                palette,
                &snapshot,
                now,
                many_cards,
                &mut reordered,
            );
            ui.add_space(6.0);
        }
        if !without_battery.is_empty() {
            // Wired-only devices and devices without a reading sit in a quiet, folded list.
            ui.add_space(4.0);
            let id = ui.make_persistent_id("without-battery");
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
                .show_header(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "No battery reading · {}",
                            without_battery.len()
                        ))
                        .size(CAPTION_SIZE)
                        .family(heading_family())
                        .color(colour(palette.muted)),
                    );
                    let (line, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 1.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().line_segment(
                        [line.left_center(), line.right_center()],
                        Stroke::new(1.0_f32, colour(palette.border)),
                    );
                })
                .body_unindented(|ui| {
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(
                            "Wired devices and devices that do not report a battery.",
                        )
                        .size(CAPTION_SIZE)
                        .color(colour(palette.muted)),
                    );
                    ui.add_space(4.0);
                    for card in without_battery {
                        self.device_card_row(
                            ui,
                            card,
                            palette,
                            &snapshot,
                            now,
                            many_cards,
                            &mut reordered,
                        );
                        ui.add_space(4.0);
                    }
                });
        }
        if !self.demo {
            self.unlisted_device(ui, &snapshot, now);
        }
        if let Some((source, target)) = reordered {
            let mut ids: Vec<_> = cards
                .iter()
                .map(|card| self.original.linked_profile(card.profile.id()))
                .collect();
            let source = self.original.linked_profile(source.as_str());
            let target = self.original.linked_profile(target.as_str());
            let positions = ids
                .iter()
                .position(|id| *id == source)
                .zip(ids.iter().position(|id| *id == target));
            if let Some((from, to)) = positions.filter(|(from, to)| from != to) {
                ids.remove(from);
                ids.insert(to, source);
                let mut updated = self.original.clone();
                for (order, id) in ids.into_iter().enumerate() {
                    let mut placement = updated.placement(id);
                    placement.order = u16::try_from(order).ok();
                    updated.set_placement(id.to_owned(), placement);
                }
                match updated.save() {
                    Ok(()) => {
                        self.settings
                            .device_placements
                            .clone_from(&updated.device_placements);
                        self.original = updated;
                    }
                    Err(error) => {
                        self.messages[self.page as usize] =
                            Some((false, format!("Could not save device order: {error}")));
                    }
                }
            }
        }
        self.show_message(ui);
    }

    /// One device card on the Devices page and the action chosen from its menu.
    #[allow(clippy::too_many_arguments)]
    fn device_card_row(
        &mut self,
        ui: &mut egui::Ui,
        card: &DeviceCard,
        palette: &Palette,
        snapshot: &LiveSnapshot,
        now: u64,
        many_cards: bool,
        reordered: &mut Option<(String, String)>,
    ) {
        let forecast = self.forecast(card, now);

        let placement = self
            .original
            .placement(self.original.linked_profile(card.profile.id()));
        let id = card.profile.id();
        let row = ui.push_id(id, |ui| {
            draw_device_card(
                ui,
                card,
                palette,
                CardOptions {
                    actions: !self.demo,
                    linked: self.original.is_linked(id),
                    history_enabled: self.original.battery_history,
                    placement,
                    // Cards without a battery have no level to show, so they stay compact.
                    compact: self.original.compact_device_cards
                        || (card.level.is_none()
                            && card.coarse.is_none()
                            && card.earbuds.is_none()),
                    reorder: !self.demo && many_cards,
                    forecast,
                },
            )
        });
        if row
            .response
            .dnd_hover_payload::<String>()
            .is_some_and(|source| source.as_str() != id)
        {
            ui.painter().rect_stroke(
                row.response.rect.shrink(1.0),
                12,
                Stroke::new(1.0_f32, colour(palette.accent)),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(source) = row
            .response
            .dnd_release_payload::<String>()
            .filter(|source| source.as_str() != id)
        {
            *reordered = Some((source.to_string(), id.to_owned()));
        }
        match row.inner {
            Some(CardAction::SetPinned(pinned)) => self.set_pin(id, pinned, ui.ctx()),
            Some(CardAction::Hide) => {
                let mut updated = Settings::load();
                updated.set_profile_visible(id, false);
                self.messages[self.page as usize] = Some(match updated.save() {
                    Ok(()) => {
                        self.original.set_profile_visible(id, false);
                        self.settings.set_profile_visible(id, false);
                        (
                            true,
                            format!(
                                "{} is hidden. Show it again from Settings → Device profiles.",
                                card.name
                            ),
                        )
                    }
                    Err(error) => (false, format!("Could not hide the device: {error}")),
                });
            }
            Some(CardAction::Rename) => {
                let primary = self.original.linked_profile(id);
                let target = DeviceKind::ALL
                    .into_iter()
                    .find(|kind| kind.profile_id() == primary)
                    .map_or_else(
                        || ProfileKey::Detected(primary.to_owned()),
                        ProfileKey::BuiltIn,
                    );
                self.rename_device = Some((target, card.name.clone()));
                self.messages[self.page as usize] = None;
            }
            Some(CardAction::CopyReport) => {
                self.messages[self.page as usize] = Some(
                    match wireless_battery_monitor::diagnostics::report_for_device(
                        snapshot,
                        now,
                        &self.original,
                        id,
                    ) {
                        Some(report) => {
                            ui.ctx().copy_text(report);
                            (true, "Device report copied.".into())
                        }
                        None => (false, "Device report unavailable.".into()),
                    },
                );
            }
            Some(CardAction::SendReport) => {
                use wireless_battery_monitor::diagnostics::{report_for_device, ReportDraft};
                self.report_dialog = report_for_device(snapshot, now, &self.original, id)
                    .map(|report| ReportDraft::for_device(card.connection, report));
                self.messages[self.page as usize] = self
                    .report_dialog
                    .is_none()
                    .then(|| (false, "Device report unavailable.".into()));
            }
            Some(CardAction::Link) => {
                let candidates = snapshot
                    .recent_connections
                    .iter()
                    .filter(|other| {
                        other.current(now)
                            && other.id != id
                            && other.kind == card.kind.label()
                            && other.connection != card.connection
                            && other.connection != Connection::Unknown
                            && card.connection != Connection::Unknown
                            && !self.original.is_linked(&other.id)
                    })
                    .map(|other| (other.id.clone(), other.name.clone(), other.connection))
                    .collect();
                self.link_dialog = Some((id.to_owned(), candidates));
            }
            Some(CardAction::Unlink) => {
                let mut edited = self.original.clone();
                edited.unlink_device(id);
                self.save_links(edited);
            }
            Some(CardAction::History) => {
                let id = self.original.linked_profile(id);
                let history = crate::history::DeviceHistory::load(now);
                self.history_dialog = Some((card.name.clone(), history.device(id).to_vec()));
            }
            None => {}
        }
    }

    /// "About 6 h left" or "Full in 40 min" from the battery history, when it is recorded.
    fn forecast(&mut self, card: &DeviceCard, now: u64) -> Option<String> {
        if !self.original.battery_history || self.demo || card.level.is_none() {
            return None;
        }
        let stale = self
            .forecast_history
            .as_ref()
            .is_none_or(|(loaded, _)| now.saturating_sub(*loaded) >= 60);
        if stale {
            self.forecast_history = Some((now, crate::history::DeviceHistory::load(now)));
        }
        let (_, history) = self.forecast_history.as_ref()?;
        let id = self.original.linked_profile(card.profile.id());
        crate::history::forecast_label(history.device(id), now)
    }

    /// Shown once, on the first start, until the user closes it.
    fn welcome_tip(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        if self.demo || self.original.welcome_dismissed {
            return;
        }
        section_card(ui, "Welcome to GearDot", |ui| {
            ui.label(
                egui::RichText::new(
                    "Battery levels show here and on your taskbar. Right-click the taskbar \
                     indicator, or the GearDot icon next to the clock, for quick options.",
                )
                .color(colour(palette.muted)),
            );
            if button_row(ui, [("Got it", "Hide this tip.", true)]).is_some() {
                // Saved by the automatic settings save.
                self.settings.welcome_dismissed = true;
            }
        });
        ui.add_space(8.0);
    }

    /// One physical device seen on two connections (say, a headset on its receiver and on
    /// Bluetooth) shows as two cards; offer to link them into one.
    fn link_suggestion(&mut self, ui: &mut egui::Ui, cards: &[DeviceCard]) {
        use wireless_battery_monitor::device_links::{pair_key, same_model};
        if self.demo {
            return;
        }
        let known = |card: &DeviceCard| {
            card.connection != Connection::Unknown && !self.original.is_linked(card.profile.id())
        };
        let pair = cards.iter().enumerate().find_map(|(index, left)| {
            cards[index + 1..]
                .iter()
                .find(|right| {
                    known(left)
                        && known(right)
                        && left.connection != right.connection
                        && same_model(&left.name, &right.name)
                        && !self
                            .original
                            .not_linked
                            .contains(&pair_key(left.profile.id(), right.profile.id()))
                })
                .map(|right| (left, right))
        });
        let Some((left, right)) = pair else {
            return;
        };
        // The card with a battery level leads, so the linked card keeps a reading.
        let (primary, secondary) = if left.level.is_none() && right.level.is_some() {
            (right, left)
        } else {
            (left, right)
        };
        let (primary_id, secondary_id) = (
            primary.profile.id().to_owned(),
            secondary.profile.id().to_owned(),
        );
        let message = format!(
            "{} ({}) and {} ({}) look like one device. Link them to see one card.",
            primary.name,
            primary.connection.label(),
            secondary.name,
            secondary.connection.label()
        );
        let mut choice = None;
        section_card(ui, "Same device?", |ui| {
            ui.label(message);
            choice = button_row(
                ui,
                [
                    ("Link", "Show both connections as one device.", true),
                    ("Not the same", "Keep them apart and stop asking.", true),
                ],
            );
        });
        ui.add_space(8.0);
        match choice {
            Some(0) => {
                let mut updated = self.original.clone();
                if updated.link_devices(&primary_id, &secondary_id) {
                    self.save_links(updated);
                }
            }
            Some(_) => {
                // Saved by the automatic settings save.
                self.settings
                    .not_linked
                    .insert(pair_key(&primary_id, &secondary_id));
            }
            None => {}
        }
    }

    pub(super) fn save_links(&mut self, updated: Settings) {
        self.messages[self.page as usize] = Some(match updated.save() {
            Ok(()) => {
                self.settings.linked_devices = updated.linked_devices.clone();
                self.original = updated;
                (true, "Device links saved.".into())
            }
            Err(error) => (false, format!("Could not save links: {error}")),
        });
    }

    pub(super) fn show_link_dialog(&mut self, ctx: &egui::Context) {
        let Some((primary, candidates)) = &self.link_dialog else {
            return;
        };
        let mut selected = None;
        let modal = egui::Modal::new(egui::Id::new("link-connections")).show(ctx, |ui| {
            ui.heading("Link another connection");
            ui.label("Choose another connection for this same physical device.");
            if candidates.is_empty() {
                ui.label("Connect the device in its other mode first, then try again.");
            }
            for (id, name, connection) in candidates {
                if ui
                    .button(format!("{name} · {}", connection.label()))
                    .clicked()
                {
                    selected = Some(id.clone());
                }
            }
            ui.button("Cancel").clicked()
        });
        if let Some(selected) = selected {
            let mut updated = self.original.clone();
            if updated.link_devices(primary, &selected) {
                self.save_links(updated);
            }
            self.link_dialog = None;
        } else if modal.inner || modal.should_close() {
            self.link_dialog = None;
        }
    }

    pub(super) fn show_history_dialog(&mut self, ctx: &egui::Context) {
        let Some((name, samples)) = &self.history_dialog else {
            return;
        };
        let now = unix_now();
        let modal = egui::Modal::new(egui::Id::new("battery-history")).show(ctx, |ui| {
            ui.heading("Battery history");
            ui.label(name);
            if samples.len() < 2 {
                ui.label("Collecting readings. The graph needs at least two.");
            } else {
                let size = egui::vec2(285.0, 105.0);
                let (response, painter) = ui.allocate_painter(size, egui::Sense::hover());
                let rect = response.rect.shrink(2.0);
                painter.rect_stroke(
                    rect,
                    4.0,
                    ui.visuals().widgets.noninteractive.bg_stroke,
                    egui::StrokeKind::Inside,
                );
                let first = samples.first().map_or(now, |s| s.at);
                let last = samples.last().map_or(now, |s| s.at);
                let point = |sample: &crate::history::Sample| {
                    let x = (sample.at - first) as f32 / (last - first).max(1) as f32;
                    egui::pos2(
                        rect.left() + rect.width() * x,
                        rect.bottom() - rect.height() * f32::from(sample.percent) / 100.0,
                    )
                };
                for pair in samples
                    .windows(2)
                    .filter(|pair| pair[1].at.saturating_sub(pair[0].at) <= 900)
                {
                    painter.line_segment(
                        [point(&pair[0]), point(&pair[1])],
                        egui::Stroke::new(1.8_f32, ui.visuals().selection.stroke.color),
                    );
                }
                ui.label("0–100% · Up to 7 days of readings");
            }
            if let Some(minutes) = crate::history::minutes_until_full(samples, now) {
                ui.label(format!(
                    "Estimated time to full: {} h {:02} min",
                    minutes / 60,
                    minutes % 60
                ));
            } else if let Some(hours) = crate::history::estimate_hours(samples, now) {
                ui.label(format!("Estimated remaining: {hours:.1} h"));
            }
            ui.button("Close").clicked()
        });
        if modal.inner || modal.should_close() {
            self.history_dialog = None;
        }
    }

    pub(super) fn show_rename_device(&mut self, ctx: &egui::Context) {
        let Some((profile, name)) = self.rename_device.as_mut() else {
            return;
        };
        let mut requested_name = None;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("rename-device")).show(ctx, |ui| {
            ui.heading("Rename device");
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(name).char_limit(30));
            if let Some((false, message)) = &self.messages[self.page as usize] {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
            match button_row(
                ui,
                [
                    ("Save", "Use this name in GearDot.", true),
                    ("Original", "Go back to the detected name.", true),
                    ("Cancel", "Keep the current name.", true),
                ],
            ) {
                Some(0) => requested_name = Some(name.clone()),
                Some(1) => requested_name = Some(String::new()),
                Some(_) => cancel = true,
                None => {}
            }
        });
        if let Some(name) = requested_name {
            let mut updated = self.original.clone();
            updated.set_display_name(profile.id(), &name);
            match updated.save() {
                Ok(()) => {
                    self.settings.set_display_name(profile.id(), &name);
                    self.original = updated;
                    self.rename_device = None;
                    self.messages[self.page as usize] = None;
                }
                Err(error) => {
                    self.messages[self.page as usize] =
                        Some((false, format!("Could not save name: {error}")))
                }
            }
        } else if cancel || modal.should_close() {
            self.rename_device = None;
            self.messages[self.page as usize] = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_files_are_named_with_the_way_to_bring_them_back() {
        assert_eq!(
            missing_files_message(&["HeadsetControl.exe"], false),
            "Some battery levels can't be read without HeadsetControl.exe. To bring it back, \
             run GearDot Setup again, then open GearDot again."
        );
        let both = ["GearDot-DeviceProbe.exe", "HeadsetControl.exe"];
        assert!(missing_files_message(&both, true).contains(
            "GearDot-DeviceProbe.exe and HeadsetControl.exe. To bring them back, extract the \
             whole ZIP"
        ));
    }
}
