//! Shared controls, device glyphs and device cards for the details window.
use super::*;

pub(super) fn colour(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

pub(super) fn request_device_refresh() -> std::io::Result<()> {
    let dir = live_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("refresh.request"), b"")
}

pub(super) fn current_snapshot() -> LiveSnapshot {
    if runtime::monitor_running() {
        LiveSnapshot::load()
    } else {
        LiveSnapshot::default()
    }
}

pub(super) const PAGE_TITLE_SIZE: f32 = 24.0;
pub(super) const SECTION_TITLE_SIZE: f32 = 15.0;
pub(super) const BODY_SIZE: f32 = 13.0;
pub(super) const CAPTION_SIZE: f32 = 11.5;

pub(super) fn heading_family() -> egui::FontFamily {
    egui::FontFamily::Name("GearDot heading".into())
}

pub(super) fn install_typography(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let windows_fonts =
        std::env::var_os("SystemRoot").map(|root| std::path::PathBuf::from(root).join("Fonts"));
    for (name, file) in [
        ("GearDot regular", "segoeui.ttf"),
        ("GearDot semibold", "seguisb.ttf"),
    ] {
        if let Some(data) = windows_fonts
            .as_ref()
            .and_then(|dir| std::fs::read(dir.join(file)).ok())
        {
            fonts
                .font_data
                .insert(name.into(), egui::FontData::from_owned(data).into());
        }
    }
    let body = fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap();
    if fonts.font_data.contains_key("GearDot regular") {
        body.insert(0, "GearDot regular".into());
    }
    let mut headings = body.clone();
    if fonts.font_data.contains_key("GearDot semibold") {
        headings.insert(0, "GearDot semibold".into());
    }
    fonts.families.insert(heading_family(), headings);
    ctx.set_fonts(fonts);

    use egui::TextStyle;
    ctx.style_mut(|style| {
        style.text_styles.extend([
            (
                TextStyle::Heading,
                egui::FontId::new(PAGE_TITLE_SIZE, heading_family()),
            ),
            (TextStyle::Body, egui::FontId::proportional(BODY_SIZE)),
            (TextStyle::Button, egui::FontId::proportional(BODY_SIZE)),
            (TextStyle::Small, egui::FontId::proportional(CAPTION_SIZE)),
        ]);
    });
}

pub(super) fn heading(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .size(PAGE_TITLE_SIZE)
        .family(heading_family())
}

pub(super) fn page_heading(ui: &mut egui::Ui, title: &str) {
    ui.label(heading(title));
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 9.0);
}

pub(super) fn section_card(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let fill = ui.visuals().faint_bg_color;
    egui::Frame::new()
        .fill(fill)
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 26.0;
            ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);
            ui.label(heading(title).size(SECTION_TITLE_SIZE));
            contents(ui);
        });
}

pub(super) fn settings_panel(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(11, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            contents(ui);
        });
}

const INFO_SIZE: f32 = 14.0;

/// A small ⓘ beside a short label; pointing at it explains the setting.
pub(super) fn info_icon(ui: &mut egui::Ui, rect: Rect, id: egui::Id, hint: &str) {
    // Senses clicks so that a click on the ⓘ stays on it and never changes the setting
    // underneath; the explanation shows on hover.
    let response = ui
        .interact(rect, id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::Help);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, hint));
    let colour = if response.hovered() {
        ui.visuals().hyperlink_color
    } else {
        ui.visuals().weak_text_color()
    };
    let centre = rect.center();
    let painter = ui.painter();
    painter.circle_stroke(centre, 6.0, Stroke::new(1.2_f32, colour));
    painter.circle_filled(centre + Vec2::new(0.0, -2.6), 0.95, colour);
    painter.line_segment(
        [centre + Vec2::new(0.0, -0.6), centre + Vec2::new(0.0, 3.2)],
        Stroke::new(1.3_f32, colour),
    );
    response.on_hover_text(hint);
}

/// A label, an optional ⓘ with `hint`, and the control on the right.
pub(super) fn setting_row(
    ui: &mut egui::Ui,
    label: &str,
    hint: &str,
    control: impl FnOnce(&mut egui::Ui, egui::Id),
) -> egui::Response {
    let row = ui.horizontal(|ui| {
        let label = ui.label(label);
        if !hint.is_empty() {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(INFO_SIZE), egui::Sense::hover());
            info_icon(ui, rect, label.id.with("info"), hint);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            control(ui, label.id);
        });
        label
    });
    row.inner.union(row.response)
}

/// Buttons sharing one row in equal widths. Each is `(label, hover text, enabled)`;
/// returns the index of the button that was clicked.
pub(super) fn button_row<const N: usize>(
    ui: &mut egui::Ui,
    buttons: [(&str, &str, bool); N],
) -> Option<usize> {
    let mut clicked = None;
    ui.columns(N, |columns| {
        for (index, (column, (label, hint, enabled))) in columns.iter_mut().zip(buttons).enumerate()
        {
            let width = column.available_width();
            if column
                .add_enabled(
                    enabled,
                    egui::Button::new(label).min_size(Vec2::new(width, 28.0)),
                )
                .on_hover_text(hint)
                .on_disabled_hover_text(hint)
                .clicked()
            {
                clicked = Some(index);
            }
        }
    });
    clicked
}

pub(super) struct CheckControl<'a> {
    pub(super) value: &'a mut bool,
    pub(super) label: &'a str,
    pub(super) trailing: bool,
    /// Shown from a ⓘ after the label when not empty.
    pub(super) hint: &'a str,
}

impl<'a> CheckControl<'a> {
    pub(super) fn new(value: &'a mut bool, label: &'a str) -> Self {
        Self {
            value,
            label,
            trailing: false,
            hint: "",
        }
    }

    pub(super) fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }
}

impl egui::Widget for CheckControl<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let extra = 24.0;
        let info = if self.hint.is_empty() {
            0.0
        } else {
            INFO_SIZE + 6.0
        };
        let text = egui::WidgetText::from(self.label).into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            (ui.available_width() - extra - info).max(0.0),
            egui::TextStyle::Body,
        );
        let width = if self.trailing {
            ui.available_width()
        } else {
            text.size().x + extra + info
        };
        let height = (text.size().y + 2.0).max(ui.spacing().interact_size.y);
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
        if response.clicked() {
            *self.value = !*self.value;
            response.mark_changed();
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                ui.is_enabled(),
                *self.value,
                self.label,
            )
        });
        let style = ui.style().interact(&response);
        let accent = ui.visuals().hyperlink_color;
        let center = Pos2::new(
            if self.trailing {
                rect.right() - 8.0
            } else {
                rect.left() + 8.0
            },
            rect.center().y,
        );
        let box_rect = Rect::from_center_size(center, Vec2::splat(15.0));
        let outline = if response.has_focus() || response.hovered() {
            accent
        } else {
            style.bg_stroke.color
        };
        ui.painter().rect(
            box_rect,
            4,
            if *self.value {
                accent
            } else {
                style.weak_bg_fill
            },
            Stroke::new(1.0_f32, outline),
            egui::StrokeKind::Inside,
        );
        if *self.value {
            let luma = (u32::from(accent.r()) * 54
                + u32::from(accent.g()) * 183
                + u32::from(accent.b()) * 19)
                >> 8;
            let ink = if luma >= 145 {
                Color32::from_gray(16)
            } else {
                Color32::WHITE
            };
            let points = [
                center + Vec2::new(-3.7, 0.0),
                center + Vec2::new(-1.1, 2.7),
                center + Vec2::new(3.9, -2.7),
            ];
            ui.painter().add(egui::Shape::line(
                points.to_vec(),
                Stroke::new(1.9_f32, ink),
            ));
            for point in points {
                ui.painter().circle_filled(point, 0.95, ink);
            }
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                box_rect.expand(1.5),
                5,
                Stroke::new(1.0_f32, accent),
                egui::StrokeKind::Outside,
            );
        }
        let x = if self.trailing {
            rect.left()
        } else {
            rect.left() + extra
        };
        let y = rect.center().y - text.size().y * 0.5;
        let text_width = text.size().x;
        ui.painter()
            .galley(Pos2::new(x, y), text, style.text_color());
        if !self.hint.is_empty() {
            // Registered after the checkbox, so it is on top: pointing at it shows the
            // explanation, and clicking it does not toggle the checkbox.
            let icon = Rect::from_center_size(
                Pos2::new(x + text_width + 5.0 + INFO_SIZE * 0.5, rect.center().y),
                Vec2::splat(INFO_SIZE),
            );
            info_icon(ui, icon, response.id.with("info"), self.hint);
        }
        response
    }
}

pub(super) fn check(
    ui: &mut egui::Ui,
    value: &mut bool,
    label: &str,
    hint: &str,
) -> egui::Response {
    ui.add(CheckControl::new(value, label).hint(hint))
}

pub(super) fn setting_check(
    ui: &mut egui::Ui,
    value: &mut bool,
    label: &str,
    hint: &str,
) -> egui::Response {
    ui.add(CheckControl {
        value,
        label,
        trailing: true,
        hint,
    })
}

pub(super) fn setting_combo(
    ui: &mut egui::Ui,
    label: &str,
    hint: &str,
    selected: impl Into<egui::WidgetText>,
    options: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    // Scoped to the group, so short labels such as "Display" can repeat across groups.
    let id = ui.make_persistent_id(label);
    setting_row(ui, label, hint, |ui, text| {
        egui::ComboBox::from_id_salt(id)
            .width(110.0)
            .selected_text(selected)
            .show_ui(ui, options)
            .response
            .labelled_by(text);
    })
}

pub(super) fn setting_slider(
    ui: &mut egui::Ui,
    label: &str,
    hint: &str,
    slider: egui::Slider<'_>,
) -> egui::Response {
    setting_row(ui, label, hint, |ui, text| {
        ui.add(slider).labelled_by(text);
    })
}

pub(super) fn setting_side(ui: &mut egui::Ui, side: &mut EdgeSide) {
    setting_row(
        ui,
        "Screen edge",
        "Which side of the screen the slider opens from.",
        |ui, _| {
            ui.selectable_value(side, EdgeSide::Right, "Right");
            ui.selectable_value(side, EdgeSide::Left, "Left");
        },
    );
}

pub(super) fn settings_group(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    settings_panel(ui, |ui| {
        egui::CollapsingHeader::new(heading(title).size(SECTION_TITLE_SIZE))
            .id_salt(title)
            .show_unindented(ui, body);
    });
}

pub(super) fn action_button(ui: &mut egui::Ui, text: &str, primary: bool) -> egui::Response {
    ui.scope(|ui| {
        if primary {
            let inactive = &mut ui.visuals_mut().widgets.inactive;
            inactive.weak_bg_fill = inactive.bg_fill;
        }
        ui.add(egui::Button::new(text).min_size(Vec2::new(ui.available_width(), 34.0)))
    })
    .inner
}

pub(super) fn monitor_picker(ui: &mut egui::Ui, label: &str, hint: &str, slot: &mut u8) {
    let secondary = taskbar::secondary_count();
    let monitor_name = |index| match index {
        0 => "Primary display".to_owned(),
        index if index <= secondary => format!("Secondary display {index}"),
        index => format!("Secondary display {index} (unavailable)"),
    };
    setting_combo(ui, label, hint, monitor_name(*slot), |ui| {
        for index in 0..=secondary {
            ui.selectable_value(slot, index, monitor_name(index));
        }
    });
}

pub(super) fn themed_visuals(palette: &Palette, light: bool) -> egui::Visuals {
    let mut visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = colour(palette.background);
    visuals.window_fill = colour(palette.background);
    visuals.faint_bg_color = colour(palette.surface);
    visuals.extreme_bg_color = colour(palette.surface);
    visuals.hyperlink_color = colour(palette.accent);
    visuals.warn_fg_color = colour(palette.low);
    visuals.error_fg_color = colour(palette.low);
    visuals.selection.bg_fill = colour(palette.selection);
    visuals.selection.stroke = Stroke::new(1.0_f32, colour(palette.text));
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.bg_fill = colour(palette.surface);
        widget.weak_bg_fill = colour(palette.surface);
        widget.bg_stroke.color = colour(palette.border);
        widget.fg_stroke.color = colour(palette.text);
    }
    let inactive = &mut visuals.widgets.inactive;
    inactive.bg_fill = colour(palette.selection);
    inactive.weak_bg_fill = colour(palette.surface).lerp_to_gamma(colour(palette.selection), 0.38);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = 6.into();
        widget.bg_stroke.width = 1.0;
    }
    for widget in [
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.bg_fill = colour(palette.selection);
        widget.weak_bg_fill = colour(palette.selection);
        widget.bg_stroke.color = colour(palette.accent);
    }
    visuals
}

pub(super) fn device_glyph(
    painter: &egui::Painter,
    center: Pos2,
    kind: DeviceGlyph,
    colour: Color32,
    cutout: Color32,
) {
    let stroke = Stroke::new(2.2_f32, colour);
    let point = |x, y| center + Vec2::new(x, y);
    match kind {
        DeviceGlyph::Headset => {
            let points = (0..=24)
                .map(|i| {
                    let angle = std::f32::consts::PI * (1.0 + i as f32 / 24.0);
                    point(angle.cos() * 8.0, angle.sin() * 8.0)
                })
                .collect();
            painter.add(egui::Shape::line(points, stroke));
            for x in [-7.5, 7.5] {
                painter.rect_filled(
                    Rect::from_center_size(point(x, 3.0), Vec2::new(4.0, 8.0)),
                    1.5,
                    colour,
                );
            }
        }
        DeviceGlyph::Earbuds => {
            for x in [-5.25, 5.25] {
                painter.circle_filled(point(x, -4.5), 3.6, colour);
                painter.line_segment([point(x, -1.0), point(x, 6.5)], stroke);
                painter.circle_filled(point(x, 6.5), 1.0, colour);
            }
        }
        DeviceGlyph::Mouse => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::new(13.0, 19.0)),
                6.0,
                colour,
            );
            painter.line_segment(
                [point(0.0, -6.0), point(0.0, -1.0)],
                Stroke::new(2.0_f32, cutout),
            );
        }
        DeviceGlyph::Keyboard => {
            painter.rect_stroke(
                Rect::from_min_max(point(-11.0, -6.0), point(11.0, 6.0)),
                3,
                stroke,
                egui::StrokeKind::Inside,
            );
            for x in [-6.0, -2.0, 2.0, 6.0] {
                painter.circle_filled(point(x, -1.5), 0.9, colour);
            }
            painter.line_segment(
                [point(-4.0, 2.5), point(4.0, 2.5)],
                Stroke::new(1.2_f32, colour),
            );
        }
        DeviceGlyph::Gamepad => {
            let outline = [
                (-11.0, 5.0),
                (-10.0, -2.0),
                (-8.0, -6.0),
                (-5.0, -8.0),
                (5.0, -8.0),
                (8.0, -6.0),
                (10.0, -2.0),
                (11.0, 5.0),
                (9.0, 8.0),
                (6.0, 7.0),
                (2.0, 3.0),
                (-2.0, 3.0),
                (-6.0, 7.0),
                (-9.0, 8.0),
            ];
            painter.add(egui::Shape::closed_line(
                outline.into_iter().map(|(x, y)| point(x, y)).collect(),
                stroke,
            ));
            painter.line_segment(
                [point(-7.0, 0.0), point(-2.0, 0.0)],
                Stroke::new(1.5_f32, colour),
            );
            painter.line_segment(
                [point(-4.5, -2.5), point(-4.5, 2.5)],
                Stroke::new(1.5_f32, colour),
            );
            painter.circle_filled(point(4.0, -1.5), 1.25, colour);
            painter.circle_filled(point(7.0, 1.0), 1.25, colour);
        }
        _ => {
            painter.line_segment([point(0.0, -9.0), point(0.0, 9.0)], stroke);
            painter.add(egui::Shape::line(
                vec![point(-6.0, -6.0), point(6.0, 4.0), point(0.0, 9.0)],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![point(-6.0, 6.0), point(6.0, -4.0), point(0.0, -9.0)],
                stroke,
            ));
        }
    }
}

/// One noise mode. Only the symbol of the selected mode lights up, so the three tiles stay alike.
pub(super) fn noise_mode_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    mode: EarbudAction,
    label: &str,
    selected: bool,
) -> egui::Response {
    let size = Vec2::new(ui.available_width(), 66.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            response.enabled(),
            selected,
            label,
        )
    });

    let painter = ui.painter();
    let accent = colour(palette.accent);
    let text = colour(if response.hovered() || response.has_focus() {
        palette.text
    } else {
        palette.muted
    });
    let outline = colour(if response.has_focus() {
        palette.accent
    } else if response.hovered() {
        palette.muted
    } else {
        palette.border
    });
    painter.rect(
        rect,
        9,
        colour(palette.background),
        Stroke::new(1.0_f32, outline),
        egui::StrokeKind::Inside,
    );

    let center = Pos2::new(rect.center().x, rect.top() + 22.0);
    let (disc, glyph) = if selected {
        // A soft glow: each larger circle adds a little less light towards the edge.
        for step in 1..=8 {
            let radius = 12.5 + step as f32 * 0.8;
            painter.circle_filled(center, radius, accent.gamma_multiply(0.045));
        }
        (accent, colour(palette.background))
    } else {
        (colour(palette.surface), text)
    };
    painter.circle_filled(center, 12.5, disc);
    // One earbud inside a ring, as in the Huawei app: solid blocks sound, dotted lets it in.
    let ring = 7.6;
    painter.circle_filled(center + Vec2::new(0.9, -1.5), 2.5, glyph);
    painter.line_segment(
        [
            center + Vec2::new(-0.8, -1.5),
            center + Vec2::new(-0.8, 4.2),
        ],
        Stroke::new(1.8_f32, glyph),
    );
    let dots = |indices: std::ops::Range<u8>| {
        for dot in indices {
            let angle = f32::from(dot) * std::f32::consts::TAU / 14.0;
            painter.circle_filled(
                center + Vec2::new(angle.cos(), angle.sin()) * ring,
                0.8,
                glyph,
            );
        }
    };
    match mode {
        EarbudAction::Transparency => dots(0..14),
        // Half open, half closed: the earbuds choose between the two.
        EarbudAction::Adaptive => {
            dots(1..7);
            let arc = (0..=16)
                .map(|step| {
                    let angle = std::f32::consts::PI * (1.0 + step as f32 / 16.0);
                    center + Vec2::new(angle.cos(), angle.sin()) * ring
                })
                .collect();
            painter.line(arc, Stroke::new(1.4_f32, glyph));
        }
        _ => {
            painter.circle_stroke(center, ring, Stroke::new(1.4_f32, glyph));
        }
    }
    if mode == EarbudAction::Off {
        let diagonal = Vec2::splat(6.6);
        let gap = Vec2::new(0.9, -0.9);
        let line = [center - diagonal, center + diagonal];
        painter.line_segment(line.map(|end| end + gap), Stroke::new(1.6_f32, disc));
        painter.line_segment(line, Stroke::new(1.5_f32, glyph));
    }

    let label = painter.layout(
        label.to_owned(),
        egui::FontId::proportional(CAPTION_SIZE),
        text,
        (rect.width() - 8.0).max(1.0),
    );
    let label_center = Pos2::new(rect.center().x, rect.top() + 51.0);
    painter.galley(label_center - label.size() / 2.0, label, text);
    response
}

pub(super) fn earbud_component(
    ui: &mut egui::Ui,
    label: &str,
    reading: Option<wireless_battery_monitor::preferences::PartBattery>,
    palette: &Palette,
    low_threshold: u8,
) {
    let background = colour(palette.background);
    egui::Frame::new()
        .fill(background)
        .corner_radius(10)
        .inner_margin(7)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                let reading = reading.filter(|part| part.percent <= 100);
                let ink = reading.map_or(palette.muted, |part| {
                    palette.battery_colour(part.percent, low_threshold, part.charging, false)
                });
                let (glyph, painter) =
                    ui.allocate_painter(Vec2::new(44.0, 34.0), egui::Sense::hover());
                let center = glyph.rect.center();
                let outline = colour(if reading.is_some() {
                    palette.text
                } else {
                    palette.muted
                });
                let body = background.lerp_to_gamma(outline, 0.14);
                let stroke = Stroke::new(1.4_f32, outline);
                if label == "Case" {
                    let shell = Rect::from_center_size(center, Vec2::new(33.0, 24.0));
                    painter.rect_filled(shell, 7, body);
                    painter.rect_stroke(shell, 7, stroke, egui::StrokeKind::Inside);
                    painter.line_segment(
                        [
                            shell.left_top() + Vec2::new(1.0, 9.0),
                            shell.right_top() + Vec2::new(-1.0, 9.0),
                        ],
                        stroke,
                    );
                    painter.circle_filled(center + Vec2::new(0.0, 5.0), 1.6, colour(ink));
                } else {
                    let side = if label == "Left" { -1.0 } else { 1.0 };
                    let stem = Rect::from_center_size(
                        center + Vec2::new(side * 3.0, 5.0),
                        Vec2::new(7.0, 19.0),
                    );
                    let shell = Rect::from_center_size(
                        center + Vec2::new(side, -6.0),
                        Vec2::new(19.0, 13.0),
                    );
                    painter.rect_filled(stem, 3, body);
                    painter.rect_stroke(stem, 3, stroke, egui::StrokeKind::Inside);
                    painter.rect_filled(shell, 6, body);
                    painter.rect_stroke(shell, 6, stroke, egui::StrokeKind::Inside);
                    painter.circle_filled(center + Vec2::new(side * 6.0, -6.0), 1.5, outline);
                }
                ui.label(
                    egui::RichText::new(label)
                        .small()
                        .color(colour(palette.muted)),
                );
                if let Some(part) = reading {
                    let value = format!(
                        "{}{}%{}",
                        if part.estimated { "~" } else { "" },
                        part.percent,
                        if part.charging { " ⚡" } else { "" }
                    );
                    let response = ui.label(heading(&value).size(16.0).color(colour(ink)));
                    if part.charging {
                        response.on_hover_text("Charging");
                    } else if part.estimated {
                        response.on_hover_text("Approximate battery level");
                    }
                } else {
                    ui.label(
                        egui::RichText::new("No reading")
                            .size(CAPTION_SIZE)
                            .color(colour(palette.muted)),
                    )
                    .on_hover_text("No separate battery reading");
                }
            });
        });
}

pub(super) enum CardAction {
    SetPinned(bool),
    Rename,
    CopyReport,
    SendReport,
    Link,
    Unlink,
    History,
    Hide,
}

pub(super) fn paint_pencil(ui: &egui::Ui, response: &egui::Response) {
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Device actions")
    });
    let center = response.rect.center();
    let point = |x, y| center + Vec2::new(x, y);
    let stroke = Stroke::new(1.2_f32, ui.style().interact(response).fg_stroke.color);
    ui.painter().add(egui::Shape::closed_line(
        vec![
            point(-5.0, 5.0),
            point(-4.0, 1.5),
            point(2.0, -4.5),
            point(4.5, -2.0),
            point(-1.5, 4.0),
        ],
        stroke,
    ));
    ui.painter()
        .line_segment([point(0.7, -3.2), point(3.2, -0.7)], stroke);
}

pub(super) const DEVICE_PIN_SIZE: f32 = 26.0;

pub(super) fn device_pin_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    pinned: bool,
) -> egui::Response {
    let label = if pinned { "Unpin device" } else { "Pin device" };
    let response = ui.add_sized(
        Vec2::splat(DEVICE_PIN_SIZE),
        egui::Button::new("").selected(pinned).corner_radius(8),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, pinned, "Pin device")
    });
    let ink = colour(if pinned {
        palette.accent
    } else if response.hovered() || response.has_focus() {
        palette.text
    } else {
        palette.muted
    });
    let center = response.rect.center();
    let point = |across: f32, along: f32| {
        // Tilt the pin diagonally while keeping the tip centred in the button.
        center + Vec2::new(across - along, across + along) * std::f32::consts::FRAC_1_SQRT_2
    };
    let head = [
        point(-4.0, -6.5),
        point(4.0, -6.5),
        point(2.5, -4.5),
        point(2.5, -1.5),
        point(4.5, 1.0),
        point(4.5, 2.5),
        point(-4.5, 2.5),
        point(-4.5, 1.0),
        point(-2.5, -1.5),
        point(-2.5, -4.5),
    ];
    let painter = ui.painter();
    let stroke = Stroke::new(1.25_f32, ink);
    if pinned {
        // Fill the three convex parts while keeping a continuous outline.
        for part in [
            head[0..4].to_vec(),
            vec![head[3], head[8], head[9], head[2]],
            head[3..9].to_vec(),
        ] {
            painter.add(egui::Shape::convex_polygon(part, ink, Stroke::NONE));
        }
    }
    painter.add(egui::Shape::closed_line(head.to_vec(), stroke));
    painter.line_segment([point(0.0, 2.5), point(0.0, 7.0)], stroke);
    response.on_hover_text(label)
}

pub(super) fn device_drag_handle(ui: &mut egui::Ui, id: &str, palette: &Palette) {
    let (response, painter) = ui.allocate_painter(Vec2::new(20.0, 28.0), egui::Sense::drag());
    let active = response.hovered() || response.dragged();
    if active {
        painter.rect_filled(response.rect, 6, colour(palette.selection));
    }
    let center = response.rect.center();
    let ink = colour(if active { palette.text } else { palette.muted });
    for x in [-2.5, 2.5] {
        for y in [-5.0, 0.0, 5.0] {
            painter.circle_filled(center + Vec2::new(x, y), 1.25, ink);
        }
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Drag to reorder")
    });
    response
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text("Drag to reorder")
        .dnd_set_drag_payload(id.to_owned());
}

pub(super) struct CardOptions {
    pub(super) actions: bool,
    pub(super) linked: bool,
    pub(super) history_enabled: bool,
    pub(super) placement: wireless_battery_monitor::preferences::DevicePlacement,
    pub(super) compact: bool,
    pub(super) reorder: bool,
    /// "About 6 h left" or "Full in 40 min", shown after the connection.
    pub(super) forecast: Option<String>,
}

pub(super) fn draw_device_card(
    ui: &mut egui::Ui,
    card: &DeviceCard,
    palette: &Palette,
    options: CardOptions,
) -> Option<CardAction> {
    let CardOptions {
        actions,
        linked,
        history_enabled,
        placement,
        compact,
        reorder,
        forecast,
    } = options;
    let pinned = placement.pinned;
    let mut action = None;
    let fill = ui.visuals().widgets.noninteractive.bg_fill;
    egui::Frame::new()
        .fill(fill)
        .corner_radius(13)
        .inner_margin(if compact { 7 } else { 11 })
        .show(ui, |ui| {
            if compact {
                ui.spacing_mut().item_spacing.y = 2.0;
            }
            ui.horizontal(|ui| {
                if reorder {
                    device_drag_handle(ui, card.profile.id(), palette);
                }
                let (response, painter) =
                    ui.allocate_painter(Vec2::splat(29.0), egui::Sense::hover());
                let light = !ui.visuals().dark_mode;
                let glyph = placement.icon.map_or(card.kind, DeviceGlyph::for_input);
                let ink = placement.icon_accent.map_or_else(
                    || glyph.tint_for_device(&card.name, light),
                    |a| a.rgb(light),
                );
                device_glyph(&painter, response.rect.center(), glyph, colour(ink), fill);
                ui.vertical(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let name = egui::Label::new(
                            egui::RichText::new(&card.name)
                                .size(SECTION_TITLE_SIZE)
                                .family(heading_family()),
                        )
                        .truncate();
                        let level = card
                            .level
                            .map(|n| format!("{}{n}%", if card.approximate { "~" } else { "" }))
                            .or_else(|| card.coarse.map(str::to_owned));
                        let spacing = ui.spacing().item_spacing.x;
                        let level_width = if level.is_some() { 50.0 + spacing } else { 0.0 };
                        let name_width = (ui.available_width() - level_width).max(0.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(name_width, 22.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(name);
                            },
                        );
                        if let Some(level) = level {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(level)
                                            .color(card.colour)
                                            .family(heading_family()),
                                    )
                                    .on_hover_text(&card.status);
                                },
                            );
                        }
                    });
                    if let Some(level) = card.level {
                        let (bar, painter) = ui.allocate_painter(
                            Vec2::new(ui.available_width(), 4.0),
                            egui::Sense::hover(),
                        );
                        painter.rect_filled(bar.rect, 2, colour(palette.border));
                        if level > 0 {
                            let width = bar.rect.width() * f32::from(level.min(100)) / 100.0;
                            painter.rect_filled(
                                Rect::from_min_size(
                                    bar.rect.min,
                                    Vec2::new(width, bar.rect.height()),
                                ),
                                2,
                                card.colour,
                            );
                        }
                    }
                    if let Some(parts) = card.earbuds {
                        ui.label(egui::RichText::new(parts.summary()).small());
                    }
                    let subtitle = match &forecast {
                        Some(forecast) => format!(
                            "{} · {} · {forecast}",
                            card.kind.label(),
                            card.connection.label()
                        ),
                        None => format!("{} · {}", card.kind.label(), card.connection.label()),
                    };
                    ui.horizontal(|ui| {
                        let reserved = if actions {
                            DEVICE_PIN_SIZE + ui.spacing().item_spacing.x
                        } else {
                            0.0
                        };
                        let footer_width = (ui.available_width() - reserved).max(0.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(footer_width, if actions { DEVICE_PIN_SIZE } else { 0.0 }),
                            egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
                            |ui| {
                                ui.set_width(footer_width);
                                if actions {
                                    let menu = egui::menu::menu_custom_button(
                                        ui,
                                        egui::Button::new("").min_size(Vec2::splat(24.0)),
                                        |ui| {
                                            if ui.button("Rename").clicked() {
                                                action = Some(CardAction::Rename);
                                                ui.close_menu();
                                            }
                                            if ui
                                                .button("Copy report")
                                                .on_hover_text("Copy this device's diagnostic report.")
                                                .clicked()
                                            {
                                                action = Some(CardAction::CopyReport);
                                                ui.close_menu();
                                            }
                                            if ui
                                                .button("Send report…")
                                                .on_hover_text(
                                                    "Opens a filled-in report in your browser. Nothing is sent until you submit it.",
                                                )
                                                .clicked()
                                            {
                                                action = Some(CardAction::SendReport);
                                                ui.close_menu();
                                            }
                                            let link_action = if linked {
                                                ("Unlink connections", CardAction::Unlink)
                                            } else {
                                                ("Link another connection…", CardAction::Link)
                                            };
                                            if ui.button(link_action.0).clicked() {
                                                action = Some(link_action.1);
                                                ui.close_menu();
                                            }
                                            if history_enabled
                                                && ui.button("Battery history").clicked()
                                            {
                                                action = Some(CardAction::History);
                                                ui.close_menu();
                                            }
                                            if ui
                                                .button("Hide device")
                                                .on_hover_text(
                                                    "Hide it from Devices, the taskbar and the slider. Show it again from Settings → Device profiles.",
                                                )
                                                .clicked()
                                            {
                                                action = Some(CardAction::Hide);
                                                ui.close_menu();
                                            }
                                        },
                                    )
                                    .response
                                    .on_hover_text("Device actions");
                                    paint_pencil(ui, &menu);
                                }
                                ui.label(
                                    egui::RichText::new(subtitle)
                                        .size(BODY_SIZE)
                                        .color(colour(palette.muted)),
                                )
                                .on_hover_text(&card.status);
                                if let Some(age) = card.stale_age {
                                    ui.label(
                                        egui::RichText::new(age_label(age))
                                            .size(13.0)
                                            .strong()
                                            .color(card.colour),
                                    );
                                } else if let Some(note) = card.battery_note {
                                    ui.label(
                                        egui::RichText::new(note)
                                            .size(13.0)
                                            .strong()
                                            .color(card.colour),
                                    );
                                }
                            },
                        );
                        if actions && device_pin_button(ui, palette, pinned).clicked() {
                            action = Some(CardAction::SetPinned(!pinned));
                        }
                    });
                });
            });
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};

    fn card(name: &str, kind: DeviceGlyph, level: Option<u8>) -> DeviceCard {
        DeviceCard {
            profile: ProfileKey::Detected(format!("test:{name}")),
            noise_control: NoiseControl::Unavailable,
            name: name.into(),
            kind,
            level,
            coarse: None,
            connection: Connection::Dongle,
            status: String::new(),
            earbuds: None,
            battery_note: None,
            colour: Color32::WHITE,
            approximate: false,
            stale_age: None,
        }
    }

    fn options(forecast: Option<&str>, actions: bool) -> CardOptions {
        CardOptions {
            actions,
            linked: false,
            history_enabled: false,
            placement: Default::default(),
            compact: false,
            reorder: false,
            forecast: forecast.map(str::to_owned),
        }
    }

    /// The first frame installs GearDot's fonts, as the window does at start.
    fn render(card: DeviceCard, options: impl Fn() -> CardOptions + 'static) -> Harness<'static> {
        let mut fonts_ready = false;
        let mut harness = Harness::new_ui(move |ui| {
            if !fonts_ready {
                install_typography(ui.ctx());
                fonts_ready = true;
                return;
            }
            draw_device_card(ui, &card, Palette::for_theme(false), options());
        });
        harness.run();
        harness
    }

    #[test]
    fn the_selected_noise_mode_is_reported_and_another_can_be_clicked() {
        let modes = NoiseControl::for_model("Galaxy Buds3 Pro").modes();
        let clicked = std::rc::Rc::new(std::cell::Cell::new(None));
        let seen = clicked.clone();
        let mut harness = Harness::new_ui(move |ui| {
            for (mode, label) in modes {
                let mode = *mode;
                let selected = mode == EarbudAction::Transparency;
                let palette = Palette::for_theme(false);
                if noise_mode_button(ui, palette, mode, label, selected).clicked() {
                    seen.set(Some(mode));
                }
            }
        });
        harness.run();
        for (mode, label) in modes {
            let on = harness.get_by_label(label).toggled() == Some(egui::accesskit::Toggled::True);
            assert_eq!(on, *mode == EarbudAction::Transparency, "{label}");
        }
        harness.get_by_label("Off").click();
        harness.run();
        assert_eq!(clicked.get(), Some(EarbudAction::Off));
    }

    #[test]
    fn card_shows_name_level_and_connection() {
        let harness = render(card("VXE MAD R", DeviceGlyph::Mouse, Some(95)), || {
            options(None, false)
        });
        harness.get_by_label("VXE MAD R");
        harness.get_by_label("95%");
        harness.get_by_label("Mouse · Dongle");
    }

    #[test]
    fn card_adds_the_forecast_after_the_connection() {
        let harness = render(card("VXE MAD R", DeviceGlyph::Mouse, Some(54)), || {
            options(Some("About 6 h left"), false)
        });
        harness.get_by_label("Mouse · Dongle · About 6 h left");
    }

    #[test]
    fn approximate_levels_carry_a_tilde() {
        let mut estimated = card("Logitech G435", DeviceGlyph::Headset, Some(95));
        estimated.approximate = true;
        let harness = render(estimated, || options(None, false));
        harness.get_by_label("~95%");
    }

    #[test]
    fn card_without_a_battery_shows_no_level() {
        let harness = render(card("Akko Keyboard", DeviceGlyph::Keyboard, None), || {
            options(None, false)
        });
        harness.get_by_label("Akko Keyboard");
        assert!(harness.query_by_label_contains("%").is_none());
    }

    #[test]
    fn card_actions_are_named_for_screen_readers() {
        let harness = render(card("VXE MAD R", DeviceGlyph::Mouse, Some(95)), || {
            options(None, true)
        });
        harness.get_by_label("Device actions");
        harness.get_by_label("Pin device");
    }

    #[test]
    fn check_control_reports_its_label() {
        let mut value = false;
        let mut fonts_ready = false;
        let mut harness = Harness::new_ui(move |ui| {
            if !fonts_ready {
                install_typography(ui.ctx());
                fonts_ready = true;
                return;
            }
            setting_check(ui, &mut value, "Check for updates once a day", "");
        });
        harness.run();
        harness.get_by_label("Check for updates once a day");
    }
}
