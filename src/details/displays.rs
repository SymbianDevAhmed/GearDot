//! Per-display taskbar and slider settings, shown in Settings.
use super::*;

impl DetailsCard {
    pub(super) fn display_settings_panel(ui: &mut egui::Ui, settings: &mut Settings) {
        settings_group(ui, "Display settings", |ui| {
            setting_check(
                ui,
                &mut settings.independent_displays,
                "Per-display settings",
                "Give each display its own taskbar and slider settings.",
            );
            if !settings.independent_displays {
                return;
            }
            let displays = taskbar::displays();
            for display in displays {
                let mut options = settings.display_settings_for(&display.id, display.primary);
                let original = options;
                ui.push_id(&display.id, |ui| {
                    ui.collapsing(&display.name, |ui| {
                        setting_check(
                            ui,
                            &mut options.taskbar,
                            "Taskbar indicator",
                            "Show the indicator on this display's taskbar.",
                        );
                        if !display.has_taskbar() {
                            ui.weak("Windows has no taskbar on this display.");
                        }
                        ui.add_enabled_ui(options.taskbar, |ui| {
                            setting_combo(
                                ui,
                                "Layout",
                                "How the readings are arranged on the taskbar.",
                                options.taskbar_mode.label(),
                                |ui| {
                                    for mode in
                                        wireless_battery_monitor::preferences::TaskbarMode::ALL
                                    {
                                        ui.selectable_value(
                                            &mut options.taskbar_mode,
                                            mode,
                                            mode.label(),
                                        );
                                    }
                                },
                            );
                            setting_check(
                                ui,
                                &mut options.system_usage,
                                "CPU, GPU and RAM",
                                "Show system usage next to the battery levels.",
                            );
                            setting_check(
                                ui,
                                &mut options.connection_icons,
                                "Connection icons",
                                "Show how each device is connected: USB, Bluetooth or receiver.",
                            );
                            setting_check(
                                ui,
                                &mut options.background,
                                "Background",
                                "Draw a background behind the readings.",
                            );
                            setting_slider(
                                ui,
                                "Size",
                                "",
                                egui::Slider::new(&mut options.taskbar_scale, 80..=130).suffix("%"),
                            );
                            setting_slider(
                                ui,
                                "Offset",
                                "Distance from the left end of the taskbar.",
                                egui::Slider::new(&mut options.taskbar_offset, 0..=240)
                                    .suffix(" px"),
                            );
                        });
                        setting_check(
                            ui,
                            &mut options.edge,
                            "Slider",
                            "Show the screen-edge slider on this display.",
                        );
                        ui.add_enabled_ui(options.edge, |ui| {
                            setting_side(ui, &mut options.edge_side);
                            setting_slider(
                                ui,
                                "Size",
                                "",
                                egui::Slider::new(&mut options.edge_scale, 80..=130).suffix("%"),
                            );
                            setting_slider(
                                ui,
                                "Position",
                                "Distance from the top of the screen.",
                                egui::Slider::new(&mut options.edge_height, 0..=100).suffix("%"),
                            );
                        });
                        if settings.display_settings.contains_key(&display.id)
                            && button_row(
                                ui,
                                [(
                                    "Reset this display",
                                    "Go back to the default settings.",
                                    true,
                                )],
                            )
                            .is_some()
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
