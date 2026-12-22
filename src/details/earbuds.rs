//! Earbuds page and earbud noise-control actions.
use super::*;

impl DetailsCard {
    pub(super) fn start_earbud_action(&mut self, id: &str, action: EarbudAction) {
        let (sender, receiver) = std::sync::mpsc::channel();
        let device = id.to_owned();
        std::thread::spawn(move || {
            let _ = sender.send(crate::earbud_actions::request(&device, action));
        });
        self.earbud_request = Some((id.to_owned(), action, receiver));
        self.messages[Page::Earbuds as usize] = None;
    }

    pub(super) fn update_earbud_action(&mut self) {
        let Some((id, action, receiver)) = &self.earbud_request else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err(std::io::Error::other("Reader stopped"))
            }
        };
        let feedback = match result {
            Ok(Some(mode)) => {
                self.earbud_modes.insert(id.clone(), mode);
                None
            }
            Ok(None) => {
                self.earbud_modes.remove(id);
                let _ = request_device_refresh();
                None
            }
            Err(_) if *action == EarbudAction::Disconnect => Some((
                false,
                "Windows could not disconnect this device. Check Bluetooth settings.".into(),
            )),
            Err(_) => Some((false, "The earbuds did not confirm a noise mode.".into())),
        };
        self.earbud_request = None;
        self.messages[Page::Earbuds as usize] = feedback;
    }

    pub(super) fn earbuds_page(&mut self, ui: &mut egui::Ui) {
        self.update_earbud_action();
        ui.horizontal(|ui| {
            ui.label(heading("Earbuds"));
            if !self.demo {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻").on_hover_text("Refresh batteries").clicked() {
                        let _ = request_device_refresh();
                    }
                });
            }
        });
        ui.add_space(8.0);
        let snapshot = if self.demo {
            LiveSnapshot::default()
        } else {
            current_snapshot()
        };
        let palette = self.palette(ui);
        let cards = self.visible_cards(palette, &snapshot, unix_now());
        let mut earbuds = cards
            .iter()
            .filter(|card| card.kind == DeviceGlyph::Earbuds)
            .peekable();
        if earbuds.peek().is_none() {
            section_card(ui, "No earbuds connected", |ui| {
                ui.label("Connect your earbuds to view their battery levels.");
            });
            self.show_message(ui);
            return;
        }
        for card in earbuds {
            let id = self.original.linked_profile(card.profile.id()).to_owned();
            let pinned = self.original.placement(&id).pinned;
            ui.push_id(card.profile.id(), |ui| {
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(13)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (glyph, painter) =
                                ui.allocate_painter(Vec2::splat(32.0), egui::Sense::hover());
                            let badge = colour(palette.selection);
                            painter.rect_filled(glyph.rect, 8, badge);
                            device_glyph(
                                &painter,
                                glyph.rect.center(),
                                DeviceGlyph::Earbuds,
                                colour(palette.accent),
                                badge,
                            );
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::Label::new(heading(&card.name).size(SECTION_TITLE_SIZE))
                                        .truncate(),
                                )
                                .on_hover_text(&card.name);
                                let connection = if self.demo {
                                    "Bluetooth · Sample"
                                } else {
                                    card.connection.label()
                                };
                                ui.label(
                                    egui::RichText::new(connection)
                                        .small()
                                        .color(colour(palette.muted)),
                                );
                            });
                        });
                        ui.add_space(6.0);
                        let parts = card.earbuds.unwrap_or_default();
                        let threshold = self
                            .original
                            .battery_profile_for(self.original.linked_profile(card.profile.id()))
                            .low_threshold;
                        // Earbuds that only report one overall level get no empty tiles.
                        if parts != Default::default() {
                            ui.columns(3, |columns| {
                                for (column, (label, part)) in columns.iter_mut().zip([
                                    ("Left", parts.left),
                                    ("Case", parts.case),
                                    ("Right", parts.right),
                                ]) {
                                    earbud_component(column, label, part, palette, threshold);
                                }
                            });
                        }
                        if parts == Default::default() {
                            let value = card
                                .level
                                .map(|level| {
                                    format!("{}{level}%", if card.approximate { "~" } else { "" })
                                })
                                .or_else(|| card.coarse.map(str::to_owned))
                                .unwrap_or_else(|| "No battery reading".into());
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Overall battery")
                                        .color(colour(palette.muted)),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(heading(&value).size(15.0).color(card.colour));
                                    },
                                );
                            });
                        }
                        if !self.demo {
                            ui.horizontal(|ui| {
                                if card.connection == Connection::Bluetooth {
                                    let available = self.earbud_request.is_none();
                                    if ui
                                        .add_enabled(
                                            available,
                                            egui::Button::new("Disconnect").corner_radius(8),
                                        )
                                        .clicked()
                                    {
                                        self.start_earbud_action(&id, EarbudAction::Disconnect);
                                    }
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if device_pin_button(ui, palette, pinned).clicked() {
                                            self.set_pin(&id, !pinned, ui.ctx());
                                        }
                                    },
                                );
                            });
                            if card.noise_control == NoiseControl::Available {
                                egui::CollapsingHeader::new("Noise control")
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        let mode = self.earbud_modes.get(&id).copied();
                                        let available = self.earbud_request.is_none();
                                        ui.add_enabled_ui(available, |ui| {
                                            ui.columns(3, |columns| {
                                                let modes = [
                                                    (EarbudAction::Off, "Off"),
                                                    (EarbudAction::Transparency, "Transparency"),
                                                    (
                                                        EarbudAction::NoiseCancelling,
                                                        "Noise cancelling",
                                                    ),
                                                ];
                                                for (column, (value, label)) in
                                                    columns.iter_mut().zip(modes)
                                                {
                                                    if noise_mode_button(
                                                        column,
                                                        palette,
                                                        value,
                                                        label,
                                                        mode == Some(value),
                                                    )
                                                    .clicked()
                                                    {
                                                        self.start_earbud_action(&id, value);
                                                    }
                                                }
                                            });
                                            if ui.button("Check current mode").clicked() {
                                                self.start_earbud_action(
                                                    &id,
                                                    EarbudAction::ReadNoise,
                                                );
                                            }
                                        });
                                    });
                            } else {
                                ui.label(heading("Noise control").size(BODY_SIZE));
                                let message = if card.noise_control == NoiseControl::NoModes {
                                    "These earbuds do not support noise control modes."
                                } else {
                                    "Noise control is unavailable for this model in GearDot."
                                };
                                ui.label(
                                    egui::RichText::new(message)
                                        .small()
                                        .color(colour(palette.muted)),
                                );
                            }
                            if self
                                .earbud_request
                                .as_ref()
                                .is_some_and(|(pending, _, _)| pending == &id)
                            {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label("Waiting for Bluetooth…");
                                });
                            }
                        }
                        if let Some(age) = card.stale_age {
                            ui.label(
                                egui::RichText::new(age_label(age))
                                    .small()
                                    .color(colour(palette.muted)),
                            );
                        }
                    });
            });
            ui.add_space(7.0);
        }
        self.show_message(ui);
    }
}
