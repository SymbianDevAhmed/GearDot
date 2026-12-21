//! About page.
use super::*;

impl DetailsCard {
    pub(super) fn about_page(&self, ui: &mut egui::Ui) {
        const PROJECT_URL: &str = "https://github.com/SymbianDevAhmed/GearDot";
        let palette = self.palette(ui);
        let muted = colour(palette.muted);
        let accent = colour(palette.accent);
        let surface = colour(palette.surface);
        let section = |title| heading(title).size(SECTION_TITLE_SIZE).color(accent);

        ui.label(heading("About GearDot"));
        ui.add_space(8.0);
        egui::Frame::new().fill(surface).corner_radius(15).inner_margin(14).show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(texture) = &self.icon_texture {
                    ui.image((texture.id(), Vec2::splat(54.0)));
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(heading("GearDot").color(accent));
                    ui.label(egui::RichText::new("Peripheral battery monitor").size(BODY_SIZE).color(muted));
                });
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("See your connected devices and their available battery levels from the Windows tray.").size(BODY_SIZE));
        });

        ui.add_space(13.0);
        ui.label(section("App information"));
        egui::Frame::new()
            .fill(surface)
            .corner_radius(13)
            .inner_margin(13)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let edition = if is_portable() {
                    "Portable"
                } else {
                    "Installed / standalone"
                };
                for (label, value) in [
                    ("Version", env!("CARGO_PKG_VERSION")),
                    ("Platform", "Windows x64"),
                    ("Edition", edition),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(label).size(BODY_SIZE).color(muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(value)
                                    .size(BODY_SIZE)
                                    .family(heading_family()),
                            );
                        });
                    });
                }
            });

        ui.add_space(13.0);
        ui.label(section("Project links"));
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                egui::RichText::new("Documentation").size(BODY_SIZE),
                PROJECT_URL,
            );
            ui.label(egui::RichText::new("·").color(muted));
            ui.hyperlink_to(
                egui::RichText::new("Check for updates").size(BODY_SIZE),
                format!("{PROJECT_URL}/releases"),
            );
        });

        ui.add_space(13.0);
        ui.label(
            egui::RichText::new("Unofficial project; not affiliated with Logitech, VXE or ATK.")
                .size(CAPTION_SIZE)
                .color(muted),
        );
        ui.add_space(5.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("© 2026 Ahmed Gaber")
                    .size(BODY_SIZE)
                    .family(heading_family()),
            );
            ui.hyperlink_to(
                egui::RichText::new("@SymbianDevAhmed").size(BODY_SIZE),
                "https://github.com/SymbianDevAhmed",
            );
        });
    }
}
