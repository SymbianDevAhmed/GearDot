//! Earbuds page and earbud noise-control actions.
use super::*;
use std::sync::mpsc::{Receiver, TryRecvError};

/// How often the open page asks for the mode, which the phone or a touch on the earbuds can change.
const MODE_CHECK: Duration = Duration::from_secs(10);
/// Unanswered checks after which the last mode is no longer shown as the current one.
const MODE_MISSES: u8 = 3;
/// How often the page asks earbuds that did not answer. Each try can take the connection that the
/// battery reader needs.
const MODE_RETRY: Duration = Duration::from_secs(30);

/// The last noise mode one pair of earbuds confirmed.
#[derive(Default)]
pub(super) struct NoiseMode {
    current: Option<EarbudAction>,
    checked: Option<Instant>,
    missed: u8,
}

impl NoiseMode {
    fn due(&self, now: Instant) -> bool {
        let wait = if self.missed < MODE_MISSES {
            MODE_CHECK
        } else {
            MODE_RETRY
        };
        self.checked
            .is_none_or(|checked| now.saturating_duration_since(checked) >= wait)
    }

    /// The line under the modes while none is known. A failed change has its own message.
    fn note(&self, failed: bool) -> Option<&'static str> {
        if self.current.is_some() || failed {
            None
        } else if self.missed < MODE_MISSES {
            Some("Reading the current mode…")
        } else {
            Some("The earbuds do not report their mode.")
        }
    }

    fn answered(&mut self, mode: Option<EarbudAction>) {
        if mode.is_some() {
            self.current = mode;
            self.missed = 0;
        } else {
            self.missed = self.missed.saturating_add(1);
            if self.missed >= MODE_MISSES {
                self.current = None;
            }
        }
    }
}

fn ask_earbuds(id: &str, action: EarbudAction) -> Receiver<std::io::Result<Option<EarbudAction>>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let device = id.to_owned();
    std::thread::spawn(move || {
        let result = crate::earbud_actions::request(&device, action);
        let line = news(
            &mut LAST_FAILURE.lock().unwrap_or_else(|e| e.into_inner()),
            result.as_ref().err().map(ToString::to_string),
        );
        if let Some(line) = line {
            let _ = Log::Monitor.event("earbuds", &line);
        }
        let _ = sender.send(result);
    });
    receiver
}

static LAST_FAILURE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The line for the log, if there is news: the open page asks every 10 seconds, and the same
/// failure each time would fill the log.
fn news(last: &mut Option<String>, failure: Option<String>) -> Option<String> {
    if *last == failure {
        return None;
    }
    *last = failure;
    Some(match last {
        Some(reason) => format!("No answer: {reason}"),
        None => "They answer again".into(),
    })
}

impl DetailsCard {
    pub(super) fn start_earbud_action(&mut self, id: &str, action: EarbudAction) {
        // A background read that started before this action would report the old mode.
        self.earbud_check = None;
        self.earbud_request = Some((id.to_owned(), action, ask_earbuds(id, action)));
        self.messages[Page::Earbuds as usize] = None;
    }

    /// Follows mode changes made on the phone or the earbuds while the window is in use.
    fn check_noise_mode(&mut self, id: &str, focused: bool) {
        if let Some((device, receiver)) = &self.earbud_check {
            let mode = match receiver.try_recv() {
                Ok(result) => result.ok().flatten(),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => None,
            };
            self.earbud_modes
                .entry(device.clone())
                .or_default()
                .answered(mode);
            self.earbud_check = None;
        }
        let now = Instant::now();
        let mode = self.earbud_modes.entry(id.to_owned()).or_default();
        if focused && self.earbud_request.is_none() && mode.due(now) {
            mode.checked = Some(now);
            self.earbud_check = Some((id.to_owned(), ask_earbuds(id, EarbudAction::ReadNoise)));
        }
    }

    pub(super) fn update_earbud_action(&mut self) {
        let Some((id, action, receiver)) = &self.earbud_request else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(std::io::Error::other("Reader stopped")),
        };
        let feedback = match result {
            Ok(Some(mode)) => {
                let known = self.earbud_modes.entry(id.clone()).or_default();
                known.answered(Some(mode));
                known.checked = Some(Instant::now());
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
                            let modes = card.noise_control.modes();
                            if !modes.is_empty() {
                                egui::CollapsingHeader::new("Noise control")
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        let focused = ui
                                            .input(|input| input.viewport().focused != Some(false));
                                        self.check_noise_mode(&id, focused);
                                        let failed =
                                            self.messages[Page::Earbuds as usize].is_some();
                                        let known = self.earbud_modes.get(&id);
                                        let mode = known.and_then(|mode| mode.current);
                                        let note = known.and_then(|mode| mode.note(failed));
                                        let available = self.earbud_request.is_none();
                                        ui.add_enabled_ui(available, |ui| {
                                            // Four modes in one row would cut their names.
                                            let per_row = if modes.len() == 4 { 2 } else { 3 };
                                            for row in modes.chunks(per_row) {
                                                ui.columns(per_row, |columns| {
                                                    for (column, (value, label)) in
                                                        columns.iter_mut().zip(row)
                                                    {
                                                        if noise_mode_button(
                                                            column,
                                                            palette,
                                                            *value,
                                                            label,
                                                            mode == Some(*value),
                                                        )
                                                        .clicked()
                                                        {
                                                            self.start_earbud_action(&id, *value);
                                                        }
                                                    }
                                                });
                                            }
                                        });
                                        if let Some(note) = note.filter(|_| available) {
                                            ui.label(
                                                egui::RichText::new(note)
                                                    .small()
                                                    .color(colour(palette.muted)),
                                            );
                                        }
                                    });
                            }
                            // Earbuds without noise control show nothing about it, instead of
                            // the same "not supported" note under every pair.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_logged_once_until_it_changes() {
        let mut last = None;
        assert_eq!(news(&mut last, None), None);
        let failed = |reason: &str| Some(reason.to_owned());
        assert_eq!(
            news(&mut last, failed("error 10060")),
            failed("No answer: error 10060")
        );
        assert_eq!(news(&mut last, failed("error 10060")), None);
        assert_eq!(
            news(&mut last, failed("nothing")),
            failed("No answer: nothing")
        );
        assert_eq!(news(&mut last, None), failed("They answer again"));
        assert_eq!(news(&mut last, None), None);
    }

    #[test]
    fn noise_mode_is_checked_every_ten_seconds() {
        let start = Instant::now();
        let mut mode = NoiseMode::default();
        assert!(mode.due(start));
        mode.checked = Some(start);
        assert!(!mode.due(start + Duration::from_secs(9)));
        assert!(mode.due(start + MODE_CHECK));
        // Earbuds that do not answer are asked less often, until they do.
        for _ in 0..MODE_MISSES {
            mode.answered(None);
        }
        assert!(!mode.due(start + MODE_CHECK));
        assert!(mode.due(start + MODE_RETRY));
        mode.answered(Some(EarbudAction::Off));
        assert!(mode.due(start + MODE_CHECK));
    }

    #[test]
    fn an_unknown_mode_is_not_shown_as_loading_for_ever() {
        let mut mode = NoiseMode::default();
        assert_eq!(mode.note(false), Some("Reading the current mode…"));
        assert_eq!(mode.note(true), None);
        for _ in 0..MODE_MISSES {
            mode.answered(None);
        }
        assert_eq!(
            mode.note(false),
            Some("The earbuds do not report their mode.")
        );
        mode.answered(Some(EarbudAction::Off));
        assert_eq!(mode.note(false), None);
    }

    #[test]
    fn noise_mode_follows_the_phone_and_clears_after_three_missed_checks() {
        let mut mode = NoiseMode::default();
        mode.answered(Some(EarbudAction::Transparency));
        mode.answered(Some(EarbudAction::Off));
        assert_eq!(mode.current, Some(EarbudAction::Off));
        mode.answered(None);
        mode.answered(None);
        assert_eq!(mode.current, Some(EarbudAction::Off));
        mode.answered(None);
        assert_eq!(mode.current, None);
        mode.answered(Some(EarbudAction::NoiseCancelling));
        mode.answered(None);
        assert_eq!(mode.current, Some(EarbudAction::NoiseCancelling));
    }
}
