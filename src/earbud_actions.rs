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
}

/// The noise modes, named and ordered as in the Huawei phone app.
pub const NOISE_MODES: [(Action, &str); 3] = [
    (Action::Off, "Off"),
    (Action::Transparency, "Awareness"),
    (Action::NoiseCancelling, "Noise canceling"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NoiseControl {
    Available,
    NoModes,
    Unavailable,
}

impl NoiseControl {
    pub fn for_model(name: &str) -> Self {
        if crate::huawei_earbuds::windows::supports_noise(name) {
            return Self::Available;
        }
        match wireless_battery_monitor::preferences::normalized_device_name(name).as_str() {
            "huaweifreearc" | "freearc" | "huaweifreeclip" | "freeclip" | "soundcorek20i"
            | "k20i" => Self::NoModes,
            _ => Self::Unavailable,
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
    crate::bluetooth::run_probe(
        &std::env::current_exe()?,
        &["--earbud-action", id, &action],
        Duration::from_secs(10),
        1024,
        None,
    )
}

pub fn respond(id: &str, action: &str) -> Result<(), Box<dyn std::error::Error>> {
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
    let result = if action == Action::Disconnect {
        crate::bluetooth::disconnect_classic(address)?;
        None
    } else if NoiseControl::for_model(&device.name) == NoiseControl::Available {
        Some(
            crate::huawei_earbuds::windows::noise_mode(address, &device.name, action)
                .ok_or_else(|| io::Error::other("The earbuds did not confirm their noise mode"))?,
        )
    } else {
        return Err(io::Error::other("Noise control is unavailable for this model").into());
    };
    serde_json::to_writer(io::stdout().lock(), &result)?;
    Ok(())
}
