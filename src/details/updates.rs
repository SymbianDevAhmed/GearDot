//! Updates page: release status, the daily check switch and Check now.
use super::*;

impl DetailsCard {
    pub(super) fn updates_page(&mut self, ui: &mut egui::Ui) {
        page_heading(ui, "Updates");
        let palette = self.palette(ui);
        self.update_status(ui, palette);
    }

    /// Update check status, the daily-check switch and a "Check now" button.
    fn update_status(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let muted = colour(palette.muted);
        let current = env!("CARGO_PKG_VERSION");
        if let Some(receiver) = &self.update_request {
            match receiver.try_recv() {
                Ok(result) => {
                    self.update_request = None;
                    self.update_feedback = match result {
                        Ok(state) => {
                            let found = state.available(current).map(str::to_owned);
                            self.update_state = state;
                            Some(match found {
                                Some(version) => (true, format!("GearDot {version} is available.")),
                                None => (true, "GearDot is up to date.".into()),
                            })
                        }
                        Err(_) => Some((
                            false,
                            "Could not reach GitHub. Check your connection and try again.".into(),
                        )),
                    };
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.update_request = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                }
            }
        }
        egui::Frame::new()
            .fill(colour(palette.surface))
            .corner_radius(13)
            .inner_margin(13)
            .show(ui, |ui| {
                if let Some(version) = self.update_state.available(current) {
                    ui.label(
                        egui::RichText::new(format!("GearDot {version} is available"))
                            .size(BODY_SIZE)
                            .family(heading_family()),
                    );
                    ui.hyperlink_to(
                        egui::RichText::new("Download the new version").size(BODY_SIZE),
                        update::LATEST_RELEASE_PAGE,
                    );
                } else if self.update_state.checked_at != 0 {
                    ui.label(
                        egui::RichText::new(format!("Version {current} is the latest."))
                            .size(BODY_SIZE)
                            .color(muted),
                    );
                }
                // Saved at once: this page has no Save button.
                if setting_check(
                    ui,
                    &mut self.settings.check_for_updates,
                    "Check for updates once a day",
                )
                .changed()
                {
                    self.save_settings();
                }
                ui.horizontal(|ui| {
                    let checking = self.update_request.is_some();
                    if ui
                        .add_enabled(!checking, egui::Button::new("Check now"))
                        .clicked()
                    {
                        let (sender, receiver) = std::sync::mpsc::channel();
                        let now = unix_now();
                        std::thread::spawn(move || {
                            let _ = sender.send(crate::update_check::check_and_record(now));
                        });
                        self.update_request = Some(receiver);
                        self.update_feedback = None;
                    }
                    if checking {
                        ui.spinner();
                    }
                });
                self.show_feedback(ui, &self.update_feedback);
                ui.label(
                    egui::RichText::new("GearDot only asks GitHub for the latest version number.")
                        .size(CAPTION_SIZE)
                        .color(muted),
                );
            });
    }
}
