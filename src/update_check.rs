//! Asks GitHub for the latest release with the `curl.exe` that ships with Windows 10 and 11.
use std::{io, os::windows::process::CommandExt, path::PathBuf, process::Command};

use wireless_battery_monitor::update::{latest_from_json, UpdateState, LATEST_RELEASE_API};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The latest published version, for example `1.0.1`.
pub fn fetch_latest() -> io::Result<Option<String>> {
    // Use the system copy by full path, never one found through PATH.
    let system = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let output = Command::new(system.join("System32").join("curl.exe"))
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-time",
            "15",
            "--header",
            "Accept: application/vnd.github+json",
            "--user-agent",
            concat!("GearDot/", env!("CARGO_PKG_VERSION")),
            LATEST_RELEASE_API,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "update check failed ({})",
            output.status
        )));
    }
    Ok(latest_from_json(&String::from_utf8_lossy(&output.stdout)))
}

/// Checks now and records the result in the data folder.
pub fn check_and_record(now: u64) -> io::Result<UpdateState> {
    let latest = fetch_latest()?;
    let mut state = UpdateState::load();
    state.checked_at = now;
    if latest.is_some() {
        state.latest = latest;
    }
    state.save()?;
    Ok(state)
}
