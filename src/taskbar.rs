//! A compact native Windows taskbar indicator. No Explorer injection or hooks.
use crate::{
    earbud_actions::NoiseModes,
    icon::{charging_bolt, taskbar_charge_ink, DeviceGlyph},
    taskbar_anchor::{
        taskbar_fit, taskbar_hit_pixel, taskbar_slot_origin, window_place, TaskbarAnchor,
        TaskbarFit, WindowPlace,
    },
};
use eframe::egui;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    ffi::c_void,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

/// Whether alerts are paused from a tray or widget menu; enables "Resume alerts".
pub static ALERTS_PAUSED: AtomicBool = AtomicBool::new(false);
/// The noise modes the menus offer: those of the connected earbuds.
pub static NOISE_MODES: Mutex<NoiseModes> = Mutex::new(&[]);

/// A temporary mute chosen from a right-click menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuteChoice {
    Hour,
    Session,
    Resume,
}
use windows_sys::Win32::{
    Foundation::{
        GetLastError, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
    },
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::*,
    },
    System::{LibraryLoader::GetModuleHandleW, Registry::*},
    UI::{
        HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::*,
    },
};
use wireless_battery_monitor::{
    battery::{Connection, DeviceKind},
    edge_motion::{EdgeFrame, EdgeMotion},
    palette::{Palette, Rgb},
    preferences::{
        device_order, EdgeSide, InputCharge, LiveSnapshot, Settings, TaskbarMode, Theme,
        WidgetOptions,
    },
    update::time_ago,
};

#[derive(Clone, Copy, Debug)]
pub enum WidgetEvent {
    Details,
    Settings,
    Refresh,
    Exit,
    Suspend,
    Resume,
    DevicesChanged,
    TaskbarFallback,
    Preference(WidgetPreference),
    Mute(MuteChoice),
    Noise(crate::earbud_actions::Action),
}

#[derive(Clone, Copy, Debug)]
pub enum WidgetPreference {
    Mode(TaskbarMode),
    ConnectionIcons,
    Background,
}

impl WidgetPreference {
    pub fn apply(self, settings: &mut Settings) {
        match self {
            Self::Mode(mode) => settings.taskbar_mode = mode,
            Self::ConnectionIcons => settings.connection_icons = !settings.connection_icons,
            Self::Background => settings.taskbar_background = !settings.taskbar_background,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WidgetReading {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub connection: Connection,
    pub glyph: crate::icon::DeviceGlyph,
    pub glyph_accent: Option<wireless_battery_monitor::preferences::Accent>,
    pub level: u8,
    pub unavailable: bool,
    pub charging: bool,
    pub full: bool,
    pub low_threshold: u8,
    pub coarse: Option<&'static str>,
    pub stale: bool,
    pub estimated: bool,
    pub checked_at: u64,
    pub charge_known: bool,
    pub earbuds: Option<wireless_battery_monitor::preferences::EarbudBatteries>,
    pub(crate) pinned: bool,
    pub(crate) order: Option<u16>,
    /// The devices behind one grouped taskbar icon; empty for a single device.
    pub group: Vec<WidgetReading>,
}

impl WidgetReading {
    fn glyph_colour(&self, light: bool) -> Rgb {
        self.glyph_accent.map_or_else(
            || self.glyph.tint_for_device(&self.name, light),
            |accent| accent.rgb(light),
        )
    }

    pub fn low(&self) -> bool {
        !self.stale
            && !self.charging
            && (matches!(self.coarse, Some("Low" | "Empty"))
                || (!self.unavailable && self.level <= self.low_threshold))
    }

    pub fn shows_charge(&self) -> bool {
        self.charging && !self.full && !self.stale && !self.unavailable
    }

    pub fn battery_summary(&self) -> String {
        if let Some(parts) = self.earbuds {
            format!("{}: {} · {}", self.name, self.detail, parts.summary())
        } else {
            format!("{}: {}", self.name, self.detail)
        }
    }
}

pub fn widget_readings(
    settings: &Settings,
    snapshot: &LiveSnapshot,
    now: u64,
) -> Vec<WidgetReading> {
    let mut readings = Vec::new();
    for kind in DeviceKind::ALL {
        let visible = settings.profile_visible(kind.profile_id());
        let keep = settings.keeps_last_level(kind.sleeps());
        let reading = snapshot
            .reading_or_last(kind, now)
            .filter(|reading| visible && (keep || !reading.stale));
        let Some(reading) = reading else {
            continue;
        };
        let Some(level) = reading.level else {
            continue;
        };
        let prefix = if reading.estimated { "~" } else { "" };
        let state = if reading.stale {
            format!("last read {}", time_ago(reading.checked_at, now))
        } else {
            reading.state_label().to_owned()
        };
        readings.push(WidgetReading {
            id: kind.profile_id().into(),
            name: settings.device_name(kind).to_owned(),
            detail: format!("{prefix}{level}% · {state}"),
            connection: reading.connection,
            glyph: if kind == DeviceKind::Headset {
                DeviceGlyph::Headset
            } else {
                DeviceGlyph::Mouse
            },
            level,
            unavailable: false,
            charging: reading.charging == Some(true),
            full: reading.confirmed_full(),
            low_threshold: settings
                .battery_profile_for(kind.profile_id())
                .low_threshold,
            stale: reading.stale,
            estimated: reading.estimated,
            checked_at: reading.checked_at,
            charge_known: reading.charging.is_some(),
            ..Default::default()
        });
    }
    for reading in snapshot.connected_bluetooth(now) {
        let id = snapshot.bluetooth_profile_id(reading, now, settings);
        if !settings.profile_visible(&id) {
            continue;
        }
        let name = settings.detected_name(&id, &reading.name).to_owned();
        let low_threshold = settings.battery_profile_for(&id).low_threshold;
        readings.push(WidgetReading {
            id: id.into_owned(),
            name,
            detail: reading
                .percent
                .map_or_else(|| "Battery unavailable".into(), |level| format!("{level}%")),
            connection: Connection::Bluetooth,
            glyph: DeviceGlyph::for_bluetooth(&reading.name, reading.kind),
            level: reading.percent.unwrap_or_default(),
            checked_at: snapshot.bluetooth_checked_at,
            unavailable: reading.percent.is_none(),
            low_threshold,
            ..Default::default()
        });
    }
    for input in snapshot.preferred_inputs(now) {
        let id = snapshot.input_profile_id(input, now, settings);
        if !settings.profile_visible(&id) {
            continue;
        }
        let name = settings.detected_name(&id, &input.name).to_owned();
        let battery = input.battery;
        let coarse = input.status.level_label();
        let low_threshold = settings.battery_profile_for(&id).low_threshold;
        let reading = WidgetReading {
            id: id.into_owned(),
            name,
            glyph: if input.earbuds.is_some() {
                DeviceGlyph::Earbuds
            } else {
                DeviceGlyph::for_detected(&input.name, input.kind, input.connection())
            },
            connection: input.connection(),
            unavailable: battery.is_none(),
            coarse,
            low_threshold,
            level: battery.map_or(0, |reading| reading.percent),
            full: battery
                .is_some_and(|reading| reading.charge == InputCharge::Full && !reading.stale),
            charging: battery
                .is_some_and(|reading| reading.charge == InputCharge::Charging && !reading.stale),
            stale: battery.is_some_and(|reading| reading.stale),
            estimated: battery.is_some_and(|reading| reading.estimated),
            pinned: false,
            glyph_accent: None,
            order: None,
            group: Vec::new(),
            checked_at: battery.map_or(0, |reading| reading.checked_at),
            charge_known: battery.is_some_and(|b| b.charge != InputCharge::Unknown),
            earbuds: input.earbuds,
            detail: battery.map_or_else(
                || {
                    if input.status == wireless_battery_monitor::preferences::InputStatus::Asleep {
                        "Device asleep".into()
                    } else {
                        coarse.unwrap_or("Battery unavailable").to_owned()
                    }
                },
                |reading| {
                    let prefix = if reading.estimated { "~" } else { "" };
                    if reading.stale {
                        format!(
                            "{prefix}{}% · last read {}",
                            reading.percent,
                            time_ago(reading.checked_at, now)
                        )
                    } else {
                        format!(
                            "{prefix}{}% · {}",
                            reading.percent,
                            input.connection().label()
                        )
                    }
                },
            ),
        };
        readings.push(reading);
    }
    settings.retain_preferred_links(
        &mut readings,
        |reading| &reading.id,
        |reading| {
            (
                !reading.unavailable && !reading.stale,
                reading.earbuds.is_some(),
                !reading.unavailable,
                reading.coarse.is_some(),
            )
        },
    );
    for reading in &mut readings {
        let profile = settings.linked_profile(&reading.id);
        if profile == reading.id {
            continue;
        }
        if let Some(kind) = DeviceKind::ALL
            .into_iter()
            .find(|kind| kind.profile_id() == profile)
        {
            reading.name = settings.device_name(kind).to_owned();
            reading.low_threshold = settings.profile(kind).low_threshold;
        } else {
            reading.name = settings.detected_name(profile, &reading.name).to_owned();
            reading.low_threshold = settings.detected_battery_profile(profile).low_threshold;
        }
        reading.id = profile.to_owned();
    }
    readings.sort_by_key(|reading| {
        let placement = settings.placement(&reading.id);
        (
            !placement.pinned,
            placement.order.unwrap_or(u16::MAX),
            device_order(
                placement.pinned,
                reading.low(),
                (!reading.unavailable).then_some(reading.level),
            ),
        )
    });
    readings
}

pub fn readings_for_display(
    readings: &[WidgetReading],
    settings: &Settings,
    edge: bool,
) -> Vec<WidgetReading> {
    let mut shown: Vec<WidgetReading> = readings
        .iter()
        .filter_map(|reading| {
            let placement = settings.placement(&reading.id);
            let visible = (if edge {
                placement.edge
            } else {
                placement.taskbar
            })
            .unwrap_or(edge || !reading.unavailable || reading.coarse.is_some());
            let current = !reading.stale || settings.keeps_last_level(reading.glyph.sleeps());
            (visible && current).then(|| WidgetReading {
                glyph: placement
                    .icon
                    .map_or(reading.glyph, crate::icon::DeviceGlyph::for_input),
                glyph_accent: placement.icon_accent,
                pinned: placement.pinned,
                order: placement.order,
                ..reading.clone()
            })
        })
        .collect();
    if !edge && settings.taskbar_group_by_type {
        shown = group_by_type(shown);
    }
    distinguish_lookalikes(&mut shown);
    shown
}

/// The plural used for a grouped icon, such as "Earbuds" or "Mice".
fn group_title(glyph: crate::icon::DeviceGlyph) -> &'static str {
    use crate::icon::DeviceGlyph;
    match glyph {
        DeviceGlyph::Headset => "Headsets",
        DeviceGlyph::Mouse => "Mice",
        DeviceGlyph::Earbuds => "Earbuds",
        DeviceGlyph::Keyboard => "Keyboards",
        DeviceGlyph::Gamepad => "Controllers",
        DeviceGlyph::Bluetooth => "Devices",
    }
}

/// Combines devices of one type into one taskbar icon. The icon shows the lowest current level,
/// so a low device is never hidden, and hovering lists every device in the group.
fn group_by_type(readings: Vec<WidgetReading>) -> Vec<WidgetReading> {
    let groupable = |reading: &WidgetReading| !reading.id.is_empty();
    let mut out: Vec<WidgetReading> = Vec::new();
    for reading in readings {
        let existing = groupable(&reading)
            .then(|| {
                out.iter_mut()
                    .find(|other| groupable(other) && other.glyph == reading.glyph)
            })
            .flatten();
        match existing {
            Some(group) => {
                if group.group.is_empty() {
                    let first = group.clone();
                    group.group.push(first);
                }
                group.group.push(reading);
            }
            None => out.push(reading),
        }
    }
    for icon in out.iter_mut().filter(|icon| !icon.group.is_empty()) {
        let members = std::mem::take(&mut icon.group);
        let lowest = members
            .iter()
            .filter(|member| !member.unavailable && !member.stale)
            .min_by_key(|member| member.level)
            .unwrap_or(&members[0])
            .clone();
        *icon = WidgetReading {
            id: format!("group:{}", group_title(lowest.glyph)),
            name: format!("{} · {} devices", group_title(lowest.glyph), members.len()),
            glyph_accent: None,
            earbuds: None,
            pinned: members.iter().any(|member| member.pinned),
            order: members.iter().filter_map(|member| member.order).min(),
            group: members,
            ..lowest
        };
    }
    out
}

/// Gives devices that would look identical in the strip, such as two pairs of earbuds of the
/// same brand, different icon colours. A colour picked by the person is never changed.
fn distinguish_lookalikes(readings: &mut [WidgetReading]) {
    use wireless_battery_monitor::preferences::Accent;
    const SPARE: [Accent; 3] = [Accent::Mint, Accent::Blue, Accent::Violet];
    let mut seen = Vec::new();
    let mut next = 0;
    for reading in readings.iter_mut() {
        let look = (reading.glyph, reading.glyph_colour(false));
        if reading.glyph_accent.is_none() && seen.contains(&look) {
            reading.glyph_accent = Some(SPARE[next % SPARE.len()]);
            next += 1;
        }
        seen.push((reading.glyph, reading.glyph_colour(false)));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Layout {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: u32,
    light: bool,
    cell: i32,
    scale: u16,
    options: WidgetOptions,
    phase: bool,
    readings: Vec<WidgetReading>,
    edge: bool,
    panel_width: i32,
    reveal: i32,
    progress: Vec<u16>,
    rings: bool,
}

struct RingMotion {
    start: Instant,
    from: f32,
    target: u8,
}

impl RingMotion {
    fn current(&self, now: Instant) -> f32 {
        let t = (now.duration_since(self.start).as_secs_f32() / 0.55).min(1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        self.from + (f32::from(self.target) - self.from) * ease
    }
}

struct WidgetState {
    options: WidgetOptions,
    system_light: bool,
    phase: bool,
    readings: Vec<WidgetReading>,
    motion: BTreeMap<String, RingMotion>,
    edge: bool,
    edge_motion: EdgeMotion,
    edge_click_until: Option<Instant>,
    created_at: Instant,
    shown: bool,
    render_failed: bool,
    last_layout: Option<Layout>,
    hover: crate::edge_hover::Hover,
    pinned_hover: Option<String>,
    display: Option<Display>,
    taskbar_geometry: Option<(HWND, [i32; 4], u32)>,
    taskbar_hidden_since: Option<Instant>,
    tray_fallback: bool,
    strip: HWND,
    strip_parent: HWND,
    anchor: TaskbarAnchor,
    emit: Rc<dyn Fn(WidgetEvent)>,
    menu_open: bool,
    primary_pressed: bool,
}

/// Owns the edge window or a taskbar controller and its Explorer child strip.
pub struct TaskbarWidget {
    hwnd: HWND,
    device_notifications: HDEVNOTIFY,
    state: Box<RefCell<WidgetState>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    pub id: String,
    pub name: String,
    pub primary: bool,
    monitor: isize,
    taskbar: isize,
}

impl Display {
    pub fn has_taskbar(&self) -> bool {
        self.taskbar != 0
    }
}

pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn collect(handle: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
        let mut info: MONITORINFOEXW = zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(handle, (&mut info as *mut MONITORINFOEXW).cast()) == 0 {
            return 1;
        }
        let wide_text = |data: &[u16]| {
            String::from_utf16_lossy(
                &data[..data.iter().position(|&v| v == 0).unwrap_or(data.len())],
            )
        };
        let primary = info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0;
        let mut device: DISPLAY_DEVICEW = zeroed();
        device.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        let found = EnumDisplayDevicesW(
            info.szDevice.as_ptr(),
            0,
            &mut device,
            EDD_GET_DEVICE_INTERFACE_NAME,
        ) != 0;
        let system_name = wide_text(&info.szDevice);
        let hardware_id = if found {
            wide_text(&device.DeviceID)
        } else {
            String::new()
        };
        let name = if found {
            wide_text(&device.DeviceString)
        } else {
            String::new()
        };
        let id = wireless_battery_monitor::preferences::local_id(
            "display-",
            if hardware_id.is_empty() {
                system_name.as_bytes()
            } else {
                hardware_id.as_bytes()
            },
        );
        let label = if primary {
            "Primary".to_owned()
        } else {
            let index = system_name
                .rsplit(|c: char| !c.is_ascii_digit())
                .next()
                .unwrap_or("");
            format!("Display {index}")
        };
        let name = if name.is_empty() {
            label
        } else {
            format!("{label} · {name}")
        };
        (&mut *(data as *mut Vec<Display>)).push(Display {
            id,
            name,
            primary,
            monitor: handle as isize,
            taskbar: 0,
        });
        1
    }
    let mut list = Vec::<Display>::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            (&mut list as *mut Vec<Display>) as LPARAM,
        );
        for slot in 0..=secondary_count() {
            let taskbar = taskbar_for(slot);
            if taskbar.is_null() {
                continue;
            }
            let monitor = MonitorFromWindow(taskbar, MONITOR_DEFAULTTONEAREST) as isize;
            if let Some(display) = list.iter_mut().find(|display| display.monitor == monitor) {
                display.taskbar = taskbar as isize;
            }
        }
    }
    list.sort_by_key(|display| (!display.primary, display.name.clone()));
    list
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn px(n: i32, dpi: u32) -> i32 {
    (n * dpi as i32 + 48) / 96
}

unsafe fn taskbar_for(slot: u8) -> HWND {
    let primary = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
    if slot == 0 {
        return primary;
    }
    let class = wide("Shell_SecondaryTrayWnd");
    let mut previous = null_mut();
    for _ in 0..slot {
        previous = FindWindowExW(null_mut(), previous, class.as_ptr(), null());
        if previous.is_null() {
            return primary;
        }
    }
    previous
}

pub fn secondary_count() -> u8 {
    let mut count = 0;
    let mut previous = null_mut();
    let class = wide("Shell_SecondaryTrayWnd");
    unsafe {
        while count < 8 {
            previous = FindWindowExW(null_mut(), previous, class.as_ptr(), null());
            if previous.is_null() {
                break;
            }
            count += 1;
        }
    }
    count
}

pub fn overview_place(slot: u8, size: [f32; 2]) -> Option<WindowPlace> {
    unsafe {
        let taskbar = taskbar_for(slot);
        if taskbar.is_null() {
            return None;
        }
        let mut monitor: MONITORINFO = zeroed();
        monitor.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(
            MonitorFromWindow(taskbar, MONITOR_DEFAULTTONEAREST),
            &mut monitor,
        ) == 0
        {
            return None;
        }
        let work = monitor.rcWork;
        Some(window_place(
            [work.left, work.top, work.right, work.bottom],
            GetDpiForWindow(taskbar),
            size,
        ))
    }
}

impl TaskbarWidget {
    pub fn new(
        options: WidgetOptions,
        edge: bool,
        emit: impl Fn(WidgetEvent) + 'static,
    ) -> Option<Self> {
        let mut state = Box::new(RefCell::new(WidgetState {
            system_light: if edge {
                crate::runtime::system_light_theme()
            } else {
                light_taskbar()
            },
            options,
            phase: false,
            readings: Vec::new(),
            motion: BTreeMap::new(),
            shown: false,
            render_failed: false,
            last_layout: None,
            hover: Default::default(),
            pinned_hover: None,
            display: None,
            taskbar_geometry: None,
            taskbar_hidden_since: None,
            tray_fallback: false,
            strip: null_mut(),
            strip_parent: null_mut(),
            anchor: TaskbarAnchor::default(),
            edge,
            edge_motion: EdgeMotion::default(),
            edge_click_until: None,
            created_at: Instant::now(),
            emit: Rc::new(emit),
            menu_open: false,
            primary_pressed: false,
        }));
        unsafe {
            let class = wide(if edge {
                "WbmEdgeSlider"
            } else {
                "GearDotTaskbarWidget"
            });
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                ..zeroed()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return None;
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | if edge {
                        WS_EX_LAYERED | WS_EX_TOPMOST
                    } else {
                        0
                    },
                class.as_ptr(),
                wide("GearDot").as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                (&mut *state as *mut RefCell<WidgetState>).cast::<c_void>(),
            );
            if hwnd.is_null() {
                return None;
            }
            if SetTimer(hwnd, 1, if edge { 16 } else { 125 }, None) == 0 {
                DestroyWindow(hwnd);
                return None;
            }
            refresh_safely(hwnd, &mut state.borrow_mut());
            let mut device_notifications = null_mut();
            if !edge {
                let filter = DEV_BROADCAST_DEVICEINTERFACE_W {
                    dbcc_size: size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32,
                    dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE,
                    ..zeroed()
                };
                device_notifications = RegisterDeviceNotificationW(
                    hwnd,
                    (&filter as *const DEV_BROADCAST_DEVICEINTERFACE_W).cast(),
                    DEVICE_NOTIFY_WINDOW_HANDLE | DEVICE_NOTIFY_ALL_INTERFACE_CLASSES,
                );
            }
            Some(Self {
                hwnd,
                state,
                device_notifications,
            })
        }
    }

    pub fn bind_display(&mut self, display: &Display) {
        self.state.borrow_mut().display = Some(display.clone());
    }

    pub fn fallback_active(&self) -> bool {
        self.state.borrow().tray_fallback
    }

    pub fn update(&mut self, mut readings: Vec<WidgetReading>, options: WidgetOptions) {
        let mut state = self.state.borrow_mut();
        if state.edge && !options.reduce_motion {
            let now = Instant::now();
            state
                .motion
                .retain(|id, _| readings.iter().any(|reading| reading.id == *id));
            for reading in &readings {
                let motion = state
                    .motion
                    .entry(reading.id.clone())
                    .or_insert(RingMotion {
                        start: now,
                        from: f32::from(reading.level),
                        target: reading.level,
                    });
                if motion.target != reading.level {
                    *motion = RingMotion {
                        start: now,
                        from: motion.current(now),
                        target: reading.level,
                    };
                }
            }
        } else if state.edge {
            state.motion.clear();
        }
        if !state.edge {
            // A battery percentage change must not reorder existing taskbar icons.
            readings.sort_by_key(|reading| {
                (
                    !reading.pinned,
                    reading.order.unwrap_or(u16::MAX),
                    state
                        .readings
                        .iter()
                        .position(|old| old.id == reading.id)
                        .unwrap_or(usize::MAX),
                )
            });
        }
        state.readings = readings;
        state.options = options;
        unsafe {
            refresh_safely(self.hwnd, &mut state);
        }
    }
}

impl Drop for TaskbarWidget {
    fn drop(&mut self) {
        unsafe {
            if !self.device_notifications.is_null() {
                UnregisterDeviceNotification(self.device_notifications);
            }
            KillTimer(self.hwnd, 1);
            let state = self.state.get_mut();
            destroy_strip(self.hwnd, state);
            drop(std::mem::take(&mut state.hover));
            DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = &*(l as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<WidgetState>;
    if pointer.is_null() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        return DefWindowProcW(hwnd, msg, w, l);
    }
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    }
    // WinUser.h PBT_APMSUSPEND=4 and PBT_APMRESUMEAUTOMATIC=18.
    if msg == WM_POWERBROADCAST {
        if let Ok(state) = (*pointer).try_borrow() {
            if state.edge {
                return 1;
            }
            match w {
                4 => (state.emit)(WidgetEvent::Suspend),
                18 => (state.emit)(WidgetEvent::Resume),
                _ => {}
            }
        }
        return 1;
    }
    // DBT_DEVNODES_CHANGED, DBT_DEVICEARRIVAL and DBT_DEVICEREMOVECOMPLETE.
    if msg == WM_DEVICECHANGE && matches!(w, 7 | 0x8000 | 0x8004) {
        if let Ok(state) = (*pointer).try_borrow() {
            if !state.edge {
                (state.emit)(WidgetEvent::DevicesChanged);
            }
        }
    }
    if !matches!(
        msg,
        WM_TIMER
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_RBUTTONUP
            | WM_MBUTTONUP
            | WM_CANCELMODE
            | WM_SETTINGCHANGE
            | WM_DISPLAYCHANGE
            | WM_DPICHANGED
    ) {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let Ok(mut state) = (*pointer).try_borrow_mut() else {
        return 0;
    };
    match msg {
        WM_TIMER => {
            state.phase = state.options.animate
                && state.readings.iter().any(|r| r.charging && !r.full)
                && (state.created_at.elapsed().as_millis() / 700) & 1 == 0;
            refresh_safely(hwnd, &mut state);
            0
        }
        WM_LBUTTONDOWN => {
            state.primary_pressed = !state.menu_open;
            0
        }
        WM_LBUTTONUP => {
            if !std::mem::take(&mut state.primary_pressed) || state.menu_open {
                return 0;
            }
            if state.edge
                && state
                    .last_layout
                    .as_ref()
                    .is_none_or(|layout| layout.w < layout.panel_width)
            {
                state.edge_click_until = Some(Instant::now() + Duration::from_millis(800));
                refresh_safely(hwnd, &mut state);
            } else {
                (state.emit)(WidgetEvent::Details);
            }
            0
        }
        WM_MBUTTONUP => {
            let target = state
                .last_layout
                .as_ref()
                .and_then(hover_slot)
                .and_then(|slot| state.last_layout.as_ref()?.readings.get(slot))
                .map(|reading| reading.id.clone())
                .filter(|id| !id.is_empty());
            if target.is_some() && state.pinned_hover != target {
                state.pinned_hover = target;
            } else {
                state.pinned_hover = None;
            }
            0
        }
        WM_CANCELMODE => {
            state.primary_pressed = false;
            DefWindowProcW(hwnd, msg, w, l)
        }
        WM_RBUTTONUP => {
            if state.menu_open {
                return 0;
            }
            state.primary_pressed = false;
            state.menu_open = true;
            state.hover.hide();
            let (edge, options, emit) = (state.edge, state.options, Rc::clone(&state.emit));
            drop(state);
            // Windows runs a nested message loop while a menu is open.
            let command = context_menu(hwnd, edge, options);
            if let Ok(mut state) = (*pointer).try_borrow_mut() {
                state.menu_open = false;
                state.primary_pressed = false;
            }
            if let Some(event) = command {
                emit(event);
            }
            0
        }
        WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_DPICHANGED => {
            state.system_light = if state.edge {
                crate::runtime::system_light_theme()
            } else {
                light_taskbar()
            };
            refresh_safely(hwnd, &mut state);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe fn context_menu(hwnd: HWND, edge: bool, options: WidgetOptions) -> Option<WidgetEvent> {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return None;
    }
    AppendMenuW(menu, MF_STRING, 1, wide("Devices").as_ptr());
    AppendMenuW(menu, MF_STRING, 4, wide("Settings").as_ptr());
    AppendMenuW(menu, MF_STRING, 2, wide("Refresh now").as_ptr());
    let noise_modes = *NOISE_MODES
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if !noise_modes.is_empty() {
        let noise = CreatePopupMenu();
        if !noise.is_null() {
            for (index, (_, label)) in noise_modes.iter().enumerate() {
                AppendMenuW(noise, MF_STRING, 30 + index, wide(label).as_ptr());
            }
            if AppendMenuW(
                menu,
                MF_POPUP,
                noise as usize,
                wide("Noise control").as_ptr(),
            ) == 0
            {
                DestroyMenu(noise);
            }
        }
    }
    if !edge {
        let widget = CreatePopupMenu();
        if !widget.is_null() {
            let flags = |checked| MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
            for (index, mode) in TaskbarMode::ALL.into_iter().enumerate() {
                AppendMenuW(
                    widget,
                    flags(mode == options.taskbar_mode),
                    10 + index,
                    wide(mode.label()).as_ptr(),
                );
            }
            AppendMenuW(widget, MF_SEPARATOR, 0, null());
            AppendMenuW(
                widget,
                flags(options.connection_icons),
                14,
                wide("Connection icons").as_ptr(),
            );
            AppendMenuW(
                widget,
                flags(options.taskbar_background),
                15,
                wide("Background").as_ptr(),
            );
            if AppendMenuW(
                menu,
                MF_POPUP,
                widget as usize,
                wide("Taskbar indicator").as_ptr(),
            ) == 0
            {
                DestroyMenu(widget);
            }
        }
    }
    // Same choices as the notification-area menu.
    let mute = CreatePopupMenu();
    if !mute.is_null() {
        AppendMenuW(mute, MF_STRING, 20, wide("For 1 hour").as_ptr());
        AppendMenuW(mute, MF_STRING, 21, wide("Until GearDot exits").as_ptr());
        AppendMenuW(mute, MF_SEPARATOR, 0, null());
        let resume = if ALERTS_PAUSED.load(Ordering::Relaxed) {
            MF_STRING
        } else {
            MF_STRING | MF_GRAYED
        };
        AppendMenuW(mute, resume, 22, wide("Resume alerts").as_ptr());
        if AppendMenuW(menu, MF_POPUP, mute as usize, wide("Mute alerts").as_ptr()) == 0 {
            DestroyMenu(mute);
        }
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 3, wide("Exit").as_ptr());
    let mut cursor: POINT = zeroed();
    GetCursorPos(&mut cursor);
    SetForegroundWindow(GetAncestor(hwnd, GA_ROOT));
    let chosen = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_BOTTOMALIGN,
        cursor.x,
        cursor.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    match chosen {
        1 => Some(WidgetEvent::Details),
        2 => Some(WidgetEvent::Refresh),
        3 => Some(WidgetEvent::Exit),
        4 => Some(WidgetEvent::Settings),
        10..=13 => Some(WidgetEvent::Preference(WidgetPreference::Mode(
            TaskbarMode::ALL[(chosen - 10) as usize],
        ))),
        14 => Some(WidgetEvent::Preference(WidgetPreference::ConnectionIcons)),
        15 => Some(WidgetEvent::Preference(WidgetPreference::Background)),
        20 => Some(WidgetEvent::Mute(MuteChoice::Hour)),
        21 => Some(WidgetEvent::Mute(MuteChoice::Session)),
        22 => Some(WidgetEvent::Mute(MuteChoice::Resume)),
        30..=39 => noise_modes
            .get((chosen - 30) as usize)
            .map(|(mode, _)| WidgetEvent::Noise(*mode)),
        _ => None,
    }
}

pub(crate) fn light_taskbar() -> bool {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("SystemUsesLightTheme");
    let mut data: u32 = 0;
    let mut length = size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut data as *mut u32).cast(),
            &mut length,
        ) == 0
            && data != 0
    }
}

unsafe fn visibility(hwnd: HWND, state: &mut WidgetState, visible: bool) {
    if state.shown != visible {
        state.shown = visible;
        let surface = if state.edge { hwnd } else { state.strip };
        if !surface.is_null() {
            ShowWindow(surface, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
    if !visible {
        state.hover.hide();
        state.last_layout = None;
        state.edge_motion = EdgeMotion::default();
        state.edge_click_until = None;
    }
}

unsafe fn refresh_safely(hwnd: HWND, state: &mut WidgetState) {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use wireless_battery_monitor::diagnostics::Log;

    if state.render_failed || state.menu_open {
        return;
    }
    if catch_unwind(AssertUnwindSafe(|| refresh_layout(hwnd, state))).is_err() {
        state.render_failed = true;
        KillTimer(hwnd, 1);
        visibility(hwnd, state, false);
        tray_fallback(state, true);
        let surface = if state.edge {
            "Screen-edge slider"
        } else {
            "Taskbar indicator"
        };
        let _ = Log::Monitor.event(
            "widget",
            &format!("{surface} disabled after a rendering panic"),
        );
    }
}

unsafe fn foreground_covers_monitor(hwnd: HWND, taskbar: HWND, screen: RECT) -> bool {
    let foreground = GetForegroundWindow();
    if foreground.is_null()
        || foreground == hwnd
        || foreground == taskbar
        || foreground == GetShellWindow()
    {
        return false;
    }

    // The notification overflow and other Explorer flyouts are shell UI.
    let mut foreground_process = 0;
    let mut taskbar_process = 0;
    GetWindowThreadProcessId(foreground, &mut foreground_process);
    if !taskbar.is_null() {
        GetWindowThreadProcessId(taskbar, &mut taskbar_process);
    }
    if foreground_process != 0 && foreground_process == taskbar_process {
        return false;
    }

    // GetWindowRect can extend under the taskbar for an ordinary maximised window.
    let mut bounds: RECT = zeroed();
    if DwmGetWindowAttribute(
        foreground,
        DWMWA_EXTENDED_FRAME_BOUNDS as u32,
        (&mut bounds as *mut RECT).cast(),
        size_of::<RECT>() as u32,
    ) < 0
        && (IsZoomed(foreground) != 0 || GetWindowRect(foreground, &mut bounds) == 0)
    {
        return false;
    }
    bounds.left <= screen.left
        && bounds.top <= screen.top
        && bounds.right >= screen.right
        && bounds.bottom >= screen.bottom
}

unsafe fn strip_is_ours(controller: HWND, strip: HWND) -> bool {
    !strip.is_null()
        && GetWindowLongPtrW(strip, GWLP_USERDATA) == GetWindowLongPtrW(controller, GWLP_USERDATA)
        && IsWindow(strip) != 0
}

unsafe fn destroy_strip(controller: HWND, state: &mut WidgetState) {
    if strip_is_ours(controller, state.strip) {
        DestroyWindow(state.strip);
    }
    state.strip = null_mut();
    state.strip_parent = null_mut();
    state.shown = false;
    state.last_layout = None;
}

unsafe fn taskbar_strip(controller: HWND, taskbar: HWND, state: &mut WidgetState) -> HWND {
    if state.strip_parent == taskbar && strip_is_ours(controller, state.strip) {
        return state.strip;
    }
    destroy_strip(controller, state);
    state.strip = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_NOACTIVATE,
        wide("GearDotTaskbarWidget").as_ptr(),
        wide("GearDot").as_ptr(),
        WS_CHILD | WS_CLIPSIBLINGS,
        0,
        0,
        1,
        1,
        taskbar,
        null_mut(),
        GetModuleHandleW(null()),
        GetWindowLongPtrW(controller, GWLP_USERDATA) as *const c_void,
    );
    state.strip_parent = taskbar;
    state.strip
}

fn tray_fallback(state: &mut WidgetState, active: bool) {
    let active = !state.edge && active && state.options.taskbar && !state.readings.is_empty();
    if active != state.tray_fallback {
        state.tray_fallback = active;
        (state.emit)(WidgetEvent::TaskbarFallback);
    }
}

unsafe fn taskbar_unavailable(hwnd: HWND, state: &mut WidgetState) {
    let now = Instant::now();
    let since = *state.taskbar_hidden_since.get_or_insert(now);
    if state.edge || now.duration_since(since) >= Duration::from_millis(750) {
        visibility(hwnd, state, false);
        tray_fallback(state, true);
    }
}

unsafe fn refresh_layout(hwnd: HWND, state: &mut WidgetState) {
    let enabled = if state.edge {
        state.options.edge
    } else {
        state.options.taskbar
    };
    if !enabled {
        tray_fallback(state, false);
        visibility(hwnd, state, false);
        return;
    }
    let visible_count = state.readings.len() as i32;
    if visible_count == 0 {
        tray_fallback(state, false);
        visibility(hwnd, state, false);
        return;
    }
    if !state.edge && state.options.taskbar_mode == TaskbarMode::Tray {
        visibility(hwnd, state, false);
        tray_fallback(state, true);
        return;
    }
    let taskbar = state.display.as_ref().map_or_else(
        || taskbar_for(state.options.monitor_slot),
        |display| display.taskbar as HWND,
    );
    let tray = if taskbar.is_null() {
        null_mut()
    } else {
        FindWindowExW(taskbar, null_mut(), wide("TrayNotifyWnd").as_ptr(), null())
    };
    let mut bar: RECT = zeroed();
    let mut notify: RECT = zeroed();
    if !state.edge
        && (taskbar.is_null()
            || IsWindowVisible(taskbar) == 0
            || GetWindowRect(taskbar, &mut bar) == 0)
    {
        taskbar_unavailable(hwnd, state);
        return;
    }
    let mut monitor: MONITORINFO = zeroed();
    monitor.cbSize = size_of::<MONITORINFO>() as u32;
    let display = if let Some(display) = &state.display {
        display.monitor as HMONITOR
    } else if taskbar.is_null() {
        MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
    } else {
        MonitorFromWindow(taskbar, MONITOR_DEFAULTTONEAREST)
    };
    if GetMonitorInfoW(display, &mut monitor) == 0 {
        taskbar_unavailable(hwnd, state);
        return;
    }
    if state.edge && foreground_covers_monitor(hwnd, taskbar, monitor.rcMonitor) {
        visibility(hwnd, state, false);
        return;
    }
    let dpi = if taskbar.is_null() {
        let (mut x, mut y) = (96, 96);
        if GetDpiForMonitor(display, MDT_EFFECTIVE_DPI, &mut x, &mut y) < 0 {
            96
        } else {
            x.max(96)
        }
    } else {
        GetDpiForWindow(taskbar).max(96)
    };
    let mut rings = false;
    let mut edge_frame = EdgeFrame {
        opening: 0.0,
        fill: 1.0,
    };
    let (x, y, w, h, cell, scale, panel_width, reveal) = if state.edge {
        let work = monitor.rcWork;
        let scale = state.options.scale;
        let cell = px((56 * i32::from(scale) + 50) / 100, dpi);
        let panel_width = px((56 * i32::from(scale) + 50) / 100, dpi);
        let work_height = work.bottom - work.top;
        let available = ((work_height - px(16, dpi)) / cell).min(visible_count);
        if available <= 0 || work.right - work.left < panel_width {
            visibility(hwnd, state, false);
            return;
        }
        let panel_height = cell * available + px(10, dpi);
        let grip_width = px((6 * i32::from(scale) + 50) / 100, dpi);
        let grip_height = px(50, dpi);
        let half_height = (panel_height.max(grip_height) + 1) / 2;
        let middle = work.top
            + half_height
            + (work_height - 2 * half_height) * i32::from(state.options.edge_height_percent) / 100;
        let left = state.options.edge_side == EdgeSide::Left;
        let hit_width = grip_width.max(state.last_layout.as_ref().map_or(0, |layout| layout.w));
        let hit_left = if left {
            work.left
        } else {
            work.right - hit_width
        };
        let mut cursor: POINT = zeroed();
        let over_panel = GetCursorPos(&mut cursor) != 0
            && (hit_left..hit_left + hit_width).contains(&cursor.x)
            && (cursor.y - middle).abs()
                <= grip_height.max(state.last_layout.as_ref().map_or(0, |layout| layout.h)) / 2;
        let now = Instant::now();
        let pinned = state.edge_click_until.is_some_and(|until| now < until)
            || state
                .pinned_hover
                .as_ref()
                .is_some_and(|id| state.readings.iter().any(|r| &r.id == id));
        edge_frame = state.edge_motion.step(
            now,
            over_panel,
            pinned,
            state.options.edge_timing,
            state.options.reduce_motion,
        );
        let reveal = edge_frame.reveal(panel_width, grip_width);
        let w = grip_width + reveal;
        let h = if reveal == 0 {
            grip_height
        } else {
            panel_height
        };
        let x = if left { work.left } else { work.right - w };
        (x, middle - h / 2, w, h, cell, scale, panel_width, reveal)
    } else {
        let h = bar.bottom - bar.top;
        let shown_height =
            bar.bottom.min(monitor.rcMonitor.bottom) - bar.top.max(monitor.rcMonitor.top);
        if h < px(20, dpi) || bar.right - bar.left < h * 4 || shown_height < h / 2 {
            taskbar_unavailable(hwnd, state);
            return;
        }
        let geometry = (taskbar, [bar.left, bar.top, bar.right, bar.bottom], dpi);
        if state.taskbar_geometry != Some(geometry) {
            state.taskbar_geometry = Some(geometry);
            state.anchor = TaskbarAnchor::default();
        }
        let Some(notify_left) = (!tray.is_null()
            && GetWindowRect(tray, &mut notify) != 0
            && notify.right > notify.left
            && notify.left > bar.left
            && notify.left <= bar.right
            && notify.top < bar.bottom
            && notify.bottom > bar.top)
            .then_some(notify.left)
            .or_else(|| {
                state
                    .display
                    .as_ref()
                    .filter(|d| !d.primary)
                    .map(|_| bar.right - px(160, dpi))
            })
        else {
            taskbar_unavailable(hwnd, state);
            return;
        };
        // Follow a notification area that gets wider immediately. Wait for a
        // steady measurement before giving that space back to the strip.
        let anchor = state
            .anchor
            .position(Some(notify_left), notify_left, Instant::now())
            .min(notify_left);
        let scale = state
            .options
            .scale
            .min(((h - px(4, dpi)).max(1) * 100 / px(18, dpi).max(1)) as u16)
            .max(70);
        let standard_cell = taskbar_cell_width(scale, dpi, state.options.connection_icons);
        let ring_cell = px(((h * 96 / dpi as i32) - 4).clamp(22, 30), dpi);
        let right = anchor - px(i32::from(state.options.offset).max(4), dpi);
        let available_width = ((bar.right - bar.left) / 3).min(right - bar.left - px(12, dpi));
        let fit = match state.options.taskbar_mode {
            TaskbarMode::Standard => {
                taskbar_fit(visible_count, available_width, standard_cell, standard_cell)
            }
            TaskbarMode::Rings => taskbar_fit(visible_count, available_width, ring_cell, ring_cell),
            _ => taskbar_fit(visible_count, available_width, standard_cell, ring_cell),
        };
        if fit == TaskbarFit::Tray {
            taskbar_unavailable(hwnd, state);
            return;
        }
        rings = fit == TaskbarFit::Rings || state.options.taskbar_mode == TaskbarMode::Rings;
        let cell = if rings { ring_cell } else { standard_cell };
        let w = cell * visible_count;
        (right - w, bar.top, w, h, cell, scale, w, 0)
    };
    let light = if state.edge {
        state
            .options
            .visual_theme
            .is_light(match state.options.theme {
                Theme::System => state.system_light,
                Theme::Light => true,
                Theme::Dark => false,
            })
    } else {
        state.system_light
    };
    let slots = if state.edge {
        if reveal > 0 {
            h / cell
        } else {
            0
        }
    } else {
        w / cell
    };
    let readings: Vec<_> = state
        .readings
        .iter()
        .take(slots as usize)
        .cloned()
        .collect();
    let now = Instant::now();
    let progress = if state.edge {
        readings
            .iter()
            .map(|reading| {
                let level = state
                    .motion
                    .get(&reading.id)
                    .map_or(f32::from(reading.level), |motion| motion.current(now));
                edge_frame.progress(level)
            })
            .collect()
    } else {
        Vec::new()
    };
    let layout = Layout {
        x,
        y,
        w,
        h,
        dpi,
        light,
        cell,
        scale,
        options: state.options,
        phase: state.phase && state.options.animate && (!state.edge || reveal > 0),
        readings,
        edge: state.edge,
        panel_width,
        reveal,
        progress,
        rings,
    };
    let surface = if state.edge {
        hwnd
    } else {
        taskbar_strip(hwnd, taskbar, state)
    };
    if surface.is_null() {
        taskbar_unavailable(hwnd, state);
        return;
    }
    let layout_changed = state.last_layout.as_ref() != Some(&layout);
    if layout_changed && !paint(surface, &layout) {
        taskbar_unavailable(hwnd, state);
        return;
    }
    if !state.edge && (layout_changed || !GetWindow(surface, GW_HWNDPREV).is_null()) {
        let mut position = POINT {
            x: layout.x,
            y: layout.y,
        };
        if ScreenToClient(taskbar, &mut position) == 0
            || SetWindowPos(
                surface,
                HWND_TOP,
                position.x,
                position.y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            ) == 0
        {
            taskbar_unavailable(hwnd, state);
            return;
        }
    }
    if layout_changed {
        state.last_layout = Some(layout);
    }
    state.taskbar_hidden_since = None;
    tray_fallback(state, false);
    visibility(hwnd, state, true);
    if let Some(layout) = state.last_layout.as_ref().filter(|_| !state.menu_open) {
        update_hover(
            hwnd,
            &mut state.hover,
            layout,
            monitor.rcWork,
            &mut state.pinned_hover,
        );
    }
}

fn hover_slot(layout: &Layout) -> Option<usize> {
    let mut cursor = POINT { x: 0, y: 0 };
    if (layout.edge && (layout.w != layout.panel_width || layout.reveal == 0))
        || unsafe { GetCursorPos(&mut cursor) } == 0
        || !(layout.x..layout.x + layout.w).contains(&cursor.x)
        || !(layout.y..layout.y + layout.h).contains(&cursor.y)
    {
        return None;
    }
    let offset = if layout.edge {
        cursor.y - layout.y
    } else {
        layout.x + layout.w - 1 - cursor.x
    };
    Some((offset / layout.cell) as usize)
}

fn update_hover(
    owner: HWND,
    hover: &mut crate::edge_hover::Hover,
    layout: &Layout,
    work: RECT,
    pinned: &mut Option<String>,
) {
    if layout.edge && layout.reveal == 0 {
        hover.hide();
        return;
    }
    let animated = layout.edge && !layout.options.reduce_motion;
    let timing = layout.options.edge_timing;
    let pinned_slot = pinned
        .as_ref()
        .and_then(|id| layout.readings.iter().position(|r| &r.id == id));
    if pinned_slot.is_none() {
        *pinned = None;
    }
    let Some(slot) = pinned_slot.or_else(|| hover_slot(layout)) else {
        hover.dismiss(if animated { timing.detail_ms / 2 } else { 0 });
        return;
    };
    let Some(reading) = layout
        .readings
        .get(slot)
        .filter(|reading| !reading.id.is_empty())
    else {
        hover.hide();
        return;
    };
    let dpi = layout.dpi;
    let width = px(258, dpi);
    // A grouped icon lists one line per device under its title.
    let lines = reading.group.len().max(1) as i32;
    let height = px(39 + 20 * lines, dpi);
    let gap = px(8, dpi);
    if work.right - work.left < width || work.bottom - work.top < height {
        hover.hide();
        return;
    }
    let (x, y) = if layout.edge {
        let x = if layout.options.edge_side == EdgeSide::Left {
            layout.x + layout.w + gap
        } else {
            layout.x - width - gap
        };
        (
            x,
            layout.y + slot as i32 * layout.cell + (layout.cell - height) / 2,
        )
    } else {
        let x =
            layout.x + taskbar_slot_origin(layout.w, layout.cell, slot) + (layout.cell - width) / 2;
        let y = if layout.y - height - gap >= work.top {
            layout.y - height - gap
        } else {
            layout.y + layout.h + gap
        };
        (x, y)
    };
    let x = x.clamp(work.left, work.right - width);
    let y = y.clamp(work.top, work.bottom - height);
    let palette = layout.options.visual_theme.palette(layout.light);
    let value = reading
        .detail
        .split(" · ")
        .next()
        .unwrap_or(&reading.detail);
    let connection = match reading.connection.label() {
        "" | "Unknown" => "Connected",
        value => value,
    };
    let mut status = if reading.stale {
        reading.detail.clone()
    } else if reading.low() {
        format!("{value} · Low battery")
    } else if reading.full {
        "Fully charged · 100%".into()
    } else if reading.charging {
        format!("Charging · {value}")
    } else if reading.unavailable && reading.coarse.is_none() && connection == "Wired" {
        "Wired".into()
    } else {
        format!("{connection} · {value}")
    };
    if let Some(parts) = reading.earbuds {
        status.push_str(" · ");
        status.push_str(&parts.summary());
    }
    if !reading.group.is_empty() {
        status = reading
            .group
            .iter()
            .map(|member| {
                let level = member.detail.split(" · ").next().unwrap_or(&member.detail);
                let charging = if member.shows_charge() {
                    " · Charging"
                } else {
                    ""
                };
                format!("{} · {level}{charging}", member.name)
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    if pinned_slot.is_some() && reading.group.is_empty() {
        status.push_str(" · Pinned");
    }
    hover.show(
        owner,
        crate::edge_hover::Card {
            id: reading.id.clone(),
            slide_offset: if layout.options.edge_side == EdgeSide::Left {
                -width
            } else {
                width
            },
            x,
            y,
            width,
            height,
            dpi,
            name: reading.name.clone(),
            status,
            surface: palette.surface,
            border: palette.border,
            title: palette.text,
            text: if !reading.group.is_empty() {
                palette.text
            } else if reading.unavailable && reading.coarse.is_none() || reading.stale {
                palette.muted
            } else {
                reading_colour(layout, palette, reading)
            },
        },
        if animated && pinned_slot.is_none() {
            timing.detail_delay_ms
        } else {
            0
        },
        if animated { timing.detail_ms } else { 0 },
    );
}

unsafe fn paint(hwnd: HWND, layout: &Layout) -> bool {
    render_bitmap(layout, |dc, _| {
        let pos = POINT {
            x: layout.x,
            y: layout.y,
        };
        let src = POINT { x: 0, y: 0 };
        let size = SIZE {
            cx: layout.w,
            cy: layout.h,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            if layout.edge { &pos } else { null() },
            &size,
            dc,
            &src,
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    })
    .unwrap_or(false)
}

unsafe fn render_bitmap<T>(
    layout: &Layout,
    use_pixels: impl FnOnce(HDC, &[u32]) -> T,
) -> Option<T> {
    let Layout {
        w: width,
        h: height,
        dpi,
        cell,
        scale,
        options,
        edge,
        panel_width,
        ..
    } = *layout;
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return None;
    }
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut c_void = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() || bits.is_null() {
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        return None;
    }
    let old_bitmap = SelectObject(dc, bitmap);
    let count = (width * height) as usize;
    std::slice::from_raw_parts_mut(bits.cast::<u32>(), count).fill(0);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, 0x00ff_ffff);
    let pen = CreatePen(
        PS_SOLID,
        px((i32::from(scale) + 50) / 100, dpi).max(1),
        0x00ff_ffff,
    );
    let old_pen = SelectObject(dc, pen);
    let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    let s = |v: i32| px((v * i32::from(scale) + 50) / 100, dpi);
    let font = CreateFontW(
        if layout.rings { -px(9, dpi) } else { -s(13) },
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        ANTIALIASED_QUALITY as u32,
        DEFAULT_PITCH as u32,
        wide("Segoe UI").as_ptr(),
    );
    let old_font = SelectObject(dc, font);
    let edge_content_offset = if edge && options.edge_side == EdgeSide::Left {
        panel_width - width
    } else {
        0
    };
    for (slot, reading) in layout.readings.iter().enumerate() {
        let origin = if edge {
            cell * slot as i32
        } else {
            taskbar_slot_origin(width, cell, slot)
        };
        let (left, top) = if edge {
            (panel_width / 2 - s(7) - edge_content_offset, origin + s(17))
        } else {
            (origin + s(2), (height - s(17)) / 2)
        };
        let glyph_size = |unit| if edge { s(unit * 4 / 5) } else { s(unit) };
        if !layout.rings {
            if reading.id.is_empty() && reading.unavailable {
                // A small battery outline identifies the strip while it has no readings.
                Rectangle(dc, left + s(1), top + s(4), left + s(15), top + s(13));
                MoveToEx(dc, left + s(15), top + s(7), null_mut());
                LineTo(dc, left + s(17), top + s(7));
                LineTo(dc, left + s(17), top + s(10));
                LineTo(dc, left + s(15), top + s(10));
            } else {
                draw_glyph(dc, left, top, glyph_size, reading.glyph);
            }
        }
        let icon_space =
            if !edge && !layout.rings && options.connection_icons && !reading.id.is_empty() {
                let space = s(15);
                draw_connection_glyph(
                    dc,
                    origin + cell - space,
                    (height - s(11)) / 2,
                    s,
                    reading.connection,
                );
                space
            } else {
                0
            };
        let prefix = if reading.estimated { "~" } else { "" };
        let level = if edge {
            (layout.progress[slot] + 5) / 10
        } else {
            u16::from(reading.level)
        };
        let label = if reading.unavailable {
            reading.coarse.unwrap_or("—").to_owned()
        } else if reading.full && (!edge || level == 100) {
            "Full".to_owned()
        } else if reading.charging && edge {
            format!("⚡{prefix}{level}%")
        } else {
            format!("{prefix}{level}%")
        };
        let label = if layout.rings {
            if reading.unavailable {
                "–".into()
            } else {
                reading.level.to_string()
            }
        } else {
            label
        };
        let text = wide(&label);
        let (mut rect, align) = if edge {
            (
                RECT {
                    left: -edge_content_offset,
                    top: origin + s(39),
                    right: panel_width - edge_content_offset,
                    bottom: origin + cell + s(2),
                },
                DT_CENTER,
            )
        } else if layout.rings {
            (
                RECT {
                    left: origin,
                    top: 0,
                    right: origin + cell,
                    bottom: height
                        - if reading.shows_charge() {
                            px(8, dpi)
                        } else {
                            0
                        },
                },
                DT_CENTER,
            )
        } else {
            (
                RECT {
                    left: origin + s(21),
                    top: 0,
                    right: origin + cell - s(14) - icon_space,
                    bottom: height,
                },
                DT_LEFT,
            )
        };
        DrawTextW(
            dc,
            text.as_ptr(),
            (text.len() - 1) as i32,
            &mut rect,
            align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
    SelectObject(dc, old_font);
    DeleteObject(font);
    SelectObject(dc, old_brush);
    SelectObject(dc, old_pen);
    DeleteObject(pen);
    GdiFlush();
    let palette = if layout.edge {
        layout.options.visual_theme.palette(layout.light)
    } else {
        Palette::for_theme(layout.light)
    };
    let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), count);
    for (index, pixel) in pixels.iter_mut().enumerate() {
        let x = (index % width as usize) as i32;
        let y = (index / width as usize) as i32;
        let coverage = (*pixel & 0xff) as f32 / 255.0;
        if edge {
            *pixel = edge_pixel(layout, palette, x, y, coverage);
        } else if let Some(reading) = layout.readings.get(((width - 1 - x) / cell) as usize) {
            let plate = if options.taskbar_background {
                let half_width = width as f32 / 2.0;
                let half_height = height as f32 / 2.0;
                let inset = px(2, dpi) as f32;
                let distance = rounded_rect_distance(
                    x as f32 + 0.5 - half_width,
                    y as f32 + 0.5 - half_height,
                    half_width - 0.5,
                    (half_height - inset).max(1.0),
                    (px(6, dpi) as f32).min((half_height - inset).max(1.0)),
                );
                blend_pixel(0, palette.surface, 0.9 * (0.5 - distance).clamp(0.0, 1.0))
            } else {
                0
            };
            let label_start = px((21 * i32::from(layout.scale) + 50) / 100, layout.dpi);
            if layout.rings {
                let dx = (x % cell) as f32 + 0.5 - cell as f32 / 2.0;
                let dy = y as f32 + 0.5 - height as f32 / 2.0;
                let radius = (cell.min(height) as f32 / 2.0 - 2.0).max(1.0);
                let ring = (1.55 - (dx.hypot(dy) - radius).abs()).clamp(0.0, 1.0);
                let angle = dx.atan2(-dy).rem_euclid(std::f32::consts::TAU);
                let ink = reading_colour(layout, palette, reading);
                let arc = if !reading.unavailable
                    && angle <= std::f32::consts::TAU * f32::from(reading.level.min(100)) / 100.0
                {
                    ink
                } else {
                    palette.border
                };
                let mut painted = blend_pixel(blend_pixel(plate, arc, ring), ink, coverage);
                if reading.shows_charge() {
                    let bolt_width = px(8, dpi);
                    let bolt_height = px(9, dpi);
                    let bolt = charging_bolt(
                        x % cell - (cell - bolt_width) / 2,
                        y - height / 2 + px(1, dpi),
                        bolt_width,
                        bolt_height,
                    );
                    painted = blend_pixel(painted, taskbar_charge_ink(layout.light), bolt);
                }
                *pixel = taskbar_hit_pixel(painted);
                continue;
            }
            let ink = if x % cell < label_start {
                if reading.id.is_empty() && reading.unavailable {
                    palette.accent
                } else {
                    reading.glyph_colour(layout.light)
                }
            } else if options.connection_icons
                && x % cell >= cell - px((15 * i32::from(scale) + 50) / 100, dpi)
            {
                palette.muted
            } else {
                reading_colour(layout, palette, reading)
            };
            let mut painted = blend_pixel(plate, ink, coverage);
            if reading.shows_charge() {
                let connection = if options.connection_icons { s(15) } else { 0 };
                let bolt_height = s(15).min(height);
                let bolt = charging_bolt(
                    x % cell - (cell - connection - s(12)),
                    y - (height - bolt_height) / 2,
                    s(10),
                    bolt_height,
                );
                painted = blend_pixel(painted, taskbar_charge_ink(layout.light), bolt);
            }
            *pixel = taskbar_hit_pixel(painted);
        }
    }
    let result = use_pixels(dc, pixels);
    SelectObject(dc, old_bitmap);
    DeleteObject(bitmap);
    DeleteDC(dc);
    Some(result)
}

#[derive(Default)]
pub struct WidgetPreview(Option<(Layout, egui::TextureHandle)>);

impl WidgetPreview {
    pub fn render(
        &mut self,
        ctx: &egui::Context,
        options: WidgetOptions,
        readings: Vec<WidgetReading>,
        edge_frame: Option<EdgeFrame>,
        taskbar_light: bool,
    ) -> Option<&egui::TextureHandle> {
        let edge = edge_frame.is_some();
        let scale = options.scale;
        let rings = !edge && options.taskbar_mode == TaskbarMode::Rings;
        let cell = if rings {
            28
        } else if edge {
            (56 * i32::from(scale) + 50) / 100
        } else {
            taskbar_cell_width(scale, 96, options.connection_icons)
        };
        let count = readings.len() as i32;
        let mut layout = Layout {
            x: 0,
            y: 0,
            w: cell * count,
            h: 32,
            dpi: 96,
            light: taskbar_light,
            cell,
            scale,
            options,
            phase: false,
            readings,
            edge,
            panel_width: cell,
            reveal: 0,
            progress: Vec::new(),
            rings,
        };
        if let Some(frame) = edge_frame {
            layout.light = options.visual_theme.is_light(match options.theme {
                Theme::System => taskbar_light,
                Theme::Light => true,
                Theme::Dark => false,
            });
            let grip = (6 * i32::from(scale) + 50) / 100;
            layout.reveal = frame.reveal(cell, grip);
            layout.w = grip + layout.reveal;
            layout.h = if layout.reveal == 0 {
                50
            } else {
                cell * count + 10
            };
            layout.progress = layout
                .readings
                .iter()
                .map(|r| frame.progress(f32::from(r.level)))
                .collect();
        }
        if self
            .0
            .as_ref()
            .is_none_or(|(previous, _)| previous != &layout)
        {
            let width = layout.w as usize;
            let height = layout.h as usize;
            let image = unsafe {
                render_bitmap(&layout, |_, pixels| {
                    let rgba: Vec<_> = pixels
                        .iter()
                        .flat_map(|pixel| {
                            let [b, g, r, a] = pixel.to_le_bytes();
                            [r, g, b, a]
                        })
                        .collect();
                    egui::ColorImage::from_rgba_premultiplied([width, height], &rgba)
                })
            };
            self.0 = image.map(|image| {
                (
                    layout,
                    ctx.load_texture("widget-preview", image, egui::TextureOptions::LINEAR),
                )
            });
        }
        self.0.as_ref().map(|(_, texture)| texture)
    }
}

fn reading_colour(layout: &Layout, palette: &Palette, reading: &WidgetReading) -> Rgb {
    if reading.stale {
        return palette.muted;
    }
    if reading.unavailable {
        return match reading.coarse {
            Some("Empty" | "Low") => palette.low,
            Some("Medium") => palette.battery_level(60, reading.low_threshold),
            Some("Full") => palette.full,
            _ => palette.muted,
        };
    }
    let base = palette.battery_colour(
        reading.level,
        reading.low_threshold,
        reading.charging,
        reading.full,
    );
    if !reading.charging || reading.full || !layout.phase {
        return base;
    }
    let pulse = |channel: u8, text: u8| ((3 * u16::from(channel) + u16::from(text)) / 4) as u8;
    (
        pulse(base.0, palette.text.0),
        pulse(base.1, palette.text.1),
        pulse(base.2, palette.text.2),
    )
}

/// Premultiplied BGRA for UpdateLayeredWindow, using a monochrome GDI text mask.
fn blend_pixel(dst: u32, colour: Rgb, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    let inverse = 255 - a;
    let over = |value: u32, shift: u32| {
        ((value * a + ((dst >> shift) & 0xff) * inverse + 127) / 255) << shift
    };
    over(255, 24)
        | over(u32::from(colour.0), 16)
        | over(u32::from(colour.1), 8)
        | over(u32::from(colour.2), 0)
}

fn rounded_rect_distance(x: f32, y: f32, half_width: f32, half_height: f32, radius: f32) -> f32 {
    let dx = x.abs() - half_width + radius;
    let dy = y.abs() - half_height + radius;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

fn edge_pixel(layout: &Layout, palette: &Palette, x: i32, y: i32, mask: f32) -> u32 {
    use std::f32::consts::TAU;

    let scale = f32::from(layout.scale) / 100.0 * layout.dpi as f32 / 96.0;
    let left = layout.options.edge_side == EdgeSide::Left;
    let x = x as f32 + 0.5;
    let py = y as f32 + 0.5;
    let half_h = layout.h as f32 / 2.0;
    if layout.reveal == 0 {
        let x = if left { layout.w as f32 - x } else { x };
        let half_w = layout.w as f32 / 2.0;
        let dist =
            rounded_rect_distance(x - half_w - 1.0, py - half_h, half_w + 1.0, half_h, half_w);
        let accent =
            if layout.options.accent == wireless_battery_monitor::preferences::Accent::System {
                palette.accent
            } else {
                layout.options.accent.rgb(layout.light)
            };
        let inner = 0.94 * (0.5 - dist).clamp(0.0, 1.0);
        let glow = 0.24 * (1.0 - dist.max(0.0) / (2.0 * scale)).max(0.0);
        return blend_pixel(0, accent, inner.max(glow));
    }

    let x = if left {
        x + (layout.panel_width - layout.w) as f32
    } else {
        x
    };
    let half_w = layout.panel_width as f32 / 2.0;
    let dist = rounded_rect_distance(x - half_w, py - half_h, half_w, half_h, 10.0 * scale);
    let outer = (0.5 - dist).clamp(0.0, 1.0);
    if outer == 0.0 {
        return 0;
    }
    let mut out = blend_pixel(0, palette.surface, 0.98 * outer);
    out = blend_pixel(
        out,
        palette.border,
        0.85 * outer * (1.0 + dist).clamp(0.0, 1.0),
    );

    let slot = (y / layout.cell) as usize;
    let Some(reading) = layout.readings.get(slot) else {
        return out;
    };
    let dx = x - half_w;
    let dy = py - (slot as i32 * layout.cell) as f32 - 24.0 * scale;
    let radius = 15.0 * scale;
    let radial_distance = (dx.hypot(dy) - radius).abs();
    let thickness = 1.55 * scale;
    let base = reading_colour(layout, palette, reading);
    if radial_distance < thickness + 3.0 * scale {
        out = blend_pixel(
            out,
            palette.border,
            (thickness + 0.5 - radial_distance).clamp(0.0, 1.0),
        );
        let angle = dx.atan2(-dy).rem_euclid(TAU);
        if let Some(level) = reading.coarse {
            let filled_segments = match level {
                "Empty" => 0,
                "Low" => 1,
                "Medium" => 2,
                _ => 3,
            };
            let segment = angle * 3.0 / TAU;
            if (segment as u8) < filled_segments && segment.fract() < 0.84 {
                out = blend_pixel(
                    out,
                    base,
                    (thickness + 0.5 - radial_distance).clamp(0.0, 1.0),
                );
            }
        }
        let fraction = f32::from(layout.progress[slot]) / 1000.0;
        if fraction > 0.0 {
            let sweep = TAU * fraction;
            let arc_distance = if angle <= sweep {
                radial_distance
            } else {
                let start = dx.hypot(dy + radius);
                let end = (dx - radius * sweep.sin()).hypot(dy + radius * sweep.cos());
                start.min(end)
            };
            let intensity = if fraction >= 0.999 {
                0.94 + 0.06 * (angle / TAU).cos()
            } else {
                0.40 + 0.60 * (angle / sweep).min(1.0)
            };
            let glow = (1.0 - arc_distance / (thickness + 2.0 * scale)).clamp(0.0, 1.0);
            out = blend_pixel(out, base, glow * glow * 0.26);
            out = blend_pixel(
                out,
                base,
                intensity * (thickness + 0.5 - arc_distance).clamp(0.0, 1.0),
            );
        }
    }
    let label = if y % layout.cell >= (39.0 * scale).floor() as i32 {
        base
    } else {
        reading.glyph_colour(layout.light)
    };
    blend_pixel(out, label, mask * outer)
}

fn taskbar_cell_width(scale: u16, dpi: u32, connection_icons: bool) -> i32 {
    let units = if connection_icons { 88 } else { 73 };
    px((units * i32::from(scale) + 50) / 100, dpi)
}

unsafe fn draw_connection_glyph(
    dc: HDC,
    left: i32,
    top: i32,
    s: impl Fn(i32) -> i32,
    connection: Connection,
) {
    let line = |x1, y1, x2, y2| {
        MoveToEx(dc, left + s(x1), top + s(y1), null_mut());
        LineTo(dc, left + s(x2), top + s(y2));
    };
    match connection {
        Connection::Bluetooth => {
            line(6, 0, 6, 12);
            line(6, 0, 9, 3);
            line(9, 3, 3, 9);
            line(3, 3, 9, 9);
            line(9, 9, 6, 12);
        }
        Connection::Usb | Connection::Wired => {
            line(6, 0, 6, 12);
            line(4, 2, 6, 0);
            line(6, 0, 8, 2);
            line(3, 4, 3, 6);
            line(3, 6, 6, 8);
            line(9, 5, 9, 8);
            line(9, 8, 6, 10);
        }
        Connection::Dongle => {
            line(4, 1, 8, 1);
            line(4, 1, 4, 4);
            line(8, 1, 8, 4);
            let brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
            Rectangle(dc, left + s(3), top + s(4), left + s(10), top + s(11));
            SelectObject(dc, brush);
        }
        Connection::Wireless => {
            line(1, 4, 6, 1);
            line(6, 1, 12, 4);
            line(3, 7, 6, 5);
            line(6, 5, 10, 7);
            line(6, 9, 6, 11);
        }
        Connection::Unknown => {}
    }
}

unsafe fn draw_glyph(
    dc: HDC,
    left: i32,
    top: i32,
    s: impl Fn(i32) -> i32,
    glyph: crate::icon::DeviceGlyph,
) {
    use crate::icon::DeviceGlyph;
    let line = |x1, y1, x2, y2| {
        MoveToEx(dc, left + s(x1), top + s(y1), null_mut());
        LineTo(dc, left + s(x2), top + s(y2));
    };
    let solid = GetStockObject(WHITE_BRUSH);
    let old = SelectObject(dc, solid);
    match glyph {
        DeviceGlyph::Headset => {
            Arc(
                dc,
                left + s(1),
                top + s(1),
                left + s(17),
                top + s(17),
                left + s(17),
                top + s(9),
                left + s(1),
                top + s(9),
            );
            RoundRect(
                dc,
                left + s(1),
                top + s(8),
                left + s(6),
                top + s(17),
                s(4),
                s(4),
            );
            RoundRect(
                dc,
                left + s(12),
                top + s(8),
                left + s(17),
                top + s(17),
                s(4),
                s(4),
            );
        }
        DeviceGlyph::Mouse => {
            RoundRect(dc, left + s(4), top, left + s(14), top + s(18), s(9), s(9));
            let wheel = CreatePen(PS_SOLID, s(2).max(1), 0x0070_7070);
            let previous = SelectObject(dc, wheel);
            line(9, 4, 9, 8);
            SelectObject(dc, previous);
            DeleteObject(wheel);
        }
        DeviceGlyph::Earbuds => {
            for x in [2, 10] {
                Ellipse(dc, left + s(x), top + s(3), left + s(x + 6), top + s(10));
                RoundRect(
                    dc,
                    left + s(x + 1),
                    top + s(7),
                    left + s(x + 4),
                    top + s(15),
                    s(2),
                    s(2),
                );
            }
        }
        DeviceGlyph::Keyboard => {
            let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
            RoundRect(
                dc,
                left + s(1),
                top + s(4),
                left + s(18),
                top + s(14),
                s(4),
                s(4),
            );
            for x in [4, 7, 10, 13] {
                line(x, 7, x + 1, 7);
            }
            line(5, 10, 13, 10);
            SelectObject(dc, old_brush);
        }
        DeviceGlyph::Gamepad => {
            let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
            let outline = [
                (1, 14),
                (3, 7),
                (6, 4),
                (12, 4),
                (15, 7),
                (17, 14),
                (15, 15),
                (11, 11),
                (7, 11),
                (3, 15),
                (1, 14),
            ]
            .map(|(x, y)| POINT {
                x: left + s(x),
                y: top + s(y),
            });
            Polyline(dc, outline.as_ptr(), outline.len() as i32);
            line(4, 8, 8, 8);
            line(6, 6, 6, 10);
            line(11, 7, 12, 7);
            line(13, 9, 14, 9);
            SelectObject(dc, old_brush);
        }
        DeviceGlyph::Bluetooth => {
            line(9, 1, 9, 17);
            line(9, 1, 14, 5);
            line(14, 5, 4, 13);
            line(4, 5, 14, 13);
            line(14, 13, 9, 17);
        }
    }
    SelectObject(dc, old);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(level: u8) -> Layout {
        Layout {
            x: 0,
            y: 0,
            w: 56,
            h: 66,
            dpi: 96,
            light: false,
            cell: 56,
            scale: 100,
            options: WidgetOptions::default(),
            phase: false,
            readings: vec![WidgetReading {
                level,
                low_threshold: 20,
                ..Default::default()
            }],
            edge: true,
            rings: false,
            panel_width: 56,
            reveal: 50,
            progress: vec![u16::from(level) * 10],
        }
    }

    #[test]
    fn a_sleeping_mouse_keeps_its_last_level_on_the_taskbar() {
        use wireless_battery_monitor::preferences::LiveReading;
        let reading = |checked_at| LiveReading {
            checked_at,
            level: Some(12),
            stale: true,
            ..Default::default()
        };
        let mut settings = Settings::default();
        let mut snapshot = LiveSnapshot {
            devices: [reading(1_000), reading(1_000)],
            ..Default::default()
        };
        let shown = |settings: &Settings, snapshot: &LiveSnapshot, now| {
            readings_for_display(&widget_readings(settings, snapshot, now), settings, false)
        };
        let mouse = shown(&settings, &snapshot, 1_300);
        assert_eq!(mouse.len(), 1, "a headset that is switched off is left out");
        assert_eq!(mouse[0].glyph, DeviceGlyph::Mouse);
        assert_eq!(mouse[0].detail, "12% · last read 5 min ago");
        assert!(mouse[0].stale && !mouse[0].low());
        assert!(shown(&settings, &snapshot, 2_000).is_empty());

        settings.show_last_battery = true;
        assert_eq!(shown(&settings, &snapshot, 1_300).len(), 2);
        snapshot.devices[1] = LiveReading::default();
        assert_eq!(shown(&settings, &snapshot, 1_300).len(), 1);
    }

    #[test]
    fn devices_of_one_type_share_an_icon_showing_the_lowest_level() {
        use crate::icon::DeviceGlyph;
        let device = |id: &str, glyph, level| WidgetReading {
            id: id.into(),
            name: id.into(),
            detail: format!("{level}%"),
            glyph,
            level,
            ..Default::default()
        };
        let grouped = group_by_type(vec![
            device("FreeArc", DeviceGlyph::Earbuds, 90),
            device("MAD R", DeviceGlyph::Mouse, 95),
            device("FreeBuds 6i", DeviceGlyph::Earbuds, 100),
            device("K20i", DeviceGlyph::Earbuds, 40),
        ]);
        assert_eq!(grouped.len(), 2);
        let earbuds = &grouped[0];
        assert_eq!(earbuds.name, "Earbuds · 3 devices");
        assert_eq!(earbuds.level, 40, "the lowest level is shown");
        assert_eq!(earbuds.group.len(), 3);
        assert_eq!(earbuds.id, "group:Earbuds");
        let mouse = &grouped[1];
        assert_eq!(mouse.name, "MAD R");
        assert!(mouse.group.is_empty(), "a single device stays as it is");
    }

    #[test]
    fn lookalike_devices_get_different_icon_colours() {
        use crate::icon::DeviceGlyph;
        use wireless_battery_monitor::preferences::Accent;
        let earbuds = |name: &str, accent| WidgetReading {
            name: name.into(),
            glyph: DeviceGlyph::Earbuds,
            glyph_accent: accent,
            ..Default::default()
        };
        let mut readings = vec![
            earbuds("HUAWEI FreeArc", None),
            earbuds("HUAWEI FreeBuds 6i", None),
            earbuds("soundcore K20i", None),
            earbuds("Pinned colour", Some(Accent::Violet)),
            WidgetReading {
                name: "Logitech G435".into(),
                glyph: DeviceGlyph::Headset,
                ..Default::default()
            },
        ];
        distinguish_lookalikes(&mut readings);
        let colours: Vec<_> = readings[..3]
            .iter()
            .map(|r| r.glyph_colour(false))
            .collect();
        assert_ne!(colours[0], colours[1]);
        assert_ne!(colours[0], colours[2]);
        assert_ne!(colours[1], colours[2]);
        assert_eq!(
            readings[0].glyph_accent, None,
            "the first keeps its default colour"
        );
        assert_eq!(
            readings[3].glyph_accent,
            Some(Accent::Violet),
            "a chosen colour stays"
        );
        assert_eq!(
            readings[4].glyph_accent, None,
            "a unique device keeps its colour"
        );
    }

    #[test]
    fn medium_ring_uses_amber() {
        let pixel = edge_pixel(&example(50), Palette::for_theme(false), 43, 24, 0.0);
        let red = (pixel >> 16) & 255;
        let blue = pixel & 255;
        assert!(red > 100 && red > blue);
    }

    #[test]
    fn zero_percent_retains_the_track_without_a_filled_arc() {
        let pixel = edge_pixel(&example(0), Palette::for_theme(false), 43, 24, 0.0);
        assert!(((pixel >> 16) & 255) < 100);
    }
}
