//! On-demand actions for a uniquely identified, connected Bluetooth audio device.
use serde::{Deserialize, Serialize};
use std::{io, time::Duration};
use wireless_battery_monitor::preferences::{local_id, unix_now, LiveSnapshot, Settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Disconnect,
    ReadNoise,
    Off,
    Transparency,
    NoiseCancelling,
    Adaptive,
}

/// Noise modes in the order they are shown, with the names the maker's phone app gives them.
pub type NoiseModes = &'static [(Action, &'static str)];

const HUAWEI_MODES: NoiseModes = &[
    (Action::Off, "Off"),
    (Action::Transparency, "Awareness"),
    (Action::NoiseCancelling, "Noise canceling"),
];
const SAMSUNG_MODES: NoiseModes = &[
    (Action::Off, "Off"),
    (Action::Transparency, "Ambient sound"),
    (Action::NoiseCancelling, "Noise canceling"),
];
const SAMSUNG_ADAPTIVE_MODES: NoiseModes = &[
    (Action::Off, "Off"),
    (Action::Transparency, "Ambient sound"),
    (Action::Adaptive, "Adaptive"),
    (Action::NoiseCancelling, "Noise canceling"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NoiseControl {
    Available(NoiseModes),
    NoModes,
    Unavailable,
}

impl NoiseControl {
    pub fn for_model(name: &str) -> Self {
        if crate::huawei_earbuds::windows::supports_noise(name) {
            return Self::Available(HUAWEI_MODES);
        }
        match crate::galaxy_buds::has_adaptive_mode(name) {
            Some(true) => return Self::Available(SAMSUNG_ADAPTIVE_MODES),
            Some(false) => return Self::Available(SAMSUNG_MODES),
            None => {}
        }
        match wireless_battery_monitor::preferences::normalized_device_name(name).as_str() {
            "huaweifreearc" | "freearc" | "huaweifreeclip" | "freeclip" | "soundcorek20i"
            | "k20i" => Self::NoModes,
            _ => Self::Unavailable,
        }
    }

    /// The modes to offer; none for earbuds without noise control.
    pub fn modes(self) -> NoiseModes {
        match self {
            Self::Available(modes) => modes,
            Self::NoModes | Self::Unavailable => &[],
        }
    }
}

pub fn request(id: &str, action: Action) -> io::Result<Option<Action>> {
    // The earbuds take one connection at a time, so a click waits for a running background read.
    static CONNECTION: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _connection = CONNECTION
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let action = serde_json::to_string(&action).map_err(io::Error::other)?;
    // Galaxy Buds that do not answer take the longest: 8 seconds for a turn, then about 17.
    crate::bluetooth::run_probe::<Result<_, String>>(
        &std::env::current_exe()?,
        &["--earbud-action", id, &action],
        Duration::from_secs(30),
        4096,
        None,
    )?
    .map_err(io::Error::other)
}

/// Runs in a process of its own, which prints the new mode or the reason for the failure.
pub fn respond(id: &str, action: &str) -> io::Result<()> {
    let result = perform(id, action).map_err(|error| error.to_string());
    serde_json::to_writer(io::stdout().lock(), &result)?;
    Ok(())
}

fn perform(id: &str, action: &str) -> Result<Option<Action>, Box<dyn std::error::Error>> {
    let action: Action = serde_json::from_str(action)?;
    let snapshot = LiveSnapshot::load();
    let settings = Settings::load();
    let now = unix_now();
    let mut candidates = crate::bluetooth::classic_battery_candidates(|_| true)?
        .into_iter()
        .filter(|(address, device)| {
            let native_id = local_id("bt-", &address.to_le_bytes());
            let candidate = snapshot.bluetooth.iter().find(|r| r.id == native_id);
            let Some(candidate) = candidate else {
                return false;
            };
            settings.linked_profile(&native_id) == id
                || settings
                    .linked_profile(&snapshot.bluetooth_profile_id(candidate, now, &settings))
                    == id
                || device.container.as_deref().is_some_and(|key| key == id)
        });
    let (address, device) = candidates
        .next()
        .filter(|_| candidates.next().is_none())
        .ok_or_else(|| {
            io::Error::other("Windows could not uniquely identify a connected Bluetooth device")
        })?;
    if action == Action::Disconnect {
        crate::bluetooth::disconnect_classic(address)?;
        return Ok(None);
    }
    let mode = if crate::huawei_earbuds::windows::supports_noise(&device.name) {
        crate::huawei_earbuds::windows::noise_mode(address, &device.name, action)
            .ok_or("The earbuds did not confirm their noise mode")?
    } else if crate::galaxy_buds::has_adaptive_mode(&device.name).is_some() {
        crate::galaxy_buds::windows::noise_mode(address, action)?
    } else {
        return Err("Noise control is unavailable for this model".into());
    };
    Ok(Some(mode))
}
