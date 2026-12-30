//! Persistent user preferences and platform-independent charging/alert policy.
use crate::battery::{BatteryReading, Connection, DeviceKind};
use crate::palette::{Palette, Rgb, VisualTheme};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    #[default]
    System,
    Mint,
    Blue,
    Violet,
}
impl Accent {
    pub const ALL: [Self; 4] = [Self::System, Self::Mint, Self::Blue, Self::Violet];
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Match theme",
            Self::Mint => "Mint",
            Self::Blue => "Blue",
            Self::Violet => "Violet",
        }
    }
    pub fn rgb(self, light: bool) -> Rgb {
        match (self, light) {
            (Self::System, _) => Palette::for_theme(light).accent,
            (Self::Mint, true) => (0, 106, 79),
            (Self::Mint, false) => (105, 222, 184),
            (Self::Blue, true) => (16, 82, 160),
            (Self::Blue, false) => (130, 190, 255),
            (Self::Violet, true) => (92, 45, 155),
            (Self::Violet, false) => (194, 154, 250),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    System,
    Dark,
    Light,
}
impl Theme {
    pub const ALL: [Self; 3] = [Self::System, Self::Dark, Self::Light];
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeSide {
    Left,
    #[default]
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskbarMode {
    #[default]
    Standard,
    Adaptive,
    Rings,
    Tray,
}

impl TaskbarMode {
    pub const ALL: [Self; 4] = [Self::Standard, Self::Adaptive, Self::Rings, Self::Tray];

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Adaptive => "Automatic · compact rings then tray",
            Self::Rings => "Compact rings",
            Self::Tray => "Windows tray icons",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplaySettings {
    pub taskbar: bool,
    pub taskbar_scale: u16,
    pub taskbar_offset: u16,
    pub taskbar_mode: TaskbarMode,
    pub connection_icons: bool,
    pub background: bool,
    pub edge: bool,
    pub edge_scale: u16,
    pub edge_side: EdgeSide,
    pub edge_height: u8,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            taskbar: false,
            taskbar_scale: 100,
            taskbar_offset: 4,
            taskbar_mode: TaskbarMode::Adaptive,
            connection_icons: true,
            background: false,
            edge: false,
            edge_scale: 100,
            edge_side: EdgeSide::Right,
            edge_height: 50,
        }
    }
}

impl DisplaySettings {
    pub fn taskbar_options(self, base: WidgetOptions) -> WidgetOptions {
        WidgetOptions {
            taskbar: self.taskbar && base.taskbar,
            scale: self.taskbar_scale,
            offset: self.taskbar_offset,
            taskbar_mode: self.taskbar_mode,
            connection_icons: self.connection_icons,
            taskbar_background: self.background,
            ..base
        }
    }

    pub fn edge_options(self, base: WidgetOptions) -> WidgetOptions {
        WidgetOptions {
            edge: self.edge && base.edge,
            scale: self.edge_scale,
            edge_side: self.edge_side,
            edge_height_percent: self.edge_height,
            ..base
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetOptions {
    pub visible: [bool; 2],
    pub scale: u16,
    pub accent: Accent,
    pub animate: bool,
    pub reduce_motion: bool,
    pub connection_icons: bool,
    pub taskbar_background: bool,
    pub taskbar_mode: TaskbarMode,
    pub monitor_slot: u8,
    pub offset: u16,
    pub taskbar: bool,
    pub edge: bool,
    pub edge_side: EdgeSide,
    pub edge_height_percent: u8,
    pub edge_timing: crate::edge_motion::EdgeTiming,
    pub theme: Theme,
    pub visual_theme: VisualTheme,
}
impl Default for WidgetOptions {
    fn default() -> Self {
        Settings::default().widget_options()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceProfile {
    pub custom: bool,
    pub low_threshold: u8,
    pub refresh_seconds: u64,
    pub low_notifications: bool,
    pub full_notifications: bool,
}
impl Default for DeviceProfile {
    fn default() -> Self {
        Self {
            custom: false,
            low_threshold: 20,
            refresh_seconds: 60,
            low_notifications: true,
            full_notifications: true,
        }
    }
}
impl DeviceProfile {
    fn validated(mut self) -> Self {
        self.low_threshold = self.low_threshold.clamp(5, 50);
        self.refresh_seconds = self.refresh_seconds.clamp(15, 300);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetectedProfile {
    pub name: String,
    pub visible: bool,
    pub alerts: Option<DetectedAlerts>,
}

impl Default for DetectedProfile {
    fn default() -> Self {
        Self {
            name: String::new(),
            visible: true,
            alerts: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedAlerts {
    pub low_threshold: u8,
    pub low_notifications: bool,
    pub full_notifications: bool,
}

impl From<DeviceProfile> for DetectedAlerts {
    fn from(profile: DeviceProfile) -> Self {
        Self {
            low_threshold: profile.low_threshold,
            low_notifications: profile.low_notifications,
            full_notifications: profile.full_notifications,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DevicePlacement {
    pub devices: bool,
    pub taskbar: Option<bool>,
    pub edge: Option<bool>,
    pub pinned: bool,
    pub order: Option<u16>,
    pub icon: Option<InputKind>,
    pub icon_accent: Option<Accent>,
}

impl Default for DevicePlacement {
    fn default() -> Self {
        Self {
            devices: true,
            taskbar: None,
            edge: None,
            pinned: false,
            order: None,
            icon: None,
            icon_accent: None,
        }
    }
}

pub fn device_order(pinned: bool, low: bool, level: Option<u8>) -> (bool, bool, u8) {
    (!pinned, !low, level.unwrap_or(u8::MAX))
}

pub fn device_container_key(bytes: &[u8; 16]) -> Option<String> {
    // Exclude the null and shared Windows system containers.
    bytes[..8]
        .iter()
        .any(|byte| *byte != 0)
        .then(|| local_id("unit-", bytes))
}

/// The container Windows gives to the computer itself and to the devices built into it, such as a
/// laptop's own touchpad: {00000000-0000-0000-ffff-ffffffffffff}.
pub fn is_computer_container(bytes: &[u8; 16]) -> bool {
    bytes[..8] == [0; 8] && bytes[8..] == [0xff; 8]
}

/// Accept a Windows GUID emitted by a reader and encode it like a native GUID property.
pub fn device_container_from_guid(guid: &str) -> Option<String> {
    let guid = guid.trim_matches(['{', '}']);
    let mut fields = guid.split('-');
    let first = fields.next()?;
    let second = fields.next()?;
    let third = fields.next()?;
    let fourth = fields.next()?;
    let fifth = fields.next()?;
    if [
        first.len(),
        second.len(),
        third.len(),
        fourth.len(),
        fifth.len(),
    ] != [8, 4, 4, 4, 12]
        || fields.next().is_some()
    {
        return None;
    }
    let mut bytes = [0; 16];
    bytes[..4].copy_from_slice(&u32::from_str_radix(first, 16).ok()?.to_le_bytes());
    bytes[4..6].copy_from_slice(&u16::from_str_radix(second, 16).ok()?.to_le_bytes());
    bytes[6..8].copy_from_slice(&u16::from_str_radix(third, 16).ok()?.to_le_bytes());
    bytes[8..10].copy_from_slice(&u16::from_str_radix(fourth, 16).ok()?.to_be_bytes());
    bytes[10..].copy_from_slice(&u64::from_str_radix(fifth, 16).ok()?.to_be_bytes()[2..]);
    device_container_key(&bytes)
}

/// Stable local key without writing the device path or Bluetooth address to disk.
pub fn local_id(namespace: &str, bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf29ce484222325u64, |value, byte| {
        (value ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    });
    format!("{namespace}{hash:016x}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SliderAppearance {
    pub scale: u16,
    pub animate: bool,
    pub monitor_slot: u8,
}

impl Default for SliderAppearance {
    fn default() -> Self {
        Self {
            scale: 100,
            animate: true,
            monitor_slot: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MadRVariant {
    #[default]
    Automatic,
    MadR,
    Plus,
    Major,
    MajorPlus,
}

impl MadRVariant {
    pub const ALL: [Self; 5] = [
        Self::Automatic,
        Self::MadR,
        Self::Plus,
        Self::Major,
        Self::MajorPlus,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::MadR => "VXE MAD R",
            Self::Plus => "VXE MAD R+",
            Self::Major => "VXE MAD R Major",
            Self::MajorPlus => "VXE MAD R Major+",
        }
    }
}

/// Version of the settings file this build writes. Raise it, and add a step to
/// `Settings::migrate`, whenever a saved field is renamed, removed or reinterpreted.
pub const SETTINGS_VERSION: u32 = 3;

/// Files written before versioning carry no number and are version 1.
fn legacy_settings_version() -> u32 {
    1
}

/// For flags added later: a file that already exists belongs to someone who has used GearDot.
fn already_done() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The settings file format; see `SETTINGS_VERSION`.
    #[serde(default = "legacy_settings_version")]
    pub settings_version: u32,
    pub start_with_windows: bool,
    pub low_notifications: bool,
    pub full_notifications: bool,
    pub low_threshold: u8,
    pub refresh_seconds: u64,
    pub show_headset: bool,
    pub show_mouse: bool,
    pub widget_scale: u16,
    pub widget_accent: Accent,
    pub animate_charging: bool,
    pub reduce_motion: bool,
    pub compact_device_cards: bool,
    pub show_last_battery: bool,
    /// Look for a newer GearDot release once a day.
    pub check_for_updates: bool,
    /// Show one taskbar icon per device type, listing the devices on hover.
    pub taskbar_group_by_type: bool,
    pub independent_displays: bool,
    pub display_settings: std::collections::BTreeMap<String, DisplaySettings>,
    pub controller_vibration: bool,
    /// Read the older Logitech G435 receiver, which stops its sound for a second or two.
    pub read_older_g435: bool,
    pub connection_icons: bool,
    pub taskbar_background: bool,
    pub taskbar_mode: TaskbarMode,
    pub theme: Theme,
    pub visual_theme: VisualTheme,
    pub headset_name: String,
    pub mouse_name: String,
    pub mad_r_variant: MadRVariant,
    pub monitor_slot: u8,
    pub widget_offset: u16,
    pub notification_sound: bool,
    pub battery_alerts_muted: bool,
    pub taskbar_widget: bool,
    pub tray_device: Option<String>,
    #[serde(rename = "edge_slider")]
    pub edge_widget: bool,
    pub edge_side: EdgeSide,
    pub edge_height_percent: u8,
    pub edge_timing: crate::edge_motion::EdgeTiming,
    #[serde(default)]
    pub slider_appearance: Option<SliderAppearance>,
    pub connection_alerts: bool,
    pub profiles: [DeviceProfile; 2],
    pub detected_profiles: std::collections::BTreeMap<String, DetectedProfile>,
    pub linked_devices: std::collections::BTreeMap<String, String>,
    pub hid_calibrations: std::collections::BTreeMap<String, crate::hid_calibration::Calibration>,
    pub battery_history: bool,
    pub device_placements: std::collections::BTreeMap<String, DevicePlacement>,
    pub devices_background: Option<String>,
    pub background_opacity: u8,
    pub theme_transparency: std::collections::BTreeMap<VisualTheme, u8>,
    /// The first-start tip on the Devices page was closed.
    #[serde(default = "already_done")]
    pub welcome_dismissed: bool,
    /// Pairs of device ids (see `device_links::pair_key`) the user said are not one device.
    pub not_linked: std::collections::BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            settings_version: SETTINGS_VERSION,
            start_with_windows: false,
            low_notifications: true,
            full_notifications: true,
            low_threshold: 20,
            refresh_seconds: 60,
            show_headset: true,
            show_mouse: true,
            widget_scale: 100,
            widget_accent: Accent::System,
            animate_charging: true,
            reduce_motion: false,
            compact_device_cards: false,
            show_last_battery: false,
            check_for_updates: true,
            taskbar_group_by_type: true,
            independent_displays: false,
            display_settings: Default::default(),
            controller_vibration: false,
            read_older_g435: false,
            connection_icons: false,
            taskbar_background: false,
            taskbar_mode: TaskbarMode::Standard,
            theme: Theme::System,
            visual_theme: VisualTheme::default(),
            headset_name: String::new(),
            mouse_name: String::new(),
            mad_r_variant: MadRVariant::default(),
            monitor_slot: 0,
            widget_offset: 4,
            notification_sound: true,
            battery_alerts_muted: false,
            taskbar_widget: true,
            // The slider opens when the pointer reaches the screen edge, which surprises
            // people who did not ask for it; it is one switch away in Settings.
            edge_widget: false,
            connection_alerts: false,
            tray_device: None,
            edge_side: EdgeSide::Right,
            edge_height_percent: 50,
            edge_timing: Default::default(),
            slider_appearance: Some(SliderAppearance::default()),
            profiles: [DeviceProfile::default(); 2],
            detected_profiles: Default::default(),
            linked_devices: Default::default(),
            hid_calibrations: Default::default(),
            // Needed for the time left on device cards; readings stay on this PC.
            battery_history: true,
            device_placements: Default::default(),
            devices_background: None,
            background_opacity: 45,
            theme_transparency: Default::default(),
            welcome_dismissed: false,
            not_linked: Default::default(),
        }
    }
}

impl Settings {
    /// Defaults for Restore defaults, keeping what describes this PC and its devices:
    /// Windows startup, HID calibrations, linked devices and the closed first-start tip.
    pub fn defaults_keeping_device_data(&self) -> Self {
        Self {
            start_with_windows: self.start_with_windows,
            hid_calibrations: self.hid_calibrations.clone(),
            linked_devices: self.linked_devices.clone(),
            not_linked: self.not_linked.clone(),
            welcome_dismissed: self.welcome_dismissed,
            ..Self::default()
        }
    }

    pub fn validated(mut self) -> Self {
        let mut kept = 0;
        self.not_linked.retain(|key| {
            kept += 1;
            key.len() <= 130 && kept <= 32
        });
        self.low_threshold = self.low_threshold.clamp(5, 50);
        self.refresh_seconds = self.refresh_seconds.clamp(15, 300);
        self.widget_scale = self.widget_scale.clamp(80, 130);
        self.headset_name = validated_name(&self.headset_name);
        self.mouse_name = validated_name(&self.mouse_name);
        self.monitor_slot = self.monitor_slot.min(8);
        self.display_settings.retain(|key, prefs| {
            prefs.taskbar_scale = prefs.taskbar_scale.clamp(80, 130);
            prefs.edge_scale = prefs.edge_scale.clamp(80, 130);
            prefs.taskbar_offset = prefs.taskbar_offset.min(240);
            prefs.edge_height = prefs.edge_height.min(100);
            key.starts_with("display-") && key.len() == 24
        });
        self.widget_offset = self.widget_offset.min(240);
        self.edge_height_percent = self.edge_height_percent.min(100);
        self.edge_timing = self.edge_timing.validated();
        let mut slider = self.slider_appearance();
        slider.scale = slider.scale.clamp(80, 130);
        slider.monitor_slot = slider.monitor_slot.min(8);
        self.slider_appearance = Some(slider);
        self.tray_device = self
            .tray_device
            .filter(|id| !id.is_empty() && id.len() <= 64);
        self.profiles = self.profiles.map(DeviceProfile::validated);
        self.background_opacity = self.background_opacity.min(100);
        for value in self.theme_transparency.values_mut() {
            *value = (*value).min(85);
        }
        self.devices_background = self
            .devices_background
            .filter(|id| id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit()));
        self.detected_profiles.retain(|id, profile| {
            profile.name = validated_name(&profile.name);
            if let Some(alerts) = &mut profile.alerts {
                alerts.low_threshold = alerts.low_threshold.clamp(5, 50);
            }
            !id.is_empty() && id.len() <= 64 && *profile != DetectedProfile::default()
        });
        let mut members = std::collections::BTreeSet::new();
        self.linked_devices.retain(|secondary, primary| {
            let valid = secondary != primary
                && [secondary, primary]
                    .into_iter()
                    .all(|id| !id.is_empty() && id.len() <= 64 && !id.starts_with("xinput-"))
                && !members.contains(secondary)
                && !members.contains(primary);
            if valid {
                members.extend([secondary.clone(), primary.clone()]);
            }
            valid
        });
        let mut calibration_count = 0;
        self.hid_calibrations.retain(|id, rule| {
            let valid = id.starts_with("hid-")
                && id.len() <= 64
                && rule.field.valid()
                && calibration_count < 4;
            calibration_count += usize::from(valid);
            valid
        });
        self.device_placements.retain(|id, placement| {
            !id.is_empty() && id.len() <= 64 && *placement != DevicePlacement::default()
        });
        self
    }
    pub fn device_name(&self, kind: DeviceKind) -> &str {
        let custom = match kind {
            DeviceKind::Headset => &self.headset_name,
            DeviceKind::Mouse => &self.mouse_name,
        };
        if custom.is_empty() {
            if kind == DeviceKind::Mouse && self.mad_r_variant != MadRVariant::Automatic {
                self.mad_r_variant.label()
            } else {
                kind.name()
            }
        } else {
            custom
        }
    }
    pub fn current_theme_transparency(&self) -> u8 {
        self.theme_transparency
            .get(&self.visual_theme)
            .copied()
            .unwrap_or(if self.visual_theme == VisualTheme::Glass {
                70
            } else {
                0
            })
    }

    pub fn detected_name<'a>(&'a self, id: &str, fallback: &'a str) -> &'a str {
        self.detected_profiles
            .get(id)
            .map(|p| p.name.as_str())
            .filter(|name| !name.is_empty())
            .unwrap_or(fallback)
    }
    fn has_device_profile(&self, id: &str) -> bool {
        self.detected_profiles.contains_key(id)
            || self.device_placements.contains_key(id)
            || self.tray_device.as_deref() == Some(id)
            || self.is_linked(id)
    }

    pub fn linked_profile<'a>(&'a self, id: &'a str) -> &'a str {
        self.linked_devices.get(id).map_or(id, String::as_str)
    }

    pub fn is_linked(&self, id: &str) -> bool {
        self.linked_devices.contains_key(id)
            || self.linked_devices.values().any(|primary| primary == id)
    }

    pub fn link_devices(&mut self, primary: &str, secondary: &str) -> bool {
        if primary == secondary
            || [primary, secondary].into_iter().any(|id| {
                id.is_empty() || id.len() > 64 || id.starts_with("xinput-") || self.is_linked(id)
            })
        {
            return false;
        }
        self.linked_devices.insert(secondary.into(), primary.into());
        true
    }

    pub fn unlink_device(&mut self, id: &str) {
        self.linked_devices
            .retain(|secondary, primary| secondary != id && primary != id);
    }

    pub fn retain_preferred_links<T, Rank: Ord + Copy>(
        &self,
        entries: &mut Vec<T>,
        id: impl Fn(&T) -> &str,
        rank: impl Fn(&T) -> Rank,
    ) {
        if self.linked_devices.is_empty() {
            return;
        }
        let mut preferred = std::collections::BTreeMap::new();
        for item in entries.iter().filter(|item| self.is_linked(id(item))) {
            let member = id(item);
            let primary = self.linked_profile(member);
            let score = (rank(item), member == primary);
            let winner = preferred
                .entry(primary.to_owned())
                .or_insert_with(|| (score, member.to_owned()));
            if score > winner.0 {
                *winner = (score, member.to_owned());
            }
        }
        entries.retain(|item| {
            preferred
                .get(self.linked_profile(id(item)))
                .is_none_or(|entry| entry.1 == id(item))
        });
    }

    pub fn profile_visible(&self, id: &str) -> bool {
        let id = self.linked_profile(id);
        match DeviceKind::ALL
            .into_iter()
            .find(|kind| kind.profile_id() == id)
        {
            Some(DeviceKind::Headset) => self.show_headset,
            Some(DeviceKind::Mouse) => self.show_mouse,
            None => self.detected_visible(id),
        }
    }

    /// Shows or hides a device everywhere: Devices, the taskbar and the slider.
    pub fn set_profile_visible(&mut self, id: &str, visible: bool) {
        let id = self.linked_profile(id).to_owned();
        match DeviceKind::ALL
            .into_iter()
            .find(|kind| kind.profile_id() == id)
        {
            Some(DeviceKind::Headset) => self.show_headset = visible,
            Some(DeviceKind::Mouse) => self.show_mouse = visible,
            None => {
                let profile = self.detected_profiles.entry(id.clone()).or_default();
                profile.visible = visible;
                if *profile == DetectedProfile::default() {
                    self.detected_profiles.remove(&id);
                }
            }
        }
    }

    pub fn set_display_name(&mut self, id: &str, name: &str) {
        let name = validated_name(name);
        if id == DeviceKind::Headset.profile_id() {
            self.headset_name = name;
        } else if id == DeviceKind::Mouse.profile_id() {
            self.mouse_name = name;
        } else {
            let profile = self.detected_profiles.entry(id.to_owned()).or_default();
            profile.name = name;
            if *profile == DetectedProfile::default() {
                self.detected_profiles.remove(id);
            }
        }
    }

    pub fn battery_profile_for(&self, id: &str) -> DeviceProfile {
        let id = self.linked_profile(id);
        DeviceKind::ALL
            .into_iter()
            .find(|kind| kind.profile_id() == id)
            .map_or_else(
                || self.detected_battery_profile(id),
                |kind| self.profile(kind),
            )
    }

    pub fn detected_battery_profile(&self, id: &str) -> DeviceProfile {
        let defaults = self.default_profile();
        self.detected_profiles
            .get(id)
            .and_then(|profile| profile.alerts)
            .map_or(defaults, |alerts| DeviceProfile {
                low_threshold: alerts.low_threshold,
                low_notifications: alerts.low_notifications,
                full_notifications: alerts.full_notifications,
                ..defaults
            })
    }

    pub fn detected_visible(&self, id: &str) -> bool {
        self.detected_profiles
            .get(id)
            .is_none_or(|profile| profile.visible)
    }
    /// Whether the last level of a device stays visible for a while after it stops answering.
    pub fn keeps_last_level(&self, sleeps: bool) -> bool {
        sleeps || self.show_last_battery
    }
    pub fn placement(&self, id: &str) -> DevicePlacement {
        self.device_placements.get(id).copied().unwrap_or_default()
    }

    pub fn set_placement(&mut self, id: String, placement: DevicePlacement) {
        if placement == DevicePlacement::default() {
            self.device_placements.remove(&id);
        } else {
            self.device_placements.insert(id, placement);
        }
    }
    pub fn set_device_pinned(&mut self, id: &str, pinned: bool) {
        let id = self.linked_profile(id).to_owned();
        let mut placement = self.placement(&id);
        placement.pinned = pinned;
        self.set_placement(id, placement);
    }

    pub fn backup(&self) -> io::Result<()> {
        write_json("settings-backup.json", &self.clone().validated())
    }
    pub fn restore_backup() -> io::Result<Self> {
        Self::restore_backup_from(&data_dir()?.join("settings-backup.json"))
    }

    /// Reads a settings backup from any file, such as one copied from another PC.
    /// Backups from older versions are upgraded; the file itself is not changed.
    pub fn restore_backup_from(path: &std::path::Path) -> io::Result<Self> {
        let mut settings: Self =
            serde_json::from_slice(&fs::read(path)?).map_err(io::Error::other)?;
        if settings.settings_version < SETTINGS_VERSION {
            settings.migrate();
        }
        Ok(settings.validated())
    }

    /// Unix time of the last backup in the data folder, if there is one.
    pub fn backup_time() -> Option<u64> {
        let modified = fs::metadata(data_dir().ok()?.join("settings-backup.json"))
            .ok()?
            .modified()
            .ok()?;
        Some(
            modified
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs(),
        )
    }

    /// Brings settings saved by an older GearDot up to `SETTINGS_VERSION`.
    fn migrate(&mut self) {
        // Version 1 → 2: the format is unchanged; the file only gains its version number.
        if self.settings_version < 3 {
            // Version 3 simplified Settings. Hidden timing values go back to defaults
            // (only the hover delay is still adjustable), battery history is on so the
            // time left shows on cards, and a device hidden only from Devices is now
            // hidden everywhere, because hiding is one switch.
            self.edge_timing = crate::edge_motion::EdgeTiming {
                hover_ms: self.edge_timing.hover_ms,
                ..Default::default()
            };
            self.battery_history = true;
            let hidden: Vec<String> = self
                .device_placements
                .iter()
                .filter(|(_, placement)| !placement.devices)
                .map(|(id, _)| id.clone())
                .collect();
            for id in hidden {
                if let Some(placement) = self.device_placements.get_mut(&id) {
                    placement.devices = true;
                }
                self.set_profile_visible(&id, false);
            }
        }
        self.settings_version = SETTINGS_VERSION;
    }

    /// Reads `settings.json` from `dir`, never losing a file this build cannot fully use:
    /// an unreadable file, a file from an older version before migration, and a file from a
    /// newer version are each copied aside before GearDot can overwrite them.
    fn load_in(dir: &std::path::Path) -> Self {
        let Ok(bytes) = fs::read(dir.join("settings.json")) else {
            return Self::default().validated();
        };
        let keep_copy = |name: &str| {
            let copy = dir.join(name);
            if !copy.exists() {
                let _ = fs::write(copy, &bytes);
            }
        };
        match serde_json::from_slice::<Self>(&bytes) {
            Ok(mut settings) => {
                if settings.settings_version > SETTINGS_VERSION {
                    keep_copy("settings-from-newer-version.json");
                } else if settings.settings_version < SETTINGS_VERSION {
                    keep_copy(&format!(
                        "settings-v{}-before-upgrade.json",
                        settings.settings_version
                    ));
                    settings.migrate();
                }
                settings.validated()
            }
            Err(_) => {
                keep_copy("settings-unreadable.json");
                Self::default().validated()
            }
        }
    }
    pub fn default_profile(&self) -> DeviceProfile {
        DeviceProfile {
            custom: false,
            low_threshold: self.low_threshold,
            refresh_seconds: self.refresh_seconds,
            low_notifications: self.low_notifications,
            full_notifications: self.full_notifications,
        }
    }
    pub fn profile(&self, kind: DeviceKind) -> DeviceProfile {
        let p = self.profiles[kind.index()];
        if p.custom {
            p
        } else {
            self.default_profile()
        }
    }
    /// Every device is read at the one refresh interval; the per-device interval was
    /// removed in 1.1.0 and an old value is ignored.
    pub fn poll_seconds(&self, _kind: DeviceKind) -> u64 {
        self.refresh_seconds
    }
    pub fn reconnect_seconds(&self) -> u64 {
        4
    }
    pub fn charge_seconds(&self) -> u64 {
        15
    }
    pub fn display_settings_for(&self, id: &str, primary: bool) -> DisplaySettings {
        self.display_settings.get(id).copied().unwrap_or_else(|| {
            if !primary {
                return DisplaySettings::default();
            }
            let slider = self.slider_appearance();
            DisplaySettings {
                taskbar: true,
                taskbar_scale: self.widget_scale,
                taskbar_offset: self.widget_offset,
                taskbar_mode: self.taskbar_mode,
                connection_icons: self.connection_icons,
                background: self.taskbar_background,
                edge: true,
                edge_scale: slider.scale,
                edge_side: self.edge_side,
                edge_height: self.edge_height_percent,
            }
        })
    }

    pub fn slider_appearance(&self) -> SliderAppearance {
        self.slider_appearance.unwrap_or(SliderAppearance {
            scale: self.widget_scale,
            animate: self.animate_charging,
            monitor_slot: self.monitor_slot,
        })
    }

    pub fn slider_options(&self) -> WidgetOptions {
        let slider = self.slider_appearance();
        WidgetOptions {
            scale: slider.scale,
            animate: slider.animate && !self.reduce_motion,
            monitor_slot: slider.monitor_slot,
            ..self.widget_options()
        }
    }

    pub fn widget_options(&self) -> WidgetOptions {
        WidgetOptions {
            visible: [self.show_headset, self.show_mouse],
            scale: self.widget_scale,
            accent: self.widget_accent,
            animate: self.animate_charging && !self.reduce_motion,
            reduce_motion: self.reduce_motion,
            connection_icons: self.connection_icons,
            taskbar_background: self.taskbar_background,
            taskbar_mode: self.taskbar_mode,
            monitor_slot: self.monitor_slot,
            offset: self.widget_offset,
            taskbar: self.taskbar_widget,
            edge: self.edge_widget,
            edge_side: self.edge_side,
            edge_height_percent: self.edge_height_percent,
            edge_timing: self.edge_timing,
            theme: self.theme,
            visual_theme: self.visual_theme,
        }
    }
    pub fn load() -> Self {
        let mut settings = match data_dir() {
            Ok(dir) => Self::load_in(&dir),
            Err(_) => Self::default().validated(),
        };
        // Portable copies never start with Windows, even with settings copied from an
        // installed copy; otherwise Settings would show a change that cannot be saved.
        if is_portable() {
            settings.start_with_windows = false;
        }
        settings
    }
    pub fn save(&self) -> io::Result<()> {
        write_json("settings.json", &self.clone().validated())
    }
}

pub fn tray_reading<'a, T>(
    readings: &'a [T],
    target: Option<&str>,
    reading: impl Fn(&T) -> (&str, Option<u8>),
) -> Option<&'a T> {
    readings
        .iter()
        .filter(|item| reading(item).1.is_some())
        .min_by_key(|item| {
            let (id, level) = reading(item);
            (target != Some(id), level)
        })
}

fn validated_name(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !ch.is_control())
        .take(30)
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn portable_root() -> Option<PathBuf> {
    static ROOT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let parent = exe.parent()?;
        parent
            .join("portable.flag")
            .is_file()
            .then(|| parent.to_owned())
    })
    .clone()
}
pub fn is_portable() -> bool {
    portable_root().is_some()
}

pub fn data_dir() -> io::Result<PathBuf> {
    if let Some(root) = portable_root() {
        return Ok(root.join("data"));
    }
    local_data_dir()
}

fn local_data_dir() -> io::Result<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        std::env::var_os("LOCALAPPDATA").map(|base| resolve_data_dir(std::path::Path::new(&base)))
    })
    .clone()
    .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "LOCALAPPDATA unavailable"))
}

/// GearDot's folder under `base`. The folder from before the rename, `G435Battery`, is moved
/// on first use. If Windows cannot move it yet (for example while an older copy is still
/// running), the old folder keeps being used and the move is retried at the next start.
fn resolve_data_dir(base: &std::path::Path) -> PathBuf {
    let current = base.join("GearDot");
    let legacy = base.join("G435Battery");
    if !current.exists() && legacy.is_dir() && fs::rename(&legacy, &current).is_err() {
        return legacy;
    }
    current
}

pub fn live_data_dir() -> io::Result<PathBuf> {
    // Portable preferences travel with the app. Live observations belong to this PC.
    Ok(local_data_dir()?.join("runtime"))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TemporaryMute {
    #[default]
    Off,
    Until(u64),
    Session(String),
}

impl TemporaryMute {
    pub fn active(&self, now: u64, session: &str) -> bool {
        match self {
            Self::Off => false,
            Self::Until(until) => now < *until,
            Self::Session(id) => !session.is_empty() && id == session,
        }
    }

    pub fn load() -> Self {
        read_live_json("temporary-mute.json").unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        write_json_in(&live_data_dir()?, "temporary-mute.json", self)
    }
}

fn read_live_json<T: serde::de::DeserializeOwned>(name: &str) -> io::Result<T> {
    serde_json::from_slice(&fs::read(live_data_dir()?.join(name))?).map_err(io::Error::other)
}

pub fn request_diagnostic_scan(id: &str) -> io::Result<()> {
    write_json_in(&live_data_dir()?, "diagnostic-scan.request", &id)
}

pub fn take_diagnostic_scan_request() -> Option<String> {
    let path = live_data_dir().ok()?.join("diagnostic-scan.request");
    let claimed = path.with_extension("processing");
    fs::rename(&path, &claimed).ok()?;
    let bytes = fs::read(&claimed);
    let _ = fs::remove_file(claimed);
    serde_json::from_slice(&bytes.ok()?).ok()
}

pub fn new_monitor_session() -> String {
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{}-{started}", std::process::id())
}

pub(crate) fn read_json<T: serde::de::DeserializeOwned>(name: &str) -> io::Result<T> {
    serde_json::from_slice(&fs::read(data_dir()?.join(name))?).map_err(io::Error::other)
}

pub(crate) fn write_json<T: Serialize>(name: &str, value: &T) -> io::Result<()> {
    write_json_in(&data_dir()?, name, value)
}

fn write_json_in<T: Serialize>(dir: &std::path::Path, name: &str, value: &T) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let destination = dir.join(name);
    let temporary = dir.join(format!("{name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&temporary)?;
        use std::io::Write;
        file.write_all(&serde_json::to_vec_pretty(value).map_err(io::Error::other)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &destination)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// How long the last level of a device that stopped answering is shown, and how long a mouse or
/// keyboard can be quiet before its return counts as a new connection.
pub const LAST_LEVEL_SECONDS: u64 = 15 * 60;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LiveReading {
    pub checked_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usb_ids: Option<(u16, u16)>,
    #[serde(default)]
    pub connection: Connection,
    pub level: Option<u8>,
    pub millivolts: Option<u16>,
    pub charging: Option<bool>,
    pub estimated: bool,
    pub stale: bool,
    pub message: String,
}

impl LiveReading {
    pub fn from_reading(reading: BatteryReading, now: u64) -> Self {
        Self {
            checked_at: now,
            connection: reading.connection(),
            usb_ids: reading.usb_ids(),
            level: Some(reading.percentage()),
            millivolts: Some(reading.millivolts()),
            charging: reading.charging(),
            estimated: reading.estimated(),
            stale: false,
            message: String::new(),
        }
    }
    pub fn online(&self) -> bool {
        self.level.is_some() && !self.stale
    }
    /// This reading as the last known one, or `None` when there is none or it is too old.
    pub fn last_known(&self, now: u64) -> Option<Self> {
        let recent =
            self.checked_at != 0 && now.saturating_sub(self.checked_at) <= LAST_LEVEL_SECONDS;
        (recent && self.level.is_some()).then(|| Self {
            stale: true,
            charging: None,
            ..self.clone()
        })
    }
    /// Whether the device was away, so that its return is worth an alert. A mouse or keyboard
    /// that only slept for a few minutes was not.
    pub fn away(&self, sleeps: bool, now: u64) -> bool {
        !self.online() && !(sleeps && self.last_known(now).is_some())
    }
    pub fn confirmed_full(&self) -> bool {
        !self.stale && !self.estimated && self.level == Some(100) && self.charging.is_some()
    }
    pub fn state_label(&self) -> &'static str {
        if self.stale {
            "Last recorded reading"
        } else if self.level.is_none() {
            "Not connected"
        } else if self.confirmed_full() {
            "Full • charging complete"
        } else if self.charging == Some(true) {
            "Charging"
        } else if self.estimated && self.level == Some(100) {
            "Estimated full • charging status unavailable"
        } else if self.estimated {
            "Voltage estimate • charging status unavailable"
        } else {
            "Battery powered"
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BluetoothReading {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub percent: Option<u8>,
    #[serde(default)]
    pub kind: Option<InputKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputKind {
    Keyboard,
    Gamepad,
    Mouse,
    Headset,
    Other,
}

impl InputKind {
    /// Mice and keyboards stop answering after a short time without use, to save battery.
    pub fn sleeps(self) -> bool {
        matches!(self, Self::Mouse | Self::Keyboard)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputStatus {
    Usb,
    Receiver,
    Wired,
    WiredOnly,
    Unknown,
    Empty,
    Low,
    Medium,
    Full,
    Bluetooth,
    Wireless,
    Asleep,
}

impl InputStatus {
    pub fn level_label(self) -> Option<&'static str> {
        match self {
            Self::Empty => Some("Empty"),
            Self::Low => Some("Low"),
            Self::Medium => Some("Medium"),
            Self::Full => Some("Full"),
            _ => None,
        }
    }

    pub fn connection(self) -> Connection {
        match self {
            Self::Usb => Connection::Usb,
            Self::Bluetooth => Connection::Bluetooth,
            Self::Wireless => Connection::Wireless,
            Self::Receiver => Connection::Dongle,
            Self::Wired | Self::WiredOnly => Connection::Wired,
            _ => Connection::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputCharge {
    Unknown,
    Charging,
    Discharging,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputBattery {
    pub percent: u8,
    pub charge: InputCharge,
    pub estimated: bool,
    pub checked_at: u64,
    #[serde(default)]
    pub stale: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartBattery {
    pub percent: u8,
    pub charging: bool,
    #[serde(default)]
    pub estimated: bool,
}

impl PartBattery {
    pub fn from_report(percent: i32, charging: bool) -> Option<Self> {
        let percent = u8::try_from(percent).ok().filter(|p| *p <= 100)?;
        Some(Self {
            percent,
            charging,
            estimated: false,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EarbudBatteries {
    pub left: Option<PartBattery>,
    pub right: Option<PartBattery>,
    pub case: Option<PartBattery>,
}

impl EarbudBatteries {
    pub fn summary(self) -> String {
        [("L", self.left), ("R", self.right), ("Case", self.case)]
            .into_iter()
            .filter_map(|(label, reading)| {
                reading.filter(|r| r.percent <= 100).map(|r| {
                    let charging = if r.charging { " ⚡" } else { "" };
                    format!(
                        "{label} {}{}%{charging}",
                        if r.estimated { "~" } else { "" },
                        r.percent
                    )
                })
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// Whether the level of the pair comes from a part that is known here. While neither side
    /// answers, that can be the level of the case.
    pub fn explain(self, level: u8) -> bool {
        self.left.is_some()
            || self.right.is_some()
            || self.case.is_some_and(|case| case.percent == level)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputPeripheral {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub kind: InputKind,
    pub status: InputStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_override: Option<Connection>,
    #[serde(default)]
    pub usb_ids: Option<(u16, u16)>,
    #[serde(default)]
    pub battery: Option<InputBattery>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earbuds: Option<EarbudBatteries>,
}

impl BluetoothReading {
    pub fn profile_id(&self) -> std::borrow::Cow<'_, str> {
        if self.id.is_empty() {
            local_id("bt-name-", self.name.as_bytes()).into()
        } else {
            self.id.as_str().into()
        }
    }
}

impl InputPeripheral {
    pub fn retains_battery_from(&self, previous: &Self) -> bool {
        self.id == previous.id
            && self.kind == previous.kind
            && self.connection() == previous.connection()
            && self.usb_ids == previous.usb_ids
            && self.status != InputStatus::WiredOnly
            && !self.id.starts_with("xinput-")
    }

    /// Keeps the left and right levels for up to a minute when one scan gets no answer from the
    /// earbuds, so the card does not jump between their level and the rounded one from Windows.
    pub fn keep_earbud_levels(&mut self, previous: &Self, now: u64) {
        let Some(level) = previous.battery.filter(|level| {
            !level.stale && !level.estimated && now.saturating_sub(level.checked_at) <= 60
        }) else {
            return;
        };
        let has_bud = previous
            .earbuds
            .is_some_and(|parts| parts.left.is_some() || parts.right.is_some());
        if has_bud && self.earbuds.is_none() && self.battery.is_some() {
            self.earbuds = previous.earbuds;
            self.battery = Some(level);
        }
    }

    pub fn connection(&self) -> Connection {
        self.connection_override
            .unwrap_or_else(|| self.status.connection())
    }

    pub fn profile_id(&self) -> std::borrow::Cow<'_, str> {
        if self.id.is_empty() {
            local_id("input-name-", self.name.as_bytes()).into()
        } else {
            self.id.as_str().into()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedPhoneBattery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentConnection {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub connection: Connection,
    pub seen: u64,
}

impl RecentConnection {
    pub fn current(&self, now: u64) -> bool {
        self.seen != 0 && self.seen <= now && now - self.seen <= 7 * 24 * 3600
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LiveSnapshot {
    #[serde(default)]
    pub monitor_session: String,
    #[serde(default)]
    pub completed_diagnostic_scan: String,
    pub devices: [LiveReading; 2],
    pub refresh_seconds: u64,
    #[serde(default)]
    pub device_intervals: [u64; 2],
    #[serde(default)]
    pub recent_connections: Vec<RecentConnection>,
    #[serde(default)]
    pub bluetooth: Vec<BluetoothReading>,
    #[serde(default)]
    pub bluetooth_checked_at: u64,
    #[serde(default)]
    pub bluetooth_error: Option<String>,
    #[serde(default)]
    pub input_peripherals: Vec<InputPeripheral>,
    #[serde(default)]
    pub inputs_checked_at: u64,
    #[serde(default)]
    pub cached_phone: Option<CachedPhoneBattery>,
    #[serde(default)]
    pub inputs_hid_error: Option<String>,
    #[serde(default)]
    pub audio_error: Option<String>,
}

pub fn normalized_device_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

impl LiveSnapshot {
    pub fn load() -> Self {
        read_live_json("live-status.json").unwrap_or_default()
    }
    pub fn save(&self) -> io::Result<()> {
        write_json_in(&live_data_dir()?, "live-status.json", self)
    }
    pub fn diagnostic_scan_warnings(&self, id: &str) -> Option<bool> {
        (self.completed_diagnostic_scan == id && !id.is_empty()).then(|| {
            self.bluetooth_error.is_some()
                || self.inputs_hid_error.is_some()
                || self.audio_error.is_some()
        })
    }

    pub fn remember_connections(
        &mut self,
        now: u64,
        observed: impl IntoIterator<Item = RecentConnection>,
    ) -> bool {
        let old_count = self.recent_connections.len();
        self.recent_connections.retain(|entry| entry.current(now));
        let mut changed = self.recent_connections.len() != old_count;
        for entry in observed {
            if entry.connection == Connection::Unknown || entry.id.starts_with("xinput-") {
                continue;
            }
            if let Some(old) = self
                .recent_connections
                .iter_mut()
                .find(|old| old.id == entry.id)
            {
                if old.name != entry.name
                    || old.connection != entry.connection
                    || old.kind != entry.kind
                    || entry.seen.saturating_sub(old.seen) >= 600
                {
                    *old = entry;
                    changed = true;
                }
            } else {
                self.recent_connections.push(entry);
                changed = true;
            }
        }
        if self.recent_connections.len() > 64 {
            self.recent_connections
                .sort_unstable_by_key(|entry| std::cmp::Reverse(entry.seen));
            self.recent_connections.truncate(64);
            changed = true;
        }
        changed
    }

    pub fn connected_bluetooth(&self, now: u64) -> impl Iterator<Item = &BluetoothReading> {
        let inputs = self.connected_inputs(now);
        self.bluetooth_devices(now).filter(move |reading| {
            if let Some(key) = self.bluetooth_container(reading, inputs) {
                if inputs.iter().any(|input| {
                    input.container.as_deref() == Some(key)
                        && (reading.percent.is_none() || Self::input_rank(input).0)
                }) {
                    return false;
                }
            }
            self.matching_bluetooth_input(reading, inputs)
                .is_none_or(|input| reading.percent.is_some() && !Self::input_rank(input).0)
        })
    }

    pub(crate) fn bluetooth_devices(&self, now: u64) -> impl Iterator<Item = &BluetoothReading> {
        self.bluetooth
            .iter()
            .enumerate()
            .filter_map(move |(index, entry)| {
                if !self.bluetooth_is_current(now) {
                    return None;
                }
                let rank = |r: &BluetoothReading, index| {
                    (
                        r.percent.is_some(),
                        r.kind.is_some(),
                        std::cmp::Reverse(index),
                    )
                };
                let superseded = self
                    .bluetooth
                    .iter()
                    .enumerate()
                    .any(|(other_index, other)| {
                        let same_identity = (!entry.id.is_empty() && entry.id == other.id)
                            || entry.container.as_ref().is_some_and(|key| {
                                other.container.as_ref() == Some(key)
                                    && (entry.kind.is_none()
                                        || other.kind.is_none()
                                        || entry.kind == other.kind)
                            });
                        same_identity && rank(other, other_index) > rank(entry, index)
                    });
                (!superseded).then_some(entry)
            })
    }

    fn input_rank(input: &InputPeripheral) -> (bool, bool, bool, bool) {
        (
            input.battery.is_some_and(|b| !b.stale),
            input.earbuds.is_some(),
            input.status.level_label().is_some(),
            input.battery.is_some(),
        )
    }

    fn input_container<'a>(
        input: &'a InputPeripheral,
        inputs: &[InputPeripheral],
    ) -> Option<&'a str> {
        let key = input.container.as_deref()?;
        inputs
            .iter()
            .all(|other| {
                std::ptr::eq(other, input)
                    || other.container.as_deref() != Some(key)
                    || (other.kind == input.kind && other.connection() != input.connection())
                    || (input.connection() == Connection::Bluetooth
                        && other.connection() == Connection::Bluetooth
                        && (input.kind == other.kind
                            || input.kind == InputKind::Other
                            || other.kind == InputKind::Other))
            })
            .then_some(key)
    }

    fn bluetooth_container<'a>(
        &self,
        reading: &'a BluetoothReading,
        inputs: &[InputPeripheral],
    ) -> Option<&'a str> {
        let key = reading.container.as_deref()?;
        let compatible = |kind| {
            reading.kind.is_none_or(|known| {
                known == kind || known == InputKind::Other || kind == InputKind::Other
            })
        };
        (self
            .bluetooth
            .iter()
            .filter(|r| r.container.as_deref() == Some(key))
            .all(|r| r.kind.is_none_or(compatible))
            && inputs
                .iter()
                .filter(|d| d.container.as_deref() == Some(key))
                .all(|d| Self::input_container(d, inputs) == Some(key) && compatible(d.kind)))
        .then_some(key)
    }

    pub fn preferred_inputs(&self, now: u64) -> impl Iterator<Item = &InputPeripheral> {
        let inputs = self.connected_inputs(now);
        let bluetooth: Vec<_> = self.bluetooth_devices(now).collect();
        inputs.iter().enumerate().filter_map(move |(index, input)| {
            let rank = Self::input_rank(input);
            let key = Self::input_container(input, inputs);
            let superseded = inputs.iter().enumerate().any(|(i, other)| {
                ((!input.id.is_empty() && input.id == other.id)
                    || key.is_some_and(|key| other.container.as_deref() == Some(key)))
                    && (Self::input_rank(other), std::cmp::Reverse(i))
                        > (rank, std::cmp::Reverse(index))
            });
            let bluetooth_has_battery = !rank.0
                && bluetooth.iter().any(|reading| {
                    reading.percent.is_some()
                        && (key.is_some_and(|key| {
                            self.bluetooth_container(reading, inputs) == Some(key)
                        }) || self
                            .matching_bluetooth_input(reading, inputs)
                            .is_some_and(|matched| std::ptr::eq(input, matched)))
                });
            (!superseded && !bluetooth_has_battery).then_some(input)
        })
    }

    fn container_profile<'a>(&'a self, key: &'a str, now: u64, settings: &Settings) -> &'a str {
        if settings.has_device_profile(key) {
            return key;
        }
        self.connected_inputs(now)
            .iter()
            .filter(|d| d.container.as_deref() == Some(key))
            .map(|d| d.id.as_str())
            .chain(
                self.bluetooth
                    .iter()
                    .filter(|r| r.container.as_deref() == Some(key))
                    .map(|r| r.id.as_str()),
            )
            .find(|id| settings.has_device_profile(id))
            .unwrap_or(key)
    }

    pub fn bluetooth_profile_id<'a>(
        &'a self,
        reading: &'a BluetoothReading,
        now: u64,
        settings: &Settings,
    ) -> std::borrow::Cow<'a, str> {
        let inputs = self.connected_inputs(now);
        if let Some(key) = self.bluetooth_container(reading, inputs) {
            let profile = self.container_profile(key, now, settings);
            if profile != key || settings.has_device_profile(profile) {
                return profile.into();
            }
            return self
                .matching_bluetooth_input(reading, inputs)
                .filter(|input| settings.has_device_profile(&input.id))
                .map_or_else(|| key.into(), InputPeripheral::profile_id);
        }
        let native_id = reading.profile_id();
        if let Some(input) = self.matching_bluetooth_input(reading, inputs) {
            if let Some(key) = Self::input_container(input, inputs) {
                let profile = self.container_profile(key, now, settings);
                if profile != key || !settings.has_device_profile(&native_id) {
                    return profile.into();
                }
            }
            if settings.has_device_profile(&input.id) {
                return input.profile_id();
            }
        }
        native_id
    }

    fn bluetooth_is_current(&self, now: u64) -> bool {
        self.bluetooth_checked_at != 0 && now.saturating_sub(self.bluetooth_checked_at) <= 45
    }

    fn matching_bluetooth_input<'a>(
        &self,
        reading: &BluetoothReading,
        inputs: &'a [InputPeripheral],
    ) -> Option<&'a InputPeripheral> {
        if let Some(exact) = inputs.iter().find(|d| {
            !reading.id.is_empty() && d.id == reading.id && d.connection() == Connection::Bluetooth
        }) {
            return Some(exact);
        }
        let name = normalized_device_name(&reading.name);
        if name.is_empty() || name == "bluetoothdevice" || name == "unknowndevice" {
            return None;
        }
        // Name matching fills in missing identity only for a unique pair across the two sources.
        // Keep different known containers separate even if they share the same model name.
        if self.bluetooth.iter().any(|other| {
            !std::ptr::eq(other, reading)
                && normalized_device_name(&other.name) == name
                && (reading.container.is_none() || other.container != reading.container)
        }) {
            return None;
        }
        let mut matches = inputs.iter().filter(|device| {
            device.connection() == Connection::Bluetooth
                && (device.container.is_none() || reading.container.is_none())
                && (device.kind == InputKind::Other
                    || reading.kind.is_none_or(|kind| kind == device.kind))
                && normalized_device_name(&device.name) == name
        });
        let device = matches.next()?;
        matches.next().is_none().then_some(device)
    }

    pub fn input_profile_id<'a>(
        &'a self,
        input: &'a InputPeripheral,
        now: u64,
        settings: &Settings,
    ) -> std::borrow::Cow<'a, str> {
        let inputs = self.connected_inputs(now);
        if input.connection() == Connection::Bluetooth {
            if let Some(reading) = self.bluetooth_devices(now).find(|reading| {
                self.matching_bluetooth_input(reading, inputs)
                    .is_some_and(|matched| std::ptr::eq(matched, input))
            }) {
                return self.bluetooth_profile_id(reading, now, settings);
            }
        }
        if let Some(key) = Self::input_container(input, inputs) {
            return self.container_profile(key, now, settings).into();
        }
        input.profile_id()
    }

    /// The profile of the one visible Bluetooth device whose name matches, for an action chosen
    /// without picking a device. None when several match.
    pub fn only_bluetooth_device(
        &self,
        settings: &Settings,
        now: u64,
        matches: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let native = self
            .connected_bluetooth(now)
            .filter(|reading| matches(&reading.name))
            .map(|reading| self.bluetooth_profile_id(reading, now, settings));
        let inputs = self
            .preferred_inputs(now)
            .filter(|input| input.connection() == Connection::Bluetooth && matches(&input.name))
            .map(|input| self.input_profile_id(input, now, settings));
        let mut found: std::collections::BTreeSet<_> = native
            .chain(inputs)
            .filter(|id| settings.profile_visible(id))
            .map(|id| settings.linked_profile(&id).to_owned())
            .collect();
        found.pop_first().filter(|_| found.is_empty())
    }

    pub fn connected_inputs(&self, now: u64) -> &[InputPeripheral] {
        if self.inputs_checked_at != 0 && now.saturating_sub(self.inputs_checked_at) <= 90 {
            &self.input_peripherals
        } else {
            &[]
        }
    }
    pub fn reading(&self, kind: DeviceKind, now: u64) -> LiveReading {
        let mut reading = self.devices[kind.index()].clone();
        let interval = self.device_intervals[kind.index()];
        let interval = if interval == 0 {
            self.refresh_seconds
        } else {
            interval
        };
        if reading.checked_at == 0
            || now.saturating_sub(reading.checked_at) > interval.clamp(15, 300) * 2 + 30
        {
            reading.stale = true;
            reading.message =
                "No recent live update; start the monitor or reconnect the device.".into();
        }
        reading
    }

    /// The current reading of a device, or its last one while that is recent enough to show.
    pub fn reading_or_last(&self, kind: DeviceKind, now: u64) -> Option<LiveReading> {
        let reading = self.reading(kind, now);
        if reading.online() {
            Some(reading)
        } else {
            reading.last_known(now)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alert {
    Low,
    Full,
}

/// A low-level alert is latched until recovery; a full alert requires a known charging session.
#[derive(Default)]
pub struct AlertTracker {
    low_alerted: bool,
    charge_seen: bool,
    full_alerted: bool,
}

impl AlertTracker {
    pub fn observe(&mut self, reading: BatteryReading, settings: &Settings) -> Option<Alert> {
        self.observe_profile(reading, settings.default_profile())
    }
    pub fn observe_profile(
        &mut self,
        reading: BatteryReading,
        profile: DeviceProfile,
    ) -> Option<Alert> {
        self.observe_telemetry(
            reading.percentage(),
            reading.charging(),
            reading.estimated(),
            profile,
        )
    }

    pub fn observe_telemetry(
        &mut self,
        level: u8,
        charging: Option<bool>,
        estimated: bool,
        profile: DeviceProfile,
    ) -> Option<Alert> {
        if level >= profile.low_threshold.saturating_add(5) || charging == Some(true) {
            self.low_alerted = false;
        }
        if level < 95 {
            self.full_alerted = false;
        }
        if charging == Some(true) && level < 100 {
            self.charge_seen = true;
        }
        // A device can stop reporting charging at precisely 100%.
        if !estimated && level == 100 && self.charge_seen && !self.full_alerted {
            self.full_alerted = true;
            self.charge_seen = false;
            if profile.full_notifications {
                return Some(Alert::Full);
            }
        }
        if charging == Some(false) && level < 100 {
            self.charge_seen = false;
        }
        if profile.low_notifications
            && charging != Some(true)
            && level <= profile.low_threshold
            && !self.low_alerted
        {
            self.low_alerted = true;
            return Some(Alert::Low);
        }
        None
    }

    pub fn observe_coarse(&mut self, status: InputStatus, profile: DeviceProfile) -> Option<Alert> {
        match status {
            InputStatus::Empty | InputStatus::Low => self.observe_telemetry(0, None, true, profile),
            InputStatus::Medium | InputStatus::Full => {
                self.low_alerted = false;
                None
            }
            _ => None,
        }
    }

    pub fn disconnected(&mut self) {
        self.charge_seen = false;
    }
}

/// Decides when a device that shows a battery level again has really been away.
#[derive(Default)]
pub struct ReturnTracker {
    seen: std::collections::BTreeMap<String, Seen>,
    pass: u64,
}

struct Seen {
    /// Unix time of the last battery reading.
    at: u64,
    pass: u64,
}

impl ReturnTracker {
    /// Starts looking at the devices of one scan.
    pub fn begin(&mut self, now: u64) {
        let last = self.pass;
        self.seen.retain(|_, seen| {
            seen.pass == last || now.saturating_sub(seen.at) <= LAST_LEVEL_SECONDS
        });
        self.pass += 1;
    }

    /// Records a device with a battery level read at `at`. True when it was away before this
    /// scan. A mouse or keyboard that `sleeps` has to be away for longer than its usual sleep.
    pub fn returned(&mut self, id: &str, at: u64, sleeps: bool, now: u64) -> bool {
        let pass = self.pass;
        self.seen
            .insert(id.to_owned(), Seen { at, pass })
            .is_none_or(|before| {
                before.pass + 1 < pass
                    && !(sleeps && now.saturating_sub(before.at) <= LAST_LEVEL_SECONDS)
            })
    }
}

/// Low battery alerts for each side of a pair of earbuds and for its case. People who wear one side
/// at a time drain the sides apart, so one side's alert must not use up the other's.
#[derive(Default)]
pub struct EarbudAlerts([AlertTracker; 3]);

impl EarbudAlerts {
    /// The parts that have just become low, such as "right earbud 15%".
    pub fn observe(&mut self, parts: EarbudBatteries, profile: DeviceProfile) -> Vec<String> {
        [
            ("left earbud", parts.left),
            ("right earbud", parts.right),
            ("charging case", parts.case),
        ]
        .into_iter()
        .zip(&mut self.0)
        .filter_map(|((name, part), tracker)| {
            // Zero can also mean that the level is not known.
            let part = part.filter(|part| part.percent != 0)?;
            let alert = tracker.observe_telemetry(
                part.percent,
                Some(part.charging),
                part.estimated,
                profile,
            );
            let about = if part.estimated { "~" } else { "" };
            (alert == Some(Alert::Low)).then(|| format!("{name} {about}{}%", part.percent))
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("geardot-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn settings_without_a_version_are_upgraded_and_kept_aside() {
        let dir = scratch("settings-v1");
        let old = r#"{"low_threshold": 25, "start_with_windows": true}"#;
        fs::write(dir.join("settings.json"), old).unwrap();
        let settings = Settings::load_in(&dir);
        assert_eq!(settings.settings_version, SETTINGS_VERSION);
        assert_eq!(
            settings.low_threshold, 25,
            "existing values survive the upgrade"
        );
        assert!(settings.start_with_windows);
        assert_eq!(
            fs::read_to_string(dir.join("settings-v1-before-upgrade.json")).unwrap(),
            old
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_backup_from_any_folder_and_version_can_be_restored() {
        let dir = scratch("backup-restore");
        let file = dir.join("from-another-pc.json");
        fs::write(&file, r#"{"low_threshold": 35}"#).unwrap();
        let restored = Settings::restore_backup_from(&file).unwrap();
        assert_eq!(restored.low_threshold, 35);
        assert_eq!(restored.settings_version, SETTINGS_VERSION);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            r#"{"low_threshold": 35}"#
        );
        fs::write(&file, "not json").unwrap();
        assert!(Settings::restore_backup_from(&file).is_err());
        assert!(Settings::restore_backup_from(&dir.join("missing.json")).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unreadable_settings_file_is_kept_before_defaults_are_used() {
        let dir = scratch("settings-broken");
        fs::write(dir.join("settings.json"), "{ not json").unwrap();
        let settings = Settings::load_in(&dir);
        assert_eq!(settings, Settings::default().validated());
        assert_eq!(
            fs::read_to_string(dir.join("settings-unreadable.json")).unwrap(),
            "{ not json"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_from_a_newer_version_are_kept_aside() {
        let dir = scratch("settings-newer");
        let newer = format!(
            r#"{{"settings_version": {}, "low_threshold": 30, "future_option": true}}"#,
            SETTINGS_VERSION + 1
        );
        fs::write(dir.join("settings.json"), &newer).unwrap();
        let settings = Settings::load_in(&dir);
        assert_eq!(settings.low_threshold, 30);
        assert_eq!(
            fs::read_to_string(dir.join("settings-from-newer-version.json")).unwrap(),
            newer
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn current_settings_load_without_extra_files() {
        let dir = scratch("settings-current");
        let saved = serde_json::to_vec(&Settings::default()).unwrap();
        fs::write(dir.join("settings.json"), saved).unwrap();
        assert_eq!(Settings::load_in(&dir), Settings::default().validated());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(
            Settings::load_in(&dir.join("missing")),
            Settings::default().validated()
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_old_data_folder_moves_to_the_new_name_once() {
        let base = scratch("data-dir");
        fs::create_dir_all(base.join("G435Battery/runtime")).unwrap();
        fs::write(base.join("G435Battery/settings.json"), "{}").unwrap();
        let dir = resolve_data_dir(&base);
        assert_eq!(dir, base.join("GearDot"));
        assert!(dir.join("settings.json").is_file());
        assert!(dir.join("runtime").is_dir());
        assert!(!base.join("G435Battery").exists());
        // A later start uses the moved folder and leaves any recreated old folder alone.
        fs::create_dir_all(base.join("G435Battery")).unwrap();
        assert_eq!(resolve_data_dir(&base), base.join("GearDot"));
        assert!(base.join("G435Battery").exists());
        let fresh = scratch("data-dir-fresh");
        assert_eq!(resolve_data_dir(&fresh), fresh.join("GearDot"));
        let _ = fs::remove_dir_all(base);
        let _ = fs::remove_dir_all(fresh);
    }
    fn mouse(level: u8, charging: bool) -> BatteryReading {
        BatteryReading::from_reported(3900, level, charging).unwrap()
    }

    #[test]
    fn tray_selection_falls_back_to_a_reported_level_and_remembers_the_target() {
        let readings = [
            ("mouse", Some(70)),
            ("keyboard", None),
            ("headset", Some(0)),
        ];
        let lookup = |target| tray_reading(&readings, target, |r| *r).copied();
        assert_eq!(lookup(None), Some(("headset", Some(0))));
        assert_eq!(lookup(Some("mouse")), Some(("mouse", Some(70))));
        assert_eq!(lookup(Some("keyboard")), lookup(None));
        assert_eq!(lookup(Some("disconnected")), lookup(None));
        let settings = Settings {
            tray_device: Some("disconnected".into()),
            ..Default::default()
        };
        let roundtrip: Settings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(roundtrip.validated().tray_device, settings.tray_device);
    }

    #[test]
    fn placement_round_trips_and_pinned_devices_precede_low_batteries() {
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        let id = DeviceKind::Mouse.profile_id();
        assert_eq!(settings.placement(id), DevicePlacement::default());
        let placement = DevicePlacement {
            devices: false,
            taskbar: Some(true),
            edge: Some(false),
            pinned: true,
            ..DevicePlacement::default()
        };
        settings.set_placement(id.into(), placement);
        let restored: Settings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(restored.placement(id), placement);
        assert!(device_order(true, false, Some(90)) < device_order(false, true, Some(5)));
        assert!(device_order(false, true, Some(12)) < device_order(false, false, Some(6)));
        assert!(device_order(false, false, Some(90)) < device_order(false, false, None));
    }

    #[test]
    fn device_pins_survive_reload_and_follow_linked_profiles() {
        let mut settings = Settings::default();
        assert!(settings.link_devices("primary", "secondary"));
        settings.set_placement(
            "primary".into(),
            DevicePlacement {
                order: Some(3),
                ..DevicePlacement::default()
            },
        );
        settings.set_device_pinned("secondary", true);
        for device in 0..256 {
            settings.set_device_pinned(&format!("device-{device}"), true);
        }

        let encoded = serde_json::to_vec(&settings).unwrap();
        let mut restored = serde_json::from_slice::<Settings>(&encoded)
            .unwrap()
            .validated();
        assert_eq!(
            restored
                .device_placements
                .values()
                .filter(|p| p.pinned)
                .count(),
            257
        );
        assert!(restored.placement("primary").pinned);
        assert!(!restored.device_placements.contains_key("secondary"));
        restored.set_device_pinned("secondary", false);
        assert!(!restored.placement("primary").pinned);
        assert_eq!(restored.placement("primary").order, Some(3));
    }

    #[test]
    fn temporary_mute_expires_at_its_deadline_or_when_the_monitor_restarts() {
        assert!(TemporaryMute::Until(3600).active(3599, "next-session"));
        assert!(!TemporaryMute::Until(3600).active(3600, "next-session"));
        let mute = TemporaryMute::Session("active-session".into());
        assert!(mute.active(0, "active-session"));
        assert!(!mute.active(0, "next-session"));
        assert!(!mute.active(0, ""));
        assert!(!TemporaryMute::Off.active(0, "active-session"));
    }

    #[test]
    fn quick_controls_preserve_old_defaults_and_independent_choices() {
        let mut settings: Settings = serde_json::from_str(r#"{"edge_slider":false}"#).unwrap();
        assert!(settings.widget_options().taskbar);
        assert!(!settings.widget_options().edge);
        assert!(!settings.battery_alerts_muted);

        settings.taskbar_widget = false;
        settings.edge_widget = true;
        settings.battery_alerts_muted = true;
        settings.profiles[DeviceKind::Mouse.index()].custom = true;
        let restored: Settings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert!(!restored.widget_options().taskbar);
        assert!(restored.widget_options().edge);
        assert!(restored.battery_alerts_muted);
        assert!(restored.profile(DeviceKind::Mouse).low_notifications);
    }
    #[test]
    fn transparency_is_independent_for_each_theme_and_the_background_image() {
        let mut settings = Settings::default();
        assert_eq!(settings.current_theme_transparency(), 0);
        settings.theme_transparency.insert(VisualTheme::Ion, 30);
        settings.theme_transparency.insert(VisualTheme::Arctic, 100);
        settings.visual_theme = VisualTheme::Glass;
        assert_eq!(settings.current_theme_transparency(), 70);
        settings.visual_theme = VisualTheme::Arctic;
        let roundtrip: Settings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        let mut roundtrip = roundtrip.validated();
        assert_eq!(roundtrip.current_theme_transparency(), 85);
        roundtrip.visual_theme = VisualTheme::Ion;
        assert_eq!(roundtrip.current_theme_transparency(), 30);
        assert_eq!(roundtrip.background_opacity, 45);
    }

    #[test]
    fn obsidian_is_the_default_and_saved_themes_keep_their_value() {
        assert_eq!(Settings::default().visual_theme, VisualTheme::Obsidian);
        let missing: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.visual_theme, VisualTheme::Obsidian);
        let saved: Settings = serde_json::from_str(r#"{"visual_theme":"Ion"}"#).unwrap();
        assert_eq!(saved.validated().visual_theme, VisualTheme::Ion);
    }

    #[test]
    fn detected_profile_and_background_are_local_persistent_settings() {
        let mut saved: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(saved.background_opacity, 45);
        assert!(saved.devices_background.is_none());
        assert!(saved.detected_visible("hid-example"));

        saved.detected_profiles.insert(
            "hid-example".into(),
            DetectedProfile {
                name: "  Work keyboard  ".into(),
                visible: false,
                alerts: None,
            },
        );
        saved.devices_background = Some("12ab34cd56ef1234".into());
        saved.background_opacity = 170;
        let saved = saved.validated();
        let restored: Settings =
            serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(restored, saved);
        assert_eq!(restored.background_opacity, 100);
        assert!(!restored.detected_visible("hid-example"));
        assert_eq!(
            restored.detected_name("hid-example", "Keyboard"),
            "Work keyboard"
        );
    }

    #[test]
    fn preferences_are_bounded_and_default_to_opt_in_startup() {
        let s = Settings {
            low_threshold: 255,
            refresh_seconds: 0,
            ..Default::default()
        }
        .validated();
        assert_eq!(s.low_threshold, 50);
        assert_eq!(s.refresh_seconds, 15);
        assert!(!s.start_with_windows);
    }
    #[test]
    fn low_alert_is_latched_until_recovery() {
        let s = Settings::default();
        let mut tracker = AlertTracker::default();
        assert_eq!(tracker.observe(mouse(20, false), &s), Some(Alert::Low));
        assert_eq!(tracker.observe(mouse(19, false), &s), None);
        assert_eq!(tracker.observe(mouse(25, false), &s), None);
        assert_eq!(tracker.observe(mouse(20, false), &s), Some(Alert::Low));
    }
    #[test]
    fn full_requires_observed_charge_and_is_not_repeated() {
        let s = Settings::default();
        let mut tracker = AlertTracker::default();
        assert_eq!(tracker.observe(mouse(100, false), &s), None);
        assert_eq!(tracker.observe(mouse(80, true), &s), None);
        assert_eq!(tracker.observe(mouse(100, false), &s), Some(Alert::Full));
        assert_eq!(tracker.observe(mouse(100, true), &s), None);
        assert_eq!(tracker.observe(mouse(99, true), &s), None);
        assert_eq!(tracker.observe(mouse(100, true), &s), None);
    }
    #[test]
    fn earbud_alerts_name_the_part_that_became_low() {
        let profile = Settings::default().default_profile();
        let part = PartBattery::from_report;
        let mut alerts = EarbudAlerts::default();
        let mut low = |left, right, case| {
            let parts = EarbudBatteries { left, right, case };
            alerts.observe(parts, profile).join(", ")
        };
        assert_eq!(low(part(21, false), part(60, false), part(80, false)), "");
        assert_eq!(
            low(part(20, false), part(60, false), part(80, false)),
            "left earbud 20%"
        );
        assert_eq!(low(part(19, false), part(60, false), part(80, false)), "");
        // The left side charges in the case while the right one is worn, down to its own alert.
        assert_eq!(low(part(30, true), part(22, false), part(75, false)), "");
        assert_eq!(
            low(None, part(20, false), part(20, false)),
            "right earbud 20%, charging case 20%"
        );
        // Back from the case and low again.
        assert_eq!(
            low(part(18, false), part(15, false), part(12, false)),
            "left earbud 18%"
        );
    }

    #[test]
    fn a_nearly_empty_case_alerts_once_until_it_is_charged() {
        let profile = Settings::default().default_profile();
        let mut alerts = EarbudAlerts::default();
        let mut low = |percent, charging, profile| {
            let case = PartBattery::from_report(percent, charging);
            let parts = EarbudBatteries {
                case,
                ..Default::default()
            };
            !alerts.observe(parts, profile).is_empty()
        };
        // Earbuds can send zero for a case they have not heard from.
        assert!(!low(0, false, profile));
        assert!(low(20, false, profile));
        assert!(!low(12, false, profile));
        // Charging, or full: no news.
        assert!(!low(13, true, profile));
        assert!(!low(100, true, profile));
        assert!(!low(100, false, profile));
        assert!(low(20, false, profile));

        assert!(!low(50, false, profile));
        let silent = DeviceProfile {
            low_notifications: false,
            ..profile
        };
        assert!(!low(5, false, silent));
    }

    #[test]
    fn a_level_for_the_pair_is_explained_by_a_side_or_by_the_case() {
        let part = |percent| PartBattery::from_report(percent, false);
        let case_only = EarbudBatteries {
            case: part(12),
            ..Default::default()
        };
        assert!(case_only.explain(12));
        assert!(!case_only.explain(18));
        let worn = EarbudBatteries {
            right: part(18),
            ..case_only
        };
        assert!(worn.explain(18));
        assert!(!EarbudBatteries::default().explain(18));
    }

    #[test]
    fn an_estimated_earbud_level_is_marked_in_its_alert() {
        let estimated = PartBattery {
            estimated: true,
            ..PartBattery::from_report(10, false).unwrap()
        };
        let parts = EarbudBatteries {
            left: Some(estimated),
            ..Default::default()
        };
        assert_eq!(
            EarbudAlerts::default().observe(parts, DeviceProfile::default()),
            ["left earbud ~10%"]
        );
    }

    #[test]
    fn disabled_and_disconnected_alerts_are_not_emitted() {
        let s = Settings {
            low_notifications: false,
            full_notifications: false,
            ..Default::default()
        };
        let mut tracker = AlertTracker::default();
        assert_eq!(tracker.observe(mouse(10, false), &s), None);
        assert_eq!(tracker.observe(mouse(80, true), &s), None);
        assert_eq!(tracker.observe(mouse(100, false), &s), None);
        let s = Settings::default();
        tracker.observe(mouse(80, true), &s);
        tracker.disconnected();
        assert_eq!(tracker.observe(mouse(100, false), &s), None);
    }
    #[test]
    fn settings_roundtrip_and_missing_fields_use_defaults() {
        let settings = Settings {
            refresh_seconds: 30,
            low_threshold: 15,
            taskbar_background: true,
            edge_widget: false,
            edge_side: EdgeSide::Left,
            edge_height_percent: 25,
            ..Default::default()
        };
        assert_eq!(
            serde_json::from_str::<Settings>(&serde_json::to_string(&settings).unwrap()).unwrap(),
            settings
        );
        assert!(settings.widget_options().taskbar_background);
        let partial = serde_json::from_str::<Settings>(r#"{"refresh_seconds":30}"#).unwrap();
        assert!(partial.low_notifications);
        assert!(!partial.widget_options().taskbar_background);
        assert!(!partial.start_with_windows);
        assert_eq!(partial.widget_options(), WidgetOptions::default());
        assert_eq!(partial.theme, Theme::System);
        assert_eq!(partial.refresh_seconds, 30);
    }
    #[test]
    fn diagnostic_scan_feedback_requires_a_matching_completion() {
        let mut snapshot = LiveSnapshot::default();
        assert_eq!(snapshot.diagnostic_scan_warnings("current"), None);
        snapshot.completed_diagnostic_scan = "previous".into();
        assert_eq!(snapshot.diagnostic_scan_warnings("current"), None);
        snapshot.completed_diagnostic_scan = "current".into();
        assert_eq!(snapshot.diagnostic_scan_warnings("current"), Some(false));
        snapshot.bluetooth_error = Some("Bluetooth probe failed".into());
        assert_eq!(snapshot.diagnostic_scan_warnings("current"), Some(true));
    }

    #[test]
    fn older_settings_keep_the_slider_appearance_until_changed_independently() {
        let mut settings = serde_json::from_str::<Settings>(
            r#"{"widget_scale":120,"animate_charging":false,"monitor_slot":2}"#,
        )
        .unwrap()
        .validated();
        settings.widget_scale = 85;
        settings.animate_charging = true;
        settings.monitor_slot = 0;
        let slider = settings.slider_options();
        assert_eq!(
            (slider.scale, slider.animate, slider.monitor_slot),
            (120, false, 2)
        );
        let taskbar = settings.widget_options();
        assert_eq!(
            (taskbar.scale, taskbar.animate, taskbar.monitor_slot),
            (85, true, 0)
        );
        let saved = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&saved).unwrap(), settings);
    }

    #[test]
    fn appearance_preferences_are_bounded() {
        let s = Settings {
            widget_scale: 250,
            show_headset: false,
            widget_accent: Accent::Violet,
            theme: Theme::Light,
            edge_side: EdgeSide::Left,
            edge_height_percent: 255,
            ..Default::default()
        }
        .validated();
        assert_eq!(s.widget_scale, 130);
        assert_eq!(s.widget_options().visible, [false, true]);
        assert_eq!(s.widget_options().accent, Accent::Violet);
        assert_eq!(s.theme, Theme::Light);
        assert_eq!(s.widget_options().edge_side, EdgeSide::Left);
        assert_eq!(s.widget_options().edge_height_percent, 100);
    }
    #[test]
    fn remembers_offline_links_without_storing_transient_controller_slots() {
        let mut state = LiveSnapshot::default();
        let entry = |id: &str, connection| RecentConnection {
            id: id.into(),
            name: "Mouse".into(),
            kind: "Mouse".into(),
            connection,
            seen: 10,
        };
        assert!(state.remember_connections(
            10,
            [
                entry("usb-mouse", Connection::Dongle),
                entry("xinput-0", Connection::Wireless),
            ]
        ));
        assert!(!state.remember_connections(20, []));
        assert_eq!(state.recent_connections.len(), 1);
        assert!(state.remember_connections(7 * 24 * 3600 + 11, []));
        assert!(state.recent_connections.is_empty());
    }

    #[test]
    fn linked_connections_prefer_current_readings_and_can_be_unlinked() {
        let mut settings = Settings::default();
        assert!(settings.link_devices("bluetooth", "receiver"));
        assert!(!settings.link_devices("receiver", "third"));
        assert!(!settings.link_devices("third", "xinput-0"));
        let mut readings = vec![("bluetooth", false), ("receiver", true), ("other", true)];
        settings.retain_preferred_links(&mut readings, |reading| reading.0, |reading| reading.1);
        assert_eq!(readings, [("receiver", true), ("other", true)]);
        assert_eq!(settings.linked_profile("receiver"), "bluetooth");
        settings.unlink_device("receiver");
        assert_eq!(settings.linked_profile("receiver"), "receiver");
    }

    #[test]
    fn detected_alerts_override_the_default_per_device() {
        let mut settings: Settings = serde_json::from_str(
            r#"{"detected_profiles":{"headphones":{"name":"Desk headphones","visible":true}}}"#,
        )
        .unwrap();
        assert!(!settings.widget_options().connection_icons);
        assert_eq!(
            settings.detected_battery_profile("headphones"),
            settings.default_profile()
        );

        settings
            .detected_profiles
            .get_mut("headphones")
            .unwrap()
            .alerts = Some(DetectedAlerts {
            low_threshold: 35,
            low_notifications: true,
            full_notifications: false,
        });
        settings.low_threshold = 10;
        let roundtrip: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        let mut one = AlertTracker::default();
        let mut other = AlertTracker::default();
        let profile = roundtrip.detected_battery_profile("headphones");
        assert_eq!(
            one.observe_telemetry(30, None, false, profile),
            Some(Alert::Low)
        );
        assert_eq!(
            other.observe_telemetry(30, None, false, roundtrip.detected_battery_profile("other")),
            None
        );
        assert_eq!(one.observe_telemetry(80, Some(true), false, profile), None);
        assert_eq!(
            one.observe_telemetry(100, Some(false), false, profile),
            None
        );
    }

    #[test]
    fn custom_device_names_do_not_change_device_identity() {
        let s = Settings {
            headset_name: " Studio Headset ".into(),
            mouse_name: "\n".into(),
            ..Default::default()
        }
        .validated();
        assert_eq!(s.device_name(DeviceKind::Headset), "Studio Headset");
        assert_eq!(s.device_name(DeviceKind::Mouse), "VXE MAD R");
        assert_eq!(DeviceKind::Headset.index(), 0);
    }
    #[test]
    fn snapshot_freshness_uses_each_devices_poll_interval() {
        let reading = LiveReading::from_reading(mouse(55, false), 100);
        let snapshot = LiveSnapshot {
            devices: [reading.clone(), reading],
            refresh_seconds: 60,
            device_intervals: [30, 300],
            ..Default::default()
        };
        assert!(snapshot.reading(DeviceKind::Headset, 200).stale);
        assert!(!snapshot.reading(DeviceKind::Mouse, 200).stale);
    }

    #[test]
    fn the_last_level_of_a_quiet_device_is_shown_for_a_while() {
        let reading = LiveReading::from_reading(mouse(55, true), 1_000);
        let last = reading.last_known(1_000 + LAST_LEVEL_SECONDS).unwrap();
        assert_eq!((last.level, last.checked_at), (Some(55), 1_000));
        assert!(last.stale && !last.online());
        assert_eq!(last.charging, None, "charging is not known any more");
        assert!(reading.last_known(1_001 + LAST_LEVEL_SECONDS).is_none());
        assert!(LiveReading::default().last_known(1_000).is_none());

        let mut snapshot = LiveSnapshot {
            refresh_seconds: 60,
            ..Default::default()
        };
        assert!(snapshot.reading_or_last(DeviceKind::Mouse, 900).is_none());
        snapshot.devices[1] = reading;
        let shown = |now| snapshot.reading_or_last(DeviceKind::Mouse, now);
        assert!(shown(1_010).unwrap().online());
        assert!(shown(1_500).unwrap().stale);
        assert!(shown(1_001 + LAST_LEVEL_SECONDS).is_none());
    }

    #[test]
    fn a_nap_is_not_a_reconnection() {
        let asleep = LiveReading::from_reading(mouse(55, false), 1_000)
            .last_known(1_100)
            .unwrap();
        assert!(!asleep.away(true, 1_000 + LAST_LEVEL_SECONDS));
        assert!(asleep.away(true, 1_001 + LAST_LEVEL_SECONDS));
        assert!(asleep.away(false, 1_100), "a headset was switched off");
        assert!(LiveReading::default().away(true, 1_100), "unplugged");
        assert!(!LiveReading::from_reading(mouse(55, false), 1_000).away(true, 1_100));
    }

    #[test]
    fn a_device_returns_once_and_only_after_it_was_away() {
        let mut tracker = ReturnTracker::default();
        let mut scan = |now: u64, devices: &[(&str, bool)]| -> Vec<bool> {
            tracker.begin(now);
            devices
                .iter()
                .map(|(id, sleeps)| tracker.returned(id, now, *sleeps, now))
                .collect()
        };
        let both = [("mouse", true), ("headset", false)];
        assert_eq!(scan(1_000, &both), [true, true]);
        assert_eq!(scan(1_012, &both), [false, false]);
        assert!(scan(1_024, &[]).is_empty());
        assert_eq!(scan(1_036, &both), [false, true]);
        assert!(scan(1_048, &[]).is_empty());
        assert_eq!(
            scan(1_037 + LAST_LEVEL_SECONDS, &both),
            [true, true],
            "both were away for more than 15 minutes"
        );
        assert_eq!(
            scan(5_000 + LAST_LEVEL_SECONDS, &both),
            [false, false],
            "a late scan is not an absence"
        );
    }
    #[test]
    fn settings_from_older_versions_ignore_removed_power_saving_mode() {
        let settings: Settings = serde_json::from_str(
            r#"{"power_saving":true,"refresh_seconds":45,"animate_charging":true}"#,
        )
        .unwrap();
        assert_eq!(settings.poll_seconds(DeviceKind::Mouse), 45);
        assert!(settings.widget_options().animate);
        assert!(serde_json::to_value(settings)
            .unwrap()
            .get("power_saving")
            .is_none());
    }

    #[test]
    fn per_device_alerts_stay_but_every_device_uses_one_refresh_interval() {
        let s = Settings {
            animate_charging: true,
            connection_icons: false,
            taskbar_background: false,
            taskbar_mode: TaskbarMode::Standard,
            profiles: [
                DeviceProfile {
                    custom: true,
                    low_threshold: 35,
                    refresh_seconds: 30,
                    ..Default::default()
                },
                DeviceProfile::default(),
            ],
            ..Default::default()
        }
        .validated();
        assert_eq!(s.profile(DeviceKind::Headset).low_threshold, 35);
        assert_eq!(s.profile(DeviceKind::Mouse).low_threshold, 20);
        // The old per-device interval (30 s) is ignored in favour of the global one.
        assert_eq!(s.poll_seconds(DeviceKind::Headset), s.refresh_seconds);
        assert_eq!(s.reconnect_seconds(), 4);
        assert_eq!(s.charge_seconds(), 15);
        assert!(s.widget_options().animate);
        let mut tracker = AlertTracker::default();
        assert_eq!(
            tracker.observe_profile(mouse(30, false), s.profile(DeviceKind::Headset)),
            Some(Alert::Low)
        );
        let mut other = AlertTracker::default();
        assert_eq!(
            other.observe_profile(mouse(30, false), s.profile(DeviceKind::Mouse)),
            None
        );
    }
    #[test]
    fn estimated_voltage_never_claims_confirmed_full() {
        let headset = LiveReading::from_reading(BatteryReading::from_voltage(4200).unwrap(), 1);
        assert!(!headset.confirmed_full());
        assert!(headset.state_label().contains("Estimated full"));
        let mouse = LiveReading::from_reading(mouse(100, true), 1);
        assert!(mouse.confirmed_full());
    }
}

#[cfg(test)]
mod connection_identity_tests {
    use super::*;

    fn usb(id: &str, key: &str, status: InputStatus) -> InputPeripheral {
        InputPeripheral {
            id: id.into(),
            name: "Same model".into(),
            container: Some(key.into()),
            kind: InputKind::Mouse,
            status,
            connection_override: None,
            usb_ids: None,
            battery: None,
            earbuds: None,
        }
    }

    fn radio(key: &str) -> BluetoothReading {
        BluetoothReading {
            container: Some(key.into()),
            id: "bt-example".into(),
            name: "Same model".into(),
            percent: Some(40),
            kind: Some(InputKind::Mouse),
        }
    }

    #[test]
    fn a_bluetooth_action_needs_exactly_one_matching_device() {
        let settings = Settings::default();
        let buds = |id: &str, name: &str| BluetoothReading {
            id: id.into(),
            name: name.into(),
            ..radio(id)
        };
        let mut snapshot = LiveSnapshot {
            bluetooth_checked_at: 1,
            inputs_checked_at: 1,
            bluetooth: vec![buds("unit-6i", "FreeBuds 6i"), buds("unit-arc", "FreeArc")],
            ..Default::default()
        };
        let target = |snapshot: &LiveSnapshot, settings: &Settings, now| {
            snapshot.only_bluetooth_device(settings, now, |name| name.starts_with("FreeBuds"))
        };
        assert_eq!(target(&snapshot, &settings, 1).as_deref(), Some("unit-6i"));

        // The same earbuds with a reading of their own are still one device.
        let mut input = usb("bt-6i", "unit-6i", InputStatus::Bluetooth);
        input.name = "FreeBuds 6i".into();
        snapshot.input_peripherals = vec![input];
        assert_eq!(target(&snapshot, &settings, 1).as_deref(), Some("unit-6i"));

        let mut hidden = settings.clone();
        hidden.set_profile_visible("unit-6i", false);
        assert_eq!(target(&snapshot, &hidden, 1), None);

        // Two pairs leave it open which one is meant.
        snapshot.bluetooth.push(buds("unit-pro", "FreeBuds Pro 4"));
        assert_eq!(target(&snapshot, &settings, 1), None);

        // Gone, or not heard from for a while.
        snapshot.bluetooth.truncate(1);
        assert_eq!(target(&snapshot, &settings, 1000), None);
    }

    #[test]
    fn earbud_levels_survive_a_missed_scan_for_a_minute() {
        let battery = |percent, checked_at| {
            Some(InputBattery {
                percent,
                charge: InputCharge::Discharging,
                estimated: false,
                checked_at,
                stale: false,
            })
        };
        let mut windows_only = usb("bt-buds", "unit-buds", InputStatus::Bluetooth);
        windows_only.battery = battery(100, 160);
        let mut previous = windows_only.clone();
        previous.battery = battery(92, 100);
        previous.earbuds = Some(EarbudBatteries {
            right: PartBattery::from_report(92, false),
            ..Default::default()
        });

        let mut missed = windows_only.clone();
        missed.keep_earbud_levels(&previous, 160);
        assert_eq!(missed, previous);

        let mut expired = windows_only.clone();
        expired.keep_earbud_levels(&previous, 161);
        assert_eq!(expired, windows_only);

        // A new answer always wins.
        let mut answered = previous.clone();
        answered.battery = battery(91, 160);
        let expected = answered.clone();
        answered.keep_earbud_levels(&previous, 160);
        assert_eq!(answered, expected);
    }

    #[test]
    fn confirmed_container_keeps_one_card_and_one_profile_across_connection_changes() {
        let mut snapshot = LiveSnapshot {
            bluetooth_checked_at: 1,
            inputs_checked_at: 1,
            bluetooth: vec![radio("unit-device")],
            input_peripherals: vec![usb("cable", "unit-device", InputStatus::Usb)],
            ..Default::default()
        };
        assert_eq!(snapshot.preferred_inputs(1).count(), 0);
        assert_eq!(snapshot.connected_bluetooth(1).count(), 1);

        snapshot.input_peripherals[0].battery = Some(InputBattery {
            percent: 46,
            charge: InputCharge::Charging,
            estimated: false,
            checked_at: 2,
            stale: false,
        });
        assert_eq!(snapshot.preferred_inputs(2).count(), 1);
        assert_eq!(snapshot.connected_bluetooth(2).count(), 0);
        assert_eq!(
            snapshot.input_profile_id(&snapshot.input_peripherals[0], 2, &Settings::default()),
            "unit-device"
        );
        snapshot.input_peripherals.clear();
        assert_eq!(
            snapshot.bluetooth_profile_id(&snapshot.bluetooth[0], 2, &Settings::default()),
            "unit-device"
        );
    }

    #[test]
    fn another_unit_with_the_same_model_name_stays_separate() {
        let mut snapshot = LiveSnapshot {
            bluetooth_checked_at: 1,
            inputs_checked_at: 1,
            bluetooth: vec![radio("unit-device")],
            input_peripherals: vec![usb("cable", "unit-other", InputStatus::Usb)],
            ..Default::default()
        };
        assert_eq!(snapshot.preferred_inputs(1).count(), 1);
        assert_eq!(snapshot.connected_bluetooth(1).count(), 1);
        snapshot.input_peripherals = vec![
            usb("usb-a", "unit-device", InputStatus::Usb),
            usb("usb-b", "unit-device", InputStatus::Usb),
        ];
        assert_eq!(snapshot.preferred_inputs(1).count(), 2);
        assert_eq!(snapshot.connected_bluetooth(1).count(), 1);
    }

    #[test]
    fn only_the_computer_itself_has_the_computer_container() {
        let mut computer = [0xff; 16];
        computer[..8].fill(0);
        assert!(is_computer_container(&computer));
        // No container at all, and a mouse on a USB port.
        assert!(!is_computer_container(&[0; 16]));
        let mut mouse = computer;
        mouse[0] = 1;
        assert!(!is_computer_container(&mouse));
    }

    #[test]
    fn bluetooth_profiles_and_readers_share_one_physical_unit() {
        let mut classic = radio("unit-earbuds");
        classic.name = "HUAWEI FreeArc".into();
        classic.kind = Some(InputKind::Headset);
        classic.percent = None;
        let le = BluetoothReading {
            id: "bt-le".into(),
            percent: Some(70),
            ..classic.clone()
        };
        let mut reader = usb("provider-earbuds", "unit-earbuds", InputStatus::Bluetooth);
        reader.name = classic.name.clone();
        reader.kind = InputKind::Headset;
        reader.battery = Some(InputBattery {
            percent: 70,
            charge: InputCharge::Unknown,
            estimated: false,
            checked_at: 2,
            stale: false,
        });
        let mut snapshot = LiveSnapshot {
            bluetooth_checked_at: 2,
            inputs_checked_at: 2,
            bluetooth: vec![classic, le],
            input_peripherals: vec![reader],
            ..Default::default()
        };
        let mut settings = Settings::default();
        settings
            .device_placements
            .insert("bt-example".into(), DevicePlacement::default());
        assert_eq!(snapshot.connected_bluetooth(2).count(), 0);
        let input = snapshot.preferred_inputs(2).next().unwrap();
        assert_eq!(snapshot.input_profile_id(input, 2, &settings), "bt-example");
        snapshot.input_peripherals.clear();
        let native = snapshot.connected_bluetooth(2).next().unwrap();
        assert_eq!(native.percent, Some(70));
        assert_eq!(snapshot.connected_bluetooth(2).count(), 1);
        assert_eq!(
            snapshot.bluetooth_profile_id(native, 2, &settings),
            "bt-example"
        );
    }

    #[test]
    fn bluetooth_fallback_handles_case_difference_and_preserves_distinct_units() {
        let mut native = radio("unit-earbuds");
        native.name = "soundcore K20i".into();
        native.kind = Some(InputKind::Headset);
        let mut reader = usb("vendor", "unit-other", InputStatus::Bluetooth);
        reader.name = "Soundcore K20i".into();
        reader.kind = InputKind::Headset;
        reader.battery = Some(InputBattery {
            percent: 91,
            charge: InputCharge::Unknown,
            estimated: false,
            checked_at: 2,
            stale: false,
        });
        let mut snapshot = LiveSnapshot {
            bluetooth_checked_at: 2,
            inputs_checked_at: 2,
            bluetooth: vec![native],
            input_peripherals: vec![reader],
            ..Default::default()
        };
        assert_eq!(snapshot.connected_bluetooth(2).count(), 1);
        assert_eq!(snapshot.preferred_inputs(2).count(), 1);
        snapshot.input_peripherals[0].container = None;
        assert_eq!(snapshot.connected_bluetooth(2).count(), 0);
        let selected = snapshot.preferred_inputs(2).next().unwrap();
        assert_eq!(
            snapshot.input_profile_id(selected, 2, &Settings::default()),
            "unit-earbuds"
        );
        snapshot.input_peripherals[0]
            .battery
            .as_mut()
            .unwrap()
            .stale = true;
        assert_eq!(snapshot.connected_bluetooth(2).count(), 1);
        assert_eq!(snapshot.preferred_inputs(2).count(), 0);
    }

    #[test]
    fn removed_cpu_gpu_and_ram_options_in_old_files_are_ignored() {
        // CPU, GPU and RAM readings were removed in 1.1.0; files that still name them load.
        let legacy: Settings = serde_json::from_str(r#"{
            "show_system_usage": true,
            "taskbar_system_metrics_enabled": true,
            "display_settings": {"display-1234567890abcdef": {"system_metrics_enabled": true, "taskbar": true}}
        }"#).unwrap();
        let display = legacy.display_settings_for("display-1234567890abcdef", true);
        assert!(display.taskbar);
        let saved = serde_json::to_string(&legacy).unwrap();
        assert!(
            !saved.contains("system"),
            "nothing about system usage is written back"
        );
    }

    #[test]
    fn display_overrides_are_independent_and_the_master_switch_still_applies() {
        let mut settings = Settings::default();
        let id = "display-1234567890abcdef";
        let mut display = settings.display_settings_for(id, false);
        display.taskbar = true;
        display.edge = true;
        display.edge_side = EdgeSide::Left;
        display.taskbar_offset = 95;
        settings.display_settings.insert(id.into(), display);
        assert_eq!(
            settings.display_settings_for("display-ffffffffffffffff", false),
            DisplaySettings::default()
        );
        assert_eq!(
            display.taskbar_options(settings.widget_options()).offset,
            95
        );
        assert_eq!(
            display.edge_options(settings.slider_options()).edge_side,
            EdgeSide::Left
        );
        settings.taskbar_widget = false;
        assert!(!display.taskbar_options(settings.widget_options()).taskbar);
    }

    #[test]
    fn version_two_files_move_to_the_simpler_settings() {
        let mut old: Settings = serde_json::from_str(
            r#"{"settings_version":2,"battery_history":false,
                "edge_timing":{"slide_ms":400,"fill_ms":2000,"hover_ms":250,"hide_ms":900,
                               "replay_fill":true,"detail_ms":300,"detail_delay_ms":200},
                "device_placements":{"hid-1234":{"devices":false}},
                "taskbar_system_metrics_enabled":true}"#,
        )
        .unwrap();
        assert!(
            old.welcome_dismissed,
            "existing users do not see the first-start tip"
        );
        old.migrate();
        let old = old.validated();
        assert_eq!(old.settings_version, SETTINGS_VERSION);
        assert!(old.battery_history);
        assert_eq!(old.edge_timing.hover_ms, 250);
        assert_eq!(
            old.edge_timing.slide_ms,
            crate::edge_motion::EdgeTiming::default().slide_ms
        );
        assert!(!old.profile_visible("hid-1234"));
        assert!(old.placement("hid-1234").devices);
    }

    #[test]
    fn new_installs_start_simple_and_restore_defaults_keeps_device_data() {
        let fresh = Settings::default();
        assert!(fresh.battery_history && !fresh.edge_widget);
        assert!(!fresh.welcome_dismissed);

        let mut used = Settings {
            start_with_windows: true,
            welcome_dismissed: true,
            low_threshold: 40,
            ..Settings::default()
        };
        used.link_devices("hid-1", "bt-1");
        used.not_linked
            .insert(crate::device_links::pair_key("hid-2", "bt-2"));
        let reset = used.defaults_keeping_device_data();
        assert_eq!(reset.low_threshold, 20);
        assert!(reset.start_with_windows && reset.welcome_dismissed);
        assert_eq!(reset.linked_devices, used.linked_devices);
        assert_eq!(reset.not_linked, used.not_linked);
    }

    #[test]
    fn showing_a_device_again_leaves_no_empty_profile() {
        let mut settings = Settings::default();
        settings.set_profile_visible("hid-1234", false);
        assert!(!settings.profile_visible("hid-1234"));
        settings.set_profile_visible("hid-1234", true);
        assert!(settings.profile_visible("hid-1234"));
        assert!(settings.detected_profiles.is_empty());

        let headset = DeviceKind::Headset.profile_id();
        settings.set_profile_visible(headset, false);
        assert!(!settings.show_headset && settings.show_mouse);
    }
}
