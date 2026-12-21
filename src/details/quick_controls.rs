//! Quick controls page: alerts, temporary mute and per-display settings.
use super::*;

impl DetailsCard {
    pub(super) fn quick_controls_page(&mut self, ui: &mut egui::Ui) {
        page_heading(ui, "Quick Controls");
        let mut updated = self.original.clone();
        section_card(ui, "Battery display", |ui| {
            check(ui, &mut updated.taskbar_widget, "Taskbar battery indicator");
            check(ui, &mut updated.edge_widget, "Screen-edge battery slider");
        });
        section_card(ui, "Alerts", |ui| {
            check(
                ui,
                &mut updated.battery_alerts_muted,
                "Mute battery and connection alerts",
            );
        });
        Self::display_settings_panel(ui, &mut updated);
        self.save_quick_controls(updated);
        section_card(ui, "Temporary mute", |ui| {
            let now = unix_now();
            let snapshot = current_snapshot();
            let mute = TemporaryMute::load();
            let active = mute.active(now, &snapshot.monitor_session);
            let status = if active {
                match mute {
                    TemporaryMute::Until(end) => format!(
                        "Alerts paused for {} more min",
                        end.saturating_sub(now).div_ceil(60)
                    ),
                    _ => "Alerts paused until GearDot exits".to_owned(),
                }
            } else if self.original.battery_alerts_muted {
                "Alerts are muted in the Alerts section above".to_owned()
            } else {
                "Pause battery and connection alerts".to_owned()
            };
            ui.weak(status);
            let mut request = None;
            ui.columns(2, |columns| {
                if action_button(&mut columns[0], "Mute for 1 hour", true).clicked() {
                    request = Some(TemporaryMute::Until(now + 3600));
                }
                columns[1]
                    .add_enabled_ui(!snapshot.monitor_session.is_empty(), |ui| {
                        if action_button(ui, "Mute until exit", false).clicked() {
                            request = Some(TemporaryMute::Session(snapshot.monitor_session));
                        }
                    })
                    .response
                    .on_disabled_hover_text("Start the GearDot monitor to mute until exit.");
            });
            if active && action_button(ui, "End temporary mute", false).clicked() {
                request = Some(TemporaryMute::Off);
            }
            if let Some(mute) = request {
                self.set_temporary_mute(mute);
            }
        });
        self.show_message(ui);
    }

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

    pub(super) fn save_quick_controls(&mut self, updated: Settings) {
        if updated != self.original {
            match updated.save() {
                Ok(()) => {
                    // Keep unrelated edits in the Settings draft.
                    if updated.taskbar_widget != self.original.taskbar_widget {
                        self.settings.taskbar_widget = updated.taskbar_widget;
                    }
                    if updated.edge_widget != self.original.edge_widget {
                        self.settings.edge_widget = updated.edge_widget;
                    }
                    if updated.battery_alerts_muted != self.original.battery_alerts_muted {
                        self.settings.battery_alerts_muted = updated.battery_alerts_muted;
                        if updated.battery_alerts_muted {
                            if let Some(notifier) = self.notifier.as_mut() {
                                notifier.clear();
                            }
                        }
                    }
                    if updated.independent_displays != self.original.independent_displays {
                        self.settings.independent_displays = updated.independent_displays;
                    }
                    if updated.display_settings != self.original.display_settings {
                        self.settings
                            .display_settings
                            .clone_from(&updated.display_settings);
                    }
                    self.original = updated;
                    self.messages[self.page as usize] = Some((true, "Saved.".into()));
                }
                Err(error) => {
                    self.messages[self.page as usize] =
                        Some((false, format!("Could not save: {error}")))
                }
            }
        }
    }

    pub(super) fn set_temporary_mute(&mut self, mute: TemporaryMute) {
        self.messages[self.page as usize] = Some(match mute.save() {
            Ok(()) => {
                if mute != TemporaryMute::Off {
                    if let Some(notifier) = self.notifier.as_mut() {
                        notifier.clear();
                    }
                }
                (true, "Temporary mute updated.".into())
            }
            Err(error) => (false, format!("Could not update temporary mute: {error}")),
        });
    }
}
