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
    diagnostics::{Log, UsbDevice},
    edge_motion::{detail_progress, EdgeMotion},
    palette::{Palette, Rgb, VisualTheme},
    preferences::{
        data_dir, device_order, is_portable, live_data_dir, new_monitor_session,
        request_diagnostic_scan, unix_now, Accent, EdgeSide, InputCharge, InputStatus,
        LiveSnapshot, Settings, TemporaryMute, Theme,
    },
    update::{self, UpdateState},
};

mod about;
mod backup;
mod chrome;
mod diagnostics;
mod displays;
mod earbuds;
mod overview;
mod report;
mod settings;
mod widgets;

use chrome::*;
use widgets::*;

const NAVIGATION_WIDTH: f32 = 88.0;
const NAVIGATION_PADDING: i8 = 8;
const WINDOW_SIZE: [f32; 2] = [470.0, 664.0];
const MIN_WINDOW_SIZE: [f32; 2] = [422.0, 480.0];
const WINDOW_RADIUS: f32 = 16.0;
const WORKSPACE_RADIUS: f32 = 14.0;
const CORNER_STEPS: usize = 12;

pub fn show(open_settings: bool, demo: bool) -> Result<(), Box<dyn std::error::Error>> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(WINDOW_SIZE)
        .with_min_inner_size(MIN_WINDOW_SIZE)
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
    if !demo {
        if let Some(place) = crate::taskbar::overview_place(settings.monitor_slot, WINDOW_SIZE) {
            viewport = viewport
                .with_position(Pos2::from(place.position))
                .with_inner_size([WINDOW_SIZE[0], place.height])
                .with_min_inner_size([MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1].min(place.height)]);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let mut app = details_card(settings, open_settings, demo);
    if !demo {
        app.missing_files = runtime::missing_program_files();
    }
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
        export_feedback: None,
        pending_scan: None,
        earbud_request: None,
        earbud_modes: Default::default(),
        earbud_check: None,
        hid_discovery: HidDiscovery::load(),
        next_widget_sync: Instant::now(),
        notifier: None,
        icon_texture: None,
        popup: !open_settings && !demo,
        demo,
        backdrop: None,
        glass_active: false,
        animations: runtime::animations_enabled(),
        motion: None,
        background_id: None,
        background_texture: None,
        window_icons: runtime::WindowIcons::default(),
        widget_previews: Default::default(),
        edge_preview_motion: EdgeMotion::default(),
        edge_preview_device: None,
        confirm_defaults: false,
        rename_device: None,
        link_dialog: None,
        history_dialog: None,
        report_dialog: None,
        update_request: None,
        unlisted_request: None,
        update_state: UpdateState::load(),
        update_install: None,
        can_update: !demo && runtime::installed_by_setup(),
        update_feedback: None,
        forecast_history: None,
        missing_files: Vec::new(),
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
    Diagnostics,
    Settings,
    About,
}

enum Destination {
    Close,
    Page(Page),
}

type Feedback = Option<(bool, String)>;
/// The device being linked and its candidate connections: (key, name, connection).
type LinkDialog = Option<(String, Vec<(String, String, Connection)>)>;
/// A running earbud action: device, requested mode and the worker's reply.
type EarbudRequest = Option<(
    String,
    EarbudAction,
    std::sync::mpsc::Receiver<std::io::Result<Option<EarbudAction>>>,
)>;

struct DetailsCard {
    page: Page,
    /// Restore defaults asks first, because settings save as soon as they change.
    confirm_defaults: bool,
    rename_device: Option<(ProfileKey, String)>,
    link_dialog: LinkDialog,
    history_dialog: Option<(String, Vec<crate::history::Sample>)>,
    report_dialog: Option<wireless_battery_monitor::diagnostics::ReportDraft>,
    original: Settings,
    settings: Settings,
    messages: [Feedback; Page::About as usize + 1],
    checks_feedback: Feedback,
    export_feedback: Feedback,
    pending_scan: Option<(String, Instant)>,
    earbud_request: EarbudRequest,
    earbud_modes: std::collections::BTreeMap<String, earbuds::NoiseMode>,
    /// The running background read of one pair's noise mode, and its worker's reply.
    earbud_check: Option<(
        String,
        std::sync::mpsc::Receiver<std::io::Result<Option<EarbudAction>>>,
    )>,
    hid_discovery: HidDiscovery,
    next_widget_sync: Instant,
    notifier: Option<runtime::Notifier>,
    icon_texture: Option<egui::TextureHandle>,
    popup: bool,
    demo: bool,
    backdrop: Option<(bool, bool, u8)>,
    glass_active: bool,
    animations: bool,
    motion: Option<WindowMotion>,
    background_id: Option<String>,
    background_texture: Option<egui::TextureHandle>,
    window_icons: runtime::WindowIcons,
    widget_previews: [WidgetPreview; 2],
    edge_preview_motion: EdgeMotion,
    edge_preview_device: Option<(usize, Instant)>,
    /// A running "Check now" request in Settings.
    update_request: Option<std::sync::mpsc::Receiver<std::io::Result<UpdateState>>>,
    /// USB devices being listed for a report about a device GearDot does not show.
    unlisted_request: Option<std::sync::mpsc::Receiver<Result<Vec<UsbDevice>, String>>>,
    update_state: UpdateState,
    /// The update started from About: its download, check and installer start.
    update_install: Option<std::sync::mpsc::Receiver<std::io::Result<()>>>,
    /// Whether an installer can update this copy; a portable copy is replaced by hand.
    can_update: bool,
    update_feedback: Feedback,
    /// Battery history for card forecasts, reloaded at most once a minute.
    forecast_history: Option<(u64, crate::history::DeviceHistory)>,
    /// Programs that belong beside GearDot.exe and are not there.
    missing_files: Vec<&'static str>,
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
                    if button_row(
                        ui,
                        [(
                            "Remove calibration",
                            "Delete the saved calibration for this device.",
                            true,
                        )],
                    )
                    .is_some()
                    {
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
                let capture_hint = "Read the device now and match it to the percentage above.";
                let (capture, start_over) = if self.first.is_some() {
                    match button_row(
                        ui,
                        [
                            ("Capture second", capture_hint, ready),
                            ("Start over", "Forget the first reading.", true),
                        ],
                    ) {
                        Some(0) => (true, false),
                        Some(_) => (false, true),
                        None => (false, false),
                    }
                } else {
                    (
                        button_row(ui, [("Capture first", capture_hint, ready)]).is_some(),
                        false,
                    )
                };
                if capture {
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
                if start_over {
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

impl DetailsCard {
    fn request_destination(&mut self, destination: Destination, ctx: &egui::Context, now: Instant) {
        if matches!(destination, Destination::Page(page) if page == self.page) {
            return;
        }
        // Normally already saved; this catches a slider still held while leaving.
        if self.settings != self.original && !self.demo {
            self.save_settings();
        }
        self.apply_destination(destination, ctx, now);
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

    fn confirm_restore_defaults(&mut self, ctx: &egui::Context) {
        if !self.confirm_defaults {
            return;
        }
        let modal = egui::Modal::new(egui::Id::new("restore-defaults")).show(ctx, |ui| {
            ui.set_width(300.0);
            ui.heading("Restore defaults?");
            ui.label(
                "Settings go back to their defaults. Start with Windows, HID calibrations \
                 and linked devices are kept.",
            );
            match button_row(
                ui,
                [
                    ("Restore", "Go back to the default settings.", true),
                    ("Cancel", "Keep your settings.", true),
                ],
            ) {
                Some(0) => {
                    self.settings = self.settings.defaults_keeping_device_data();
                    self.confirm_defaults = false;
                    self.messages[self.page as usize] = Some((true, "Defaults restored.".into()));
                }
                Some(_) => self.confirm_defaults = false,
                None => {}
            }
        });
        if modal.should_close() {
            self.confirm_defaults = false;
        }
    }

    fn background_tint(&self) -> Color32 {
        Color32::WHITE.gamma_multiply(f32::from(self.settings.background_opacity) / 100.0)
    }

    fn palette(&self, ui: &egui::Ui) -> &'static Palette {
        self.settings.visual_theme.palette(!ui.visuals().dark_mode)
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
            // The monitor checks for updates by itself while the window is open.
            if self.update_request.is_none() {
                self.update_state = UpdateState::load();
            }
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
            && (self.animations && !self.original.reduce_motion || self.settings != self.original)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request_destination(Destination::Close, ctx, now);
        }
        if self.popup
            && self.rename_device.is_none()
            && self.link_dialog.is_none()
            && self.history_dialog.is_none()
            && self.report_dialog.is_none()
            && !self.confirm_defaults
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
                // Everyday pages at the top.
                for (page, label) in [(Page::Overview, "Devices"), (Page::Earbuds, "Earbuds")] {
                    if navigation_item(ui, palette, page, label, self.page == page, None) {
                        self.request_destination(Destination::Page(page), ctx, now);
                    }
                }
                if self.demo {
                    return;
                }
                if navigation_item(
                    ui,
                    palette,
                    Page::Diagnostics,
                    "Diagnostics",
                    self.page == Page::Diagnostics,
                    None,
                ) {
                    self.request_destination(Destination::Page(Page::Diagnostics), ctx, now);
                }
                // App pages at the bottom, set apart by a divider.
                let update = self
                    .update_state
                    .available(env!("CARGO_PKG_VERSION"))
                    .map(|version| format!("GearDot {version} is available"));
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    for (page, label, notice) in [
                        (Page::About, "About", update.as_deref()),
                        (Page::Settings, "Settings", None),
                    ] {
                        if navigation_item(ui, palette, page, label, self.page == page, notice) {
                            self.request_destination(Destination::Page(page), ctx, now);
                        }
                    }
                    ui.add_space(4.0);
                    let (line, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 1.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().line_segment(
                        [
                            line.left_center() + Vec2::new(10.0, 0.0),
                            line.right_center() - Vec2::new(10.0, 0.0),
                        ],
                        Stroke::new(1.0_f32, colour(palette.border)),
                    );
                    ui.add_space(4.0);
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
                        Page::Diagnostics => self.diagnostics_page(ui),
                        Page::Settings => self.settings_page(ui, frame),
                        Page::About => self.about_page(ui),
                    });
            });
        self.show_rename_device(ctx);
        self.show_link_dialog(ctx);
        self.show_history_dialog(ctx);
        self.show_report_dialog(ctx);
        self.confirm_restore_defaults(ctx);
        // Settings save as soon as they change; a slider saves once it is released.
        if self.settings != self.original
            && !self.demo
            && !ctx.input(|input| input.pointer.any_down())
        {
            self.save_settings();
        }
        if scale != 1.0 {
            let translation = window.center().to_vec2() * (1.0 - scale);
            ctx.transform_layer_shapes(
                egui::LayerId::background(),
                egui::emath::TSTransform::new(translation, scale),
            );
        }
    }
}
