//! Backup section of the Settings page, and data folder access.
use super::*;

impl DetailsCard {
    pub(super) fn backup_section(&mut self, ui: &mut egui::Ui) {
        ui.label(heading("Backup").size(SECTION_TITLE_SIZE));
        ui.add_space(4.0);
        section_card(ui, "Export settings", |ui| {
            ui.label("Save a copy of your current GearDot settings.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Export saved settings").clicked() {
                    self.export_feedback = Some(match self.original.backup() {
                        Ok(()) => (
                            true,
                            "Saved settings-backup.json in the data folder.".into(),
                        ),
                        Err(error) => (false, format!("Backup failed: {error}")),
                    });
                }
                if ui.button("Open backup folder").clicked() {
                    self.export_feedback = Self::open_data_folder()
                        .err()
                        .map(|error| (false, format!("Cannot open folder: {error}")));
                }
            });
            self.show_feedback(ui, &self.export_feedback);
        });
        section_card(ui, "Restore settings", |ui| {
            ui.label("Load your saved backup, then apply it when you're ready.");
            if ui.button("Load settings backup").clicked() {
                match Settings::restore_backup() {
                    Ok(mut saved) => {
                        saved.start_with_windows = self.settings.start_with_windows;
                        self.settings = saved;
                        self.messages[self.page as usize] = Some((
                            true,
                            if self.settings == self.original {
                                "This backup matches your saved settings."
                            } else {
                                "Backup loaded. Select Apply backup to use these settings."
                            }
                            .into(),
                        ));
                    }
                    Err(error) => {
                        self.messages[self.page as usize] =
                            Some((false, format!("Restore failed: {error}")))
                    }
                }
            }
            if self.settings != self.original {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Apply backup").clicked() {
                        self.save_settings();
                        if self.settings == self.original {
                            self.messages[self.page as usize] =
                                Some((true, "Backup applied.".into()));
                        }
                    }
                    if self.settings != self.original && ui.button("Discard").clicked() {
                        self.settings = self.original.clone();
                        self.messages[self.page as usize] = None;
                    }
                });
            }
            self.show_message(ui);
        });
    }

    pub(super) fn open_data_folder() -> std::io::Result<()> {
        let dir = data_dir()?;
        std::fs::create_dir_all(&dir)?;
        std::process::Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map(|_| ())
    }
}
