//! Independent details and settings window; the monitor remains lightweight.
use crate::{
    background,
    earbud_actions::{Action as EarbudAction, NoiseControl},
    icon::DeviceGlyph,
    runtime,
    taskbar::{self, WidgetPreview, WidgetReading},
    window_motion::WindowMotion,
};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use std::time::{Duration, Instant};
use wireless_battery_monitor::{
    battery::{Connection, DeviceKind},
    diagnostics::Log,
    edge_motion::{detail_progress, EdgeMotion, EdgeTiming},
    palette::{Palette, Rgb, VisualTheme},
    preferences::{
        data_dir, device_order, is_portable, live_data_dir, new_monitor_session,
        request_diagnostic_scan, unix_now, Accent, EdgeSide, InputCharge, InputStatus,
        LiveSnapshot, Settings, TemporaryMute, Theme,
    },
};

const NAVIGATION_WIDTH: f32 = 88.0;
const NAVIGATION_PADDING: i8 = 8;
const WINDOW_SIZE: [f32; 2] = [470.0, 664.0];
const WINDOW_RADIUS: f32 = 16.0;
const WORKSPACE_RADIUS: f32 = 14.0;
const CORNER_STEPS: usize = 12;

pub fn show(open_settings: bool, demo: bool) -> Result<(), Box<dyn std::error::Error>> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(WINDOW_SIZE)
        .with_min_inner_size([422.0, 480.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_icon(egui::IconData {
            rgba: include_bytes!(concat!(env!("OUT_DIR"), "/app-icon.rgba")).to_vec(),
            width: 64,
            height: 64,
        })
        .with_always_on_top();
    let mut settings = Settings::load();
    if let Ok(enabled) = runtime::startup_enabled() {
        settings.start_with_windows = enabled;
    }
    if !open_settings && !demo {
        if let Some([x, y]) = crate::taskbar::overview_position(
            settings.monitor_slot,
            WINDOW_SIZE[0] as i32,
            WINDOW_SIZE[1] as i32,
        ) {
            viewport = viewport.with_position(Pos2::new(x, y));
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let app = details_card(settings, open_settings, demo);
    eframe::run_native(
        runtime::DETAILS_TITLE,
        options,
        Box::new(|creation| {
            install_typography(&creation.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|error| std::io::Error::other(error.to_string()).into())
}

fn details_card(settings: Settings, open_settings: bool, demo: bool) -> DetailsCard {
    DetailsCard {
        page: if open_settings {
            Page::Settings
        } else {
            Page::Overview
        },
        original: settings.clone(),
        settings,
        messages: Default::default(),
        checks_feedback: None,
        history_feedback: None,
        export_feedback: None,
        pending_scan: None,
        earbud_request: None,
        earbud_modes: Default::default(),
        hid_discovery: HidDiscovery::load(),
        next_widget_sync: Instant::now(),
        notifier: None,
        icon_texture: None,
        popup: !open_settings && !demo,
        demo,
        backdrop: None,
        glass_active: false,
        animations: runtime::animations_enabled(),
        system_usage: Default::default(),
        motion: None,
        background_id: None,
        background_texture: None,
        window_icons: runtime::WindowIcons::default(),
        widget_previews: Default::default(),
        edge_preview_motion: EdgeMotion::default(),
        edge_preview_started: None,
        edge_preview_device: None,
        pending_destination: None,
        rename_device: None,
        link_dialog: None,
        history_dialog: None,
    }
}

fn age_label(seconds: u64) -> String {
    if seconds < 60 {
        format!("Last read {seconds}s ago")
    } else if seconds < 3600 {
        format!("Last read {} min ago", seconds / 60)
    } else {
        format!("Last read {}h ago", seconds / 3600)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Page {
    Overview,
    Earbuds,
    QuickControls,
    Diagnostics,
    Backup,
    Settings,
    About,
}

enum Destination {
    Close,
    Page(Page),
}

type Feedback = Option<(bool, String)>;

struct DetailsCard {
    page: Page,
    pending_destination: Option<Destination>,
    rename_device: Option<(ProfileKey, String)>,
    link_dialog: Option<(String, Vec<(String, String, Connection)>)>,
    history_dialog: Option<(String, Vec<crate::history::Sample>)>,
    original: Settings,
    settings: Settings,
    messages: [Feedback; Page::About as usize + 1],
    checks_feedback: Feedback,
    history_feedback: Feedback,
    export_feedback: Feedback,
    pending_scan: Option<(String, Instant)>,
    earbud_request: Option<(
        String,
        EarbudAction,
        std::sync::mpsc::Receiver<std::io::Result<Option<EarbudAction>>>,
    )>,
    earbud_modes: std::collections::BTreeMap<String, EarbudAction>,
    hid_discovery: HidDiscovery,
    next_widget_sync: Instant,
    notifier: Option<runtime::Notifier>,
    icon_texture: Option<egui::TextureHandle>,
    popup: bool,
    demo: bool,
    backdrop: Option<(bool, bool, u8)>,
    glass_active: bool,
    animations: bool,
    system_usage: crate::system_usage::Sampler,
    motion: Option<WindowMotion>,
    background_id: Option<String>,
    background_texture: Option<egui::TextureHandle>,
    window_icons: runtime::WindowIcons,
    widget_previews: [WidgetPreview; 2],
    edge_preview_motion: EdgeMotion,
    edge_preview_started: Option<Instant>,
    edge_preview_device: Option<(usize, Instant)>,
}

use wireless_battery_monitor::hid_calibration::{self, Calibration, Candidate, InitialCapture};

type HidCandidates = std::io::Result<Vec<Candidate>>;

#[derive(Default)]
struct HidDiscovery {
    device: Option<String>,
    reference: u8,
    first: Option<(u8, Vec<Candidate>)>,
    pending: Option<std::sync::mpsc::Receiver<HidCandidates>>,
    feedback: Option<String>,
}

impl HidDiscovery {
    fn load() -> Self {
        if let Some(initial) = InitialCapture::load() {
            return Self {
                device: Some(initial.device),
                reference: initial.reference,
                first: Some((initial.reference, initial.candidates)),
                ..Self::default()
            };
        }
        Self::default()
    }

    fn clear_capture(&mut self) {
        self.first = None;
        if let Err(error) = InitialCapture::save(None) {
            self.feedback = Some(format!("Could not clear the saved capture · {error}"));
        }
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        devices: &[wireless_battery_monitor::preferences::InputPeripheral],
        rules: &std::collections::BTreeMap<String, Calibration>,
    ) -> Option<(String, Option<Calibration>)> {
        use wireless_battery_monitor::preferences::InputStatus;
        let choices: Vec<_> = devices
            .iter()
            .filter(|d| {
                d.id.starts_with("hid-")
                    && d.status != InputStatus::WiredOnly
                    && (d.battery.is_none() || rules.contains_key(&d.id))
                    && d.usb_ids.is_some_and(|ids| {
                        devices
                            .iter()
                            .filter(|d| d.usb_ids == Some(ids))
                            .take(2)
                            .count()
                            == 1
                    })
            })
            .collect();
        let mut change = None;
        if let Some(pending) = &self.pending {
            use std::sync::mpsc::TryRecvError;
            let result = match pending.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err(std::io::Error::other("Capture stopped early.")))
                }
            };
            if let Some(result) = result {
                self.pending = None;
                self.feedback = Some(match result {
                    Ok(rows) if rows.iter().any(|row| row.value == self.reference) => {
                        if let Some((before, first)) = &self.first {
                            let field =
                                hid_calibration::confirm((*before, first), (self.reference, &rows));
                            let selected =
                                choices.iter().find(|d| Some(&d.id) == self.device.as_ref());
                            if let Some((field, device)) = field.zip(selected) {
                                if let Some(ids) = device.usb_ids {
                                    change =
                                        Some((device.id.clone(), Some(Calibration { ids, field })));
                                }
                                "Battery field verified.".into()
                            } else {
                                "No unique field matched both readings. Try a different reference level.".into()
                            }
                        } else {
                            let rows: Vec<_> = rows
                                .into_iter()
                                .filter(|r| r.value == self.reference)
                                .collect();
                            self.first = Some((self.reference, rows.clone()));
                            let initial = InitialCapture {
                                device: self.device.clone().unwrap_or_default(),
                                reference: self.reference,
                                candidates: rows,
                            };
                            match InitialCapture::save(Some(&initial)) {
                                Ok(()) => "First reading saved. Capture again after the battery changes by at least 5 percentage points.".into(),
                                Err(error) => format!("First reading captured. Keep this window open. Could not save the capture · {error}"),
                            }
                        }
                    }
                    Ok(_) => "No repeating input field matched that percentage.".into(),
                    Err(error) => format!("Capture failed · {error}"),
                });
            }
        }
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            let selected = choices.iter().find(|d| Some(&d.id) == self.device.as_ref());
            egui::ComboBox::from_id_salt("hid-calibration-device")
                .selected_text(selected.map_or("Choose a detected device", |d| d.name.as_str()))
                .show_ui(ui, |ui| {
                    for d in &choices {
                        if ui
                            .selectable_value(&mut self.device, Some(d.id.clone()), &d.name)
                            .changed()
                        {
                            self.feedback = None;
                            self.clear_capture();
                            self.reference = 0;
                        }
                    }
                });
            if let Some(device) = choices.iter().find(|d| Some(&d.id) == self.device.as_ref()) {
                if rules.contains_key(&device.id) {
                    if ui.button("Remove calibration").clicked() {
                        change = Some((device.id.clone(), None));
                    }
                    return;
                }
                if rules.len() >= 4 {
                    ui.weak("Remove an existing calibration to add another.");
                    return;
                }
                ui.weak("Enter the battery percentage shown by the device or its official app.");
                ui.add(
                    egui::DragValue::new(&mut self.reference)
                        .range(0..=100)
                        .suffix("%"),
                );
                let ready = self
                    .first
                    .as_ref()
                    .is_none_or(|(before, _)| before.abs_diff(self.reference) >= 5);
                let label = if self.first.is_some() {
                    "Capture second reading"
                } else {
                    "Capture first reading"
                };
                if ui.add_enabled(ready, egui::Button::new(label)).clicked() {
                    if let Some(ids) = device.usb_ids {
                        let (send, receive) = std::sync::mpsc::channel();
                        match std::thread::Builder::new()
                            .name("hid-calibration".into())
                            .spawn(move || {
                                let _ = send.send(crate::hid_discovery::read(ids));
                            }) {
                            Ok(_) => {
                                self.feedback = None;
                                self.pending = Some(receive);
                            }
                            Err(error) => self.feedback = Some(error.to_string()),
                        }
                    }
                }
                if self.first.is_some() && ui.button("Start over").clicked() {
                    self.feedback = None;
                    self.clear_capture();
                }
            } else if choices.is_empty() {
                ui.weak("Connect a HID device with no available battery reading.");
            }
        });
        if self.pending.is_some() {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(125));
        }
        if let Some(message) = &self.feedback {
            ui.label(message);
        }
        change
    }
}

#[derive(Clone, PartialEq, Eq)]
enum ProfileKey {
    BuiltIn(DeviceKind),
    Detected(String),
}

impl ProfileKey {
    fn id(&self) -> &str {
        match self {
            Self::BuiltIn(kind) => kind.profile_id(),
            Self::Detected(id) => id,
        }
    }
}

struct DeviceCard {
    profile: ProfileKey,
    noise_control: NoiseControl,
    name: String,
    kind: DeviceGlyph,
    level: Option<u8>,
    coarse: Option<&'static str>,
    connection: Connection,
    status: String,
    earbuds: Option<wireless_battery_monitor::preferences::EarbudBatteries>,
    battery_note: Option<&'static str>,
    colour: Color32,
    approximate: bool,
    stale_age: Option<u64>,
}

fn colour(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

fn request_device_refresh() -> std::io::Result<()> {
    let dir = live_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("refresh.request"), b"")
}

fn current_snapshot() -> LiveSnapshot {
    if runtime::monitor_running() {
        LiveSnapshot::load()
    } else {
        LiveSnapshot::default()
    }
}

const PAGE_TITLE_SIZE: f32 = 24.0;
const SECTION_TITLE_SIZE: f32 = 15.0;
const BODY_SIZE: f32 = 13.0;
const CAPTION_SIZE: f32 = 11.5;

fn heading_family() -> egui::FontFamily {
    egui::FontFamily::Name("GearDot heading".into())
}

fn install_typography(ctx: &egui::Context) {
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

fn heading(text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .size(PAGE_TITLE_SIZE)
        .family(heading_family())
}

fn page_heading(ui: &mut egui::Ui, title: &str) {
    ui.label(heading(title));
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 9.0);
}

fn section_card(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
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

fn settings_panel(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(11, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            contents(ui);
        });
}

fn setting_row(ui: &mut egui::Ui, label: &str, control: impl FnOnce(&mut egui::Ui, egui::Id)) {
    ui.horizontal(|ui| {
        let label = ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            control(ui, label.id);
        });
    });
}

struct CheckControl<'a> {
    value: &'a mut bool,
    label: &'a str,
    trailing: bool,
}

impl<'a> CheckControl<'a> {
    fn new(value: &'a mut bool, label: &'a str) -> Self {
        Self {
            value,
            label,
            trailing: false,
        }
    }
}

impl egui::Widget for CheckControl<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let extra = 24.0;
        let text = egui::WidgetText::from(self.label).into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            (ui.available_width() - extra).max(0.0),
            egui::TextStyle::Body,
        );
        let width = if self.trailing {
            ui.available_width()
        } else {
            text.size().x + extra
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
        ui.painter()
            .galley(Pos2::new(x, y), text, style.text_color());
        response
    }
}

fn check(ui: &mut egui::Ui, value: &mut bool, label: &str) -> egui::Response {
    ui.add(CheckControl::new(value, label))
}

fn setting_check(ui: &mut egui::Ui, value: &mut bool, label: &str) -> egui::Response {
    ui.add(CheckControl {
        value,
        label,
        trailing: true,
    })
}

fn setting_combo(
    ui: &mut egui::Ui,
    label: &str,
    selected: impl Into<egui::WidgetText>,
    options: impl FnOnce(&mut egui::Ui),
) {
    setting_row(ui, label, |ui, text| {
        egui::ComboBox::from_id_salt(label)
            .width(110.0)
            .selected_text(selected)
            .show_ui(ui, options)
            .response
            .labelled_by(text);
    });
}

fn setting_slider(ui: &mut egui::Ui, label: &str, slider: egui::Slider<'_>) {
    setting_row(ui, label, |ui, text| {
        ui.add(slider).labelled_by(text);
    });
}

fn setting_side(ui: &mut egui::Ui, side: &mut EdgeSide) {
    setting_row(ui, "Screen edge", |ui, _| {
        ui.selectable_value(side, EdgeSide::Right, "Right");
        ui.selectable_value(side, EdgeSide::Left, "Left");
    });
}

fn settings_group(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    settings_panel(ui, |ui| {
        egui::CollapsingHeader::new(heading(title).size(SECTION_TITLE_SIZE))
            .id_salt(title)
            .show_unindented(ui, body);
    });
}

fn action_button(ui: &mut egui::Ui, text: &str, primary: bool) -> egui::Response {
    ui.scope(|ui| {
        if primary {
            let inactive = &mut ui.visuals_mut().widgets.inactive;
            inactive.weak_bg_fill = inactive.bg_fill;
        }
        ui.add(egui::Button::new(text).min_size(Vec2::new(ui.available_width(), 34.0)))
    })
    .inner
}

fn monitor_picker(ui: &mut egui::Ui, label: &str, slot: &mut u8) {
    let secondary = taskbar::secondary_count();
    let monitor_name = |index| match index {
        0 => "Primary display".to_owned(),
        index if index <= secondary => format!("Secondary display {index}"),
        index => format!("Secondary display {index} (unavailable)"),
    };
    setting_combo(ui, label, monitor_name(*slot), |ui| {
        for index in 0..=secondary {
            ui.selectable_value(slot, index, monitor_name(index));
        }
    });
}

fn themed_visuals(palette: &Palette, light: bool) -> egui::Visuals {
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

fn device_glyph(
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

fn noise_mode_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    mode: EarbudAction,
    label: &str,
    selected: bool,
) -> egui::Response {
    let response = ui.add_sized(
        Vec2::new(ui.available_width(), 64.0),
        egui::Button::new("").frame(false).selected(selected),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            response.enabled(),
            selected,
            label,
        )
    });

    let rect = response.rect;
    let painter = ui.painter();
    let accent = colour(palette.accent);
    let emphasis = selected || response.hovered() || response.has_focus();
    let surface = colour(if emphasis {
        palette.selection
    } else {
        palette.background
    });
    let text = colour(if emphasis {
        palette.text
    } else {
        palette.muted
    });
    painter.rect_filled(rect, 9, surface);
    painter.rect_stroke(
        rect,
        9,
        Stroke::new(
            if selected { 1.5_f32 } else { 1.0_f32 },
            if selected || response.has_focus() {
                accent
            } else {
                colour(palette.border)
            },
        ),
        egui::StrokeKind::Inside,
    );

    let center = Pos2::new(rect.center().x, rect.top() + 19.0);
    painter.circle_filled(
        center,
        11.0,
        if selected {
            accent
        } else {
            colour(palette.surface)
        },
    );
    let glyph = if selected {
        colour(palette.background)
    } else {
        text
    };
    let stroke = Stroke::new(1.4_f32, glyph);
    match mode {
        EarbudAction::Off => {
            painter.circle_stroke(center, 5.4, stroke);
            let diagonal = Vec2::splat(3.8);
            painter.line_segment([center - diagonal, center + diagonal], stroke);
        }
        EarbudAction::Transparency => {
            painter.circle_filled(center, 1.7, glyph);
            for spoke in 0..8 {
                let angle = spoke as f32 * std::f32::consts::TAU / 8.0;
                let direction = Vec2::new(angle.cos(), angle.sin());
                painter.line_segment([center + direction * 4.4, center + direction * 6.2], stroke);
            }
        }
        EarbudAction::NoiseCancelling => {
            painter.circle_stroke(center, 6.0, stroke);
            painter.circle_stroke(center, 3.0, stroke);
        }
        _ => {}
    }

    let style = if selected {
        heading_family()
    } else {
        egui::FontFamily::Proportional
    };
    let label = painter.layout(
        label.to_owned(),
        egui::FontId::new(CAPTION_SIZE, style),
        text,
        (rect.width() - 8.0).max(1.0),
    );
    let label_center = Pos2::new(rect.center().x, rect.top() + 46.0);
    painter.galley(label_center - label.size() / 2.0, label, text);
    response
}

fn earbud_component(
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

enum CardAction {
    SetPinned(bool),
    Rename,
    CopyReport,
    Link,
    Unlink,
    History,
}

fn paint_pencil(ui: &egui::Ui, response: &egui::Response) {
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

const DEVICE_PIN_SIZE: f32 = 26.0;

fn device_pin_button(ui: &mut egui::Ui, palette: &Palette, pinned: bool) -> egui::Response {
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

fn device_drag_handle(ui: &mut egui::Ui, id: &str, palette: &Palette) {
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

struct CardOptions {
    actions: bool,
    linked: bool,
    history_enabled: bool,
    placement: wireless_battery_monitor::preferences::DevicePlacement,
    compact: bool,
    reorder: bool,
}

fn draw_device_card(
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
                    let subtitle = format!("{} · {}", card.kind.label(), card.connection.label());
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
                                            if ui.button("Rename device").clicked() {
                                                action = Some(CardAction::Rename);
                                                ui.close_menu();
                                            }
                                            if ui.button("Copy device report").clicked() {
                                                action = Some(CardAction::CopyReport);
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

impl DetailsCard {
    fn request_destination(&mut self, destination: Destination, ctx: &egui::Context, now: Instant) {
        if self.pending_destination.is_some() {
            return;
        }
        if matches!(destination, Destination::Page(page) if page == self.page) {
            return;
        }
        if self.settings != self.original {
            self.pending_destination = Some(destination);
            ctx.request_repaint();
        } else {
            self.apply_destination(destination, ctx, now);
        }
    }

    fn apply_destination(&mut self, destination: Destination, ctx: &egui::Context, now: Instant) {
        match destination {
            Destination::Close if self.animations && !self.original.reduce_motion => {
                self.motion.get_or_insert(WindowMotion::Still).close(now);
                ctx.request_repaint();
            }
            Destination::Close => {
                self.motion = Some(WindowMotion::Closed);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Destination::Page(page) => self.page = page,
        }
    }

    fn confirm_settings_changes(&mut self, ctx: &egui::Context, now: Instant) {
        if self.pending_destination.is_none() {
            return;
        }
        let modal = egui::Modal::new(egui::Id::new("unsaved-settings")).show(ctx, |ui| {
            ui.heading("Unsaved settings");
            ui.label("Save your settings before leaving?");
            if let Some((false, message)) = &self.messages[self.page as usize] {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Save changes").clicked() {
                    self.save_settings();
                    if self.settings == self.original {
                        if let Some(destination) = self.pending_destination.take() {
                            self.apply_destination(destination, ctx, now);
                        }
                    }
                }
                if ui.button("Discard changes").clicked() {
                    self.settings = self.original.clone();
                    self.messages[self.page as usize] = None;
                    if let Some(destination) = self.pending_destination.take() {
                        self.apply_destination(destination, ctx, now);
                    }
                }
                if ui.button("Keep editing").clicked() {
                    self.pending_destination = None;
                }
            });
        });
        if modal.should_close() {
            self.pending_destination = None;
        }
    }

    fn background_tint(&self) -> Color32 {
        Color32::WHITE.gamma_multiply(f32::from(self.settings.background_opacity) / 100.0)
    }

    fn palette(&self, ui: &egui::Ui) -> &'static Palette {
        self.settings.visual_theme.palette(!ui.visuals().dark_mode)
    }
    fn device_cards(
        &self,
        palette: &Palette,
        snapshot: &LiveSnapshot,
        now: u64,
    ) -> Vec<DeviceCard> {
        let mut cards = Vec::new();
        for (index, kind) in DeviceKind::ALL.into_iter().enumerate() {
            let mut reading = snapshot.reading(kind, now);
            if self.demo {
                reading = wireless_battery_monitor::preferences::LiveReading {
                    level: Some([18, 64][index]),
                    checked_at: now,
                    connection: [Connection::Dongle, Connection::Wired][index],
                    charging: (index == 1).then_some(true),
                    ..Default::default()
                };
            }
            let Some(level) = reading.level.filter(|_| reading.online()) else {
                continue;
            };
            let low_threshold = self
                .original
                .battery_profile_for(kind.profile_id())
                .low_threshold;
            let is_low = reading.charging != Some(true) && level <= low_threshold;
            let status = if is_low {
                "Low battery"
            } else {
                reading.state_label()
            }
            .into();
            let battery_note = if reading.confirmed_full() {
                Some("Full")
            } else if reading.charging == Some(true) {
                Some("Charging")
            } else if is_low {
                Some("Low battery")
            } else {
                None
            };
            cards.push(DeviceCard {
                earbuds: None,
                profile: ProfileKey::BuiltIn(kind),
                noise_control: NoiseControl::Unavailable,
                name: kind.name().into(),
                kind: if kind == DeviceKind::Headset {
                    DeviceGlyph::Headset
                } else {
                    DeviceGlyph::Mouse
                },
                level: Some(level),
                coarse: None,
                connection: reading.connection,
                status,
                battery_note,
                colour: colour(palette.battery_colour(
                    level,
                    low_threshold,
                    reading.charging == Some(true),
                    reading.confirmed_full(),
                )),
                approximate: reading.estimated,
                stale_age: None,
            });
        }
        for reading in snapshot.connected_bluetooth(now) {
            let id = snapshot.bluetooth_profile_id(reading, now, &self.original);
            let kind = DeviceGlyph::for_bluetooth(&reading.name, reading.kind);
            let threshold = self.original.battery_profile_for(&id).low_threshold;
            let battery_note = reading
                .percent
                .is_some_and(|percent| percent <= threshold)
                .then_some("Low battery");
            let battery_colour = reading.percent.map_or(palette.muted, |level| {
                palette.battery_level(level, threshold)
            });
            let status = if reading.percent.is_some() {
                "Bluetooth · Connected"
            } else {
                "Bluetooth · Battery unavailable"
            };
            cards.push(DeviceCard {
                earbuds: None,
                profile: ProfileKey::Detected(id.into_owned()),
                noise_control: NoiseControl::for_model(&reading.name),
                name: reading.name.clone(),
                kind,
                level: reading.percent,
                coarse: None,
                connection: Connection::Bluetooth,
                status: status.into(),
                battery_note,
                colour: colour(battery_colour),
                approximate: false,
                stale_age: None,
            });
        }
        if self.demo {
            cards.push(DeviceCard {
                earbuds: Some(wireless_battery_monitor::preferences::EarbudBatteries {
                    left: wireless_battery_monitor::preferences::PartBattery::from_report(
                        76, false,
                    ),
                    right: wireless_battery_monitor::preferences::PartBattery::from_report(
                        84, true,
                    ),
                    case: wireless_battery_monitor::preferences::PartBattery::from_report(
                        52, false,
                    ),
                }),
                profile: ProfileKey::Detected("demo-earbuds".into()),
                noise_control: NoiseControl::Unavailable,
                name: "Bluetooth earbuds (sample)".into(),
                kind: DeviceGlyph::Earbuds,
                level: Some(76),
                coarse: None,
                connection: Connection::Bluetooth,
                status: "Bluetooth · Sample reading".into(),
                battery_note: None,
                colour: colour(palette.battery_level(76, self.original.low_threshold)),
                approximate: false,
                stale_age: None,
            });
        }
        for input in snapshot.preferred_inputs(now) {
            let id = snapshot.input_profile_id(input, now, &self.original);
            let threshold = self.original.battery_profile_for(&id).low_threshold;
            let kind = if input.earbuds.is_some() {
                DeviceGlyph::Earbuds
            } else {
                DeviceGlyph::for_detected(&input.name, input.kind, input.connection())
            };
            let connection = input.connection();
            let coarse = input.status.level_label();
            let display_battery = input
                .battery
                .filter(|b| !b.stale || self.original.show_last_battery);
            let mut status = if coarse.is_some() {
                "Battery level".to_owned()
            } else {
                match input.status {
                    InputStatus::Wired | InputStatus::WiredOnly => "Wired".into(),
                    InputStatus::Receiver => "Peripheral status unavailable".into(),
                    InputStatus::Asleep => "Device asleep".into(),
                    _ => "Battery unavailable".into(),
                }
            };
            let mut ink = match coarse {
                Some("Empty" | "Low") => palette.low,
                Some("Medium") => palette.battery_level(60, threshold),
                Some("Full") => palette.full,
                _ => palette.muted,
            };
            let mut note = None;
            let mut stale_age = None;
            if let Some(battery) = display_battery {
                if battery.stale {
                    note = Some("Last reading");
                    stale_age = Some(now.saturating_sub(battery.checked_at));
                } else {
                    ink = palette.battery_colour(
                        battery.percent,
                        threshold,
                        battery.charge == InputCharge::Charging,
                        battery.charge == InputCharge::Full,
                    );
                    note = match battery.charge {
                        InputCharge::Full => Some("Full"),
                        InputCharge::Charging => Some("Charging"),
                        InputCharge::Discharging if battery.percent <= threshold => {
                            Some("Low battery")
                        }
                        InputCharge::Unknown | InputCharge::Discharging => None,
                    };
                }
                status = if input.status == InputStatus::Asleep {
                    "Device asleep".into()
                } else if battery.stale {
                    "Battery reading out of date".into()
                } else if battery.estimated {
                    "Estimated from device battery level".into()
                } else {
                    "Device-reported".into()
                };
            }
            cards.push(DeviceCard {
                earbuds: input.earbuds,
                profile: ProfileKey::Detected(id.into_owned()),
                noise_control: if connection == Connection::Bluetooth {
                    NoiseControl::for_model(&input.name)
                } else {
                    NoiseControl::Unavailable
                },
                name: input.name.clone(),
                kind,
                level: display_battery.map(|reading| reading.percent),
                coarse,
                connection,
                status,
                battery_note: note,
                colour: colour(ink),
                approximate: display_battery.is_some_and(|reading| reading.estimated),
                stale_age,
            });
        }
        cards.sort_by_key(|card| (card.connection, card.level.unwrap_or(u8::MAX)));
        cards
    }

    fn overview_heading(&self, ui: &mut egui::Ui, title: egui::RichText, palette: &Palette) {
        let title = title.color(colour(palette.text));
        if (self.background_texture.is_some() && self.settings.background_opacity > 0)
            || self.settings.current_theme_transparency() > 0
        {
            egui::Frame::new()
                .fill(colour(palette.surface))
                .corner_radius(7)
                .inner_margin(egui::Margin::symmetric(7, 3))
                .show(ui, |ui| ui.label(title));
        } else {
            ui.label(title);
        }
    }

    fn visible_cards(
        &self,
        palette: &Palette,
        snapshot: &LiveSnapshot,
        now: u64,
    ) -> Vec<DeviceCard> {
        let mut cards = self.device_cards(palette, snapshot, now);
        cards.retain_mut(|card| {
            if !self.demo
                && !self
                    .original
                    .placement(self.original.linked_profile(card.profile.id()))
                    .devices
            {
                return false;
            }
            match &card.profile {
                ProfileKey::BuiltIn(kind) => {
                    if !self.demo && !self.original.profile_visible(kind.profile_id()) {
                        return false;
                    }
                    card.name = self.original.device_name(*kind).to_owned();
                }
                ProfileKey::Detected(id) => {
                    if !self.demo && !self.original.profile_visible(id) {
                        return false;
                    }
                    card.name = self.original.detected_name(id, &card.name).to_owned();
                }
            }
            let original_id = card.profile.id();
            let primary = self.original.linked_profile(original_id);
            if primary != original_id {
                if let Some(kind) = DeviceKind::ALL
                    .into_iter()
                    .find(|kind| kind.profile_id() == primary)
                {
                    card.name = self.original.device_name(kind).to_owned();
                } else {
                    card.name = self.original.detected_name(primary, &card.name).to_owned();
                }
            }
            true
        });
        self.original.retain_preferred_links(
            &mut cards,
            |card| card.profile.id(),
            |card| {
                (
                    card.level.is_some() && card.stale_age.is_none(),
                    card.earbuds.is_some(),
                    card.level.is_some(),
                    card.coarse.is_some(),
                )
            },
        );
        cards.sort_by(|left, right| {
            let key = |card: &DeviceCard| {
                let placement = self
                    .original
                    .placement(self.original.linked_profile(card.profile.id()));
                (
                    !placement.pinned,
                    placement.order.unwrap_or(u16::MAX),
                    device_order(
                        placement.pinned,
                        card.battery_note == Some("Low battery")
                            || matches!(card.coarse, Some("Low" | "Empty")),
                        card.level,
                    ),
                )
            };
            key(left)
                .cmp(&key(right))
                .then_with(|| left.name.cmp(&right.name))
        });
        cards
    }

    fn set_pin(&mut self, id: &str, pinned: bool, ctx: &egui::Context) {
        let mut updated = Settings::load();
        updated.set_device_pinned(id, pinned);
        self.messages[self.page as usize] = match updated.save() {
            Ok(()) => {
                self.original.set_device_pinned(id, pinned);
                self.settings.set_device_pinned(id, pinned);
                ctx.request_repaint();
                None
            }
            Err(error) => Some((false, format!("Could not save device pin: {error}"))),
        };
    }

    fn start_earbud_action(&mut self, id: &str, action: EarbudAction) {
        let (sender, receiver) = std::sync::mpsc::channel();
        let device = id.to_owned();
        std::thread::spawn(move || {
            let _ = sender.send(crate::earbud_actions::request(&device, action));
        });
        self.earbud_request = Some((id.to_owned(), action, receiver));
        self.messages[Page::Earbuds as usize] = None;
    }

    fn update_earbud_action(&mut self) {
        let Some((id, action, receiver)) = &self.earbud_request else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err(std::io::Error::other("Reader stopped"))
            }
        };
        let feedback = match result {
            Ok(Some(mode)) => {
                self.earbud_modes.insert(id.clone(), mode);
                None
            }
            Ok(None) => {
                self.earbud_modes.remove(id);
                let _ = request_device_refresh();
                None
            }
            Err(_) if *action == EarbudAction::Disconnect => Some((
                false,
                "Windows could not disconnect this device. Check Bluetooth settings.".into(),
            )),
            Err(_) => Some((false, "The earbuds did not confirm a noise mode.".into())),
        };
        self.earbud_request = None;
        self.messages[Page::Earbuds as usize] = feedback;
    }

    fn earbuds_page(&mut self, ui: &mut egui::Ui) {
        self.update_earbud_action();
        ui.horizontal(|ui| {
            ui.label(heading("Earbuds"));
            if !self.demo {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻").on_hover_text("Refresh batteries").clicked() {
                        let _ = request_device_refresh();
                    }
                });
            }
        });
        ui.add_space(8.0);
        let snapshot = if self.demo {
            LiveSnapshot::default()
        } else {
            current_snapshot()
        };
        let palette = self.palette(ui);
        let cards = self.visible_cards(palette, &snapshot, unix_now());
        let mut earbuds = cards
            .iter()
            .filter(|card| card.kind == DeviceGlyph::Earbuds)
            .peekable();
        if earbuds.peek().is_none() {
            section_card(ui, "No earbuds connected", |ui| {
                ui.label("Connect your earbuds to view their battery levels.");
            });
            self.show_message(ui);
            return;
        }
        for card in earbuds {
            let id = self.original.linked_profile(card.profile.id()).to_owned();
            let pinned = self.original.placement(&id).pinned;
            ui.push_id(card.profile.id(), |ui| {
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(13)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (glyph, painter) =
                                ui.allocate_painter(Vec2::splat(32.0), egui::Sense::hover());
                            let badge = colour(palette.selection);
                            painter.rect_filled(glyph.rect, 8, badge);
                            device_glyph(
                                &painter,
                                glyph.rect.center(),
                                DeviceGlyph::Earbuds,
                                colour(palette.accent),
                                badge,
                            );
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::Label::new(heading(&card.name).size(SECTION_TITLE_SIZE))
                                        .truncate(),
                                )
                                .on_hover_text(&card.name);
                                let connection = if self.demo {
                                    "Bluetooth · Sample"
                                } else {
                                    card.connection.label()
                                };
                                ui.label(
                                    egui::RichText::new(connection)
                                        .small()
                                        .color(colour(palette.muted)),
                                );
                            });
                        });
                        ui.add_space(6.0);
                        let parts = card.earbuds.unwrap_or_default();
                        let threshold = self
                            .original
                            .battery_profile_for(self.original.linked_profile(card.profile.id()))
                            .low_threshold;
                        ui.columns(3, |columns| {
                            for (column, (label, part)) in columns.iter_mut().zip([
                                ("Left", parts.left),
                                ("Case", parts.case),
                                ("Right", parts.right),
                            ]) {
                                earbud_component(column, label, part, palette, threshold);
                            }
                        });
                        if parts == Default::default() {
                            let value = card
                                .level
                                .map(|level| {
                                    format!("{}{level}%", if card.approximate { "~" } else { "" })
                                })
                                .or_else(|| card.coarse.map(str::to_owned))
                                .unwrap_or_else(|| "No battery reading".into());
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Overall battery")
                                        .color(colour(palette.muted)),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(heading(&value).size(15.0).color(card.colour));
                                    },
                                );
                            });
                        }
                        if !self.demo {
                            ui.horizontal(|ui| {
                                if card.connection == Connection::Bluetooth {
                                    let available = self.earbud_request.is_none();
                                    if ui
                                        .add_enabled(
                                            available,
                                            egui::Button::new("Disconnect").corner_radius(8),
                                        )
                                        .clicked()
                                    {
                                        self.start_earbud_action(&id, EarbudAction::Disconnect);
                                    }
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if device_pin_button(ui, palette, pinned).clicked() {
                                            self.set_pin(&id, !pinned, ui.ctx());
                                        }
                                    },
                                );
                            });
                            if card.noise_control == NoiseControl::Available {
                                egui::CollapsingHeader::new("Noise control")
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        let mode = self.earbud_modes.get(&id).copied();
                                        let available = self.earbud_request.is_none();
                                        ui.add_enabled_ui(available, |ui| {
                                            ui.columns(3, |columns| {
                                                let modes = [
                                                    (EarbudAction::Off, "Off"),
                                                    (EarbudAction::Transparency, "Transparency"),
                                                    (
                                                        EarbudAction::NoiseCancelling,
                                                        "Noise cancelling",
                                                    ),
                                                ];
                                                for (column, (value, label)) in
                                                    columns.iter_mut().zip(modes)
                                                {
                                                    if noise_mode_button(
                                                        column,
                                                        palette,
                                                        value,
                                                        label,
                                                        mode == Some(value),
                                                    )
                                                    .clicked()
                                                    {
                                                        self.start_earbud_action(&id, value);
                                                    }
                                                }
                                            });
                                            if ui.button("Check current mode").clicked() {
                                                self.start_earbud_action(
                                                    &id,
                                                    EarbudAction::ReadNoise,
                                                );
                                            }
                                        });
                                    });
                            } else {
                                ui.label(heading("Noise control").size(BODY_SIZE));
                                let message = if card.noise_control == NoiseControl::NoModes {
                                    "These earbuds do not support noise control modes."
                                } else {
                                    "Noise control is unavailable for this model in GearDot."
                                };
                                ui.label(
                                    egui::RichText::new(message)
                                        .small()
                                        .color(colour(palette.muted)),
                                );
                            }
                            if self
                                .earbud_request
                                .as_ref()
                                .is_some_and(|(pending, _, _)| pending == &id)
                            {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label("Waiting for Bluetooth…");
                                });
                            }
                        }
                        if let Some(age) = card.stale_age {
                            ui.label(
                                egui::RichText::new(age_label(age))
                                    .small()
                                    .color(colour(palette.muted)),
                            );
                        }
                    });
            });
            ui.add_space(7.0);
        }
        self.show_message(ui);
    }

    fn overview(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette(ui);
        let refresh = ui
            .horizontal(|ui| {
                self.overview_heading(
                    ui,
                    heading(if self.demo {
                        "Device preview"
                    } else {
                        "Devices"
                    }),
                    palette,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    !self.demo
                        && ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("↻")
                                        .size(17.0)
                                        .color(colour(palette.accent)),
                                )
                                .min_size(Vec2::splat(25.0))
                                .corner_radius(5)
                                .fill(colour(palette.selection))
                                .stroke(Stroke::new(1.0_f32, colour(palette.border))),
                            )
                            .on_hover_text("Refresh batteries")
                            .clicked()
                })
                .inner
            })
            .inner;
        if refresh {
            let _ = request_device_refresh();
        }
        let snapshot = if self.demo {
            LiveSnapshot::default()
        } else {
            current_snapshot()
        };
        let now = unix_now();
        let cards = self.visible_cards(palette, &snapshot, now);
        if self.original.show_system_usage && !self.demo {
            let stats = self.system_usage.sample(Instant::now());
            section_card(ui, "System usage", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (label, usage) in ["CPU", "GPU engines", "RAM"].into_iter().zip(stats) {
                        ui.label(usage.map_or_else(
                            || format!("{label} · —"),
                            |load| format!("{label} · {load}%"),
                        ));
                    }
                });
            });
            ui.add_space(8.0);
            ui.ctx().request_repaint_after(Duration::from_secs(2));
        } else {
            self.system_usage = Default::default();
        }
        if cards.is_empty() {
            let scanning = !snapshot.monitor_session.is_empty()
                && (snapshot.bluetooth_checked_at == 0 || snapshot.inputs_checked_at == 0);
            section_card(
                ui,
                if scanning {
                    "Looking for devices"
                } else {
                    "No devices to show"
                },
                |ui| {
                    if scanning {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.weak("GearDot is checking connected devices.");
                        });
                    } else {
                        ui.weak("Connect a device by USB, Bluetooth or its wireless receiver.");
                    }
                    if ui.button("Open Diagnostics").clicked() {
                        self.request_destination(
                            Destination::Page(Page::Diagnostics),
                            ui.ctx(),
                            Instant::now(),
                        );
                    }
                },
            );
        }
        ui.add_space(9.0);
        let mut reordered = None;
        for card in &cards {
            let placement = self
                .original
                .placement(self.original.linked_profile(card.profile.id()));
            let id = card.profile.id();
            let row = ui.push_id(id, |ui| {
                draw_device_card(
                    ui,
                    card,
                    palette,
                    CardOptions {
                        actions: !self.demo,
                        linked: self.original.is_linked(id),
                        history_enabled: self.original.battery_history,
                        placement,
                        compact: self.original.compact_device_cards,
                        reorder: !self.demo && cards.len() > 1,
                    },
                )
            });
            if row
                .response
                .dnd_hover_payload::<String>()
                .is_some_and(|source| source.as_str() != id)
            {
                ui.painter().rect_stroke(
                    row.response.rect.shrink(1.0),
                    12,
                    Stroke::new(1.0_f32, colour(palette.accent)),
                    egui::StrokeKind::Inside,
                );
            }
            if let Some(source) = row
                .response
                .dnd_release_payload::<String>()
                .filter(|source| source.as_str() != id)
            {
                reordered = Some((source, id));
            }
            match row.inner {
                Some(CardAction::SetPinned(pinned)) => self.set_pin(id, pinned, ui.ctx()),
                Some(CardAction::Rename) => {
                    let primary = self.original.linked_profile(id);
                    let target = DeviceKind::ALL
                        .into_iter()
                        .find(|kind| kind.profile_id() == primary)
                        .map_or_else(
                            || ProfileKey::Detected(primary.to_owned()),
                            ProfileKey::BuiltIn,
                        );
                    self.rename_device = Some((target, card.name.clone()));
                    self.messages[self.page as usize] = None;
                }
                Some(CardAction::CopyReport) => {
                    self.messages[self.page as usize] = Some(
                        match wireless_battery_monitor::diagnostics::report_for_device(
                            &snapshot,
                            now,
                            &self.original,
                            id,
                        ) {
                            Some(report) => {
                                ui.ctx().copy_text(report);
                                (true, "Device report copied.".into())
                            }
                            None => (false, "Device report unavailable.".into()),
                        },
                    );
                }
                Some(CardAction::Link) => {
                    let candidates = snapshot
                        .recent_connections
                        .iter()
                        .filter(|other| {
                            other.current(now)
                                && other.id != id
                                && other.kind == card.kind.label()
                                && other.connection != card.connection
                                && other.connection != Connection::Unknown
                                && card.connection != Connection::Unknown
                                && !self.original.is_linked(&other.id)
                        })
                        .map(|other| (other.id.clone(), other.name.clone(), other.connection))
                        .collect();
                    self.link_dialog = Some((id.to_owned(), candidates));
                }
                Some(CardAction::Unlink) => {
                    let mut edited = self.original.clone();
                    edited.unlink_device(id);
                    self.save_links(edited);
                }
                Some(CardAction::History) => {
                    let id = self.original.linked_profile(id);
                    let history = crate::history::DeviceHistory::load(now);
                    self.history_dialog = Some((card.name.clone(), history.device(id).to_vec()));
                }
                None => {}
            }
            ui.add_space(6.0);
        }
        if let Some((source, target)) = reordered {
            let mut ids: Vec<_> = cards
                .iter()
                .map(|card| self.original.linked_profile(card.profile.id()))
                .collect();
            let source = self.original.linked_profile(source.as_str());
            let target = self.original.linked_profile(target);
            let positions = ids
                .iter()
                .position(|id| *id == source)
                .zip(ids.iter().position(|id| *id == target));
            if let Some((from, to)) = positions.filter(|(from, to)| from != to) {
                ids.remove(from);
                ids.insert(to, source);
                let mut updated = self.original.clone();
                for (order, id) in ids.into_iter().enumerate() {
                    let mut placement = updated.placement(id);
                    placement.order = u16::try_from(order).ok();
                    updated.set_placement(id.to_owned(), placement);
                }
                match updated.save() {
                    Ok(()) => {
                        self.settings
                            .device_placements
                            .clone_from(&updated.device_placements);
                        self.original = updated;
                    }
                    Err(error) => {
                        self.messages[self.page as usize] =
                            Some((false, format!("Could not save device order: {error}")));
                    }
                }
            }
        }
        self.show_message(ui);
    }

    fn save_links(&mut self, updated: Settings) {
        self.messages[self.page as usize] = Some(match updated.save() {
            Ok(()) => {
                self.settings.linked_devices = updated.linked_devices.clone();
                self.original = updated;
                (true, "Device links saved.".into())
            }
            Err(error) => (false, format!("Could not save links: {error}")),
        });
    }

    fn show_link_dialog(&mut self, ctx: &egui::Context) {
        let Some((primary, candidates)) = &self.link_dialog else {
            return;
        };
        let mut selected = None;
        let modal = egui::Modal::new(egui::Id::new("link-connections")).show(ctx, |ui| {
            ui.heading("Link another connection");
            ui.label("Choose another connection for this same physical device.");
            if candidates.is_empty() {
                ui.label("Connect the device in its other mode first, then try again.");
            }
            for (id, name, connection) in candidates {
                if ui
                    .button(format!("{name} · {}", connection.label()))
                    .clicked()
                {
                    selected = Some(id.clone());
                }
            }
            ui.button("Cancel").clicked()
        });
        if let Some(selected) = selected {
            let mut updated = self.original.clone();
            if updated.link_devices(primary, &selected) {
                self.save_links(updated);
            }
            self.link_dialog = None;
        } else if modal.inner || modal.should_close() {
            self.link_dialog = None;
        }
    }

    fn show_history_dialog(&mut self, ctx: &egui::Context) {
        let Some((name, samples)) = &self.history_dialog else {
            return;
        };
        let now = unix_now();
        let modal = egui::Modal::new(egui::Id::new("battery-history")).show(ctx, |ui| {
            ui.heading("Battery history");
            ui.label(name);
            if samples.len() < 2 {
                ui.label("Collecting readings. The graph needs at least two.");
            } else {
                let size = egui::vec2(285.0, 105.0);
                let (response, painter) = ui.allocate_painter(size, egui::Sense::hover());
                let rect = response.rect.shrink(2.0);
                painter.rect_stroke(
                    rect,
                    4.0,
                    ui.visuals().widgets.noninteractive.bg_stroke,
                    egui::StrokeKind::Inside,
                );
                let first = samples.first().map_or(now, |s| s.at);
                let last = samples.last().map_or(now, |s| s.at);
                let point = |sample: &crate::history::Sample| {
                    let x = (sample.at - first) as f32 / (last - first).max(1) as f32;
                    egui::pos2(
                        rect.left() + rect.width() * x,
                        rect.bottom() - rect.height() * f32::from(sample.percent) / 100.0,
                    )
                };
                for pair in samples
                    .windows(2)
                    .filter(|pair| pair[1].at.saturating_sub(pair[0].at) <= 900)
                {
                    painter.line_segment(
                        [point(&pair[0]), point(&pair[1])],
                        egui::Stroke::new(1.8_f32, ui.visuals().selection.stroke.color),
                    );
                }
                ui.label("0–100% · Up to 7 days of readings");
            }
            if let Some(minutes) = crate::history::minutes_until_full(samples, now) {
                ui.label(format!(
                    "Estimated time to full: {} h {:02} min",
                    minutes / 60,
                    minutes % 60
                ));
            } else if let Some(hours) = crate::history::estimate_hours(samples, now) {
                ui.label(format!("Estimated remaining: {hours:.1} h"));
            }
            ui.button("Close").clicked()
        });
        if modal.inner || modal.should_close() {
            self.history_dialog = None;
        }
    }

    fn show_rename_device(&mut self, ctx: &egui::Context) {
        let Some((profile, name)) = self.rename_device.as_mut() else {
            return;
        };
        let mut requested_name = None;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("rename-device")).show(ctx, |ui| {
            ui.heading("Rename device");
            ui.label("Display name in GearDot");
            ui.add(egui::TextEdit::singleline(name).char_limit(30));
            if let Some((false, message)) = &self.messages[self.page as usize] {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Save name").clicked() {
                    requested_name = Some(name.clone());
                }
                if ui.button("Use original name").clicked() {
                    requested_name = Some(String::new());
                }
                cancel = ui.button("Cancel").clicked();
            });
        });
        if let Some(name) = requested_name {
            let mut updated = self.original.clone();
            updated.set_display_name(profile.id(), &name);
            match updated.save() {
                Ok(()) => {
                    self.settings.set_display_name(profile.id(), &name);
                    self.original = updated;
                    self.rename_device = None;
                    self.messages[self.page as usize] = None;
                }
                Err(error) => {
                    self.messages[self.page as usize] =
                        Some((false, format!("Could not save name: {error}")))
                }
            }
        } else if cancel || modal.should_close() {
            self.rename_device = None;
            self.messages[self.page as usize] = None;
        }
    }

    fn quick_controls_page(&mut self, ui: &mut egui::Ui) {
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

    fn display_settings_panel(ui: &mut egui::Ui, settings: &mut Settings) {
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

    fn save_quick_controls(&mut self, updated: Settings) {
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

    fn set_temporary_mute(&mut self, mute: TemporaryMute) {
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

    fn show_message(&self, ui: &mut egui::Ui) {
        self.show_feedback(ui, &self.messages[self.page as usize]);
    }

    fn show_feedback(&self, ui: &mut egui::Ui, feedback: &Feedback) {
        if let Some((ok, message)) = feedback {
            let palette = self.palette(ui);
            ui.colored_label(
                colour(if *ok { palette.full } else { palette.low }),
                message,
            );
        }
    }

    fn diagnostics_page(&mut self, ui: &mut egui::Ui) {
        let snapshot = current_snapshot();
        let now = unix_now();
        page_heading(ui, "Diagnostics");
        if let Some((id, started)) = &self.pending_scan {
            if let Some(warnings) = snapshot.diagnostic_scan_warnings(id) {
                self.checks_feedback = Some(if warnings {
                    (
                        false,
                        "Scan finished with warnings. See Windows device detection.".into(),
                    )
                } else {
                    (true, "Scan complete.".into())
                });
                self.pending_scan = None;
            } else if started.elapsed() >= Duration::from_secs(60) {
                self.checks_feedback = Some((false, "Scan timed out. Try rescanning.".into()));
                self.pending_scan = None;
            }
        }
        section_card(ui, "Device checks", |ui| {
            let scanning = self.pending_scan.is_some();
            ui.columns(3, |columns| {
                columns[0].add_enabled_ui(!scanning, |ui| {
                    if action_button(ui, if scanning { "Scanning…" } else { "Rescan" }, true)
                        .on_hover_text("Rescan connected devices")
                        .clicked()
                    {
                        let id = new_monitor_session();
                        self.checks_feedback = match request_diagnostic_scan(&id) {
                            Ok(()) => {
                                self.pending_scan = Some((id, Instant::now()));
                                None
                            }
                            Err(error) => Some((false, format!("Could not start scan: {error}"))),
                        };
                    }
                });
                if action_button(&mut columns[1], "Copy report", false)
                    .on_hover_text("Copy the diagnostic report to the clipboard")
                    .clicked()
                {
                    columns[1]
                        .ctx()
                        .copy_text(wireless_battery_monitor::diagnostics::report(
                            &snapshot, now,
                        ));
                    self.checks_feedback = Some((true, "Report copied.".into()));
                }
                if action_button(&mut columns[2], "Open logs", false)
                    .on_hover_text("Open the GearDot data and logs folder")
                    .clicked()
                {
                    self.checks_feedback = Self::open_data_folder()
                        .err()
                        .map(|error| (false, format!("Cannot open folder: {error}")));
                }
            });
            if self.pending_scan.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak("Checking connected devices…");
                });
            }
            self.show_feedback(ui, &self.checks_feedback);
        });
        section_card(ui, "Battery history", |ui| {
            let mut recording = self.original.battery_history;
            if check(ui, &mut recording, "Record battery history on this PC")
                .on_hover_text(
                    "Keep up to seven days of readings. Turning this off stops recording.",
                )
                .changed()
            {
                let mut updated = self.original.clone();
                updated.battery_history = recording;
                self.history_feedback = Some(match updated.save() {
                    Ok(()) => {
                        self.original = updated;
                        self.settings.battery_history = recording;
                        (
                            true,
                            if recording {
                                "Battery history enabled."
                            } else {
                                "Battery history recording stopped."
                            }
                            .into(),
                        )
                    }
                    Err(error) => (
                        false,
                        format!("Could not save battery history setting: {error}"),
                    ),
                });
            }
            self.show_feedback(ui, &self.history_feedback);
        });
        let cards = self.device_cards(self.palette(ui), &snapshot, now);
        section_card(ui, "HID battery calibration", |ui| {
            if let Some((id, rule)) = self.hid_discovery.show(
                ui,
                snapshot.connected_inputs(now),
                &self.original.hid_calibrations,
            ) {
                let mut updated = Settings::load();
                if let Some(rule) = rule {
                    updated.hid_calibrations.insert(id, rule);
                } else {
                    updated.hid_calibrations.remove(&id);
                }
                match updated.save() {
                    Ok(()) => {
                        self.original
                            .hid_calibrations
                            .clone_from(&updated.hid_calibrations);
                        self.settings.hid_calibrations = updated.hid_calibrations;
                        if rule.is_some() {
                            self.hid_discovery.clear_capture();
                        }
                        self.hid_discovery.feedback = Some(
                            if rule.is_some() {
                                "Calibration saved."
                            } else {
                                "Calibration removed."
                            }
                            .into(),
                        );
                    }
                    Err(error) => {
                        self.hid_discovery.feedback =
                            Some(format!("Could not save calibration · {error}"))
                    }
                }
            }
        });
        section_card(ui, "Windows device detection", |ui| {
            let scan_status = |timestamp, expiry| {
                let elapsed = now.saturating_sub(timestamp);
                match (timestamp, elapsed) {
                    (0, _) => "Waiting for first scan".into(),
                    (_, seconds) if seconds > expiry => format!("Last scan {seconds}s ago · stale"),
                    (_, seconds) => format!("Scanned {seconds}s ago"),
                }
            };
            let bluetooth = snapshot.connected_bluetooth(now).count();
            let inputs = snapshot.preferred_inputs(now).count();
            ui.label(format!(
                "Bluetooth · {bluetooth} detected · {}",
                scan_status(snapshot.bluetooth_checked_at, 45)
            ));
            if let Some(error) = &snapshot.bluetooth_error {
                ui.colored_label(
                    colour(self.palette(ui).low),
                    format!("Bluetooth scan failed: {error}"),
                );
            }
            ui.label(format!(
                "USB / Audio / XInput · {inputs} detected · {}",
                scan_status(snapshot.inputs_checked_at, 60)
            ));
            if let Some(error) = &snapshot.inputs_hid_error {
                ui.colored_label(
                    colour(self.palette(ui).low),
                    format!("USB HID scan failed: {error}"),
                );
            }
            if let Some(error) = &snapshot.audio_error {
                ui.colored_label(
                    colour(self.palette(ui).low),
                    format!("Windows Audio scan failed: {error}"),
                );
            }
            for card in cards
                .iter()
                .filter(|card| matches!(card.profile, ProfileKey::Detected(_)))
            {
                let source = match &card.profile {
                    _ if card.connection == Connection::Bluetooth => "Windows Bluetooth",
                    ProfileKey::Detected(id) if id.starts_with("xinput-") => "Windows XInput",
                    ProfileKey::Detected(id) if id.starts_with("audio-") => "Windows Audio",
                    _ => "Windows USB HID",
                };
                let battery = match (card.level, card.coarse) {
                    (Some(level), _) => format!("{level}% · {source}"),
                    (_, Some(level)) => format!("{level} · no percentage provided"),
                    _ => "Battery level unavailable".into(),
                };
                ui.separator();
                ui.label(egui::RichText::new(&card.name).strong());
                ui.label(
                    egui::RichText::new(format!("{source} · {}", card.connection.label())).weak(),
                );
                ui.label(battery);
            }
        });
        let readers = DeviceKind::ALL.map(|kind| (kind, snapshot.reading(kind, now)));
        if readers.iter().any(|(_, reading)| reading.online()) {
            section_card(ui, "Device battery readers", |ui| {
                for (kind, reading) in readers {
                    let Some(level) = reading.level.filter(|_| reading.online()) else {
                        continue;
                    };
                    ui.separator();
                    ui.label(egui::RichText::new(kind.name()).strong());
                    let battery = if reading.estimated {
                        format!("~{level}% estimated from voltage")
                    } else {
                        format!("{level}% reported by the device")
                    };
                    ui.label(format!("{} · {battery}", reading.connection.label()));
                }
            });
        }
    }

    fn widget_preview(&mut self, ui: &mut egui::Ui, readings: &[WidgetReading], edge: bool) {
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
            if action_button(ui, "Play animation", false).clicked() {
                self.edge_preview_motion = EdgeMotion::default();
                self.edge_preview_started = Some(now);
                self.edge_preview_device = None;
            }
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

    fn sync_widget_settings(&mut self) {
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

    fn save_settings(&mut self) {
        self.sync_widget_settings();
        let mut updated = self.settings.clone().validated();
        if is_portable() {
            updated.start_with_windows = false;
        }
        let before = runtime::startup_enabled().unwrap_or(self.original.start_with_windows);
        match runtime::set_startup(updated.start_with_windows) {
            Ok(()) => match updated.save() {
                Ok(()) => {
                    if updated.battery_alerts_muted {
                        if let Some(notifier) = self.notifier.as_mut() {
                            notifier.clear();
                        }
                    }
                    self.original = updated.clone();
                    self.settings = updated;
                    let message = if self.page == Page::Backup {
                        "Backup applied."
                    } else {
                        "Settings saved."
                    };
                    self.messages[self.page as usize] = Some((true, message.into()));
                    let _ = Log::Ui.event("settings", "Settings saved");
                }
                Err(error) => {
                    let rollback = runtime::set_startup(before);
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
            },
            Err(error) => {
                self.messages[self.page as usize] =
                    Some((false, format!("Could not change startup: {error}")))
            }
        }
    }

    fn settings_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(heading("Settings"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        self.settings != self.original,
                        egui::Button::new(
                            egui::RichText::new("Save settings").family(heading_family()),
                        ),
                    )
                    .clicked()
                {
                    self.save_settings();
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

    fn settings_page(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let spacing = ui.spacing_mut();
        spacing.item_spacing = Vec2::new(7.0, 5.0);
        spacing.interact_size.y = 21.0;
        spacing.button_padding = Vec2::new(8.0, 3.0);
        spacing.slider_width = 96.0;

        settings_panel(ui, |ui| {
            ui.label(heading("Appearance").size(SECTION_TITLE_SIZE));
            setting_row(ui, "Theme", |ui, label| {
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
                setting_row(ui, "Colour mode", |ui, label| {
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
            setting_row(ui, "Transparency", |ui, label| {
                if ui
                    .add(egui::Slider::new(&mut transparency, 0..=85).suffix("%"))
                    .labelled_by(label)
                    .changed()
                {
                    self.settings
                        .theme_transparency
                        .insert(self.settings.visual_theme, transparency);
                }
            });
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
            setting_row(ui, "Devices background", |ui, _| {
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
            });
            if self.settings.devices_background.is_some() {
                setting_slider(
                    ui,
                    "Image opacity",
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
                )
                .on_hover_text("Use less space between details on each device card.");
                check(
                    &mut columns[0],
                    &mut self.settings.reduce_motion,
                    "Reduce motion",
                );
                check(
                    &mut columns[1],
                    &mut self.settings.show_last_battery,
                    "Last known battery",
                )
                .on_hover_text(
                    "Show the last known battery level when a fresh reading is unavailable.",
                );
                check(
                    &mut columns[1],
                    &mut self.settings.show_system_usage,
                    "System usage",
                )
                .on_hover_text("Show CPU, GPU and RAM in Devices.");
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
                    CheckControl::new(&mut self.settings.start_with_windows, "Start with Windows"),
                )
                .on_disabled_hover_text("Available in the installed edition.");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Restore defaults").clicked() {
                        self.settings = Settings::default();
                        self.messages[self.page as usize] = Some((
                            true,
                            "Defaults loaded. Click Save settings to apply.".into(),
                        ));
                    }
                });
            });
            setting_row(ui, "Refresh interval", |ui, label| {
                ui.add(
                    egui::Slider::new(&mut self.settings.refresh_seconds, 15..=300).suffix(" s"),
                )
                .labelled_by(label);
            });
        });
        settings_group(ui, "Device profiles", |ui| {
            let cards = self.device_cards(self.palette(ui), &current_snapshot(), unix_now());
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
                        let placement_id = self.settings.linked_profile(&identity).to_owned();
                        let mut placement = self.settings.placement(&placement_id);
                        let original_placement = placement;
                        setting_check(ui, &mut placement.devices, "Show in Devices");
                        let has_battery = card.level.is_some();
                        let mut taskbar = placement.taskbar.unwrap_or(has_battery);
                        let mut edge = placement.edge.unwrap_or(has_battery);
                        if setting_check(ui, &mut taskbar, "Show on taskbar indicator").changed() {
                            placement.taskbar = Some(taskbar);
                        }
                        if setting_check(ui, &mut edge, "Show in edge slider").changed() {
                            placement.edge = Some(edge);
                        }
                        setting_check(ui, &mut placement.pinned, "Pin to top");
                        use wireless_battery_monitor::preferences::{Accent, InputKind};
                        setting_combo(
                            ui,
                            "Device icon",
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
                            "Icon colour",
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
                                    setting_combo(ui, "Mouse model", variant.label(), |ui| {
                                        for model in MadRVariant::ALL {
                                            ui.selectable_value(variant, model, model.label());
                                        }
                                    });
                                }
                                let (visible, name) = match kind {
                                    DeviceKind::Headset => (
                                        &mut self.settings.show_headset,
                                        &mut self.settings.headset_name,
                                    ),
                                    DeviceKind::Mouse => (
                                        &mut self.settings.show_mouse,
                                        &mut self.settings.mouse_name,
                                    ),
                                };
                                setting_check(ui, visible, "Show device");
                                setting_row(ui, "Display name", |ui, label| {
                                    ui.add(
                                        egui::TextEdit::singleline(name)
                                            .hint_text("Automatic")
                                            .desired_width(145.0)
                                            .char_limit(30),
                                    )
                                    .labelled_by(label);
                                });
                                let profile = &mut self.settings.profiles[kind.index()];
                                setting_check(ui, &mut profile.custom, "Custom battery settings");
                                ui.add_enabled_ui(profile.custom, |ui| {
                                    setting_slider(
                                        ui,
                                        "Refresh",
                                        egui::Slider::new(&mut profile.refresh_seconds, 15..=300)
                                            .suffix(" s"),
                                    );
                                    setting_check(
                                        ui,
                                        &mut profile.low_notifications,
                                        "Low battery alert",
                                    );
                                    ui.add_enabled_ui(profile.low_notifications, |ui| {
                                        setting_slider(
                                            ui,
                                            "Low threshold",
                                            egui::Slider::new(&mut profile.low_threshold, 5..=50)
                                                .suffix("%"),
                                        )
                                    });
                                    if kind == DeviceKind::Mouse {
                                        setting_check(
                                            ui,
                                            &mut profile.full_notifications,
                                            "Full battery alert",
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
                                setting_check(ui, &mut edited.visible, "Show device");
                                setting_row(ui, "Display name", |ui, label| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut edited.name)
                                            .hint_text("Automatic")
                                            .desired_width(145.0)
                                            .char_limit(30),
                                    )
                                    .labelled_by(label);
                                });
                                let mut custom = edited.alerts.is_some();
                                if setting_check(ui, &mut custom, "Custom battery alerts").changed()
                                {
                                    edited.alerts =
                                        custom.then(|| self.settings.default_profile().into());
                                }
                                if let Some(alerts) = &mut edited.alerts {
                                    setting_check(
                                        ui,
                                        &mut alerts.low_notifications,
                                        "Low battery alert",
                                    );
                                    setting_slider(
                                        ui,
                                        "Low threshold",
                                        egui::Slider::new(&mut alerts.low_threshold, 5..=50)
                                            .suffix("%"),
                                    );
                                    setting_check(
                                        ui,
                                        &mut alerts.full_notifications,
                                        "Full battery alert",
                                    )
                                    .on_hover_text("Requires a device that reports charging.");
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
                "Enable taskbar indicators",
            );
            if self.settings.independent_displays {
                ui.weak("Change individual layouts and system readings under Controls → Display settings.");
                return;
            }
            setting_check(
                ui,
                &mut self.settings.taskbar_system_usage,
                "Show CPU, GPU and RAM on the taskbar",
            );
            setting_combo(
                ui,
                "Taskbar layout",
                self.settings.taskbar_mode.label(),
                |ui| {
                    for mode in wireless_battery_monitor::preferences::TaskbarMode::ALL {
                        ui.selectable_value(&mut self.settings.taskbar_mode, mode, mode.label());
                    }
                },
            );
            setting_check(
                ui,
                &mut self.settings.connection_icons,
                "Show connection icons on the taskbar",
            );
            setting_check(
                ui,
                &mut self.settings.taskbar_background,
                "Show background behind taskbar battery readings",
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
            setting_combo(ui, "Tray icon battery", selected_name.to_owned(), |ui| {
                ui.selectable_value(&mut self.settings.tray_device, None, "Lowest battery");
                for reading in readings.iter().filter(|reading| !reading.unavailable) {
                    ui.selectable_value(
                        &mut self.settings.tray_device,
                        Some(reading.id.clone()),
                        &reading.name,
                    );
                }
            });
            setting_slider(
                ui,
                "Indicator size",
                egui::Slider::new(&mut self.settings.widget_scale, 80..=130).suffix("%"),
            );
            monitor_picker(ui, "Taskbar display", &mut self.settings.monitor_slot);
            setting_slider(
                ui,
                "Left offset",
                egui::Slider::new(&mut self.settings.widget_offset, 0..=240).suffix(" px"),
            );
            setting_check(
                ui,
                &mut self.settings.animate_charging,
                "Animate charging indicator",
            );
            self.widget_preview(ui, &readings, false);
        });
        settings_group(ui, "Screen-edge slider", |ui| {
            setting_check(
                ui,
                &mut self.settings.edge_widget,
                "Show screen-edge slider",
            );
            let independent = self.settings.independent_displays;
            if independent {
                ui.weak("Choose the slider placement under Controls → Display settings.");
            }
            let mut slider = self.settings.slider_appearance();
            ui.add_enabled_ui(self.settings.edge_widget, |ui| {
                setting_combo(ui, "Accent", self.settings.widget_accent.label(), |ui| {
                    for accent in Accent::ALL {
                        ui.selectable_value(
                            &mut self.settings.widget_accent,
                            accent,
                            accent.label(),
                        );
                    }
                });
                if !independent {
                    monitor_picker(ui, "Slider display", &mut slider.monitor_slot);
                    setting_slider(
                        ui,
                        "Slider size",
                        egui::Slider::new(&mut slider.scale, 80..=130).suffix("%"),
                    );
                    setting_side(ui, &mut self.settings.edge_side);
                    setting_slider(
                        ui,
                        "Position from top",
                        egui::Slider::new(&mut self.settings.edge_height_percent, 0..=100)
                            .suffix("%"),
                    );
                }
                setting_check(ui, &mut slider.animate, "Animate charging indicator");
                ui.separator();
                ui.label(heading("Animation").size(SECTION_TITLE_SIZE));
                let timing = &mut self.settings.edge_timing;
                setting_slider(
                    ui,
                    "Slide duration",
                    egui::Slider::new(&mut timing.slide_ms, 60..=700).suffix(" ms"),
                );
                setting_check(
                    ui,
                    &mut timing.replay_fill,
                    "Animate battery on each opening",
                );
                ui.add_enabled_ui(timing.replay_fill, |ui| {
                    setting_slider(
                        ui,
                        "Battery fill duration",
                        egui::Slider::new(&mut timing.fill_ms, 150..=2000).suffix(" ms"),
                    );
                });
                setting_slider(
                    ui,
                    "Hover delay",
                    egui::Slider::new(&mut timing.hover_ms, 0..=600).suffix(" ms"),
                );
                setting_slider(
                    ui,
                    "Hide delay",
                    egui::Slider::new(&mut timing.hide_ms, 0..=1500).suffix(" ms"),
                );
                ui.separator();
                ui.label(heading("Device details on hover").size(SECTION_TITLE_SIZE));
                setting_slider(
                    ui,
                    "Card animation",
                    egui::Slider::new(&mut timing.detail_ms, 60..=600).suffix(" ms"),
                );
                setting_slider(
                    ui,
                    "Card hover delay",
                    egui::Slider::new(&mut timing.detail_delay_ms, 0..=600).suffix(" ms"),
                );
                if action_button(ui, "Reset animation timing", false).clicked() {
                    *timing = EdgeTiming::default();
                }
                if self.settings.reduce_motion {
                    ui.weak("Reduce motion is on. The device card opens immediately.");
                }
            });
            self.settings.slider_appearance = Some(slider);
            let readings =
                taskbar::widget_readings(&self.settings, &current_snapshot(), unix_now());
            self.widget_preview(ui, &readings, true);
        });
        settings_group(ui, "Notifications", |ui| {
            setting_check(
                ui,
                &mut self.settings.battery_alerts_muted,
                "Mute battery and connection alerts",
            );
            setting_check(
                ui,
                &mut self.settings.low_notifications,
                "Notify when battery is low",
            );
            ui.add_enabled_ui(self.settings.low_notifications, |ui| {
                setting_slider(
                    ui,
                    "Low battery",
                    egui::Slider::new(&mut self.settings.low_threshold, 5..=50).suffix("%"),
                )
            });
            setting_check(
                ui,
                &mut self.settings.full_notifications,
                "Notify when charging is complete",
            );
            setting_check(
                ui,
                &mut self.settings.controller_vibration,
                "Vibrate supported XInput controllers when battery is low",
            );
            setting_check(
                ui,
                &mut self.settings.connection_alerts,
                "Show battery when a supported device reconnects",
            );
            setting_check(
                ui,
                &mut self.settings.notification_sound,
                "Play notification sound (Windows settings apply)",
            );
            let muted = self.original.battery_alerts_muted
                || TemporaryMute::load().active(unix_now(), &current_snapshot().monitor_session);
            if ui
                .add_enabled(!muted, egui::Button::new("Test notification"))
                .clicked()
            {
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
    }

    fn backup_page(&mut self, ui: &mut egui::Ui) {
        page_heading(ui, "Backup");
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

    fn open_data_folder() -> std::io::Result<()> {
        let dir = data_dir()?;
        std::fs::create_dir_all(&dir)?;
        std::process::Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map(|_| ())
    }

    fn about_page(&self, ui: &mut egui::Ui) {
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

impl eframe::App for DetailsCard {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.icon_texture.is_none() {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [64, 64],
                include_bytes!(concat!(env!("OUT_DIR"), "/app-icon.rgba")),
            );
            self.icon_texture =
                Some(ctx.load_texture("app-emblem", image, egui::TextureOptions::LINEAR));
        }
        let hwnd = runtime::details_hwnd(frame);
        if !self.demo && hwnd.is_some_and(runtime::take_details_exit) {
            self.motion = Some(WindowMotion::Closed);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.window_icons.refresh(frame);
        let now = Instant::now();
        if !self.demo && now >= self.next_widget_sync {
            self.sync_widget_settings();
            self.next_widget_sync = now + Duration::from_secs(1);
        }
        let motion = self.motion.get_or_insert({
            if self.animations && !self.original.reduce_motion {
                WindowMotion::Opening(now)
            } else {
                WindowMotion::Still
            }
        });
        if matches!(motion, WindowMotion::Closed) {
            return;
        }
        if ctx.input(|input| input.viewport().close_requested())
            && (self.animations && !self.original.reduce_motion
                || self.settings != self.original
                || self.pending_destination.is_some())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request_destination(Destination::Close, ctx, now);
        }
        if self.popup
            && self.rename_device.is_none()
            && self.link_dialog.is_none()
            && self.history_dialog.is_none()
            && self.pending_destination.is_none()
            && ctx.input(|input| input.key_pressed(egui::Key::Escape))
        {
            self.request_destination(Destination::Close, ctx, now);
        }
        let motion = self.motion.as_mut().expect("window motion initialized");
        motion.advance(now);
        if matches!(motion, WindowMotion::Closed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let scale = motion.scale(now);
        if motion.running() {
            ctx.request_repaint();
        }

        let mode_light = match self.settings.theme {
            Theme::System => runtime::system_light_theme(),
            Theme::Light => true,
            Theme::Dark => false,
        };
        let theme = self.settings.visual_theme;
        let light = theme.is_light(mode_light);
        let transparency = self.settings.current_theme_transparency();
        let wants_glass = theme == VisualTheme::Glass
            && transparency > 0
            && !motion.running()
            && runtime::transparency_enabled();
        if let Some(hwnd) = hwnd {
            if !self.demo {
                if let Some(page) = runtime::take_details_page(hwnd) {
                    let page = match page {
                        runtime::DetailsPage::Devices => Page::Overview,
                        runtime::DetailsPage::Settings => Page::Settings,
                    };
                    self.request_destination(Destination::Page(page), ctx, now);
                }
            }
            runtime::keep_details_frameless(hwnd);
            if self.backdrop != Some((wants_glass, light, transparency)) {
                self.glass_active =
                    runtime::set_composition(hwnd, wants_glass, light, transparency);
                self.backdrop = Some((wants_glass, light, transparency));
            }
        }

        let palette = theme.palette(light);
        let background = colour(palette.background);
        let glass = self.glass_active;
        let opacity = 1.0 - f32::from(transparency) / 100.0;
        let root_colour = if theme == VisualTheme::Glass && !glass {
            background.lerp_to_gamma(colour(palette.surface), 0.45)
        } else {
            background
        };
        let root_fill = root_colour.gamma_multiply(opacity);
        ctx.style_mut(|style| {
            style.visuals = themed_visuals(palette, light);
            style.spacing.interact_size.y = 24.0;
            style.spacing.button_padding = Vec2::new(8.0, 4.0);
            style.interaction.selectable_labels = false;
        });
        let window = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::background());

        let workspace = Rect::from_min_max(
            window.min + Vec2::new(NAVIGATION_WIDTH - 1.0, 43.0),
            window.max - Vec2::splat(8.0),
        );
        let surface = colour(palette.surface);
        let raised = background.lerp_to_gamma(surface, 0.58);
        let top = if theme == VisualTheme::Glass {
            raised.lerp_to_gamma(colour(palette.accent), 0.13)
        } else {
            raised.lerp_to_gamma(surface, 0.23)
        };
        let top = top.gamma_multiply(opacity);
        let bottom = raised.gamma_multiply(if glass { opacity * 0.7 } else { opacity });
        // Draw each surface once so their alpha does not accumulate across the workspace.
        paint_window_chrome(&painter, window, workspace, root_fill);
        paint_workspace(&painter, workspace, top, bottom, None);
        if self.background_id != self.settings.devices_background {
            self.background_id
                .clone_from(&self.settings.devices_background);
            self.background_texture =
                self.background_id
                    .as_deref()
                    .and_then(|id| match background::texture(ctx, id) {
                        Ok(texture) => Some(texture),
                        Err(error) => {
                            self.messages[Page::Overview as usize] = Some((
                                false,
                                format!("Could not load the Devices background: {error}"),
                            ));
                            None
                        }
                    });
        }
        if self.page == Page::Overview {
            if let Some(texture) = &self.background_texture {
                let tint = self.background_tint();
                paint_workspace(&painter, workspace, tint, tint, Some(texture));
            }
        }
        if theme == VisualTheme::Glass {
            paint_glass_edge(&painter, window.shrink(0.7), light);
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        if let Some(notifier) = self.notifier.as_mut() {
            notifier.tick();
        }

        egui::TopBottomPanel::top("title")
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 7)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (title, painter) = ui.allocate_painter(
                        Vec2::new((ui.available_width() - 76.0).max(48.0), 24.0),
                        egui::Sense::click_and_drag(),
                    );
                    let start = title.rect.left_center();
                    if let Some(texture) = &self.icon_texture {
                        let emblem =
                            Rect::from_center_size(start + Vec2::new(11.0, 0.0), Vec2::splat(22.0));
                        painter.image(
                            texture.id(),
                            emblem,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    painter.text(
                        start + Vec2::new(29.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        "GearDot",
                        egui::FontId::new(19.0, heading_family()),
                        colour(palette.accent),
                    );
                    if title.drag_started_by(egui::PointerButton::Primary) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("×").on_hover_text("Close").clicked() {
                            self.request_destination(Destination::Close, ctx, now);
                        }
                        if ui.button("−").on_hover_text("Minimize").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });

        egui::SidePanel::left("navigation")
            .show_separator_line(false)
            .exact_width(NAVIGATION_WIDTH)
            .resizable(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(NAVIGATION_PADDING, 14)))
            .show(ctx, |ui| {
                if navigation_item(
                    ui,
                    palette,
                    Page::Overview,
                    "Devices",
                    self.page == Page::Overview,
                ) {
                    self.request_destination(Destination::Page(Page::Overview), ctx, now);
                }
                if navigation_item(
                    ui,
                    palette,
                    Page::Earbuds,
                    "Earbuds",
                    self.page == Page::Earbuds,
                ) {
                    self.request_destination(Destination::Page(Page::Earbuds), ctx, now);
                }
                if self.demo {
                    return;
                }
                for (page, label) in [
                    (Page::QuickControls, "Controls"),
                    (Page::Diagnostics, "Diagnostics"),
                ] {
                    if navigation_item(ui, palette, page, label, self.page == page) {
                        self.request_destination(Destination::Page(page), ctx, now);
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    for (page, label) in [
                        (Page::About, "About"),
                        (Page::Backup, "Backup"),
                        (Page::Settings, "Settings"),
                    ] {
                        if navigation_item(ui, palette, page, label, self.page == page) {
                            self.request_destination(Destination::Page(page), ctx, now);
                        }
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 14,
                right: 20,
                top: 15,
                bottom: 16,
            }))
            .show(ctx, |ui| {
                if self.page == Page::Settings {
                    self.settings_header(ui);
                }
                egui::ScrollArea::vertical()
                    .id_salt(self.page)
                    .show(ui, |ui| match self.page {
                        Page::Overview => self.overview(ui),
                        Page::Earbuds => self.earbuds_page(ui),
                        Page::QuickControls => self.quick_controls_page(ui),
                        Page::Diagnostics => self.diagnostics_page(ui),
                        Page::Backup => self.backup_page(ui),
                        Page::Settings => self.settings_page(ui, frame),
                        Page::About => self.about_page(ui),
                    });
            });
        self.show_rename_device(ctx);
        self.show_link_dialog(ctx);
        self.show_history_dialog(ctx);
        self.confirm_settings_changes(ctx, now);
        if scale != 1.0 {
            let translation = window.center().to_vec2() * (1.0 - scale);
            ctx.transform_layer_shapes(
                egui::LayerId::background(),
                egui::emath::TSTransform::new(translation, scale),
            );
        }
    }
}

fn paint_glass_edge(painter: &egui::Painter, bounds: Rect, light: bool) {
    let highlight = |alpha| Color32::from_white_alpha(alpha);
    painter.rect_stroke(
        bounds,
        WINDOW_RADIUS,
        Stroke::new(1.0_f32, highlight(if light { 145 } else { 88 })),
        egui::StrokeKind::Inside,
    );
    painter.rect_stroke(
        bounds.shrink(1.2),
        WINDOW_RADIUS - 1.2,
        Stroke::new(2.0_f32, highlight(25)),
        egui::StrokeKind::Inside,
    );
    let y = bounds.top() + 1.8;
    let edge = |fraction| Pos2::new(egui::lerp(bounds.x_range(), fraction), y);
    painter.line_segment(
        [edge(0.075), edge(0.36)],
        Stroke::new(1.0_f32, highlight(105)),
    );
    painter.line_segment(
        [edge(0.36), edge(0.55)],
        Stroke::new(1.0_f32, highlight(45)),
    );
}

fn rounded_outline(rect: Rect, radius: f32) -> impl Iterator<Item = Pos2> {
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let centers = [
        rect.right_top() + Vec2::new(-radius, radius),
        rect.right_bottom() - Vec2::splat(radius),
        rect.left_bottom() + Vec2::new(radius, -radius),
        rect.left_top() + Vec2::splat(radius),
    ];
    centers
        .into_iter()
        .enumerate()
        .flat_map(move |(corner, center)| {
            (0..=CORNER_STEPS).map(move |step| {
                let angle = (corner as f32 - 1.0 + step as f32 / CORNER_STEPS as f32)
                    * std::f32::consts::FRAC_PI_2;
                center + Vec2::new(angle.cos(), angle.sin()) * radius
            })
        })
}

fn paint_window_chrome(painter: &egui::Painter, window: Rect, workspace: Rect, fill: Color32) {
    let feather = 1.0 / painter.ctx().pixels_per_point();
    let inner_edge = rounded_outline(window.shrink(feather), WINDOW_RADIUS - feather);
    let outer_edge = rounded_outline(window, WINDOW_RADIUS);
    let workspace_edge = rounded_outline(workspace, WORKSPACE_RADIUS);
    let mut mesh = egui::Mesh::default();
    for ((outer, inner), workspace) in outer_edge.zip(inner_edge).zip(workspace_edge) {
        mesh.colored_vertex(outer, Color32::TRANSPARENT);
        mesh.colored_vertex(inner, fill);
        mesh.colored_vertex(workspace, fill);
    }
    let vertex_count = mesh.vertices.len() as u32;
    for i in (0..vertex_count).step_by(3) {
        let next = (i + 3) % vertex_count;
        mesh.add_triangle(i, next, next + 1);
        mesh.add_triangle(i, next + 1, i + 1);
        mesh.add_triangle(i + 1, next + 1, next + 2);
        mesh.add_triangle(i + 1, next + 2, i + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn paint_workspace(
    painter: &egui::Painter,
    rect: Rect,
    top: Color32,
    bottom: Color32,
    image: Option<&egui::TextureHandle>,
) {
    if !rect.is_positive() {
        return;
    }
    let tint = |position: Pos2| {
        top.lerp_to_gamma(
            bottom,
            ((position.y - rect.top()) / rect.height()).clamp(0.0, 1.0),
        )
    };
    let mut mesh = image.map_or_else(egui::Mesh::default, |image| {
        egui::Mesh::with_texture(image.id())
    });
    let crop = image.map(|image| {
        let size = image.size_vec2();
        let scale = (rect.width() / size.x).max(rect.height() / size.y);
        rect.size() / (size * scale)
    });
    let vertex = |mesh: &mut egui::Mesh, position: Pos2| {
        if let Some(crop) = crop {
            let relative = (position - rect.center()) / rect.size();
            let uv = Pos2::new(0.5 + relative.x * crop.x, 0.5 + relative.y * crop.y);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: position,
                uv,
                color: tint(position),
            });
        } else {
            mesh.colored_vertex(position, tint(position));
        }
    };
    vertex(&mut mesh, rect.center());
    for position in rounded_outline(rect, WORKSPACE_RADIUS) {
        vertex(&mut mesh, position);
    }
    let last = (mesh.vertices.len() - 1) as u32;
    for index in 1..last {
        mesh.add_triangle(0, index, index + 1);
    }
    mesh.add_triangle(0, last, 1);
    painter.add(egui::Shape::mesh(mesh));
}

fn navigation_item(
    ui: &mut egui::Ui,
    palette: &Palette,
    page: Page,
    label: &str,
    selected: bool,
) -> bool {
    let (response, painter) =
        ui.allocate_painter(Vec2::new(ui.available_width(), 48.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    let bounds = response.rect;
    if selected || response.hovered() || response.has_focus() {
        painter.rect_filled(bounds, 7, colour(palette.selection));
    }
    let ink = colour(if selected {
        palette.accent
    } else {
        palette.text
    });
    let center = Pos2::new(bounds.center().x, bounds.top() + 16.0);
    let p = |x, y| center + Vec2::new(x, y);
    let stroke = Stroke::new(1.3_f32, ink);
    match page {
        Page::Overview => {
            painter.rect_stroke(
                Rect::from_min_max(p(-8.0, -6.0), p(4.0, 3.5)),
                2,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(-6.0, 6.0), p(-2.0, 6.0)], stroke);
            let phone = Rect::from_min_max(p(1.0, -2.0), p(8.0, 7.0));
            painter.rect_filled(
                phone.expand(0.6),
                2,
                colour(if selected || response.hovered() || response.has_focus() {
                    palette.selection
                } else {
                    palette.background
                }),
            );
            painter.rect_stroke(phone, 2, stroke, egui::StrokeKind::Inside);
            painter.circle_filled(p(4.5, 4.9), 0.7, ink);
        }
        Page::Earbuds => {
            device_glyph(
                &painter,
                center,
                DeviceGlyph::Earbuds,
                ink,
                colour(palette.background),
            );
        }
        Page::QuickControls => {
            painter.add(egui::Shape::line(
                vec![
                    p(1.0, -7.0),
                    p(-5.0, 1.0),
                    p(0.0, 1.0),
                    p(-1.0, 7.0),
                    p(5.0, -1.0),
                    p(0.0, -1.0),
                    p(1.0, -7.0),
                ],
                stroke,
            ));
        }
        Page::Diagnostics => {
            painter.circle_stroke(p(-1.5, -1.5), 4.5, stroke);
            painter.line_segment([p(2.0, 2.0), p(6.0, 6.0)], stroke);
        }
        Page::Backup => {
            painter.rect_stroke(
                Rect::from_min_max(p(-6.4, -3.6), p(6.4, 6.0)),
                1.4,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(-7.2, -6.6), p(7.2, -3.6)),
                1.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([p(-2.0, 0.0), p(2.0, 0.0)], stroke);
        }
        Page::Settings => {
            for (y, x) in [(-4.5, -2.5), (0.0, 2.0), (4.5, -1.0)] {
                painter.line_segment([p(-7.0, y), p(7.0, y)], stroke);
                painter.circle_filled(p(x, y), 2.1, ink);
            }
        }
        Page::About => {
            painter.circle_stroke(center, 7.0, stroke);
            painter.circle_filled(p(0.0, -3.0), 0.9, ink);
            painter.line_segment([p(0.0, 0.0), p(0.0, 3.5)], stroke);
        }
    }
    let label_bounds = bounds.shrink2(Vec2::new(5.0, 0.0));
    let font = egui::FontId::new(
        CAPTION_SIZE,
        if selected {
            heading_family()
        } else {
            egui::FontFamily::Proportional
        },
    );
    let mut text = painter.layout_no_wrap(label.to_owned(), font.clone(), ink);
    if text.size().x > label_bounds.width() {
        let scale = label_bounds.width() / text.size().x;
        text = painter.layout_no_wrap(
            label.to_owned(),
            egui::FontId::new(font.size * scale, font.family.clone()),
            ink,
        );
    }
    let label_center = Pos2::new(bounds.center().x, bounds.top() + 34.0);
    painter
        .with_clip_rect(label_bounds)
        .galley(label_center - text.size() / 2.0, text, ink);
    response.clicked()
}
