//! Normalize readings from vendor backends before matching the Windows device list.
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use wireless_battery_monitor::battery::Connection;
use wireless_battery_monitor::preferences::{
    local_id, normalized_device_name, CachedPhoneBattery, EarbudBatteries, InputBattery,
    InputCharge, InputKind, InputPeripheral, InputStatus, PartBattery,
};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Reading {
    key: String,
    name: String,
    container: Option<String>,
    via: String,
    kind: String,
    level: String,
    detail: String,
    #[serde(default = "missing_percent")]
    percent: i32,
    charging: bool,
    full: bool,
    connected: bool,
    asleep: bool,
    millivolts: i32,
    vid: u16,
    pid: u16,
    earbuds: Option<EarbudBatteries>,
}

fn missing_percent() -> i32 {
    -1
}

// The shipped C++ probe exposes the known earbud drivers' component readings in
// its detail field. Only accept complete, labelled percentages from that probe.
fn legacy_earbuds(key: &str, detail: &str) -> Option<EarbudBatteries> {
    if !matches!(
        key.split_once(':')?.0,
        "inzone" | "galaxybuds" | "nothingear" | "bt" | "airpods"
    ) {
        return None;
    }
    let mut parts = EarbudBatteries::default();
    for part in detail.split(',') {
        let Some((label, value)) = part.trim().split_once(' ') else {
            continue;
        };
        let Some((percent, tail)) = value.split_once('%') else {
            continue;
        };
        let tail = tail.trim();
        if !matches!(tail, "" | "⚡") {
            continue;
        }
        let Some(reading) = percent
            .parse()
            .ok()
            .and_then(|level| PartBattery::from_report(level, tail == "⚡"))
        else {
            continue;
        };
        match label {
            "L" => parts.left = Some(reading),
            "R" => parts.right = Some(reading),
            "case" => parts.case = Some(reading),
            _ => {}
        }
    }
    (parts != EarbudBatteries::default()).then_some(parts)
}

impl Reading {
    fn into_device(self, provider: &str) -> Option<InputPeripheral> {
        if !self.connected || self.key.is_empty() || self.name.trim().is_empty() {
            return None;
        }
        let kind = match self.kind.as_str() {
            "mouse" => InputKind::Mouse,
            "keyboard" => InputKind::Keyboard,
            "gamepad" => InputKind::Gamepad,
            "headset" | "earbuds" => InputKind::Headset,
            _ => InputKind::Other,
        };
        let via = self.via.to_ascii_lowercase();
        let connection = if via.contains(" / ") {
            InputStatus::Unknown
        } else if via.contains("bluetooth") || via == "ble" {
            InputStatus::Bluetooth
        } else if [
            "receiver",
            "dongle",
            "2.4",
            "adapter",
            "lightspeed",
            "unifying",
        ]
        .iter()
        .any(|part| via.contains(part))
        {
            InputStatus::Receiver
        } else if via.contains("usb") || via.contains("wired") {
            InputStatus::Usb
        } else if via.contains("wireless") {
            InputStatus::Wireless
        } else {
            InputStatus::Unknown
        };
        let status = if self.asleep {
            InputStatus::Asleep
        } else {
            match self.level.trim().to_ascii_lowercase().as_str() {
                "empty" | "critical" => InputStatus::Empty,
                "low" => InputStatus::Low,
                "medium" | "good" => InputStatus::Medium,
                "full" => InputStatus::Full,
                _ => connection,
            }
        };
        // Apple proximity advertisements encode each level in ten-point steps.
        let stepped_battery = self.key.starts_with("airpods:");
        let mut earbuds = self.earbuds.or_else(|| {
            if provider != "wdbm-" || kind != InputKind::Headset {
                return None;
            }
            if stepped_battery {
                // The legacy Apple driver appends components to the transport label.
                let (_, components) = self.via.split_once(" · ")?;
                legacy_earbuds(&self.key, &components.replace("  ", ","))
            } else {
                legacy_earbuds(&self.key, &self.detail)
            }
        });
        if let Some(parts) = earbuds.as_mut().filter(|_| stepped_battery) {
            for part in [&mut parts.left, &mut parts.right, &mut parts.case]
                .into_iter()
                .flatten()
            {
                part.estimated = true;
            }
        }
        let battery = u8::try_from(self.percent)
            .ok()
            .filter(|value| *value <= 100)
            .filter(|_| !self.asleep && status.level_label().is_none())
            .map(|percent| InputBattery {
                percent,
                charge: if self.full {
                    InputCharge::Full
                } else if self.charging {
                    InputCharge::Charging
                } else {
                    InputCharge::Discharging
                },
                estimated: self.millivolts > 0
                    || stepped_battery
                    || earbuds.is_some_and(|parts| {
                        [parts.left, parts.right, parts.case]
                            .into_iter()
                            .flatten()
                            .any(|part| part.estimated)
                    }),
                checked_at: 0,
                stale: false,
            });
        if !self.asleep && battery.is_none() && status.level_label().is_none() && earbuds.is_none()
        {
            return None;
        }
        let id = self
            .key
            .strip_prefix("xinput:")
            .and_then(|key| key.split_once(':'))
            .filter(|(slot, ty)| {
                kind == InputKind::Gamepad && *ty == "0" && matches!(*slot, "0" | "1" | "2" | "3")
            })
            .map_or_else(
                || {
                    let bluetooth_id = (connection == InputStatus::Bluetooth)
                        .then(|| self.key.split_once(':'))
                        .flatten()
                        .filter(|(prefix, address)| {
                            matches!(*prefix, "moto" | "baseus" | "bt" | "bluetooth")
                                && address.len() == 12
                        })
                        .and_then(|(_, address)| u64::from_str_radix(address, 16).ok())
                        .filter(|address| *address != 0)
                        .map(|address| local_id("bt-", &address.to_le_bytes()));
                    bluetooth_id.unwrap_or_else(|| local_id(provider, self.key.as_bytes()))
                },
                |(slot, _)| format!("xinput-{slot}"),
            );
        let container = self
            .key
            .strip_prefix("bt:")
            .filter(|_| connection == InputStatus::Bluetooth)
            .and_then(wireless_battery_monitor::preferences::device_container_from_guid)
            .or(self.container);
        Some(InputPeripheral {
            container,
            earbuds,
            id,
            name: wireless_battery_monitor::registry_name(self.vid, self.pid)
                .unwrap_or(&self.name)
                .chars()
                .filter(|c| !c.is_control())
                .take(100)
                .collect::<String>()
                .trim_end_matches('\u{FFFD}')
                .to_owned(),
            kind,
            status,
            connection_override: (self.asleep || status.level_label().is_some())
                .then(|| connection.connection()),
            usb_ids: (self.vid != 0 && self.pid != 0).then_some((self.vid, self.pid)),
            battery,
        })
    }
}

pub fn same_named_device(left: &InputPeripheral, right: &InputPeripheral) -> bool {
    left.kind == right.kind
        && !left.name.trim().is_empty()
        && !normalized_device_name(&left.name).is_empty()
        && normalized_device_name(&left.name) == normalized_device_name(&right.name)
        && left.usb_ids.zip(right.usb_ids).is_none_or(|(a, b)| a == b)
        && (left.connection() == right.connection()
            || left.connection() == Connection::Unknown
            || right.connection() == Connection::Unknown)
}

fn different_containers(left: &InputPeripheral, right: &InputPeripheral) -> bool {
    matches!(
        (&left.container, &right.container),
        (Some(left), Some(right)) if left != right
    )
}

/// Show new Windows endpoints while vendor battery readers finish.
#[cfg(any(windows, test))]
pub fn add_new_windows_inputs(
    current: &mut Vec<InputPeripheral>,
    devices: Vec<InputPeripheral>,
) -> bool {
    let start = current.len();
    for device in devices {
        if device.id.starts_with("xinput-")
            || current.iter().any(|old| {
                old.id == device.id
                    || (["batteryhub-", "wdbm-", "headsetcontrol-"]
                        .iter()
                        .any(|prefix| old.id.starts_with(prefix))
                        && !different_containers(old, &device)
                        && (same_named_device(old, &device)
                            || (old.kind == device.kind
                                && old.usb_ids.is_some()
                                && old.usb_ids == device.usb_ids
                                && matches!(
                                    (old.connection(), device.connection()),
                                    (Connection::Dongle, Connection::Usb)
                                ))))
            })
        {
            continue;
        }
        current.push(device);
    }
    current.len() != start
}

/// The side whose level stands for the pair: the weaker one, but not one that is charging in the
/// case while the other is in use. People often wear one side only.
fn main_bud(parts: EarbudBatteries) -> Option<PartBattery> {
    [parts.left, parts.right]
        .into_iter()
        .flatten()
        .min_by_key(|part| (part.charging, part.percent))
}

type BluetoothUnits = std::collections::BTreeMap<(u16, u16), Vec<String>>;

/// Tells which Bluetooth device a reading belongs to. The readers name only its USB ID, so without
/// this it had its own card beside the one from Windows, which often has another name for it.
fn find_bluetooth_units(readings: &mut [Reading], units: impl FnOnce() -> BluetoothUnits) {
    let mut unknown: Vec<_> = readings
        .iter_mut()
        .filter(|r| {
            matches!(r.via.as_str(), "USB / Bluetooth" | "Bluetooth")
                && r.container.is_none()
                && !r.key.starts_with("bt:")
                && r.pid != 0
        })
        .collect();
    if unknown.is_empty() {
        return;
    }
    let units = units();
    for reading in &mut unknown {
        // With two of the same model the reading could be of either, so it stays on its own.
        if let Some([unit]) = units.get(&(reading.vid, reading.pid)).map(Vec::as_slice) {
            reading.via = "Bluetooth".into();
            reading.container = Some(unit.clone());
        }
    }
}

fn merge(devices: &mut Vec<InputPeripheral>, readings: Vec<Reading>, provider: &str) {
    let entries: Vec<_> = readings
        .into_iter()
        .filter_map(|r| {
            // RawGameController's battery report does not identify the transport.
            let ambiguous_controller =
                r.kind == "gamepad" && (r.key.starts_with("xbox:") || r.key.starts_with("xinput:"));
            Some((r.into_device(provider)?, ambiguous_controller))
        })
        .collect();
    // Resolve against a snapshot so scan order cannot assign a reading to
    // one of several indistinguishable devices.
    let prior = devices.clone();
    let matches = |old: &InputPeripheral, new: &InputPeripheral| {
        if old.id == new.id {
            return 4;
        }
        if different_containers(old, new) {
            return 0;
        }
        if old.container.is_some()
            && old.container == new.container
            && old.connection() == Connection::Bluetooth
            && new.connection() == Connection::Bluetooth
        {
            return 3;
        }
        if old.kind != new.kind
            || matches!(
                (old.connection(), new.connection()),
                (
                    Connection::Bluetooth,
                    Connection::Usb | Connection::Dongle | Connection::Wired
                ) | (
                    Connection::Usb | Connection::Dongle | Connection::Wired,
                    Connection::Bluetooth
                )
            )
        {
            return 0;
        }
        if same_named_device(old, new) {
            2
        } else if old.usb_ids.is_some()
            && old.usb_ids == new.usb_ids
            && (old.battery.is_none()
                || provider == "headsetcontrol-"
                || (old.connection() == Connection::Usb
                    && new.connection() == Connection::Dongle
                    && normalized_device_name(&old.name) == normalized_device_name(&new.name)))
        {
            1
        } else {
            0
        }
    };
    let mut claimed = vec![false; prior.len()];
    for (row, (new, ambiguous_controller)) in entries.iter().enumerate() {
        let connection = new.connection();
        let strength = prior.iter().map(|old| matches(old, new)).max().unwrap_or(0);
        let mut candidates = prior
            .iter()
            .enumerate()
            .filter(|(_, old)| strength > 0 && matches(old, new) == strength);
        let candidate = candidates
            .next()
            .filter(|_| candidates.next().is_none())
            .filter(|(index, old)| {
                !claimed[*index]
                    && !entries.iter().enumerate().any(|(other, (reading, _))| {
                        other != row && matches(old, reading) >= strength
                    })
            });
        if let Some((index, _)) = candidate {
            claimed[index] = true;
            if devices[index].container.is_none() {
                devices[index].container.clone_from(&new.container);
            }
            if devices[index].kind == InputKind::Other {
                devices[index].kind = new.kind;
            }
            if devices[index].status != InputStatus::WiredOnly
                && (devices[index].earbuds.is_none()
                    || (matches!(provider, "huawei-" | "soundcore-") && new.earbuds.is_some()))
            {
                devices[index].earbuds = new.earbuds;
                // Windows has one rounded level for the pair: it said 100% while the weaker bud was
                // at 92%. Alerts and the taskbar use this level, so take the weaker bud's.
                let has_bud = new
                    .earbuds
                    .is_some_and(|parts| parts.left.is_some() || parts.right.is_some());
                if let Some(battery) = new.battery.filter(|level| has_bud && !level.estimated) {
                    devices[index].battery = Some(battery);
                }
            }
            if !ambiguous_controller
                && devices[index].connection() == Connection::Usb
                && connection == Connection::Dongle
                && devices[index].usb_ids.is_some()
                && devices[index].usb_ids == new.usb_ids
            {
                devices[index].connection_override = Some(Connection::Dongle);
            }
            if devices[index].status != InputStatus::WiredOnly
                && !(devices[index].status == InputStatus::Wired && new.id.starts_with("xinput-"))
                && (!ambiguous_controller
                    || matches!(
                        devices[index].connection(),
                        Connection::Bluetooth | Connection::Dongle | Connection::Wireless
                    ))
                && devices[index].battery.is_none()
                && (new.battery.is_some() || devices[index].status.level_label().is_none())
            {
                devices[index].battery = new.battery;
                if !ambiguous_controller
                    && devices[index].usb_ids.is_some()
                    && devices[index].usb_ids == new.usb_ids
                {
                    // Keep a useful Windows name, including user-visible aliases. A generic one
                    // must go: the next reader finds this device again by its model name.
                    let name = devices[index].name.to_ascii_lowercase();
                    let vid = devices[index].usb_ids.map_or(0, |(vid, _)| vid);
                    if wireless_battery_monitor::generic_device_name(vid, &name)
                        || [
                            "usb mouse",
                            "usb keyboard",
                            "usb controller",
                            "xinput controller",
                        ]
                        .iter()
                        .any(|prefix| name.starts_with(prefix))
                    {
                        devices[index].name.clone_from(&new.name);
                    }
                }
                let observed = devices[index].connection();
                if new.status != InputStatus::Unknown {
                    devices[index].status = new.status;
                    devices[index].connection_override = Some(match (observed, connection) {
                        (connection, Connection::Unknown | Connection::Wireless)
                            if connection != Connection::Unknown =>
                        {
                            connection
                        }
                        (Connection::Wired, Connection::Usb) => Connection::Wired,
                        (_, connection) => connection,
                    });
                }
            }
        } else if !ambiguous_controller
            && (strength == 0
                || strength == 1
                    && entries
                        .iter()
                        .filter(|(other, _)| other.usb_ids == new.usb_ids && other.kind == new.kind)
                        .count()
                        > prior
                            .iter()
                            .filter(|old| old.usb_ids == new.usb_ids && old.kind == new.kind)
                            .count()
                    && matches!(connection, Connection::Dongle)
                    && !prior.iter().any(|old| same_named_device(old, new)))
        {
            devices.push(new.clone());
        }
    }
}

#[derive(Deserialize)]
struct HeadsetControlResponse {
    #[serde(default)]
    devices: Vec<HeadsetControlDevice>,
}

#[derive(Deserialize)]
struct HeadsetControlDevice {
    device: String,
    id_vendor: String,
    id_product: String,
    battery: Option<HeadsetControlBattery>,
}

#[derive(Deserialize)]
struct HeadsetControlBattery {
    status: String,
    level: i32,
}

impl HeadsetControlDevice {
    fn into_reading(self) -> Option<Reading> {
        let battery = self.battery?;
        if !matches!(
            battery.status.as_str(),
            "BATTERY_AVAILABLE" | "BATTERY_CHARGING"
        ) || !(0..=100).contains(&battery.level)
        {
            return None;
        }
        let vid = u16::from_str_radix(self.id_vendor.strip_prefix("0x")?, 16).ok()?;
        let pid = u16::from_str_radix(self.id_product.strip_prefix("0x")?, 16).ok()?;
        Some(Reading {
            key: format!("{vid:04x}:{pid:04x}"),
            name: self.device,
            kind: "headset".into(),
            percent: battery.level,
            charging: battery.status == "BATTERY_CHARGING",
            connected: true,
            vid,
            pid,
            ..Reading::default()
        })
    }
}

#[cfg(windows)]
pub fn poll(
    devices: &mut Vec<InputPeripheral>,
    read_older_g435: bool,
) -> Option<CachedPhoneBattery> {
    let exe = std::env::current_exe().ok()?;
    let mut cached_phone = None;
    let sources = [
        (exe.clone(), "--batteryhub-probe", "batteryhub-"),
        (
            exe.with_file_name("GearDot-DeviceProbe.exe"),
            "--json",
            "wdbm-",
        ),
    ];
    let read_earbuds = |arg| {
        crate::bluetooth::run_probe::<Vec<Reading>>(
            &exe,
            &[arg],
            Duration::from_secs(20),
            128 * 1024,
            None,
        )
    };
    std::thread::scope(|scope| {
        let moto = scope.spawn(|| read_earbuds("--moto-buds-probe"));
        let baseus = scope.spawn(|| read_earbuds("--baseus-probe"));
        let huawei = scope.spawn(|| read_earbuds("--huawei-earbuds-probe"));
        let soundcore = scope.spawn(|| read_earbuds("--soundcore-earbuds-probe"));
        // AirPods and Beats only announce their level now and then, so GearDot itself listens: a
        // new process for every scan would forget the level whenever one short scan hears nothing.
        let mut apple = Some(scope.spawn(|| from_batteryhub(batteryhub::device::poll_airpods())));
        for (path, arg, prefix) in sources {
            match crate::bluetooth::run_probe::<Vec<Reading>>(
                &path,
                &[arg],
                Duration::from_secs(20),
                512 * 1024,
                None,
            ) {
                Ok(mut readings) => {
                    readings.retain(|reading| {
                        if reading.key == "phonelink" && reading.kind == "phone" {
                            cached_phone = reading.cached_phone();
                            return false;
                        }
                        true
                    });
                    let _ = wireless_battery_monitor::diagnostics::Log::Monitor
                        .event("device driver", &format!("{prefix} responded"));
                    find_bluetooth_units(
                        &mut readings,
                        wireless_battery_monitor::devices::bluetooth_units,
                    );
                    merge(devices, readings, prefix);
                }
                Err(error) => {
                    let _ = wireless_battery_monitor::diagnostics::Log::Monitor
                        .event("device driver", &format!("{prefix}: {error}"));
                }
            }
            // Before the C++ probe, which starts afresh each time and may have heard one side only.
            match apple.take().map(|task| task.join()) {
                Some(Ok(readings)) => merge(devices, readings, "batteryhub-"),
                Some(Err(_)) => {
                    let _ = wireless_battery_monitor::diagnostics::Log::Monitor
                        .event("device driver", "AirPods: listener stopped");
                }
                None => {}
            }
        }
        for (family, prefix, task) in [
            ("Moto Buds", "batteryhub-", moto),
            ("Baseus", "batteryhub-", baseus),
            ("Huawei earbuds", "huawei-", huawei),
            ("Soundcore earbuds", "soundcore-", soundcore),
        ] {
            match task.join() {
                Ok(Ok(readings)) => merge(devices, readings, prefix),
                Ok(Err(error)) => {
                    let _ = wireless_battery_monitor::diagnostics::Log::Monitor
                        .event("device driver", &format!("{family}: {error}"));
                }
                Err(_) => {
                    let _ = wireless_battery_monitor::diagnostics::Log::Monitor
                        .event("device driver", &format!("{family}: probe worker stopped"));
                }
            }
        }
    });
    let sony = from_batteryhub(batteryhub::device::poll_sony_headsets());
    merge(devices, sony, "batteryhub-");
    merge(
        devices,
        older_g435(devices, read_older_g435, &exe),
        "batteryhub-",
    );
    // Use the packaged executable at an absolute path. No search on PATH or runtime download.
    let result = crate::bluetooth::run_probe::<HeadsetControlResponse>(
        &exe.with_file_name("HeadsetControl.exe"),
        &["-b", "-o", "json", "--timeout", "1500"],
        Duration::from_secs(12),
        128 * 1024,
        Some(1),
    );
    let log = wireless_battery_monitor::diagnostics::Log::Monitor;
    match result {
        Ok(response) => {
            let _ = log.event("device driver", "headsetcontrol- responded");
            merge(
                devices,
                response
                    .devices
                    .into_iter()
                    .filter_map(HeadsetControlDevice::into_reading)
                    .collect(),
                "headsetcontrol-",
            );
        }
        Err(error) => {
            let _ = log.event("device driver", &format!("headsetcontrol-: {error}"));
        }
    }
    cached_phone
}

impl Reading {
    fn cached_phone(&self) -> Option<CachedPhoneBattery> {
        let percent = u8::try_from(self.percent)
            .ok()
            .filter(|&level| level <= 100)?;
        (self.connected && !self.asleep).then_some(CachedPhoneBattery {
            percent,
            charging: self.charging,
        })
    }
}

/// The Logitech G435 receiver that only answers while its sound is stopped.
pub(crate) const OLDER_G435: (u16, u16) = (0x046d, 0x0acb);

/// When to read that receiver again, and the level to show until then.
#[derive(Default)]
struct OlderG435 {
    next: Option<Instant>,
    last: Option<(Instant, Reading)>,
}

impl OlderG435 {
    /// Each read stops the sound, so even a failed one is not repeated soon.
    const AFTER_READ: Duration = Duration::from_secs(15 * 60);
    const AFTER_SOUND: Duration = Duration::from_secs(60);
    const KEEP_LEVEL: Duration = Duration::from_secs(2 * 60 * 60);

    fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }

    /// `readings` is empty when sound was playing and the receiver was left alone.
    fn record(&mut self, readings: std::io::Result<Vec<Reading>>, now: Instant) {
        let Ok(readings) = readings else {
            self.next = Some(now + Self::AFTER_READ);
            return;
        };
        let Some(reading) = readings.into_iter().find(|r| (r.vid, r.pid) == OLDER_G435) else {
            self.next = Some(now + Self::AFTER_SOUND);
            return;
        };
        self.next = Some(now + Self::AFTER_READ);
        if !reading.connected {
            self.last = None;
        } else if reading.percent >= 0 {
            self.last = Some((now, reading));
        }
    }

    fn level(&self, now: Instant) -> Option<Reading> {
        self.last
            .as_ref()
            .filter(|(at, _)| now.duration_since(*at) < Self::KEEP_LEVEL)
            .map(|(_, reading)| reading.clone())
    }
}

#[cfg(windows)]
fn older_g435(devices: &[InputPeripheral], enabled: bool, exe: &std::path::Path) -> Vec<Reading> {
    static STATE: std::sync::Mutex<OlderG435> = std::sync::Mutex::new(OlderG435 {
        next: None,
        last: None,
    });
    let mut state = STATE.lock().unwrap_or_else(|error| error.into_inner());
    if !enabled || !devices.iter().any(|d| d.usb_ids == Some(OLDER_G435)) {
        *state = OlderG435::default();
        return Vec::new();
    }
    if state.due(Instant::now()) {
        // A full conversation, including leaving the receiver's special mode, fits well inside
        // this limit. Stopping it halfway would leave the headset silent until it is replugged.
        let result = crate::bluetooth::run_probe(
            exe,
            &["--older-g435-probe"],
            Duration::from_secs(40),
            16 * 1024,
            None,
        );
        let outcome = match &result {
            Ok(readings) => {
                let readings: &Vec<Reading> = readings;
                match readings.first() {
                    None => "sound is playing, not read".to_owned(),
                    Some(r) if !r.connected => "headset is off".to_owned(),
                    Some(r) if r.percent < 0 => "no answer".to_owned(),
                    Some(r) => format!("{} mV", r.millivolts),
                }
            }
            Err(error) => error.to_string(),
        };
        let _ = wireless_battery_monitor::diagnostics::Log::Monitor
            .event("device driver", &format!("Older G435 receiver: {outcome}"));
        state.record(result, Instant::now());
    }
    state.level(Instant::now()).into_iter().collect()
}

#[cfg(windows)]
pub fn g435_fallback() -> Option<wireless_battery_monitor::battery::BatteryReading> {
    use wireless_battery_monitor::battery::{BatteryReading, Connection};
    let exe = std::env::current_exe().ok()?;
    for (executable, argument, driver) in [
        (exe.clone(), "--batteryhub-g435-probe", "BatteryHub"),
        (
            exe.with_file_name("GearDot-DeviceProbe.exe"),
            "--g435-json",
            "W.D.B.M",
        ),
    ] {
        let Ok(readings) = crate::bluetooth::run_probe::<Vec<Reading>>(
            &executable,
            &[argument],
            Duration::from_secs(5),
            16 * 1024,
            None,
        ) else {
            continue;
        };
        if let Some(reading) = readings.into_iter().find_map(|reading| {
            if !reading.connected
                || reading.asleep
                || (reading.vid, reading.pid) != (0x046d, 0x0adf)
            {
                return None;
            }
            BatteryReading::from_voltage(u16::try_from(reading.millivolts).ok()?).ok()
        }) {
            let _ = wireless_battery_monitor::diagnostics::Log::Monitor.event(
                "device driver",
                &format!("Logitech G435 fallback: {driver}"),
            );
            return Some(reading.with_connection(Connection::Dongle));
        }
    }
    None
}

#[cfg(windows)]
pub fn write_batteryhub_response(probe: &str) -> Result<(), Box<dyn std::error::Error>> {
    if matches!(
        probe,
        "--huawei-earbuds-probe" | "--soundcore-earbuds-probe"
    ) {
        let huawei = probe == "--huawei-earbuds-probe";
        let supported = if huawei {
            crate::huawei_earbuds::windows::is_supported
        } else {
            crate::soundcore_earbuds::windows::is_supported
        };
        let readings: Vec<_> = crate::bluetooth::classic_battery_candidates(supported)?
            .into_iter()
            .filter_map(|(address, device)| {
                let (parts, overall) = if huawei {
                    let report = crate::huawei_earbuds::windows::probe(address, &device.name)?;
                    (report.parts, report.overall)
                } else {
                    (
                        crate::soundcore_earbuds::windows::probe(address, &device.name)?,
                        None,
                    )
                };
                let battery = main_bud(parts);
                Some(Reading {
                    key: format!("bt:{address:012x}"),
                    name: device.name,
                    container: device.container,
                    via: "Bluetooth".into(),
                    kind: "earbuds".into(),
                    percent: battery
                        .map(|part| part.percent)
                        .or(overall)
                        .or(parts.case.map(|part| part.percent))
                        .map_or(-1, i32::from),
                    charging: battery.is_some_and(|part| part.charging),
                    connected: true,
                    earbuds: (parts != EarbudBatteries::default()).then_some(parts),
                    ..Reading::default()
                })
            })
            .collect();
        serde_json::to_writer(std::io::stdout().lock(), &readings)?;
        return Ok(());
    }
    let devices = match probe {
        "--batteryhub-g435-probe" => batteryhub::device::poll_g435_adf(),
        "--older-g435-probe" => batteryhub::device::poll_g435_acb(),
        "--moto-buds-probe" => batteryhub::device::poll_earbuds(false),
        "--baseus-probe" => batteryhub::device::poll_earbuds(true),
        _ => batteryhub::poll_all_devices(),
    };
    serde_json::to_writer(std::io::stdout().lock(), &from_batteryhub(devices))?;
    Ok(())
}

#[cfg(windows)]
fn from_batteryhub(devices: Vec<batteryhub::device::DeviceStatus>) -> Vec<Reading> {
    use batteryhub::DeviceKind;
    devices
        .into_iter()
        .map(|r| {
            let (vid, pid) = r.hw.unwrap_or((r.vid, 0));
            let full = r.is_full();
            let earbuds = r.buds.and_then(|buds| {
                let parts = EarbudBatteries {
                    left: PartBattery::from_report(buds.left, buds.left_charging),
                    right: PartBattery::from_report(buds.right, buds.right_charging),
                    case: buds
                        .case
                        .and_then(|(level, charging)| PartBattery::from_report(level, charging)),
                };
                (parts != EarbudBatteries::default()).then_some(parts)
            });
            Reading {
                key: r.key,
                name: r.name,
                container: None,
                via: r.via,
                kind: match r.kind {
                    DeviceKind::Mouse => "mouse",
                    DeviceKind::Keyboard => "keyboard",
                    DeviceKind::Headset | DeviceKind::Earbuds => "headset",
                    DeviceKind::Gamepad => "gamepad",
                    _ => "other",
                }
                .to_owned(),
                level: r.level_text,
                detail: r.detail,
                percent: r.percent,
                charging: r.charging,
                full,
                connected: r.connected,
                asleep: r.asleep,
                millivolts: r.millivolts,
                vid,
                pid,
                earbuds,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(name: &str) -> Reading {
        Reading {
            key: name.into(),
            name: name.into(),
            via: "2.4 GHz receiver".into(),
            kind: "mouse".into(),
            percent: 74,
            connected: true,
            vid: 1,
            pid: 2,
            ..Reading::default()
        }
    }

    #[test]
    fn bluetooth_reader_guid_matches_the_native_property_and_keeps_separate_units() {
        use wireless_battery_monitor::preferences::device_container_key;
        let mut devices = Vec::new();
        let reading = |key: &str| Reading {
            key: key.into(),
            name: "HUAWEI FreeBuds 6i".into(),
            kind: "headset".into(),
            via: "Bluetooth".into(),
            percent: 100,
            connected: true,
            ..Default::default()
        };
        let first = || reading("bt:{01234567-89AB-CDEF-0123-456789ABCDEF}");
        let other = reading("bt:{11234567-89AB-CDEF-0123-456789ABCDEF}");
        merge(&mut devices, vec![first()], "batteryhub-");
        let expected = device_container_key(&[
            0x67, 0x45, 0x23, 0x01, 0xab, 0x89, 0xef, 0xcd, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
            0xcd, 0xef,
        ]);
        assert_eq!(devices[0].container, expected);
        merge(&mut devices, vec![first(), other], "wdbm-");
        assert_eq!(devices.len(), 2);
        assert_ne!(devices[0].container, devices[1].container);
    }

    #[test]
    fn receiver_bud_details_keep_only_labelled_valid_components() {
        let parts = legacy_earbuds("inzone:0EC2", "L 86%, R 0%, case 41%").unwrap();
        assert_eq!(parts.summary(), "L 86% · R 0% · Case 41%");
        let parts = legacy_earbuds("bt:test", "L 84% ⚡, R 255%, case ?").unwrap();
        assert_eq!(parts.summary(), "L 84% ⚡");
        assert!(legacy_earbuds("mouse:example", "L 86%, R 79%").is_none());
    }

    #[test]
    fn apple_broadcast_marks_only_reported_battery_levels_as_estimates() {
        let apple = Reading {
            key: "airpods:200E:AirPods Pro".into(),
            via: "Bluetooth".into(),
            kind: "earbuds".into(),
            earbuds: Some(EarbudBatteries {
                left: PartBattery::from_report(70, false),
                case: PartBattery::from_report(30, true),
                ..EarbudBatteries::default()
            }),
            ..reading("AirPods Pro")
        }
        .into_device("batteryhub-")
        .unwrap();
        assert!(apple.battery.unwrap().estimated);
        assert_eq!(apple.earbuds.unwrap().summary(), "L ~70% · Case ~30% ⚡");

        let fallback = Reading {
            key: "airpods:200E:AirPods Pro".into(),
            via: "Bluetooth · L 70%  R ?  case 30%⚡".into(),
            kind: "headset".into(),
            ..reading("AirPods Pro")
        }
        .into_device("wdbm-")
        .unwrap();
        assert_eq!(apple.earbuds, fallback.earbuds);
        assert!(
            !reading("Windows device")
                .into_device("bt-")
                .unwrap()
                .battery
                .unwrap()
                .estimated
        );
    }

    #[test]
    fn early_inventory_preserves_battery_and_distinct_identical_devices() {
        let mut first = reading("Same model").into_device("hid-").unwrap();
        first.id = "hid-first".into();
        let mut second = first.clone();
        second.id = "hid-second".into();
        second.battery = None;
        let mut duplicate = first.clone();
        duplicate.battery = None;
        let mut current = vec![first.clone()];
        assert!(add_new_windows_inputs(
            &mut current,
            vec![duplicate, second.clone()]
        ));
        assert_eq!(current, [first, second]);
    }

    #[test]
    fn early_inventory_keeps_separate_containers_and_bluetooth_connections() {
        let mut receiver = reading("Example Mouse").into_device("batteryhub-").unwrap();
        receiver.container = Some("receiver-container".into());
        let mut usb = receiver.clone();
        usb.id = "hid-usb".into();
        usb.container = Some("usb-container".into());
        usb.status = InputStatus::Usb;
        usb.connection_override = None;
        let mut bluetooth = usb.clone();
        bluetooth.id = "hid-bluetooth".into();
        bluetooth.container = None;
        bluetooth.status = InputStatus::Bluetooth;
        let mut inventory = vec![receiver.clone()];
        assert!(add_new_windows_inputs(
            &mut inventory,
            vec![usb.clone(), bluetooth.clone()]
        ));
        assert_eq!(inventory, [receiver, usb, bluetooth]);
    }

    #[test]
    fn receiver_detection_keeps_the_existing_windows_battery() {
        let mut usb = reading("Example Mouse").into_device("windows-").unwrap();
        usb.status = InputStatus::Usb;
        usb.connection_override = None;
        let mut inventory = vec![usb];
        merge(
            &mut inventory,
            vec![Reading {
                percent: 80,
                ..reading("Example Mouse")
            }],
            "vendor-",
        );
        assert_eq!(inventory.len(), 1);
        assert_eq!(inventory[0].connection(), Connection::Dongle);
        assert_eq!(inventory[0].battery.unwrap().percent, 74);
    }

    #[test]
    fn shares_results_across_providers_without_overwriting_a_good_reading() {
        let mut devices = Vec::new();
        merge(&mut devices, vec![reading("Mouse A")], "rust-");
        merge(
            &mut devices,
            vec![Reading {
                percent: 80,
                ..reading("Mouse-A")
            }],
            "cpp-",
        );
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].battery.unwrap().percent, 74);
    }

    #[test]
    fn earbud_level_follows_the_weaker_bud_instead_of_the_rounded_windows_level() {
        let earbuds = |percent, parts| Reading {
            key: "bt:0123456789ab".into(),
            kind: "earbuds".into(),
            via: "Bluetooth".into(),
            percent,
            earbuds: parts,
            ..reading("HUAWEI FreeBuds 6i")
        };
        let parts = |estimated| {
            let part = |percent| {
                PartBattery::from_report(percent, false)
                    .map(|part| PartBattery { estimated, ..part })
            };
            Some(EarbudBatteries {
                left: part(96),
                right: part(92),
                case: part(90),
            })
        };
        let level = |new: Reading, provider| {
            let mut devices = Vec::new();
            merge(&mut devices, vec![earbuds(100, None)], "batteryhub-");
            merge(&mut devices, vec![new], provider);
            assert_eq!(devices.len(), 1);
            (devices[0].battery.unwrap().percent, devices[0].earbuds)
        };
        assert_eq!(
            level(earbuds(92, parts(false)), "huawei-"),
            (92, parts(false))
        );
        // Levels in coarse steps are no better than the one from Windows.
        assert_eq!(
            level(earbuds(80, parts(true)), "soundcore-"),
            (100, parts(true))
        );
        // Neither is the case on its own.
        let case = parts(false).map(|parts| EarbudBatteries {
            left: None,
            right: None,
            ..parts
        });
        assert_eq!(level(earbuds(90, case), "huawei-"), (100, case));
    }

    #[test]
    fn the_pair_level_is_the_weaker_side_in_use() {
        let level = |left: Option<(i32, bool)>, right: Option<(i32, bool)>| {
            let part = |side: Option<(i32, bool)>| {
                side.and_then(|(percent, charging)| PartBattery::from_report(percent, charging))
            };
            main_bud(EarbudBatteries {
                left: part(left),
                right: part(right),
                case: part(Some((10, false))),
            })
            .map(|part| (part.percent, part.charging))
        };
        assert_eq!(
            level(Some((96, false)), Some((92, false))),
            Some((92, false))
        );
        // The right side is charging in the case and the left one is worn.
        assert_eq!(
            level(Some((80, false)), Some((30, true))),
            Some((80, false))
        );
        assert_eq!(level(Some((80, true)), Some((30, true))), Some((30, true)));
        // The side in the closed case is not reported.
        assert_eq!(level(None, Some((86, false))), Some((86, false)));
        assert_eq!(level(None, None), None);
    }

    #[test]
    fn identical_attached_models_do_not_get_an_arbitrarily_assigned_reading() {
        let mut first = reading("Example Mouse").into_device("windows-").unwrap();
        first.battery = None;
        let mut second = first.clone();
        second.id = "another-physical-mouse".into();
        let mut inventory = vec![first, second];
        merge(&mut inventory, vec![reading("Example Mouse")], "vendor-");
        assert_eq!(inventory.len(), 2);
        assert!(inventory.iter().all(|device| device.battery.is_none()));
    }

    #[test]
    fn usb_and_bluetooth_records_are_not_matched_by_model_id() {
        let mut usb = reading("Example Mouse").into_device("windows-").unwrap();
        usb.status = InputStatus::Usb;
        usb.battery = None;
        let mut inventory = vec![usb];
        merge(
            &mut inventory,
            vec![Reading {
                via: "Bluetooth".into(),
                ..reading("Example Mouse")
            }],
            "vendor-",
        );
        assert_eq!(inventory.len(), 2);
        assert!(inventory[0].battery.is_none());
        assert_eq!(inventory[1].connection(), Connection::Bluetooth);
    }

    #[test]
    fn vendor_battery_can_refine_usb_to_dongle_without_replacing_windows_name() {
        let mut usb = reading("Office mouse").into_device("windows-").unwrap();
        usb.status = InputStatus::Usb;
        usb.battery = None;
        let mut inventory = vec![usb];
        merge(&mut inventory, vec![reading("Example Mouse")], "vendor-");
        assert_eq!(inventory.len(), 1);
        assert_eq!(inventory[0].name, "Office mouse");
        assert_eq!(inventory[0].connection(), Connection::Dongle);
        assert_eq!(inventory[0].battery.unwrap().percent, 74);
    }

    #[test]
    fn a_generic_receiver_name_does_not_list_one_mouse_twice() {
        // Reported with a mouse on 25A7:FA7C: Windows only knows the receiver's name, and both
        // bundled readers know the model.
        let mut windows = reading("2.4G Wireless Receiver")
            .into_device("windows-")
            .unwrap();
        windows.battery = None;
        let id = windows.id.clone();
        let mut inventory = vec![windows];
        merge(
            &mut inventory,
            vec![reading("Fantech Helios Go XD5")],
            "batteryhub-",
        );
        merge(
            &mut inventory,
            vec![reading("Fantech Helios Go XD5")],
            "wdbm-",
        );
        assert_eq!(inventory.len(), 1);
        assert_eq!(inventory[0].name, "Fantech Helios Go XD5");
        assert_eq!(inventory[0].id, id);
        assert_eq!(inventory[0].battery.unwrap().percent, 74);
    }

    #[test]
    fn a_receiver_many_brands_use_has_a_neutral_name_and_one_card() {
        // 25A7:FA7C is in the Redragon M914, Fantech XD5, Lamzu Atlantis V2 and others, and the
        // readers call every one of them the Fantech. On the other two the readers disagree.
        for (ids, shown, first, second) in [
            (
                (0x25a7, 0xfa7c),
                "Wireless gaming mouse",
                "Fantech Helios Go XD5",
                "Fantech Helios Go XD5",
            ),
            (
                (0x25a7, 0xfa07),
                "Areson wireless mouse",
                "Redragon wireless device",
                "Redragon wireless mouse",
            ),
            (
                (0x36a7, 0xa880),
                "WLMOUSE Beast X Max",
                "WLmouse Beast X Max",
                "WLMouse Beast MAX",
            ),
        ] {
            let read = |name: &str| Reading {
                vid: ids.0,
                pid: ids.1,
                ..reading(name)
            };
            // Windows shows the registry name, because the receiver only has a generic one.
            let mut windows = read(shown).into_device("windows-").unwrap();
            windows.battery = None;
            let mut inventory = vec![windows];
            merge(&mut inventory, vec![read(first)], "batteryhub-");
            merge(&mut inventory, vec![read(second)], "wdbm-");
            let names: Vec<_> = inventory
                .iter()
                .map(|device| device.name.as_str())
                .collect();
            assert_eq!(names, [shown]);
            assert_eq!(inventory[0].battery.unwrap().percent, 74);

            // The readers alone, before Windows lists the device.
            let mut inventory = Vec::new();
            merge(&mut inventory, vec![read(first)], "batteryhub-");
            merge(&mut inventory, vec![read(second)], "wdbm-");
            assert_eq!(inventory.len(), 1);
            assert_eq!(inventory[0].name, shown);
        }
    }

    #[test]
    fn a_bluetooth_mouse_with_two_names_is_one_card() {
        use wireless_battery_monitor::preferences::{BluetoothReading, LiveSnapshot};
        // Issue 20: Windows lists the mouse as "LIFT"; both readers use the mouse's own name.
        let cards = |mice: &[&str], units: &[&str], wdbm_ids: (u16, u16)| {
            let mut input_peripherals = Vec::new();
            for (provider, (vid, pid)) in [("batteryhub-", (0x046d, 0xb031)), ("wdbm-", wdbm_ids)] {
                let mut readings: Vec<_> = (0..mice.len())
                    .map(|index| Reading {
                        key: format!("logi:unit:{index}"),
                        via: "USB / Bluetooth".into(),
                        vid,
                        pid,
                        percent: 50,
                        ..reading("Logitech LIFT VERTICAL ERGONOMIC MOUSE")
                    })
                    .collect();
                find_bluetooth_units(&mut readings, || {
                    let units = units.iter().map(|unit| unit.to_string()).collect();
                    [((0x046d, 0xb031), units)].into()
                });
                merge(&mut input_peripherals, readings, provider);
            }
            let snapshot = LiveSnapshot {
                bluetooth_checked_at: 1,
                inputs_checked_at: 1,
                bluetooth: mice
                    .iter()
                    .map(|unit| BluetoothReading {
                        id: format!("bt-{unit}"),
                        name: "LIFT".into(),
                        percent: Some(50),
                        kind: None,
                        container: Some(unit.to_string()),
                    })
                    .collect(),
                input_peripherals,
                ..Default::default()
            };
            let windows = snapshot.connected_bluetooth(1).map(|r| r.name.clone());
            let readers = snapshot
                .preferred_inputs(1)
                .map(|d| format!("{} ({:?})", d.name, d.connection()));
            windows.chain(readers).collect::<Vec<_>>()
        };
        // The second reader sent no IDs at first, which left it a card of its own.
        for wdbm_ids in [(0x046d, 0xb031), (0, 0)] {
            assert_eq!(
                cards(&["mouse"], &["mouse"], wdbm_ids),
                ["Logitech LIFT VERTICAL ERGONOMIC MOUSE (Bluetooth)"]
            );
            // Neither of two such mice may disappear, whichever one a reading belongs to.
            let two = cards(&["first", "second"], &["first", "second"], wdbm_ids);
            assert_eq!(two.iter().filter(|name| *name == "LIFT").count(), 2);
        }
    }

    #[test]
    fn only_a_reading_without_its_device_is_looked_up() {
        let mut readings = [
            Reading {
                vid: 0x046d,
                pid: 0xc548,
                ..reading("behind a receiver")
            },
            Reading {
                key: "bt:{01234567-89ab-cdef-0123-456789abcdef}".into(),
                via: "Bluetooth".into(),
                vid: 0x046d,
                pid: 0xb031,
                ..reading("already known")
            },
        ];
        find_bluetooth_units(&mut readings, || panic!("not needed"));
        assert!(readings.iter().all(|r| r.container.is_none()));
    }

    #[test]
    fn separate_devices_with_one_usb_id_all_stay_listed() {
        // Two receivers of the same model: a reading cannot be assigned, but both are shown.
        let mut first = reading("2.4G Wireless Receiver")
            .into_device("windows-")
            .unwrap();
        first.battery = None;
        first.container = Some("receiver-1".into());
        let mut second = first.clone();
        second.id = "second-receiver".into();
        second.container = Some("receiver-2".into());
        let mut inventory = vec![first, second];
        for provider in ["batteryhub-", "wdbm-"] {
            merge(
                &mut inventory,
                vec![reading("Fantech Helios Go XD5")],
                provider,
            );
        }
        assert_eq!(inventory.len(), 2);

        // Two models behind one receiver, each found by a different reader.
        let mut shared = reading("2.4G Wireless Receiver")
            .into_device("windows-")
            .unwrap();
        shared.battery = None;
        let mut inventory = vec![shared];
        merge(&mut inventory, vec![reading("Mouse A")], "batteryhub-");
        merge(&mut inventory, vec![reading("Mouse B")], "wdbm-");
        let names: Vec<_> = inventory
            .iter()
            .map(|device| device.name.as_str())
            .collect();
        assert_eq!(names, ["Mouse A", "Mouse B"]);
    }

    #[test]
    fn retains_distinct_devices_and_rejects_unavailable_readings() {
        let mut devices = Vec::new();
        merge(
            &mut devices,
            vec![
                reading("Mouse A"),
                reading("Mouse B"),
                Reading {
                    percent: -1,
                    ..reading("Unknown")
                },
                Reading {
                    connected: false,
                    ..reading("Off")
                },
            ],
            "cpp-",
        );
        assert_eq!(devices.len(), 2);
    }

    #[test]
    fn a_sleeping_receiver_keeps_its_transport_without_a_live_battery() {
        let asleep = Reading {
            asleep: true,
            ..reading("Example Mouse")
        };
        let device = asleep.into_device("vendor-").unwrap();
        assert_eq!(device.status, InputStatus::Asleep);
        assert_eq!(device.connection(), Connection::Dongle);
        assert!(device.battery.is_none());
    }

    #[test]
    fn headsetcontrol_fallback_uses_usb_identity_and_ignores_invalid_levels() {
        let response: HeadsetControlResponse = serde_json::from_str(
            r#"{
            "devices": [
                {"device":"Wireless headset","id_vendor":"0x1234","id_product":"0x5678",
                 "battery":{"status":"BATTERY_CHARGING","level":73}},
                {"device":"Sleeping headset","id_vendor":"0x1234","id_product":"0x5679",
                 "battery":{"status":"BATTERY_UNAVAILABLE","level":-1}}
            ]
        }"#,
        )
        .unwrap();
        let mut devices = vec![Reading {
            key: "vendor-a".into(),
            name: "Previous model name".into(),
            via: "Dongle".into(),
            kind: "headset".into(),
            percent: 60,
            connected: true,
            vid: 0x1234,
            pid: 0x5678,
            ..Reading::default()
        }
        .into_device("wdbm-")
        .unwrap()];
        let entries: Vec<_> = response
            .devices
            .into_iter()
            .filter_map(HeadsetControlDevice::into_reading)
            .collect();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].charging);
        merge(&mut devices, entries, "headsetcontrol-");
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].battery.unwrap().percent, 60);
    }

    #[test]
    fn accepts_recent_phone_link_data_without_exposing_the_phone_name() {
        let mut reading = Reading {
            name: "My private phone name".into(),
            key: "phonelink".into(),
            kind: "phone".into(),
            connected: true,
            charging: true,
            percent: 74,
            ..Reading::default()
        };
        assert_eq!(
            reading.cached_phone(),
            Some(CachedPhoneBattery {
                percent: 74,
                charging: true
            })
        );
        reading.asleep = true;
        assert!(reading.cached_phone().is_none());
        reading.asleep = false;
        reading.percent = 101;
        assert!(reading.cached_phone().is_none());
    }

    #[test]
    fn coarse_readings_do_not_invent_percentages() {
        let device = Reading {
            level: "Low".into(),
            ..reading("Controller")
        }
        .into_device("cpp-")
        .unwrap();
        assert_eq!(device.status, InputStatus::Low);
        assert_eq!(
            device.connection(),
            wireless_battery_monitor::battery::Connection::Dongle
        );
        assert!(device.battery.is_none());
    }

    #[test]
    fn ignores_unmatched_gamesir_battery_when_the_wired_g7_se_is_connected() {
        let mut devices = vec![InputPeripheral {
            container: None,
            earbuds: None,
            id: "hid-g7".into(),
            name: "GameSir-G7 SE Controller for Xbox".into(),
            kind: InputKind::Gamepad,
            status: InputStatus::WiredOnly,
            connection_override: None,
            usb_ids: Some((0x045e, 0x02ff)),
            battery: None,
        }];
        merge(
            &mut devices,
            vec![Reading {
                key: "xbox:1000:0".into(),
                name: "GameSir controller".into(),
                via: "Xbox Wireless / Bluetooth".into(),
                kind: "gamepad".into(),
                vid: 0x3537,
                pid: 0x1000,
                percent: 10,
                connected: true,
                ..Reading::default()
            }],
            "batteryhub-",
        );
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].connection(), Connection::Wired);
        assert!(devices[0].battery.is_none());
    }

    #[test]
    fn verified_receiver_keeps_its_transport_when_windows_reports_a_battery() {
        let mut devices = vec![InputPeripheral {
            container: None,
            earbuds: None,
            id: "hid-wireless".into(),
            name: "Wireless Xbox Controller".into(),
            kind: InputKind::Gamepad,
            status: InputStatus::Receiver,
            connection_override: None,
            usb_ids: Some((0x045e, 0x0001)),
            battery: None,
        }];
        merge(
            &mut devices,
            vec![Reading {
                key: "xbox:0001:0".into(),
                name: "Xbox Controller".into(),
                via: "Xbox Wireless / Bluetooth".into(),
                kind: "gamepad".into(),
                vid: 0x045e,
                pid: 1,
                percent: 64,
                connected: true,
                ..Reading::default()
            }],
            "batteryhub-",
        );
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].connection(), Connection::Dongle);
        assert_eq!(devices[0].battery.unwrap().percent, 64);
    }

    #[test]
    fn older_g435_is_read_rarely_and_never_while_sound_plays() {
        let start = Instant::now();
        let minutes = |count: u64| start + Duration::from_secs(count * 60);
        let level = |percent| Reading {
            key: "g435:0acb".into(),
            name: "Logitech G435".into(),
            kind: "headset".into(),
            percent,
            millivolts: 3798,
            connected: true,
            vid: OLDER_G435.0,
            pid: OLDER_G435.1,
            ..Reading::default()
        };
        let mut state = OlderG435::default();
        assert!(state.due(start));

        // Sound was playing: nothing was sent, so it may look again in a minute.
        state.record(Ok(Vec::new()), start);
        assert!(!state.due(start + Duration::from_secs(59)));
        assert!(state.due(minutes(1)));
        assert!(state.level(minutes(1)).is_none());

        state.record(Ok(vec![level(55)]), minutes(1));
        assert!(!state.due(minutes(15)));
        assert!(state.due(minutes(16)));

        // The level stays while sound plays or a read fails, but not for hours.
        state.record(Ok(Vec::new()), minutes(16));
        state.record(Ok(vec![level(-1)]), minutes(17));
        assert!(!state.due(minutes(31)));
        state.record(Err(std::io::Error::other("timed out")), minutes(32));
        assert!(!state.due(minutes(46)));
        assert_eq!(state.level(minutes(120)).unwrap().percent, 55);
        assert!(state.level(minutes(121)).is_none());

        state.record(
            Ok(vec![Reading {
                connected: false,
                ..level(-1)
            }]),
            minutes(47),
        );
        assert!(state.level(minutes(47)).is_none());
        assert!(!state.due(minutes(61)));
    }

    #[test]
    fn older_g435_level_joins_the_windows_headset() {
        let mut devices = vec![InputPeripheral {
            container: None,
            earbuds: None,
            id: "audio-g435".into(),
            name: "Headphones (G435 Wireless Gaming Headset)".into(),
            kind: InputKind::Headset,
            status: InputStatus::Usb,
            connection_override: None,
            usb_ids: Some(OLDER_G435),
            battery: None,
        }];
        merge(
            &mut devices,
            vec![Reading {
                key: "g435:0acb".into(),
                name: "Logitech G435".into(),
                kind: "headset".into(),
                via: "2.4 GHz receiver".into(),
                percent: 55,
                millivolts: 3798,
                connected: true,
                vid: OLDER_G435.0,
                pid: OLDER_G435.1,
                ..Reading::default()
            }],
            "batteryhub-",
        );
        assert_eq!(devices.len(), 1);
        let battery = devices[0].battery.unwrap();
        assert_eq!((battery.percent, battery.estimated), (55, true));
        assert_eq!(devices[0].connection(), Connection::Dongle);
    }
}
