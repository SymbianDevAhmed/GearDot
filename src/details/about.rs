//! About page, with the update check.
use super::*;

impl DetailsCard {
    pub(super) fn about_page(&mut self, ui: &mut egui::Ui) {
        const PROJECT_URL: &str = "https://github.com/SymbianDevAhmed/GearDot";
        let palette = self.palette(ui);
        let muted = colour(palette.muted);
        let accent = colour(palette.accent);
        let surface = colour(palette.surface);
        let edition = if is_portable() {
            "Portable"
        } else {
            "Installed"
        };

        ui.label(heading("About GearDot"));
        ui.add_space(8.0);
        // Name, version, edition, purpose and links in one card.
        egui::Frame::new()
            .fill(surface)
            .corner_radius(15)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(texture) = &self.icon_texture {
                        ui.image((texture.id(), Vec2::splat(54.0)));
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(heading("GearDot").color(accent));
                        ui.label(
                            egui::RichText::new("Peripheral battery monitor")
                                .size(BODY_SIZE)
                                .color(muted),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Battery levels for your devices, in the taskbar or tray.")
                        .size(BODY_SIZE),
                );
                ui.add_space(4.0);
                // Version and edition sit below the description, clear of the logo.
                ui.label(
                    egui::RichText::new(format!(
                        "Version {} · {edition}",
                        env!("CARGO_PKG_VERSION")
                    ))
                    .size(BODY_SIZE)
                    .color(muted),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(
                        egui::RichText::new("Documentation").size(BODY_SIZE),
                        PROJECT_URL,
                    );
                    ui.label(egui::RichText::new("·").color(muted));
                    ui.hyperlink_to(
                        egui::RichText::new("All releases").size(BODY_SIZE),
                        format!("{PROJECT_URL}/releases"),
                    );
                });
            });

        ui.add_space(13.0);
        ui.label(heading("Updates").size(SECTION_TITLE_SIZE).color(accent));
        self.update_status(ui, palette);

        ui.add_space(13.0);
        ui.label(
            egui::RichText::new("Independent project. Brand names belong to their owners.")
                .size(CAPTION_SIZE)
                .color(muted),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("© 2026 Ahmed Gaber ·")
                    .size(BODY_SIZE)
                    .family(heading_family()),
            );
            ui.hyperlink_to(
                egui::RichText::new("@SymbianDevAhmed").size(BODY_SIZE),
                "https://github.com/SymbianDevAhmed",
            );
        });
    }

    /// Update check status, the automatic check switch and a "Check now" button.
    fn update_status(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let muted = colour(palette.muted);
        let current = env!("CARGO_PKG_VERSION");
        if let Some(receiver) = &self.update_request {
            match receiver.try_recv() {
                Ok(result) => {
                    self.update_request = None;
                    self.update_feedback = match result {
                        // The status row already shows the result; only failures need a message.
                        Ok(state) => {
                            self.update_state = state;
                            None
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
        self.poll_update_install(ui.ctx());
        egui::Frame::new()
            .fill(colour(palette.surface))
            .corner_radius(13)
            .inner_margin(13)
            .show(ui, |ui| {
                if let Some(version) = self.update_state.available(current).map(str::to_owned) {
                    self.new_version(ui, &version, muted);
                }
                // One row: when GearDot last looked, and a button to look now.
                ui.horizontal(|ui| {
                    let checked =
                        update::last_checked_label(self.update_state.checked_at, unix_now());
                    let status = if self.update_state.checked_at != 0
                        && self.update_state.available(current).is_none()
                    {
                        format!("Up to date · {checked}")
                    } else {
                        checked
                    };
                    ui.label(egui::RichText::new(status).size(BODY_SIZE).color(muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let checking = self.update_request.is_some();
                        let idle = !checking && self.update_install.is_none();
                        if ui
                            .add_enabled(idle, egui::Button::new("Check now"))
                            .on_hover_text(
                                "GearDot only asks GitHub for the latest version number.",
                            )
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
                });
                // Saved at once: this page has no Save button.
                if setting_check(
                    ui,
                    &mut self.settings.check_for_updates,
                    "Check automatically",
                    "Every 6 hours. GearDot only asks GitHub for the latest version number.",
                )
                .changed()
                {
                    self.save_settings();
                }
                self.show_feedback(ui, &self.update_feedback);
            });
    }

    /// The newer version, with a button that installs it or, for a copy no installer can update,
    /// the page to download it from.
    fn new_version(&mut self, ui: &mut egui::Ui, version: &str, muted: egui::Color32) {
        ui.label(
            egui::RichText::new(format!("GearDot {version} is available"))
                .size(BODY_SIZE)
                .family(heading_family()),
        );
        if !self.can_update {
            ui.hyperlink_to(
                egui::RichText::new("Download the new version").size(BODY_SIZE),
                update::LATEST_RELEASE_PAGE,
            );
            return;
        }
        ui.horizontal(|ui| {
            let installing = self.update_install.is_some();
            if ui
                .add_enabled(!installing, egui::Button::new("Update now"))
                .on_hover_text(
                    "GearDot downloads the new version, closes, installs it and opens again. \
                     Your settings stay.",
                )
                .clicked()
            {
                let (sender, receiver) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let _ = sender.send(crate::update_check::install_latest());
                });
                self.update_install = Some(receiver);
                self.update_feedback = None;
            }
            if installing {
                ui.spinner();
                ui.label(
                    egui::RichText::new(format!("Downloading GearDot {version}…"))
                        .size(BODY_SIZE)
                        .color(muted),
                );
            } else {
                ui.hyperlink_to(
                    egui::RichText::new("Release page").size(BODY_SIZE),
                    update::LATEST_RELEASE_PAGE,
                );
            }
        });
    }

    /// Closes GearDot once the installer runs, because it waits for that; or shows a failure.
    fn poll_update_install(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.update_install else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(250));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err(std::io::Error::other("the update stopped"))
            }
        };
        self.update_install = None;
        match result {
            Ok(()) => {
                runtime::ExitRequest::send();
                self.motion = Some(WindowMotion::Closed);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(error) => {
                let _ = Log::Ui.event("update", &error.to_string());
                self.update_feedback = Some((
                    false,
                    "The update could not be installed, and this version keeps working. Try \
                     again, or download it from the release page."
                        .into(),
                ));
            }
        }
    }
}
