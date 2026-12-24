//! Settings page, taskbar widget preview and saving settings.
use super::*;

impl DetailsCard {
    pub(super) fn widget_preview(
        &mut self,
        ui: &mut egui::Ui,
        readings: &[WidgetReading],
        edge: bool,
    ) {
        let options = if edge {
            self.settings.slider_options()
        } else {
            self.settings.widget_options()
        };
        let taskbar_light = taskbar::light_taskbar();
        let mut selected = taskbar::readings_for_display(readings, &self.settings, edge);
        let example = readings.is_empty();
        if example {
            selected = [
                (DeviceGlyph::Headset, 18, Connection::Bluetooth),
                (DeviceGlyph::Mouse, 76, Connection::Dongle),
            ]
            .into_iter()
            .map(|(glyph, level, connection)| WidgetReading {
                glyph,
                name: if glyph == DeviceGlyph::Headset {
                    "Bluetooth headset"
                } else {
                    "Wireless mouse"
                }
                .into(),
                level,
                connection,
                low_threshold: self.settings.low_threshold,
                ..Default::default()
            })
            .collect();
        }
        selected.truncate(2);
        ui.separator();
        ui.weak(if example {
            "Preview · Sample devices"
        } else {
            "Preview"
        });

        if !edge {
            if options.taskbar
                && options.taskbar_mode == wireless_battery_monitor::preferences::TaskbarMode::Tray
                && !selected.is_empty()
            {
                let palette = Palette::for_theme(taskbar_light);
                ui.horizontal(|ui| {
                    for reading in &selected {
                        let ink = palette.battery_colour(
                            reading.level,
                            reading.low_threshold,
                            reading.charging,
                            reading.full,
                        );
                        let value = if reading.unavailable {
                            "–".into()
                        } else {
                            reading.level.to_string()
                        };
                        ui.label(egui::RichText::new(value).monospace().color(colour(ink)));
                    }
                });
            } else if options.taskbar && !selected.is_empty() {
                let texture = self.widget_previews[0].render(
                    ui.ctx(),
                    options,
                    selected,
                    None,
                    taskbar_light,
                );
                let (rect, painter) = ui
                    .allocate_painter(Vec2::new(ui.available_width(), 34.0), egui::Sense::hover());
                let shell = if taskbar_light {
                    Color32::from_rgb(239, 239, 243)
                } else {
                    Color32::from_rgb(27, 27, 31)
                };
                painter.rect_filled(rect.rect, 6, shell);
                let anchor = rect.rect.right() - 17.0;
                painter.line_segment(
                    [
                        Pos2::new(anchor, rect.rect.top() + 8.0),
                        Pos2::new(anchor, rect.rect.bottom() - 8.0),
                    ],
                    Stroke::new(1.0_f32, colour(Palette::for_theme(taskbar_light).muted)),
                );
                if let Some(texture) = texture {
                    let size = texture.size_vec2();
                    let left = (anchor - size.x - f32::from(options.offset.max(4)))
                        .max(rect.rect.left() + 4.0);
                    let image = Rect::from_min_size(
                        Pos2::new(left, rect.rect.center().y - size.y / 2.0),
                        size,
                    );
                    painter.image(
                        texture.id(),
                        image,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            } else {
                ui.weak(if options.taskbar {
                    "No devices assigned to the taskbar."
                } else {
                    "Taskbar indicator is off."
                });
            }

            return;
        }
        if options.edge && !selected.is_empty() {
            let palette = self.palette(ui);
            let now = Instant::now();
            let timing = options.edge_timing;
            let demo_duration = Duration::from_millis(
                u64::from(
                    timing.hover_ms + timing.slide_ms + timing.detail_delay_ms + timing.detail_ms,
                ) + 850,
            );
            let playing = self
                .edge_preview_started
                .is_some_and(|start| now - start < demo_duration);
            let height =
                (56.0 * f32::from(options.scale) / 100.0 * selected.len() as f32 + 32.0).max(96.0);
            let (response, painter) = ui.allocate_painter(
                Vec2::new(ui.available_width(), height),
                egui::Sense::hover(),
            );
            let blind = response.rect;
            painter.rect_filled(blind, 6, colour(palette.background));
            let frame = self.edge_preview_motion.step(
                now,
                response.hovered() || playing,
                false,
                timing,
                options.reduce_motion,
            );
            if playing || response.hovered() || frame.opening > 0.0 {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
            if let Some(texture) = self.widget_previews[1].render(
                ui.ctx(),
                options,
                selected.clone(),
                Some(frame),
                taskbar_light,
            ) {
                let size = texture.size_vec2();
                let left = match options.edge_side {
                    EdgeSide::Left => blind.left(),
                    EdgeSide::Right => blind.right() - size.x,
                };
                let top = blind.top()
                    + (blind.height() - size.y) * f32::from(options.edge_height_percent) / 100.0;
                let strip = Rect::from_min_size(Pos2::new(left, top), size);
                painter.image(
                    texture.id(),
                    strip,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                let cell = (56.0 * f32::from(options.scale) / 100.0).round();
                let slot = if frame.opening == 1.0 {
                    response
                        .hover_pos()
                        .filter(|point| strip.contains(*point))
                        .map(|point| ((point.y - top) / cell) as usize)
                        .or_else(|| playing.then_some(0))
                        .filter(|&slot| slot < selected.len())
                } else {
                    None
                };
                if self.edge_preview_device.map(|(slot, _)| slot) != slot {
                    self.edge_preview_device = slot.map(|slot| (slot, now));
                }
                if let Some((slot, started)) = self.edge_preview_device {
                    let (delay, duration) = if options.reduce_motion {
                        (0, 0)
                    } else {
                        (timing.detail_delay_ms, timing.detail_ms)
                    };
                    let alpha = detail_progress(now - started, delay, duration);
                    let device = &selected[slot];
                    let width = (blind.width() - size.x - 20.0).clamp(0.0, 210.0);
                    let left_side = options.edge_side == EdgeSide::Left;
                    let x = if left_side {
                        strip.right() + 8.0
                    } else {
                        strip.left() - width - 8.0
                    };
                    let y = (top + (slot as f32 + 0.5) * cell - 23.0)
                        .clamp(blind.top(), blind.bottom() - 46.0);
                    let bounds = Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, 46.0));
                    let offset = if left_side { -width } else { width } * (1.0 - alpha);
                    let card = bounds.translate(Vec2::new(offset, 0.0));
                    let painter = painter.with_clip_rect(blind.intersect(bounds));
                    let alpha = (alpha * 2.5).min(1.0);
                    painter.rect_filled(card, 7, colour(palette.surface).gamma_multiply(alpha));
                    painter.text(
                        card.min + Vec2::new(10.0, 8.0),
                        egui::Align2::LEFT_TOP,
                        &device.name,
                        egui::FontId::proportional(13.0),
                        colour(palette.text).gamma_multiply(alpha),
                    );
                    let status = if device.unavailable {
                        "Battery unavailable".to_owned()
                    } else {
                        format!("{}% · {}", device.level, device.connection.label())
                    };
                    painter.text(
                        card.min + Vec2::new(10.0, 26.0),
                        egui::Align2::LEFT_TOP,
                        status,
                        egui::FontId::proportional(12.0),
                        colour(palette.muted).gamma_multiply(alpha),
                    );
                }
            }
        } else {
            ui.weak(if options.edge {
                "No devices assigned to the edge slider."
            } else {
                "Edge slider is off."
            });
        }
    }

    pub(super) fn sync_widget_settings(&mut self) {
        let saved = Settings::load();
        for (draft, original, stored) in [
            (
                &mut self.settings.connection_icons,
                &mut self.original.connection_icons,
                saved.connection_icons,
            ),
            (
                &mut self.settings.taskbar_background,
                &mut self.original.taskbar_background,
                saved.taskbar_background,
            ),
        ] {
            if *draft == *original {
                *draft = stored;
            }
            *original = stored;
        }
        if self.settings.taskbar_mode == self.original.taskbar_mode {
            self.settings.taskbar_mode = saved.taskbar_mode;
        }
        self.original.taskbar_mode = saved.taskbar_mode;
        let displays: std::collections::BTreeSet<_> = self
            .original
            .display_settings
            .keys()
            .chain(saved.display_settings.keys())
            .cloned()
            .collect();
        for id in displays {
            if self.settings.display_settings.get(&id) == self.original.display_settings.get(&id) {
                if let Some(&options) = saved.display_settings.get(&id) {
                    self.settings.display_settings.insert(id.clone(), options);
                } else {
                    self.settings.display_settings.remove(&id);
                }
            }
        }
        self.original.display_settings = saved.display_settings;
    }

    pub(super) fn save_settings(&mut self) {
        self.sync_widget_settings();
        let mut updated = self.settings.clone().validated();
        if is_portable() {
            updated.start_with_windows = false;
        }
        // Saves happen on every change, so Windows startup is only touched when it changes.
        let startup_changed = updated.start_with_windows != self.original.start_with_windows;
        let before = runtime::startup_enabled().unwrap_or(self.original.start_with_windows);
        if startup_changed {
            if let Err(error) = runtime::set_startup(updated.start_with_windows) {
                self.settings.start_with_windows = self.original.start_with_windows;
                self.messages[self.page as usize] =
                    Some((false, format!("Could not change startup: {error}")));
                return;
            }
        }
        match updated.save() {
            Ok(()) => {
                if updated.battery_alerts_muted {
                    if let Some(notifier) = self.notifier.as_mut() {
                        notifier.clear();
                    }
                }
                self.original = updated.clone();
                self.settings = updated;
                // A success message (such as "Defaults restored.") stays; an old error goes.
                if matches!(self.messages[self.page as usize], Some((false, _))) {
                    self.messages[self.page as usize] = None;
                }
                let _ = Log::Ui.event("settings", "Settings saved");
            }
            Err(error) => {
                let rollback = if startup_changed {
                    runtime::set_startup(before)
                } else {
                    Ok(())
                };
                // Go back to what is saved, so the failed change is not retried every frame.
                self.settings = self.original.clone();
                self.messages[self.page as usize] = Some((
                    false,
                    format!(
                        "Could not save settings: {error}{}",
                        if rollback.is_err() {
                            " (startup change could not be reverted)"
                        } else {
                            ""
                        }
                    ),
                ));
            }
        }
    }

    pub(super) fn settings_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(heading("Settings"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("Restore defaults")
                    .on_hover_text("Asks first. Start with Windows, HID calibrations and linked devices are kept.")
                    .clicked()
                {
                    self.confirm_defaults = true;
                }
            });
        });
        if let Some((success, message)) = &self.messages[self.page as usize] {
            let palette = self.palette(ui);
            ui.label(egui::RichText::new(message).color(colour(if *success {
                palette.full
            } else {
                palette.low
            })));
        }
        ui.add_space(7.0);
    }

    pub(super) fn settings_page(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let spacing = ui.spacing_mut();
        spacing.item_spacing = Vec2::new(7.0, 5.0);
        spacing.interact_size.y = 21.0;
        spacing.button_padding = Vec2::new(8.0, 3.0);
        spacing.slider_width = 96.0;

        settings_panel(ui, |ui| {
            ui.label(heading("Appearance").size(SECTION_TITLE_SIZE));
            setting_row(ui, "Theme", "", |ui, label| {
                egui::ComboBox::from_id_salt("theme")
                    .width(110.0)
                    .selected_text(self.settings.visual_theme.label())
                    .show_ui(ui, |ui| {
                        for theme in VisualTheme::ALL {
                            ui.selectable_value(
                                &mut self.settings.visual_theme,
                                theme,
                                theme.label(),
                            );
                        }
                    })
                    .response
                    .labelled_by(label);
            });
            if matches!(
                self.settings.visual_theme,
                VisualTheme::Ion | VisualTheme::Glass
            ) {
                setting_row(ui, "Colour mode", "Light or dark.", |ui, label| {
                    egui::ComboBox::from_id_salt("theme-mode")
                        .width(110.0)
                        .selected_text(self.settings.theme.label())
                        .show_ui(ui, |ui| {
                            for theme in Theme::ALL {
                                ui.selectable_value(&mut self.settings.theme, theme, theme.label());
                            }
                        })
                        .response
                        .labelled_by(label);
                });
            }
            let mut transparency = self.settings.current_theme_transparency();
            setting_row(
                ui,
                "Transparency",
                "How much of the desktop shows through the window.",
                |ui, label| {
                    if ui
                        .add(egui::Slider::new(&mut transparency, 0..=85).suffix("%"))
                        .labelled_by(label)
                        .changed()
                    {
                        self.settings
                            .theme_transparency
                            .insert(self.settings.visual_theme, transparency);
                    }
                },
            );
            if transparency > 0
                && self.settings.visual_theme == VisualTheme::Glass
                && !self.glass_active
                && !self.motion.as_ref().is_some_and(WindowMotion::running)
            {
                ui.label(
                    egui::RichText::new("Live blur is unavailable on this Windows setup.")
                        .small()
                        .weak(),
                );
            }
            setting_row(
                ui,
                "Background",
                "An image behind the Devices page.",
                |ui, _| {
                    if ui
                        .button("Choose image…")
                        .on_hover_text("Choose a background image for Devices")
                        .clicked()
                    {
                        match background::choose(frame) {
                            Ok(Some(id)) => {
                                self.settings.devices_background = Some(id);
                                self.messages[self.page as usize] = None;
                                ui.ctx().request_repaint();
                            }
                            Ok(None) => {}
                            Err(error) => {
                                self.messages[self.page as usize] = Some((false, error.to_string()))
                            }
                        }
                    }
                    if self.settings.devices_background.is_some() && ui.button("Remove").clicked() {
                        self.settings.devices_background = None;
                        self.messages[self.page as usize] = None;
                        ui.ctx().request_repaint();
                    }
                },
            );
            if self.settings.devices_background.is_some() {
                setting_slider(
                    ui,
                    "Image opacity",
                    "How strongly the background image shows.",
                    egui::Slider::new(&mut self.settings.background_opacity, 0..=100).suffix("%"),
                );
                if let Some(texture) = &self.background_texture {
                    let (preview, painter) = ui.allocate_painter(
                        Vec2::new(ui.available_width(), 86.0),
                        egui::Sense::hover(),
                    );
                    let base = colour(self.palette(ui).background);
                    let rect = preview.rect;
                    painter.rect_filled(rect, 10, base);
                    let tint = self.background_tint();
                    paint_workspace(&painter, rect, tint, tint, Some(texture));
                }
                if ui.small_button("Open Devices").clicked() {
                    self.request_destination(
                        Destination::Page(Page::Overview),
                        ui.ctx(),
                        Instant::now(),
                    );
                }
            }
            ui.separator();
            ui.columns(2, |columns| {
                check(
                    &mut columns[0],
                    &mut self.settings.compact_device_cards,
                    "Compact cards",
                    "Less space on each device card.",
                );
                check(
                    &mut columns[0],
                    &mut self.settings.reduce_motion,
                    "Reduce motion",
                    "Turn off animations in GearDot.",
                );
                check(
                    &mut columns[1],
                    &mut self.settings.show_last_battery,
                    "Last reading",
                    "Keep showing the last reading while a device is not reporting.",
                );
            });
        });
        settings_panel(ui, |ui| {
            ui.label(heading("General").size(SECTION_TITLE_SIZE));
            if is_portable() {
                self.settings.start_with_windows = false;
            }
            ui.horizontal(|ui| {
                ui.add_enabled(
                    !is_portable(),
                    CheckControl::new(&mut self.settings.start_with_windows, "Start with Windows")
                        .hint("Open GearDot when you sign in to Windows."),
                )
                .on_disabled_hover_text("Available in the installed edition.");
            });
            setting_row(
                ui,
                "Refresh every",
                "How often GearDot reads battery levels.",
                |ui, label| {
                    ui.add(
                        egui::Slider::new(&mut self.settings.refresh_seconds, 15..=300)
                            .suffix(" s"),
                    )
                    .labelled_by(label);
                },
            );
            check(
                ui,
                &mut self.settings.battery_history,
                "Battery history",
                "Keeps up to 7 days of readings on this PC. Needed for the time left on cards and the history graph.",
            );
        });
        settings_group(ui, "Device profiles", |ui| {
            let snapshot = current_snapshot();
            let older_g435 = snapshot
                .connected_inputs(unix_now())
                .iter()
                .any(|device| device.usb_ids == Some(crate::driver_bridge::OLDER_G435));
            if older_g435 || self.settings.read_older_g435 {
                check(
                    ui,
                    &mut self.settings.read_older_g435,
                    "Read Logitech G435 battery",
                    "This G435 receiver can only be read by pausing the headset's sound and microphone for a second or two. GearDot does it at most every 15 minutes, and only while no sound is playing. If the headset stops responding, unplug the receiver and plug it back in.",
                );
            }
            let cards = self.device_cards(self.palette(ui), &snapshot, unix_now());
            if cards.is_empty() {
                ui.label("Connect a device to see its profile here.");
            }
            for card in cards {
                let identity = card.profile.id().to_owned();
                egui::CollapsingHeader::new(&card.name)
                    .id_salt(&identity)
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · {}",
                                card.kind.label(),
                                card.connection.label()
                            ))
                            .small()
                            .weak(),
                        );
                        // Devices are hidden from their card menu; this is the way back.
                        let shown = self.settings.profile_visible(&identity);
                        if !shown {
                            ui.weak("Hidden from Devices, the taskbar and the slider.");
                            if button_row(
                                ui,
                                [("Show device", "Show this device everywhere again.", true)],
                            )
                            .is_some()
                            {
                                self.settings.set_profile_visible(&identity, true);
                            }
                        }
                        let placement_id = self.settings.linked_profile(&identity).to_owned();
                        let mut placement = self.settings.placement(&placement_id);
                        let original_placement = placement;
                        let has_battery = card.level.is_some();
                        ui.add_enabled_ui(shown, |ui| {
                            let mut taskbar = placement.taskbar.unwrap_or(has_battery);
                            let mut edge = placement.edge.unwrap_or(has_battery);
                            if setting_check(ui, &mut taskbar, "Show on taskbar", "Include this device in the taskbar indicator.").changed() {
                                placement.taskbar = Some(taskbar);
                            }
                            if setting_check(ui, &mut edge, "Show in slider", "Include this device in the screen-edge slider.").changed() {
                                placement.edge = Some(edge);
                            }
                        });
                        use wireless_battery_monitor::preferences::{Accent, InputKind};
                        setting_combo(
                            ui,
                            "Icon",
                            "The picture shown for this device.",
                            placement
                                .icon
                                .map_or("Automatic", |kind| DeviceGlyph::for_input(kind).label()),
                            |ui| {
                                ui.selectable_value(&mut placement.icon, None, "Automatic");
                                for kind in [
                                    InputKind::Mouse,
                                    InputKind::Keyboard,
                                    InputKind::Headset,
                                    InputKind::Gamepad,
                                    InputKind::Other,
                                ] {
                                    ui.selectable_value(
                                        &mut placement.icon,
                                        Some(kind),
                                        DeviceGlyph::for_input(kind).label(),
                                    );
                                }
                            },
                        );
                        setting_combo(
                            ui,
                            "Colour",
                            "The colour of this device's icon.",
                            placement.icon_accent.map_or("Default", Accent::label),
                            |ui| {
                                ui.selectable_value(&mut placement.icon_accent, None, "Default");
                                for accent in Accent::ALL {
                                    ui.selectable_value(
                                        &mut placement.icon_accent,
                                        Some(accent),
                                        accent.label(),
                                    );
                                }
                            },
                        );
                        if placement != original_placement {
                            self.settings.set_placement(placement_id, placement);
                        }
                        match card.profile {
                            ProfileKey::BuiltIn(kind) => {
                                if kind == DeviceKind::Mouse {
                                    use wireless_battery_monitor::preferences::MadRVariant;
                                    let variant = &mut self.settings.mad_r_variant;
                                    setting_combo(
                                        ui,
                                        "Model",
                                        "Pick your MAD R model so the battery reading matches.",
                                        variant.label(),
                                        |ui| {
                                            for model in MadRVariant::ALL {
                                                ui.selectable_value(variant, model, model.label());
                                            }
                                        },
                                    );
                                }
                                let profile = &mut self.settings.profiles[kind.index()];
                                setting_check(
                                    ui,
                                    &mut profile.custom,
                                    "Custom alerts",
                                    "Use different alerts for this device.",
                                );
                                ui.add_enabled_ui(profile.custom, |ui| {
                                    setting_check(
                                        ui,
                                        &mut profile.low_notifications,
                                        "Low battery",
                                        "Alert when this device's battery is low.",
                                    );
                                    ui.add_enabled_ui(profile.low_notifications, |ui| {
                                        setting_slider(
                                            ui,
                                            "Threshold",
                                            "Alert at this level or below.",
                                            egui::Slider::new(&mut profile.low_threshold, 5..=50)
                                                .suffix("%"),
                                        )
                                    });
                                    if kind == DeviceKind::Mouse {
                                        setting_check(
                                            ui,
                                            &mut profile.full_notifications,
                                            "Fully charged",
                                            "Alert when this device finishes charging.",
                                        );
                                    }
                                });
                            }
                            ProfileKey::Detected(id) => {
                                let original = self
                                    .settings
                                    .detected_profiles
                                    .get(&id)
                                    .cloned()
                                    .unwrap_or_default();
                                let mut edited = original.clone();
                                let mut custom = edited.alerts.is_some();
                                if setting_check(
                                    ui,
                                    &mut custom,
                                    "Custom alerts",
                                    "Use different alerts for this device.",
                                )
                                .changed()
                                {
                                    edited.alerts =
                                        custom.then(|| self.settings.default_profile().into());
                                }
                                if let Some(alerts) = &mut edited.alerts {
                                    setting_check(
                                        ui,
                                        &mut alerts.low_notifications,
                                        "Low battery",
                                        "Alert when this device's battery is low.",
                                    );
                                    setting_slider(
                                        ui,
                                        "Threshold",
                                        "Alert at this level or below.",
                                        egui::Slider::new(&mut alerts.low_threshold, 5..=50)
                                            .suffix("%"),
                                    );
                                    setting_check(
                                        ui,
                                        &mut alerts.full_notifications,
                                        "Fully charged",
                                        "Alert when this device finishes charging. Needs a device that reports charging.",
                                    );
                                }
                                if edited != original {
                                    self.settings.detected_profiles.insert(id, edited);
                                }
                            }
                        }
                    });
            }
        });
        settings_group(ui, "Taskbar indicator", |ui| {
            setting_check(
                ui,
                &mut self.settings.taskbar_widget,
                "Show indicator",
                "Show battery levels on the Windows taskbar.",
            );
            // Layout, size and readings are per display in independent mode; the options
            // below that stay global (grouping, tray icon, animation) are always shown.
            let independent = self.settings.independent_displays;
            if independent {
                ui.weak("Set for each display under Display settings.");
            } else {
                setting_combo(
                    ui,
                    "Layout",
                    "How the readings are arranged on the taskbar.",
                    self.settings.taskbar_mode.label(),
                    |ui| {
                        for mode in wireless_battery_monitor::preferences::TaskbarMode::ALL {
                            ui.selectable_value(
                                &mut self.settings.taskbar_mode,
                                mode,
                                mode.label(),
                            );
                        }
                    },
                );
                setting_check(
                    ui,
                    &mut self.settings.connection_icons,
                    "Connection icons",
                    "Show how each device is connected: USB, Bluetooth or receiver.",
                );
                setting_check(
                    ui,
                    &mut self.settings.taskbar_background,
                    "Background",
                    "Draw a background behind the readings.",
                );
            }
            setting_check(
                ui,
                &mut self.settings.taskbar_group_by_type,
                "One icon per type",
                "Group devices of the same type into one icon. Hover it to see each device.",
            );
            let readings =
                taskbar::widget_readings(&self.settings, &current_snapshot(), unix_now());
            let selected_name =
                self.settings
                    .tray_device
                    .as_deref()
                    .map_or("Lowest battery", |id| {
                        readings
                            .iter()
                            .find(|reading| reading.id == id)
                            .map(|reading| reading.name.as_str())
                            .unwrap_or("Selected device unavailable")
                    });
            setting_combo(
                ui,
                "Tray icon",
                "Which device the GearDot icon next to the clock shows.",
                selected_name.to_owned(),
                |ui| {
                    ui.selectable_value(&mut self.settings.tray_device, None, "Lowest battery");
                    for reading in readings.iter().filter(|reading| !reading.unavailable) {
                        ui.selectable_value(
                            &mut self.settings.tray_device,
                            Some(reading.id.clone()),
                            &reading.name,
                        );
                    }
                },
            );
            if !independent {
                setting_slider(
                    ui,
                    "Size",
                    "",
                    egui::Slider::new(&mut self.settings.widget_scale, 80..=130).suffix("%"),
                );
                monitor_picker(
                    ui,
                    "Display",
                    "Which display's taskbar shows the indicator.",
                    &mut self.settings.monitor_slot,
                );
                setting_slider(
                    ui,
                    "Offset",
                    "Distance from the left end of the taskbar.",
                    egui::Slider::new(&mut self.settings.widget_offset, 0..=240).suffix(" px"),
                );
            }
            let reduce_motion = self.settings.reduce_motion;
            ui.add_enabled_ui(!reduce_motion, |ui| {
                setting_check(
                    ui,
                    &mut self.settings.animate_charging,
                    "Charging animation",
                    "Animate the battery while a device charges.",
                )
                .on_disabled_hover_text("Reduce motion is on under Appearance.");
            });
            if !independent {
                self.widget_preview(ui, &readings, false);
            }
        });
        settings_group(ui, "Screen-edge slider", |ui| {
            setting_check(
                ui,
                &mut self.settings.edge_widget,
                "Show slider",
                "A battery bar that slides in from the edge of the screen.",
            );
            let independent = self.settings.independent_displays;
            if independent {
                ui.weak("Placed per display under Display settings.");
            }
            let mut slider = self.settings.slider_appearance();
            ui.add_enabled_ui(self.settings.edge_widget, |ui| {
                setting_combo(
                    ui,
                    "Accent",
                    "The slider's highlight colour.",
                    self.settings.widget_accent.label(),
                    |ui| {
                        for accent in Accent::ALL {
                            ui.selectable_value(
                                &mut self.settings.widget_accent,
                                accent,
                                accent.label(),
                            );
                        }
                    },
                );
                if !independent {
                    monitor_picker(
                        ui,
                        "Display",
                        "Which display the slider appears on.",
                        &mut slider.monitor_slot,
                    );
                    setting_slider(
                        ui,
                        "Size",
                        "",
                        egui::Slider::new(&mut slider.scale, 80..=130).suffix("%"),
                    );
                    setting_side(ui, &mut self.settings.edge_side);
                    setting_slider(
                        ui,
                        "Position",
                        "Distance from the top of the screen.",
                        egui::Slider::new(&mut self.settings.edge_height_percent, 0..=100)
                            .suffix("%"),
                    );
                }
                let reduce_motion = self.settings.reduce_motion;
                ui.add_enabled_ui(!reduce_motion, |ui| {
                    setting_check(
                        ui,
                        &mut slider.animate,
                        "Charging animation",
                        "Animate the battery while a device charges.",
                    )
                    .on_disabled_hover_text("Reduce motion is on under Appearance.");
                });
                // The other timings were removed in 1.1.0; their defaults suit almost everyone.
                setting_slider(
                    ui,
                    "Hover delay",
                    "How long to point at the edge before the slider opens.",
                    egui::Slider::new(&mut self.settings.edge_timing.hover_ms, 0..=600)
                        .suffix(" ms"),
                );
            });
            self.settings.slider_appearance = Some(slider);
            let readings =
                taskbar::widget_readings(&self.settings, &current_snapshot(), unix_now());
            self.widget_preview(ui, &readings, true);
        });
        Self::display_settings_panel(ui, &mut self.settings);
        settings_group(ui, "Notifications", |ui| {
            setting_check(ui, &mut self.settings.battery_alerts_muted, "Mute all alerts", "Stops all alerts. For a short pause, right-click the GearDot icon and choose Mute alerts.");
            // Muting overrides every alert below, so they are greyed out while muted.
            ui.add_enabled_ui(!self.settings.battery_alerts_muted, |ui| {
                setting_check(
                    ui,
                    &mut self.settings.low_notifications,
                    "Low battery",
                    "Alert when a battery is low.",
                );
                ui.add_enabled_ui(self.settings.low_notifications, |ui| {
                    setting_slider(
                        ui,
                        "Threshold",
                        "Alert at this level or below.",
                        egui::Slider::new(&mut self.settings.low_threshold, 5..=50).suffix("%"),
                    )
                });
                setting_check(
                    ui,
                    &mut self.settings.full_notifications,
                    "Fully charged",
                    "Alert when a device finishes charging.",
                );
                setting_check(
                    ui,
                    &mut self.settings.controller_vibration,
                    "Controller vibration",
                    "Vibrate supported Xbox (XInput) controllers when their battery is low.",
                );
                setting_check(
                    ui,
                    &mut self.settings.connection_alerts,
                    "Reconnect alerts",
                    "Show the battery level when a device reconnects.",
                );
                setting_check(
                    ui,
                    &mut self.settings.notification_sound,
                    "Sound",
                    "Play a sound with alerts. Windows notification settings also apply.",
                );
            });
            let muted = self.original.battery_alerts_muted
                || TemporaryMute::load().active(unix_now(), &current_snapshot().monitor_session);
            let hint = if muted {
                "Alerts are muted. Unmute them to send a test."
            } else {
                "Send a sample alert."
            };
            if button_row(ui, [("Test notification", hint, !muted)]).is_some() {
                self.notifier
                    .get_or_insert_with(runtime::Notifier::new)
                    .show(
                        "GearDot",
                        "Test notification — your app is ready.",
                        true,
                        self.settings.notification_sound,
                    );
                let _ = Log::Ui.event("notification", "Test requested");
                self.messages[self.page as usize] = Some((
                    true,
                    "Test requested. Check Windows notification settings if it does not appear."
                        .into(),
                ));
            }
        });
        self.backup_section(ui, frame);
    }
}
