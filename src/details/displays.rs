//! Per-display taskbar and slider settings, shown in Settings.
use super::*;

impl DetailsCard {
    pub(super) fn display_settings_panel(ui: &mut egui::Ui, settings: &mut Settings) {
        settings_group(ui, "Display settings", |ui| {
            setting_check(
                ui,
                &mut settings.independent_displays,
                "Use independent settings for each display",
            );
            if !settings.independent_displays {
                return;
            }
            ui.weak("Taskbar and slider master switches apply to all displays.");
            let displays = taskbar::displays();
            for display in displays {
                let mut options = settings.display_settings_for(&display.id, display.primary);
                let original = options;
                ui.push_id(&display.id, |ui| {
                    ui.collapsing(&display.name, |ui| {
                        setting_check(ui, &mut options.taskbar, "Show taskbar indicator");
                        if !display.has_taskbar() {
                            ui.weak("Windows has no taskbar on this display.");
                        }
                        ui.add_enabled_ui(options.taskbar, |ui| {
                            setting_combo(ui, "Layout", options.taskbar_mode.label(), |ui| {
                                for mode in wireless_battery_monitor::preferences::TaskbarMode::ALL
                                {
                                    ui.selectable_value(
                                        &mut options.taskbar_mode,
                                        mode,
                                        mode.label(),
                                    );
                                }
                            });
                            setting_check(ui, &mut options.system_usage, "Show CPU, GPU and RAM");
                            setting_check(
                                ui,
                                &mut options.connection_icons,
                                "Show connection icons",
                            );
                            setting_check(ui, &mut options.background, "Show indicator background");
                            setting_slider(
                                ui,
                                "Indicator size",
                                egui::Slider::new(&mut options.taskbar_scale, 80..=130).suffix("%"),
                            );
                            setting_slider(
                                ui,
                                "Left offset",
                                egui::Slider::new(&mut options.taskbar_offset, 0..=240)
                                    .suffix(" px"),
                            );
                        });
                        setting_check(ui, &mut options.edge, "Show screen-edge slider");
                        ui.add_enabled_ui(options.edge, |ui| {
                            setting_side(ui, &mut options.edge_side);
                            setting_slider(
                                ui,
                                "Slider size",
                                egui::Slider::new(&mut options.edge_scale, 80..=130).suffix("%"),
                            );
                            setting_slider(
                                ui,
                                "Position from top",
                                egui::Slider::new(&mut options.edge_height, 0..=100).suffix("%"),
                            );
                        });
                        if settings.display_settings.contains_key(&display.id)
                            && ui.button("Reset this display").clicked()
                        {
                            settings.display_settings.remove(&display.id);
                            options = original;
                        }
                    });
                });
                if options != original {
                    settings.display_settings.insert(display.id, options);
                }
            }
        });
    }
}
