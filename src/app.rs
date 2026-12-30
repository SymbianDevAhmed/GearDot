use crate::{
    bluetooth,
    earbud_actions::{Action, NoiseControl, NoiseModes},
    icon::BatteryIcon,
    runtime::{DetailsPage, Notifier},
    taskbar::{
        readings_for_display, widget_readings, MuteChoice, TaskbarWidget, WidgetEvent,
        WidgetPreference, WidgetReading,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::{Duration, Instant},
};
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu},
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent, TrayIconId,
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::WindowId,
};
use wireless_battery_monitor::{
    battery::{BatteryError, BatteryReading, DeviceKind},
    devices,
    diagnostics::Log,
    palette::{Palette, Rgb},
    preferences::{
        live_data_dir, new_monitor_session, take_diagnostic_scan_request, tray_reading, unix_now,
        Alert, AlertTracker, BluetoothReading, EarbudAlerts, InputPeripheral, LiveReading,
        LiveSnapshot, ReturnTracker, Settings, TaskbarMode, TemporaryMute, LAST_LEVEL_SECONDS,
    },
    update::UpdateState,
};

const DEVICE_CHANGE_DELAY: Duration = Duration::from_millis(300);
const SETTINGS_CHECK: Duration = Duration::from_secs(2);
const MENU_SETTLE: Duration = Duration::from_millis(100);

enum Event {
    Menu(MenuEvent),
    Tray(TrayIconEvent),
    Widget(WidgetEvent),
    DisplayWidget(String, WidgetEvent),
    /// Whether the earbuds confirmed a noise mode chosen in a menu.
    NoiseMode(std::io::Result<()>),
    Reading(DeviceKind, u64, Result<BatteryReading, BatteryError>),
    Bluetooth(u64, std::io::Result<Vec<BluetoothReading>>),
    WindowsInputs(u64, bool, Vec<InputPeripheral>),
    Inputs(
        u64,
        devices::InputScan,
        Option<wireless_battery_monitor::preferences::CachedPhoneBattery>,
    ),
}

/// Presentation and device schedules are independent of battery protocols.
pub struct TrayApp {
    tray: Option<TrayIcon>,
    tray_pressed: Option<TrayIconId>,
    pending_menu: VecDeque<MenuEvent>,
    menu_due: Option<Instant>,
    fallback_update_deferred: bool,
    snapshot_save_pending: bool,
    tray_appearance: Option<Option<Rgb>>,
    tray_tooltip: String,
    tray_fallback: bool,
    fallback_icons: BTreeMap<String, (TrayIcon, WidgetReading, Rgb)>,
    history: crate::history::DeviceHistory,
    widget: Option<TaskbarWidget>,
    edge: Option<TaskbarWidget>,
    display_widgets: BTreeMap<(String, bool), Option<TaskbarWidget>>,
    bluetooth_failures: u8,
    bluetooth_pending: bool,
    next_bluetooth: Instant,
    next_inputs: Instant,
    inputs_pending: bool,
    device_change_due: Option<Instant>,
    rescan_built_in: [bool; 2],
    rescan_bluetooth: bool,
    rescan_inputs: bool,
    windows_inputs_pending: bool,
    rescan_windows_inputs: bool,
    diagnostic_scan: Option<String>,
    notifier: Option<Notifier>,
    refresh: MenuItem,
    details: MenuItem,
    settings_item: MenuItem,
    widget_menu: WidgetMenu,
    mute_menu: MuteMenu,
    noise_menu: NoiseMenu,
    alerts: [AlertTracker; 2],
    detected_alerts: BTreeMap<String, AlertTracker>,
    /// Kept while the earbuds are away, so taking them out again does not repeat an alert.
    earbud_alerts: BTreeMap<String, EarbudAlerts>,
    detected_returns: ReturnTracker,
    vibration_until: [Option<Instant>; 4],
    snapshot: LiveSnapshot,
    settings: Settings,
    alerts_muted: bool,
    details_process: Option<std::process::Child>,
    pending_details_page: Option<DetailsPage>,
    quit: MenuItem,
    proxy: EventLoopProxy<Event>,
    pending: [bool; 2],
    confirming_usb_disconnect: [bool; 2],
    quitting: bool,
    /// Set when the window starts an update and needs the monitor to close.
    exit_request: crate::runtime::ExitRequest,
    suspended: bool,
    epoch: u64,
    last_wall_check: u64,
    next_due: [Instant; 2],
    next_settings: Instant,
    startup_error: Option<String>,
    show_on_start: bool,
    update_check: Option<std::sync::mpsc::Receiver<std::io::Result<UpdateState>>>,
    next_update_check: Instant,
}

/// Tray menu items that pause alerts without opening GearDot.
struct MuteMenu {
    hour: MenuItem,
    session: MenuItem,
    resume: MenuItem,
}

impl MuteMenu {
    fn new(active: bool) -> Self {
        crate::taskbar::ALERTS_PAUSED.store(active, std::sync::atomic::Ordering::Relaxed);
        Self {
            hour: MenuItem::new("For 1 hour", true, None),
            session: MenuItem::new("Until GearDot exits", true, None),
            resume: MenuItem::new("Resume alerts", active, None),
        }
    }

    fn submenu(&self) -> Result<Submenu, tray_icon::menu::Error> {
        let submenu = Submenu::new("Mute alerts", true);
        submenu.append(&self.hour)?;
        submenu.append(&self.session)?;
        submenu.append(&PredefinedMenuItem::separator())?;
        submenu.append(&self.resume)?;
        Ok(submenu)
    }
}

/// Noise modes of the connected earbuds, without opening GearDot. The menu marks none of them,
/// because the mode can change on the phone or the earbuds at any time.
#[derive(Default)]
struct NoiseMenu {
    modes: NoiseModes,
    items: Vec<MenuItem>,
}

impl NoiseMenu {
    fn new(modes: NoiseModes) -> Self {
        Self {
            modes,
            items: modes
                .iter()
                .map(|(_, label)| MenuItem::new(label, true, None))
                .collect(),
        }
    }

    fn submenu(&self) -> Result<Submenu, tray_icon::menu::Error> {
        let submenu = Submenu::new("Noise control", true);
        for item in &self.items {
            submenu.append(item)?;
        }
        Ok(submenu)
    }

    fn selection(&self, id: &MenuId) -> Option<Action> {
        let index = self.items.iter().position(|item| item.id() == id)?;
        Some(self.modes[index].0)
    }
}

struct WidgetMenu {
    modes: [CheckMenuItem; 4],
    connections: CheckMenuItem,
    background: CheckMenuItem,
}

impl WidgetMenu {
    fn new(settings: &Settings) -> Self {
        Self {
            modes: TaskbarMode::ALL.map(|mode| {
                CheckMenuItem::new(mode.label(), true, mode == settings.taskbar_mode, None)
            }),
            connections: CheckMenuItem::new(
                "Connection icons",
                true,
                settings.connection_icons,
                None,
            ),
            background: CheckMenuItem::new("Background", true, settings.taskbar_background, None),
        }
    }

    fn submenu(&self) -> Result<Submenu, tray_icon::menu::Error> {
        let submenu = Submenu::new("Taskbar indicator", true);
        for item in &self.modes {
            submenu.append(item)?;
        }
        submenu.append(&PredefinedMenuItem::separator())?;
        submenu.append(&self.connections)?;
        submenu.append(&self.background)?;
        Ok(submenu)
    }

    fn selection(&self, id: &MenuId) -> Option<WidgetPreference> {
        if let Some(index) = self.modes.iter().position(|item| item.id() == id) {
            Some(WidgetPreference::Mode(TaskbarMode::ALL[index]))
        } else if self.connections.id() == id {
            Some(WidgetPreference::ConnectionIcons)
        } else if self.background.id() == id {
            Some(WidgetPreference::Background)
        } else {
            None
        }
    }

    fn sync(&self, settings: &Settings) {
        for (mode, item) in TaskbarMode::ALL.into_iter().zip(&self.modes) {
            item.set_checked(mode == settings.taskbar_mode);
        }
        self.connections.set_checked(settings.connection_icons);
        self.background.set_checked(settings.taskbar_background);
    }
}

impl TrayApp {
    pub fn run(show_on_start: bool) -> Result<(), Box<dyn std::error::Error>> {
        crate::runtime::log_crashes();
        let _ = Log::Monitor.event("lifecycle", concat!("Started v", env!("CARGO_PKG_VERSION")));
        let event_loop = EventLoop::<Event>::with_user_event().build()?;
        let proxy = event_loop.create_proxy();
        let menu_proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(move |event| {
            let _ = menu_proxy.send_event(Event::Menu(event));
        }));
        let tray_proxy = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = tray_proxy.send_event(Event::Tray(event));
        }));
        let settings = Settings::load();
        let snapshot = LiveSnapshot {
            monitor_session: new_monitor_session(),
            recent_connections: LiveSnapshot::load().recent_connections,
            refresh_seconds: settings.refresh_seconds,
            device_intervals: DeviceKind::ALL.map(|k| settings.poll_seconds(k)),
            ..Default::default()
        };
        let _ = snapshot.save();
        let now = Instant::now();
        let mut app = Self {
            tray: None,
            tray_pressed: None,
            pending_menu: VecDeque::new(),
            menu_due: None,
            fallback_update_deferred: false,
            snapshot_save_pending: false,
            widget: None,
            edge: None,
            display_widgets: BTreeMap::new(),
            bluetooth_failures: 0,
            bluetooth_pending: false,
            next_bluetooth: now,
            next_inputs: now,
            inputs_pending: false,
            device_change_due: None,
            rescan_built_in: [false; 2],
            rescan_bluetooth: false,
            rescan_inputs: false,
            windows_inputs_pending: false,
            rescan_windows_inputs: false,
            diagnostic_scan: None,
            notifier: None,
            update_check: None,
            // Leave startup to the device scans before looking for updates.
            next_update_check: Instant::now() + Duration::from_secs(60),
            tray_appearance: None,
            tray_tooltip: String::new(),
            tray_fallback: false,
            fallback_icons: BTreeMap::new(),
            history: crate::history::DeviceHistory::load(unix_now()),
            refresh: MenuItem::new("Refresh now", true, None),
            details: MenuItem::new("Devices", true, None),
            settings_item: MenuItem::new("Settings", true, None),
            widget_menu: WidgetMenu::new(&settings),
            mute_menu: MuteMenu::new(
                TemporaryMute::load().active(unix_now(), &snapshot.monitor_session),
            ),
            noise_menu: NoiseMenu::default(),
            alerts: std::array::from_fn(|_| AlertTracker::default()),
            detected_alerts: BTreeMap::new(),
            earbud_alerts: BTreeMap::new(),
            detected_returns: ReturnTracker::default(),
            vibration_until: [None; 4],
            alerts_muted: settings.battery_alerts_muted
                || TemporaryMute::load().active(unix_now(), &snapshot.monitor_session),
            snapshot,
            settings,
            details_process: None,
            pending_details_page: None,
            quit: MenuItem::new("Exit", true, None),
            proxy,
            pending: [false; 2],
            confirming_usb_disconnect: [false; 2],
            quitting: false,
            exit_request: crate::runtime::ExitRequest::listen(),
            suspended: false,
            epoch: 0,
            last_wall_check: unix_now(),
            next_due: [now; 2],
            next_settings: now,
            startup_error: None,
            show_on_start,
        };
        let event_result = event_loop.run_app(&mut app);
        if app.quitting {
            app.finish_details_exit();
        }
        let _ = app.history.flush(unix_now(), true);
        app.snapshot.monitor_session.clear();
        for reading in &mut app.snapshot.devices {
            reading.stale = true;
            reading.checked_at = 0;
            reading.message = "Monitor exited.".into();
        }
        app.snapshot.bluetooth.clear();
        app.snapshot.input_peripherals.clear();
        let _ = app.snapshot.save();
        let _ = Log::Monitor.event("lifecycle", "Exited");
        event_result?;
        if let Some(error) = app.startup_error {
            return Err(std::io::Error::other(error).into());
        }
        Ok(())
    }

    fn tray_menu(&self) -> Result<Menu, tray_icon::menu::Error> {
        let menu = Menu::new();
        menu.append(&self.details)?;
        menu.append(&self.settings_item)?;
        menu.append(&self.refresh)?;
        if !self.noise_menu.modes.is_empty() {
            menu.append(&self.noise_menu.submenu()?)?;
        }
        menu.append(&self.widget_menu.submenu()?)?;
        menu.append(&self.mute_menu.submenu()?)?;
        menu.append(&self.quit)?;
        Ok(menu)
    }

    fn create_tray(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.tray = Some(
            TrayIconBuilder::new()
                .with_menu(Box::new(self.tray_menu()?))
                .with_tooltip("GearDot · checking for devices")
                .with_menu_on_left_click(false)
                .with_icon(BatteryIcon::render(None)?)
                .build()?,
        );
        let proxy = self.proxy.clone();
        self.widget = TaskbarWidget::new(self.settings.widget_options(), false, move |event| {
            let _ = proxy.send_event(Event::Widget(event));
        });
        let proxy = self.proxy.clone();
        self.edge = TaskbarWidget::new(self.settings.slider_options(), true, move |event| {
            let _ = proxy.send_event(Event::Widget(event));
        });
        self.notifier = Some(Notifier::new());
        self.finish_update();
        self.update_ui();
        Ok(())
    }

    fn change_widget_preference(&mut self, preference: WidgetPreference) {
        let mut updated = Settings::load();
        preference.apply(&mut updated);
        if let Err(error) = updated.save() {
            let _ = Log::Monitor.event(
                "settings",
                &format!("Could not save widget settings: {error}"),
            );
        }
        self.refresh_settings(Instant::now());
        self.widget_menu.sync(&self.settings);
    }

    fn apply_menu(&mut self, event_loop: &ActiveEventLoop, event: MenuEvent) {
        if event.id() == self.quit.id() {
            self.exit(event_loop);
        } else if event.id() == self.refresh.id() {
            self.refresh_now();
        } else if event.id() == self.details.id() {
            self.open_details(DetailsPage::Devices);
        } else if event.id() == self.settings_item.id() {
            self.open_details(DetailsPage::Settings);
        } else if let Some(preference) = self.widget_menu.selection(event.id()) {
            self.change_widget_preference(preference);
        } else if let Some(mode) = self.noise_menu.selection(event.id()) {
            self.set_noise_mode(mode);
        } else if event.id() == self.mute_menu.hour.id() {
            self.mute_from_menu(MuteChoice::Hour);
        } else if event.id() == self.mute_menu.session.id() {
            self.mute_from_menu(MuteChoice::Session);
        } else if event.id() == self.mute_menu.resume.id() {
            self.mute_from_menu(MuteChoice::Resume);
        }
    }

    /// The one connected pair whose noise mode the menus can change, and its modes.
    fn noise_earbuds(&self) -> Option<(String, NoiseModes)> {
        let modes = std::cell::Cell::new(NoiseControl::Unavailable.modes());
        self.snapshot
            .only_bluetooth_device(&self.settings, unix_now(), |name| {
                let offered = NoiseControl::for_model(name).modes();
                if !offered.is_empty() {
                    modes.set(offered);
                }
                !offered.is_empty()
            })
            .map(|id| (id, modes.get()))
    }

    /// Offers the noise modes in the menus while earbuds that have them are connected.
    fn sync_noise_menu(&mut self) {
        let modes = self.noise_earbuds().map_or(&[][..], |(_, modes)| modes);
        *crate::taskbar::NOISE_MODES
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = modes;
        // Replacing a menu that is open, or was just used, would lose the choice made in it.
        if modes == self.noise_menu.modes
            || self.menu_due.is_some()
            || crate::runtime::in_menu_mode()
        {
            return;
        }
        self.noise_menu = NoiseMenu::new(modes);
        let fallback = self.fallback_icons.values().map(|(icon, ..)| icon);
        for icon in self.tray.iter().chain(fallback) {
            if let Ok(menu) = self.tray_menu() {
                icon.set_menu(Some(Box::new(menu)));
            }
        }
    }

    fn set_noise_mode(&mut self, mode: Action) {
        let earbuds = self.noise_earbuds();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let result = earbuds
                .ok_or_else(|| std::io::Error::other("The earbuds are no longer connected"))
                .and_then(|(id, _)| crate::earbud_actions::request(&id, mode))
                .map(|_| ());
            let _ = proxy.send_event(Event::NoiseMode(result));
        });
    }

    /// The tray icon and the taskbar and slider widgets offer the same mute choices.
    fn mute_from_menu(&mut self, choice: MuteChoice) {
        self.set_temporary_mute(match choice {
            MuteChoice::Hour => TemporaryMute::Until(unix_now() + 3600),
            MuteChoice::Session => TemporaryMute::Session(self.snapshot.monitor_session.clone()),
            MuteChoice::Resume => TemporaryMute::Off,
        });
    }

    /// Applies a temporary mute chosen from the tray menu at once.
    fn set_temporary_mute(&mut self, mute: TemporaryMute) {
        if let Err(error) = mute.save() {
            let _ = Log::Monitor.event("alerts", &format!("Could not change mute: {error}"));
            return;
        }
        let active = mute.active(unix_now(), &self.snapshot.monitor_session);
        self.mute_menu.resume.set_enabled(active);
        crate::taskbar::ALERTS_PAUSED.store(active, std::sync::atomic::Ordering::Relaxed);
        self.alerts_muted = self.settings.battery_alerts_muted || active;
        if active {
            if let Some(notifier) = self.notifier.as_mut() {
                notifier.clear();
            }
        }
        let _ = Log::Monitor.event(
            "alerts",
            if active {
                "Alerts paused"
            } else {
                "Alerts resumed"
            },
        );
    }

    fn publish_snapshot(&mut self) {
        if let Err(error) = self.snapshot.save() {
            if !self.snapshot_save_pending {
                let _ = Log::Monitor.event(
                    "snapshot",
                    &format!("Could not publish device data: {error}"),
                );
            }
            self.snapshot_save_pending = true;
        } else {
            self.snapshot_save_pending = false;
        }
    }

    fn open_details(&mut self, page: DetailsPage) {
        self.pending_details_page = Some(page);
        self.route_details_request(false);
    }

    fn route_details_request(&mut self, already_opening: bool) {
        let Some(page) = self.pending_details_page else {
            return;
        };
        if crate::runtime::focus_details(page) {
            self.pending_details_page = None;
            return;
        }
        if self
            .details_process
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
        {
            return;
        }
        self.pending_details_page = None;
        if already_opening {
            return;
        }
        if let Ok(exe) = std::env::current_exe() {
            let arg = match page {
                DetailsPage::Devices => "--details",
                DetailsPage::Settings => "--settings",
            };
            self.details_process = std::process::Command::new(exe).arg(arg).spawn().ok();
        }
    }

    fn request(&mut self, kind: DeviceKind) {
        let index = kind.index();
        if self.pending[index] || self.quitting || self.suspended {
            return;
        }
        self.pending[index] = true;
        self.rescan_built_in[index] = false;
        self.refresh.set_enabled(false);
        let proxy = self.proxy.clone();
        let epoch = self.epoch;
        // Distinct devices do not delay one another while disconnected or asleep.
        std::thread::spawn(move || {
            let reading = devices::read(kind).or_else(|error| {
                if kind == DeviceKind::Headset && error != BatteryError::ReceiverNotFound {
                    return crate::driver_bridge::g435_fallback().ok_or(error);
                }
                Err(error)
            });
            let _ = proxy.send_event(Event::Reading(kind, epoch, reading));
        });
    }

    fn request_bluetooth(&mut self) {
        if self.bluetooth_pending || self.suspended || self.quitting {
            return;
        }
        self.bluetooth_pending = true;
        self.rescan_bluetooth = false;
        let proxy = self.proxy.clone();
        let epoch = self.epoch;
        if let Err(error) = std::thread::Builder::new()
            .name("bluetooth-probe".into())
            .spawn(move || {
                let _ = proxy.send_event(Event::Bluetooth(epoch, bluetooth::probe()));
            })
        {
            self.bluetooth_pending = false;
            self.next_bluetooth = Instant::now() + Duration::from_secs(30);
            self.snapshot.bluetooth_error = Some(error.to_string());
            let _ = Log::Monitor.event("bluetooth", &error.to_string());
        }
    }

    fn request_inputs(&mut self) {
        if self.inputs_pending || self.suspended || self.quitting {
            return;
        }
        self.inputs_pending = true;
        self.rescan_inputs = false;
        let proxy = self.proxy.clone();
        let epoch = self.epoch;
        let calibrations = self.settings.hid_calibrations.clone();
        let read_older_g435 = self.settings.read_older_g435;
        if let Err(error) = std::thread::Builder::new()
            .name("input-probe".into())
            .spawn(move || {
                let mut scan = devices::connected_inputs();
                let _ = proxy.send_event(Event::WindowsInputs(epoch, false, scan.devices.clone()));
                let cached_phone = crate::driver_bridge::poll(&mut scan.devices, read_older_g435);
                crate::hid_discovery::apply(&mut scan.devices, &calibrations);
                let _ = proxy.send_event(Event::Inputs(epoch, scan, cached_phone));
            })
        {
            self.inputs_pending = false;
            self.next_inputs = Instant::now() + Duration::from_secs(12);
            self.snapshot.inputs_hid_error = Some(error.to_string());
            let _ = Log::Monitor.event("device driver", &error.to_string());
        }
    }

    fn request_windows_inputs(&mut self) {
        self.rescan_windows_inputs = false;
        let proxy = self.proxy.clone();
        let epoch = self.epoch;
        self.windows_inputs_pending = std::thread::Builder::new()
            .name("windows-device-inventory".into())
            .spawn(move || {
                let devices = devices::connected_inputs().devices;
                let _ = proxy.send_event(Event::WindowsInputs(epoch, true, devices));
            })
            .is_ok();
    }

    fn refresh_now(&mut self) {
        self.device_change_due = None;
        self.rescan_built_in = [true; 2];
        self.rescan_bluetooth = true;
        self.rescan_inputs = true;
        for kind in DeviceKind::ALL {
            self.request(kind);
        }
        self.request_bluetooth();
        self.request_inputs();
    }

    fn finish_diagnostic_scan(&mut self) {
        if self.suspended
            || self.quitting
            || self
                .pending
                .iter()
                .chain(&self.rescan_built_in)
                .any(|pending| *pending)
            || self.bluetooth_pending
            || self.rescan_bluetooth
            || self.inputs_pending
            || self.rescan_inputs
        {
            return;
        }
        if let Some(id) = self.diagnostic_scan.take() {
            self.snapshot.completed_diagnostic_scan = id;
            self.publish_snapshot();
        }
    }

    fn refresh_settings(&mut self, now: Instant) {
        self.next_settings = now + SETTINGS_CHECK;
        self.route_details_request(true);
        if self.snapshot_save_pending {
            self.publish_snapshot();
        }
        if !crate::runtime::in_menu_mode() {
            if let Some(tray) = self.tray.as_ref().filter(|tray| tray.rect().is_none()) {
                let _ = tray.set_visible(true);
            }
        }
        let wall = unix_now();
        if wall.saturating_sub(self.last_wall_check) > 20 {
            self.resume_devices();
        }
        self.last_wall_check = wall;
        if let Ok(dir) = live_data_dir() {
            if std::fs::remove_file(dir.join("refresh.request")).is_ok() {
                self.refresh_now();
            }
        }
        if let Some(id) = take_diagnostic_scan_request() {
            self.diagnostic_scan = Some(id);
            self.refresh_now();
            self.finish_diagnostic_scan();
        }
        let updated = Settings::load();
        let paused = TemporaryMute::load().active(wall, &self.snapshot.monitor_session);
        // An hour-long mute ends on its own; keep "Resume alerts" in step.
        self.mute_menu.resume.set_enabled(paused);
        crate::taskbar::ALERTS_PAUSED.store(paused, std::sync::atomic::Ordering::Relaxed);
        let muted = updated.battery_alerts_muted || paused;
        if muted && !self.alerts_muted {
            if let Some(notifier) = self.notifier.as_mut() {
                notifier.clear();
            }
        }
        self.alerts_muted = muted;
        if updated != self.settings {
            if updated.hid_calibrations != self.settings.hid_calibrations
                || updated.read_older_g435 != self.settings.read_older_g435
            {
                self.rescan_inputs = true;
            }
            let interval_changed = updated.refresh_seconds != self.settings.refresh_seconds
                || updated.profiles != self.settings.profiles;
            let unchanged = |id: &str| {
                use wireless_battery_monitor::preferences::DetectedAlerts;
                DetectedAlerts::from(self.settings.battery_profile_for(id))
                    == DetectedAlerts::from(updated.battery_profile_for(id))
            };
            self.detected_alerts.retain(|id, _| unchanged(id));
            self.earbud_alerts.retain(|id, _| unchanged(id));
            for kind in DeviceKind::ALL {
                if self.settings.profile(kind) != updated.profile(kind) {
                    self.alerts[kind.index()] = AlertTracker::default();
                }
            }
            self.settings = updated;
            self.widget_menu.sync(&self.settings);
            let _ = Log::Monitor.event("settings", "Preferences applied");
            self.snapshot.refresh_seconds = self.settings.refresh_seconds;
            self.snapshot.device_intervals = DeviceKind::ALL.map(|k| self.settings.poll_seconds(k));
            self.publish_snapshot();
            if interval_changed {
                for (i, due) in self.next_due.iter_mut().enumerate() {
                    if !self.pending[i] {
                        *due = now;
                    }
                }
            }
            self.update_ui();
        }
        self.sync_noise_menu();
        self.poll_update_check(now);
        if let Some(notifier) = self.notifier.as_mut() {
            notifier.tick();
        }
    }

    /// Removes the installer of an update from About, and says once what became of the update.
    fn finish_update(&mut self) {
        crate::update_check::remove_download_after_start();
        let mut state = UpdateState::load();
        let Some((version, installed)) = state.finish_installing(env!("CARGO_PKG_VERSION")) else {
            return;
        };
        let _ = state.save();
        let (title, text) = if installed {
            (
                "GearDot was updated",
                concat!("This is GearDot ", env!("CARGO_PKG_VERSION"), ".").to_owned(),
            )
        } else {
            (
                "GearDot was not updated",
                format!("GearDot {version} could not be installed. Open About to try again."),
            )
        };
        let _ = Log::Monitor.event("update", &format!("{title}: {version}"));
        if let Some(notifier) = self.notifier.as_mut() {
            notifier.show(title, &text, installed, self.settings.notification_sound);
        }
    }

    /// Starts the release check when due, and announces each new version once.
    fn poll_update_check(&mut self, now: Instant) {
        if let Some(receiver) = &self.update_check {
            match receiver.try_recv() {
                Ok(Ok(mut state)) => {
                    self.update_check = None;
                    let current = env!("CARGO_PKG_VERSION");
                    if let Some(version) = state.to_announce(current).map(str::to_owned) {
                        if let Some(notifier) = self.notifier.as_mut() {
                            notifier.show(
                                "GearDot update available",
                                &format!("GearDot {version} is ready. Open About to get it."),
                                true,
                                self.settings.notification_sound,
                            );
                        }
                        state.notified = Some(version);
                        let _ = state.save();
                    }
                }
                Ok(Err(error)) => {
                    self.update_check = None;
                    let _ = Log::Monitor.event("update", &format!("Check failed: {error}"));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.update_check = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            return;
        }
        if !self.settings.check_for_updates || now < self.next_update_check {
            return;
        }
        self.next_update_check = now + Duration::from_secs(60 * 60);
        let wall = unix_now();
        if !UpdateState::load().due(wall) {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(crate::update_check::check_and_record(wall));
        });
        self.update_check = Some(receiver);
    }

    fn apply_reading(&mut self, kind: DeviceKind, result: Result<BatteryReading, BatteryError>) {
        let index = kind.index();
        self.pending[index] = false;
        self.refresh.set_enabled(!self.pending.iter().any(|v| *v));
        let now = unix_now();
        if matches!(&result, Err(error) if !matches!(error, BatteryError::ReceiverNotFound))
            && self.snapshot.devices[index].online()
            && !self.confirming_usb_disconnect[index]
        {
            self.confirming_usb_disconnect[index] = true;
            self.next_due[index] =
                Instant::now() + Duration::from_secs(self.settings.reconnect_seconds());
            let _ = Log::Monitor.event(
                "device",
                &format!("{}: battery response missed; checking again", kind.name()),
            );
            return;
        }
        self.confirming_usb_disconnect[index] = false;
        let profile = self.settings.profile(kind);
        let mut delay = Duration::from_secs(self.settings.poll_seconds(kind));
        let status = match result {
            Ok(reading) => {
                if let Some(alert) = self.alerts[index]
                    .observe_profile(reading, profile)
                    .filter(|_| !self.settings.is_linked(kind.profile_id()))
                {
                    let _ = Log::Monitor.event("alert", &format!("{}: {:?}", kind.name(), alert));
                    if let Some(notifier) = self.notifier.as_mut().filter(|_| !self.alerts_muted) {
                        match alert {
                            Alert::Low => notifier.show(
                                "Low battery",
                                &format!(
                                    "{}: {}{}%. Time to charge.",
                                    self.settings.device_name(kind),
                                    if reading.estimated() { "~" } else { "" },
                                    reading.percentage()
                                ),
                                false,
                                self.settings.notification_sound,
                            ),
                            Alert::Full => notifier.show(
                                "Battery full",
                                &format!(
                                    "{} is fully charged (100%).",
                                    self.settings.device_name(kind)
                                ),
                                true,
                                self.settings.notification_sound,
                            ),
                        }
                    }
                }
                // Charge progress is refreshed at least every 15 seconds.
                if reading.charging() == Some(true) && reading.percentage() < 100 {
                    delay = delay.min(Duration::from_secs(self.settings.charge_seconds()));
                }
                LiveReading::from_reading(reading, now)
            }
            Err(error) => {
                delay = Duration::from_secs(self.settings.reconnect_seconds());
                self.alerts[index].disconnected();
                // Without its receiver the device is gone. Otherwise it is probably asleep.
                let gone = matches!(error, BatteryError::ReceiverNotFound);
                let keep = !gone && self.settings.keeps_last_level(kind.sleeps());
                let previous = &self.snapshot.devices[index];
                let last = previous.last_known(now).filter(|_| keep);
                LiveReading {
                    message: error.to_string(),
                    ..last.unwrap_or(LiveReading {
                        checked_at: now,
                        estimated: kind == DeviceKind::Headset,
                        ..Default::default()
                    })
                }
            }
        };
        self.next_due[index] = Instant::now() + delay;
        let previous = &self.snapshot.devices[index];
        if !self.alerts_muted
            && self.settings.connection_alerts
            && !self.settings.is_linked(kind.profile_id())
            && previous.checked_at != 0
            && !previous.message.is_empty()
            && previous.away(kind.sleeps(), now)
            && status.online()
        {
            if let (Some(level), Some(notifier)) = (status.level, self.notifier.as_mut()) {
                let name = self.settings.device_name(kind);
                let prefix = if status.estimated { "~" } else { "" };
                notifier.show(
                    "Device connected",
                    &format!("{name} · {prefix}{level}%"),
                    true,
                    self.settings.notification_sound,
                );
            }
        }
        if previous.level.is_some() != status.level.is_some()
            || previous.stale != status.stale
            || previous.charging != status.charging
            || previous.message != status.message
        {
            let label = if status.level.is_none() {
                "Unavailable"
            } else {
                status.state_label()
            };
            let _ = Log::Monitor.event("device", &format!("{}: {}", kind.name(), label));
        }
        self.snapshot.devices[index] = status;
        self.publish_snapshot();
        self.update_ui();
        if self.settings.is_linked(kind.profile_id()) {
            self.update_detected_alerts(now);
        }
    }

    fn update_detected_alerts(&mut self, now: u64) {
        let mut connected = BTreeSet::new();
        self.detected_returns.begin(now);
        let mut notifications = Vec::new();

        for reading in widget_readings(&self.settings, &self.snapshot, now) {
            if DeviceKind::ALL
                .into_iter()
                .any(|kind| kind.profile_id() == reading.id)
                && !self.settings.is_linked(&reading.id)
            {
                continue;
            }
            let profile = self.settings.battery_profile_for(&reading.id);
            connected.insert(reading.id.clone());
            let (read_at, sleeps) = (reading.checked_at, reading.glyph.sleeps());
            if !reading.unavailable
                && !self.settings.is_linked(&reading.id)
                && self
                    .detected_returns
                    .returned(&reading.id, read_at, sleeps, now)
                && !reading.stale
                && self.settings.connection_alerts
            {
                notifications.push(("Device connected", reading.battery_summary()));
            }
            let tracker = self.detected_alerts.entry(reading.id.clone()).or_default();
            if reading.stale {
                continue;
            }
            if let Some(parts) = reading.earbuds {
                let alerts = self.earbud_alerts.entry(reading.id.clone()).or_default();
                let low = alerts.observe(parts, profile);
                if !low.is_empty() {
                    let text = format!("{}: {}", reading.name, low.join(", "));
                    notifications.push(("Low battery", text));
                }
            }
            let alert = if reading.unavailable {
                let status = match reading.coarse {
                    Some("Empty") => wireless_battery_monitor::preferences::InputStatus::Empty,
                    Some("Low") => wireless_battery_monitor::preferences::InputStatus::Low,
                    Some("Medium") => wireless_battery_monitor::preferences::InputStatus::Medium,
                    Some("Full") => wireless_battery_monitor::preferences::InputStatus::Full,
                    _ => continue,
                };
                tracker.observe_coarse(status, profile)
            } else {
                tracker.observe_telemetry(
                    reading.level,
                    reading.charge_known.then_some(reading.charging),
                    reading.estimated,
                    profile,
                )
            };
            // The alert for the side or the case itself says more than one for the pair.
            let named = reading
                .earbuds
                .is_some_and(|parts| parts.explain(reading.level));
            if let Some(alert) = alert.filter(|alert| *alert != Alert::Low || !named) {
                let title = if alert == Alert::Low {
                    "Low battery"
                } else {
                    "Battery full"
                };
                notifications.push((title, reading.battery_summary()));
                if alert == Alert::Low && self.settings.controller_vibration && !self.alerts_muted {
                    if let Some(slot) = reading
                        .id
                        .strip_prefix("xinput-")
                        .and_then(|s| s.parse::<usize>().ok())
                        .filter(|&slot| slot < self.vibration_until.len())
                    {
                        self.set_controller_vibration(slot, true);
                    }
                }
            }
        }
        self.detected_alerts
            .retain(|id, _| connected.contains(id.as_str()));
        if let Some(notifier) = self.notifier.as_mut().filter(|_| !self.alerts_muted) {
            for (title, message) in notifications {
                notifier.show(
                    title,
                    &message,
                    title == "Device connected",
                    self.settings.notification_sound,
                );
            }
        }
    }

    fn set_controller_vibration(&mut self, slot: usize, on: bool) {
        use windows_sys::Win32::UI::Input::XboxController::{XInputSetState, XINPUT_VIBRATION};
        let motors = XINPUT_VIBRATION {
            wLeftMotorSpeed: if on { 16_000 } else { 0 },
            wRightMotorSpeed: if on { 9_000 } else { 0 },
        };
        let sent = unsafe { XInputSetState(slot as u32, &motors) } == 0;
        self.vibration_until[slot] =
            (on && sent).then(|| Instant::now() + Duration::from_millis(250));
    }

    fn stop_controller_vibration(&mut self) {
        for slot in 0..self.vibration_until.len() {
            if self.vibration_until[slot].is_some() {
                self.set_controller_vibration(slot, false);
            }
        }
    }

    fn update_widget_surfaces(&mut self, readings: &[WidgetReading]) {
        use crate::taskbar::displays;
        let mut taskbar_options = self.settings.widget_options();
        let mut edge_options = self.settings.slider_options();
        let battery = readings_for_display(readings, &self.settings, false);
        let edge = readings_for_display(readings, &self.settings, true);
        let is_independent = self.settings.independent_displays;
        let active_displays = if is_independent {
            displays()
        } else {
            Vec::new()
        };
        self.tray_fallback = false;
        if is_independent {
            taskbar_options.taskbar = false;
            edge_options.edge = false;
        }
        if let Some(widget) = self.widget.as_mut() {
            widget.update(battery.clone(), taskbar_options);
            self.tray_fallback = !is_independent && widget.fallback_active();
        } else {
            self.tray_fallback = !is_independent && taskbar_options.taskbar;
        }
        if let Some(widget) = self.edge.as_mut() {
            widget.update(edge.clone(), edge_options);
        }
        if !is_independent {
            self.display_widgets.clear();
        } else {
            let base = self.settings.widget_options();
            let edge_base = self.settings.slider_options();
            let mut active = BTreeSet::new();
            for display in active_displays {
                let prefs = self
                    .settings
                    .display_settings_for(&display.id, display.primary);
                let taskbar = prefs.taskbar_options(base);
                let slider = prefs.edge_options(edge_base);
                for (is_edge, options) in [(false, taskbar), (true, slider)] {
                    let enabled = if is_edge {
                        options.edge
                    } else {
                        options.taskbar
                    };
                    if !enabled {
                        continue;
                    }
                    let key = (display.id.clone(), is_edge);
                    active.insert(key.clone());
                    let widget = self.display_widgets.entry(key).or_insert_with(|| {
                        let proxy = self.proxy.clone();
                        let id = display.id.clone();
                        let mut initial = options;
                        initial.taskbar = false;
                        initial.edge = false;
                        TaskbarWidget::new(initial, is_edge, move |event| {
                            let event = match event {
                                WidgetEvent::Preference(_) | WidgetEvent::TaskbarFallback => {
                                    Event::DisplayWidget(id.clone(), event)
                                }
                                _ => Event::Widget(event),
                            };
                            let _ = proxy.send_event(event);
                        })
                    });
                    let values = if is_edge {
                        edge.clone()
                    } else {
                        battery.clone()
                    };
                    let fallback = if let Some(widget) = widget {
                        widget.bind_display(&display);
                        widget.update(values, options);
                        widget.fallback_active()
                    } else {
                        !is_edge
                    };
                    if !is_edge && fallback {
                        self.tray_fallback = true;
                    }
                }
            }
            self.display_widgets
                .retain(|key, widget| active.contains(key) && widget.is_some());
        }
        self.update_fallback_icons(battery);
    }

    fn update_ui(&mut self) {
        let now = unix_now();
        let readings = widget_readings(&self.settings, &self.snapshot, now);
        if self.snapshot.remember_connections(
            now,
            readings
                .iter()
                .filter(|reading| !reading.stale && !self.settings.is_linked(&reading.id))
                .map(
                    |reading| wireless_battery_monitor::preferences::RecentConnection {
                        id: reading.id.clone(),
                        name: reading.name.clone(),
                        kind: reading.glyph.label().into(),
                        connection: reading.connection,
                        seen: now,
                    },
                ),
        ) {
            self.publish_snapshot();
        }
        if self.settings.battery_history {
            for reading in readings.iter().filter(|r| !r.unavailable && !r.stale) {
                let charging = reading
                    .charge_known
                    .then_some(reading.charging || reading.full);
                self.history.record(
                    &reading.id,
                    crate::history::Sample {
                        at: reading.checked_at,
                        percent: reading.level,
                        millivolts: 0,
                        charging,
                    },
                    now,
                );
            }
            if let Err(error) = self.history.flush(now, false) {
                let _ = Log::Monitor.event("battery history", &error.to_string());
            }
        }
        self.update_widget_surfaces(&readings);
        if let Some(tray) = &self.tray {
            let target = self.settings.tray_device.as_deref();
            let selected = tray_reading(&readings, target, |reading| {
                (
                    reading.id.as_str(),
                    (!reading.unavailable && !reading.stale).then_some(reading.level),
                )
            });
            let warning = readings.iter().any(|r| r.low());
            let light = crate::taskbar::light_taskbar();
            let palette = Palette::for_theme(light);
            let appearance = if warning {
                Some(palette.low)
            } else {
                selected
                    .map(|r| palette.battery_colour(r.level, r.low_threshold, r.charging, r.full))
            };
            if self.tray_appearance != Some(appearance) {
                if let Ok(icon) = BatteryIcon::render(appearance) {
                    if tray.set_icon(Some(icon)).is_ok() {
                        self.tray_appearance = Some(appearance);
                    }
                }
            }
            let tooltip = match (target, selected) {
                (Some(id), Some(reading)) if reading.id == id => reading.battery_summary(),
                (Some(_), Some(reading)) => {
                    format!("{}\nSelected device unavailable", reading.battery_summary())
                }
                (Some(_), None) => "GearDot · selected device unavailable".into(),
                (None, _) if !readings.is_empty() => readings
                    .iter()
                    .map(WidgetReading::battery_summary)
                    .collect::<Vec<_>>()
                    .join("\n"),
                (None, _) => "GearDot · waiting for a device".into(),
            };
            let tooltip: String = tooltip.chars().take(120).collect();
            if self.tray_tooltip != tooltip && tray.set_tooltip(Some(&tooltip)).is_ok() {
                self.tray_tooltip = tooltip;
            }
        }
    }

    fn update_fallback_icons(&mut self, readings: Vec<WidgetReading>) {
        // A native tray popup can pump events while it still owns its icon's window.
        if self.menu_due.is_some() || crate::runtime::in_menu_mode() {
            self.fallback_update_deferred = true;
            return;
        }
        self.fallback_update_deferred = false;
        if !self.tray_fallback || !self.settings.taskbar_widget {
            self.fallback_icons.clear();
            return;
        }
        let light = crate::taskbar::light_taskbar();
        let palette = Palette::for_theme(light);
        // Leave a bounded number of native icons even if a machine has many peripherals.
        let readings = readings.into_iter().take(24).collect::<Vec<_>>();
        self.fallback_icons
            .retain(|id, _| readings.iter().any(|r| &r.id == id));
        for reading in readings {
            let level = (!reading.unavailable).then_some(reading.level);
            let colour = if reading.stale || reading.unavailable {
                palette.muted
            } else {
                palette.battery_colour(
                    reading.level,
                    reading.low_threshold,
                    reading.charging,
                    reading.full,
                )
            };
            let charge = reading
                .shows_charge()
                .then(|| crate::icon::taskbar_charge_ink(light));
            let tooltip: String = reading.battery_summary().chars().take(60).collect();
            if let Some((icon, previous, previous_colour)) =
                self.fallback_icons.get_mut(&reading.id)
            {
                if reading.level != previous.level
                    || reading.unavailable != previous.unavailable
                    || reading.shows_charge() != previous.shows_charge()
                    || colour != *previous_colour
                {
                    if let Ok(level_icon) = BatteryIcon::render_level(
                        level,
                        colour,
                        palette.surface,
                        palette.border,
                        charge,
                    ) {
                        if icon.set_icon(Some(level_icon)).is_ok() {
                            *previous_colour = colour;
                            previous.level = reading.level;
                            previous.unavailable = reading.unavailable;
                            previous.charging = reading.charging;
                            previous.full = reading.full;
                            previous.stale = reading.stale;
                        }
                    }
                }
                if (previous.name != reading.name
                    || previous.detail != reading.detail
                    || previous.earbuds != reading.earbuds)
                    && icon.set_tooltip(Some(&tooltip)).is_ok()
                {
                    previous.name.clone_from(&reading.name);
                    previous.detail.clone_from(&reading.detail);
                    previous.earbuds = reading.earbuds;
                }
            } else if let (Ok(level_icon), Ok(menu)) = (
                BatteryIcon::render_level(level, colour, palette.surface, palette.border, charge),
                self.tray_menu(),
            ) {
                if let Ok(icon) = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_menu_on_left_click(false)
                    .with_icon(level_icon)
                    .with_tooltip(tooltip)
                    .build()
                {
                    self.fallback_icons
                        .insert(reading.id.clone(), (icon, reading, colour));
                }
            }
        }
    }

    fn suspend_devices(&mut self) {
        if self.suspended {
            return;
        }
        self.suspended = true;
        self.stop_controller_vibration();
        self.device_change_due = None;
        self.snapshot.bluetooth.clear();
        self.snapshot.input_peripherals.clear();
        if let Some(notifier) = self.notifier.as_mut() {
            notifier.clear();
        }
        self.epoch = self.epoch.wrapping_add(1);
        self.confirming_usb_disconnect = [false; 2];
        for alert in &mut self.alerts {
            alert.disconnected();
        }
        for reading in &mut self.snapshot.devices {
            reading.stale = true;
            reading.charging = None;
            reading.message = "System suspended".into();
        }
        self.publish_snapshot();
        let _ = Log::Monitor.event("power", "Suspended; readings invalidated");
        self.update_ui();
    }

    fn resume_devices(&mut self) {
        self.suspended = false;
        self.epoch = self.epoch.wrapping_add(1);
        self.confirming_usb_disconnect = [false; 2];
        for alert in &mut self.alerts {
            alert.disconnected();
        }
        for reading in &mut self.snapshot.devices {
            reading.stale = true;
            reading.charging = None;
            reading.message = "Reconnecting after sleep".into();
        }
        self.next_due = [Instant::now(); 2];
        self.last_wall_check = unix_now();
        self.publish_snapshot();
        let _ = Log::Monitor.event("power", "Resumed; refreshing devices");
        self.update_ui();
        self.refresh_now();
    }

    fn exit(&mut self, event_loop: &ActiveEventLoop) {
        self.quitting = true;
        self.stop_controller_vibration();
        self.pending_details_page = None;
        crate::runtime::close_details_window();
        event_loop.exit();
    }

    fn finish_details_exit(&mut self) {
        let Some(child) = self.details_process.as_mut() else {
            return;
        };
        let deadline = Instant::now() + Duration::from_millis(600);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if Instant::now() < deadline => {
                    // The child may have been starting when Exit was chosen.
                    crate::runtime::close_details_window();
                    std::thread::sleep(Duration::from_millis(25));
                }
                _ => {
                    // Only terminate the details process this monitor launched.
                    if child.kill().is_ok() {
                        let _ = child.wait();
                    }
                    return;
                }
            }
        }
    }
}

impl ApplicationHandler<Event> for TrayApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.tray.is_none() {
            if let Err(error) = self.create_tray() {
                self.startup_error = Some(error.to_string());
                event_loop.exit();
                return;
            }
            self.refresh_now();
            if std::mem::take(&mut self.show_on_start) {
                self.open_details(DetailsPage::Devices);
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            Event::Menu(event) => {
                self.tray_pressed = None;
                self.pending_menu.push_back(event);
                self.menu_due = Some(Instant::now() + MENU_SETTLE);
            }
            Event::Tray(TrayIconEvent::Click {
                id,
                button: MouseButton::Left,
                button_state: MouseButtonState::Down,
                ..
            }) => {
                self.tray_pressed =
                    (self.menu_due.is_none() && !crate::runtime::in_menu_mode()).then_some(id);
            }
            Event::Tray(TrayIconEvent::Click {
                id,
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }) => {
                if self.tray_pressed.take().as_ref() == Some(&id) && self.menu_due.is_none() {
                    self.open_details(DetailsPage::Devices);
                }
            }
            Event::Tray(TrayIconEvent::Click {
                button: MouseButton::Right,
                ..
            })
            | Event::Tray(TrayIconEvent::Leave { .. }) => self.tray_pressed = None,
            Event::Tray(_) => {}
            Event::Widget(WidgetEvent::Details) => self.open_details(DetailsPage::Devices),
            Event::Widget(WidgetEvent::Settings) => self.open_details(DetailsPage::Settings),
            Event::Widget(WidgetEvent::Refresh) => self.refresh_now(),
            Event::Widget(WidgetEvent::Preference(preference)) => {
                self.change_widget_preference(preference)
            }
            Event::Widget(WidgetEvent::DevicesChanged) => {
                if !self.suspended && !self.quitting {
                    self.device_change_due
                        .get_or_insert_with(|| Instant::now() + DEVICE_CHANGE_DELAY);
                }
            }
            Event::Widget(WidgetEvent::TaskbarFallback)
            | Event::DisplayWidget(_, WidgetEvent::TaskbarFallback) => {
                let readings = widget_readings(&self.settings, &self.snapshot, unix_now());
                self.update_widget_surfaces(&readings);
            }
            Event::DisplayWidget(id, WidgetEvent::Preference(preference)) => {
                let mut updated = Settings::load();
                if let Some(display) = crate::taskbar::displays().into_iter().find(|d| d.id == id) {
                    let mut prefs = updated.display_settings_for(&id, display.primary);
                    match preference {
                        WidgetPreference::Mode(mode) => prefs.taskbar_mode = mode,
                        WidgetPreference::ConnectionIcons => {
                            prefs.connection_icons = !prefs.connection_icons
                        }
                        WidgetPreference::Background => prefs.background = !prefs.background,
                    }
                    updated.display_settings.insert(id, prefs);
                    if updated.save().is_ok() {
                        self.settings = updated;
                        let readings = widget_readings(&self.settings, &self.snapshot, unix_now());
                        self.update_widget_surfaces(&readings);
                    }
                }
            }
            Event::DisplayWidget(_, _) => {}
            Event::Widget(WidgetEvent::Mute(choice)) => self.mute_from_menu(choice),
            Event::Widget(WidgetEvent::Noise(mode)) => self.set_noise_mode(mode),
            Event::NoiseMode(result) => {
                if let Err(error) = result {
                    let _ = Log::Monitor.event("noise control", &error.to_string());
                    if let Some(notifier) = self.notifier.as_mut() {
                        notifier.show(
                            "Noise control",
                            "The earbuds did not confirm the noise mode. Try again.",
                            true,
                            self.settings.notification_sound,
                        );
                    }
                }
            }
            Event::Widget(WidgetEvent::Exit) => self.exit(event_loop),
            Event::Widget(WidgetEvent::Suspend) => self.suspend_devices(),
            Event::Widget(WidgetEvent::Resume) => {
                if self.suspended {
                    self.resume_devices();
                }
            }
            Event::WindowsInputs(epoch, during_battery_scan, devices) => {
                if during_battery_scan {
                    self.windows_inputs_pending = false;
                }
                if epoch == self.epoch
                    && !self.suspended
                    && !self.quitting
                    && self.rescan_inputs == during_battery_scan
                    && crate::driver_bridge::add_new_windows_inputs(
                        &mut self.snapshot.input_peripherals,
                        devices,
                    )
                {
                    self.snapshot.inputs_checked_at = unix_now();
                    self.publish_snapshot();
                    self.update_ui();
                }
            }
            Event::Inputs(epoch, mut inputs, cached_phone) => {
                self.inputs_pending = false;
                if epoch == self.epoch && !self.suspended && !self.rescan_inputs {
                    self.next_inputs = Instant::now() + Duration::from_secs(12);
                    let now = unix_now();
                    for device in &mut inputs.devices {
                        if device.id.starts_with("bt-") && device.container.is_none() {
                            device.container = self
                                .snapshot
                                .bluetooth
                                .iter()
                                .find(|r| r.id == device.id)
                                .and_then(|r| r.container.clone());
                        }
                        let previous_device = self
                            .snapshot
                            .input_peripherals
                            .iter()
                            .find(|previous| device.retains_battery_from(previous));
                        let previous = previous_device.and_then(|previous| previous.battery);
                        if let Some(reading) = device.battery.as_mut() {
                            reading.checked_at = now;
                            if let Some(previous) = previous_device {
                                device.keep_earbud_levels(previous, now);
                            }
                        } else if inputs.hid_error.is_none() {
                            let keep = if self.settings.keeps_last_level(device.kind.sleeps()) {
                                LAST_LEVEL_SECONDS
                            } else {
                                60
                            };
                            device.battery = previous
                                .filter(|reading| now.saturating_sub(reading.checked_at) <= keep)
                                .map(|mut reading| {
                                    reading.stale = true;
                                    reading
                                });
                        }
                    }
                    inputs
                        .devices
                        .sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
                    let devices_changed = self.snapshot.input_peripherals != inputs.devices;
                    if devices_changed
                        || self.snapshot.cached_phone != cached_phone
                        || self.snapshot.inputs_hid_error != inputs.hid_error
                        || self.snapshot.audio_error != inputs.audio_error
                        || self.diagnostic_scan.is_some()
                        || self.snapshot.inputs_checked_at == 0
                        || now.saturating_sub(self.snapshot.inputs_checked_at) >= 16
                    {
                        self.snapshot.input_peripherals = inputs.devices;
                        self.snapshot.cached_phone = cached_phone;
                        self.snapshot.inputs_hid_error = inputs.hid_error;
                        self.snapshot.audio_error = inputs.audio_error;
                        self.snapshot.inputs_checked_at = now;
                        self.publish_snapshot();
                        self.update_ui();
                    }
                    self.update_detected_alerts(now);
                }
            }
            Event::Bluetooth(epoch, result) => {
                self.bluetooth_pending = false;
                if epoch == self.epoch && !self.suspended {
                    let now = unix_now();
                    let interval = self.settings.reconnect_seconds();
                    self.next_bluetooth = Instant::now() + Duration::from_secs(interval);
                    match result {
                        Ok(mut readings) => {
                            readings.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
                            self.bluetooth_failures = 0;
                            let first_check = self.snapshot.bluetooth_checked_at == 0;
                            let recovered = self.snapshot.bluetooth_error.take().is_some();
                            if first_check {
                                let _ = Log::Monitor
                                    .event("bluetooth", "Connected-device probe responded");
                            }
                            if readings != self.snapshot.bluetooth {
                                if readings.len() != self.snapshot.bluetooth.len() {
                                    let _ = Log::Monitor.event(
                                        "bluetooth",
                                        &format!(
                                            "Windows reports {} connected (was {})",
                                            readings.len(),
                                            self.snapshot.bluetooth.len()
                                        ),
                                    );
                                }
                                // The native probe just confirmed that these Bluetooth devices are gone.
                                let previous = &self.snapshot.bluetooth;
                                self.snapshot.input_peripherals.retain(|device| {
                                    let matches = |r: &BluetoothReading| {
                                        r.id == device.id
                                            || device.container.as_ref().is_some_and(|key| {
                                                r.container.as_ref() == Some(key)
                                            })
                                    };
                                    device.connection()
                                        != wireless_battery_monitor::battery::Connection::Bluetooth
                                        || !previous.iter().any(matches)
                                        || readings.iter().any(matches)
                                });
                                for device in self
                                    .snapshot
                                    .input_peripherals
                                    .iter_mut()
                                    .filter(|d| d.id.starts_with("bt-"))
                                {
                                    if let Some(container) = readings
                                        .iter()
                                        .find(|r| r.id == device.id)
                                        .and_then(|r| r.container.clone())
                                    {
                                        device.container = Some(container);
                                    }
                                }
                                self.snapshot.bluetooth = readings;
                                self.snapshot.bluetooth_checked_at = now;
                                self.publish_snapshot();
                                self.update_ui();
                            } else if first_check
                                || self.diagnostic_scan.is_some()
                                || recovered
                                || now.saturating_sub(self.snapshot.bluetooth_checked_at) >= 16
                            {
                                self.snapshot.bluetooth_checked_at = now;
                                self.publish_snapshot();
                                self.update_ui();
                            }
                        }
                        Err(error) => {
                            self.bluetooth_failures = self.bluetooth_failures.saturating_add(1);
                            let message = error.to_string();
                            if self.snapshot.bluetooth_error.as_deref() != Some(message.as_str()) {
                                self.snapshot.bluetooth_error = Some(message);
                                self.publish_snapshot();
                            }
                            if self.bluetooth_failures == 1 {
                                let _ = Log::Monitor.event("bluetooth", &error.to_string());
                            }
                            if self.bluetooth_failures >= 2 && !self.snapshot.bluetooth.is_empty() {
                                self.snapshot.bluetooth.clear();
                                self.publish_snapshot();
                                self.update_ui();
                            }
                        }
                    }
                    self.update_detected_alerts(now);
                } else {
                    self.next_bluetooth = Instant::now();
                }
            }
            Event::Reading(kind, epoch, result) => {
                if epoch == self.epoch && !self.suspended {
                    self.apply_reading(kind, result);
                } else {
                    self.pending[kind.index()] = false;
                    self.next_due[kind.index()] = Instant::now();
                    self.refresh.set_enabled(!self.pending.iter().any(|v| *v));
                }
            }
        }
        self.finish_diagnostic_scan();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_settings {
            if self.exit_request.received() {
                let _ = Log::Monitor.event("update", "Closing so the installer can run");
                self.exit(event_loop);
                return;
            }
            self.refresh_settings(now);
            if !self.suspended && self.settings.independent_displays {
                let readings = widget_readings(&self.settings, &self.snapshot, unix_now());
                self.update_widget_surfaces(&readings);
            }
        }
        let mut next = self.next_settings;
        for slot in 0..self.vibration_until.len() {
            if let Some(due) = self.vibration_until[slot] {
                if now >= due || self.alerts_muted || !self.settings.controller_vibration {
                    self.set_controller_vibration(slot, false);
                } else {
                    next = next.min(due);
                }
            }
        }
        if let Some(due) = self.menu_due {
            if now >= due && !crate::runtime::in_menu_mode() {
                self.menu_due = None;
                while let Some(event) = self.pending_menu.pop_front() {
                    self.apply_menu(event_loop, event);
                    if self.quitting {
                        break;
                    }
                }
            } else {
                next = next.min(if now < due { due } else { now + MENU_SETTLE });
            }
        }
        if self.quitting {
            return;
        }
        if self.fallback_update_deferred
            && self.menu_due.is_none()
            && !crate::runtime::in_menu_mode()
        {
            let readings = widget_readings(&self.settings, &self.snapshot, unix_now());
            self.update_fallback_icons(readings_for_display(&readings, &self.settings, false));
        }
        if let Some(due) = self.device_change_due {
            if now >= due {
                self.rescan_windows_inputs = self.inputs_pending;
                self.refresh_now();
            } else {
                next = next.min(due);
            }
        }
        if self.rescan_windows_inputs && !self.windows_inputs_pending {
            if self.inputs_pending && self.rescan_inputs && !self.quitting && !self.suspended {
                self.request_windows_inputs();
            } else {
                self.rescan_windows_inputs = false;
            }
        }
        if !self.bluetooth_pending && !self.quitting && !self.suspended {
            if self.rescan_bluetooth || now >= self.next_bluetooth {
                self.request_bluetooth();
            } else {
                next = next.min(self.next_bluetooth);
            }
        }
        if !self.inputs_pending && !self.quitting && !self.suspended {
            if self.rescan_inputs || now >= self.next_inputs {
                self.request_inputs();
            } else {
                next = next.min(self.next_inputs);
            }
        }
        for kind in DeviceKind::ALL {
            let index = kind.index();
            if !self.pending[index] && !self.quitting && !self.suspended {
                if self.rescan_built_in[index] || now >= self.next_due[index] {
                    self.request(kind);
                } else {
                    next = next.min(self.next_due[index]);
                }
            }
        }
        self.finish_diagnostic_scan();
        event_loop.set_control_flow(ControlFlow::WaitUntil(next));
    }
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_menu_gains_and_loses_the_noise_modes_while_its_icon_is_shown() {
        use tray_icon::menu::ContextMenu;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetMenuItemCount;

        let refresh = MenuItem::new("Refresh now", true, None);
        let modes = NoiseControl::for_model("Galaxy Buds3 Pro").modes();
        assert_eq!(modes.len(), 4);
        let noise = NoiseMenu::new(modes);
        let build = |shown| {
            let menu = Menu::new();
            menu.append(&refresh).unwrap();
            if shown {
                menu.append(&noise.submenu().unwrap()).unwrap();
            }
            menu
        };
        let entries = |menu: &Menu| unsafe { GetMenuItemCount(menu.hpopupmenu() as _) };
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(build(false)))
            .with_icon(BatteryIcon::render(None).unwrap())
            .build()
            .unwrap();
        for round in 0..20 {
            let shown = round % 2 == 0;
            let menu = build(shown);
            assert_eq!(entries(&menu), if shown { 2 } else { 1 });
            icon.set_menu(Some(Box::new(menu.clone())));
            // The entries are shared with the menus that were replaced.
            refresh.set_enabled(!shown);
            assert_eq!(entries(&menu), if shown { 2 } else { 1 });
        }
        for (item, (mode, _)) in noise.items.iter().zip(modes) {
            assert_eq!(noise.selection(item.id()), Some(*mode));
        }
        assert_eq!(noise.selection(refresh.id()), None);
    }
}
