//! Backup section at the end of the Settings page, and data folder access.
use super::*;

impl DetailsCard {
    pub(super) fn backup_section(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let palette = self.palette(ui);
        let muted = colour(palette.muted);
        // Folds like the other Settings groups.
        settings_group(ui, "Settings backup", |ui| {
            let last = Settings::backup_time().map_or_else(
                || "Last backup: never".to_owned(),
                |time| format!("Last backup: {}", update::time_ago(time, unix_now())),
            );
            ui.label(egui::RichText::new(last).size(BODY_SIZE).color(muted));
            // Three actions sharing the row in equal widths.
            match button_row(
                ui,
                [
                    ("Backup", "Save a copy of your saved settings.", true),
                    (
                        "Restore…",
                        "Load a backup from this PC or another one. You review it before saving.",
                        true,
                    ),
                    (
                        "Open folder",
                        "Open the folder that holds backups and logs.",
                        true,
                    ),
                ],
            ) {
                Some(0) => {
                    self.export_feedback = Some(match self.original.backup() {
                        Ok(()) => (true, "Backup saved.".into()),
                        Err(error) => (false, format!("Backup failed: {error}")),
                    });
                }
                Some(1) => self.export_feedback = self.restore_from_file(frame),
                Some(_) => {
                    if let Err(error) = Self::open_data_folder() {
                        self.export_feedback =
                            Some((false, format!("Cannot open folder: {error}")));
                    }
                }
                None => {}
            }
            self.show_feedback(ui, &self.export_feedback);
        });
    }

    /// Loads a backup into the page as unsaved changes, so it is reviewed before it is saved.
    fn restore_from_file(&mut self, frame: &eframe::Frame) -> Feedback {
        let path = match runtime::choose_file(frame, "GearDot settings (*.json)\0*.json\0\0") {
            Ok(Some(path)) => path,
            Ok(None) => return None,
            Err(error) => return Some((false, format!("Cannot open the file picker: {error}"))),
        };
        match Settings::restore_backup_from(&path) {
            Ok(mut restored) => {
                // Starting with Windows belongs to this PC, not to the backup.
                restored.start_with_windows = self.settings.start_with_windows;
                if restored == self.original {
                    Some((true, "This backup matches your saved settings.".into()))
                } else {
                    self.settings = restored;
                    Some((
                        true,
                        "Backup loaded. Review the changes, then select Save settings.".into(),
                    ))
                }
            }
            Err(_) => Some((false, "This file is not a GearDot settings backup.".into())),
        }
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
