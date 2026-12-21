//! Earbud details on the Devices page, and earbud noise-control actions.
use super::*;

impl DetailsCard {
    pub(super) fn start_earbud_action(&mut self, id: &str, action: EarbudAction) {
        let (sender, receiver) = std::sync::mpsc::channel();
        let device = id.to_owned();
        std::thread::spawn(move || {
            let _ = sender.send(crate::earbud_actions::request(&device, action));
        });
        self.earbud_request = Some((id.to_owned(), action, receiver));
        self.messages[Page::Overview as usize] = None;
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
        self.messages[Page::Overview as usize] = feedback;
    }

    /// The expandable earbud panel under an earbud card on the Devices page:
    /// left, right and case levels when reported, Disconnect and noise control.
    pub(super) fn earbud_details(
        &mut self,
        ui: &mut egui::Ui,
        card: &DeviceCard,
        palette: &Palette,
    ) {
        let id = self.original.linked_profile(card.profile.id()).to_owned();
        let parts = card.earbuds.unwrap_or_default();
        // Earbuds that only report one overall level get no empty left, case and right tiles.
        if parts != Default::default() {
            let threshold = self
                .original
                .battery_profile_for(self.original.linked_profile(card.profile.id()))
                .low_threshold;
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
        if self.demo {
            return;
        }
        if card.connection == Connection::Bluetooth {
            let available = self.earbud_request.is_none();
            if ui
                .add_enabled(available, egui::Button::new("Disconnect").corner_radius(8))
                .clicked()
            {
                self.start_earbud_action(&id, EarbudAction::Disconnect);
            }
        }
        if card.noise_control == NoiseControl::Available {
            ui.label(heading("Noise control").size(BODY_SIZE));
            let mode = self.earbud_modes.get(&id).copied();
            let available = self.earbud_request.is_none();
            ui.add_enabled_ui(available, |ui| {
                ui.columns(3, |columns| {
                    let modes = [
                        (EarbudAction::Off, "Off"),
                        (EarbudAction::Transparency, "Transparency"),
                        (EarbudAction::NoiseCancelling, "Noise cancelling"),
                    ];
                    for (column, (value, label)) in columns.iter_mut().zip(modes) {
                        if noise_mode_button(column, palette, value, label, mode == Some(value))
                            .clicked()
                        {
                            self.start_earbud_action(&id, value);
                        }
                    }
                });
                if ui.button("Check current mode").clicked() {
                    self.start_earbud_action(&id, EarbudAction::ReadNoise);
                }
            });
        } else if card.noise_control == NoiseControl::NoModes {
            ui.label(
                egui::RichText::new("These earbuds do not support noise control modes.")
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
        if let Some(age) = card.stale_age {
            ui.label(
                egui::RichText::new(age_label(age))
                    .small()
                    .color(colour(palette.muted)),
            );
        }
    }
}
