//! Asks GitHub for the latest release, and downloads and starts its installer, with the
//! `curl.exe` that ships with Windows 10 and 11.
use std::{
    fs, io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

use wireless_battery_monitor::{
    preferences::data_dir,
    update::{is_newer, latest_from_json, setup_from_json, Setup, UpdateState, LATEST_RELEASE_API},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Runs curl with the options every request needs and returns what it printed.
fn curl(args: &[&str]) -> io::Result<Vec<u8>> {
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
            "--proto",
            "=https",
            "--user-agent",
            concat!("GearDot/", env!("CARGO_PKG_VERSION")),
        ])
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "GitHub request failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output.stdout)
}

fn latest_release() -> io::Result<String> {
    let json = curl(&[
        "--max-time",
        "15",
        "--header",
        "Accept: application/vnd.github+json",
        LATEST_RELEASE_API,
    ])?;
    Ok(String::from_utf8_lossy(&json).into_owned())
}

/// Checks now and records the result in the data folder.
pub fn check_and_record(now: u64) -> io::Result<UpdateState> {
    let latest = latest_from_json(&latest_release()?);
    let mut state = UpdateState::load();
    state.checked_at = now;
    if latest.is_some() {
        state.latest = latest;
    }
    state.save()?;
    Ok(state)
}

/// Downloads the installer of the latest release, checks it and starts it. The installer waits
/// until GearDot has closed, and opens it again when it is done (`setup-wrapper.nsi`).
pub fn install_latest() -> io::Result<()> {
    let setup = setup_from_json(&latest_release()?)
        .filter(|setup| is_newer(&setup.version, env!("CARGO_PKG_VERSION")))
        .ok_or_else(|| io::Error::other("the latest release has no installer to check"))?;
    let folder = download_folder()?;
    fs::create_dir_all(&folder)?;
    let file = folder.join("GearDot-Setup-x64.exe");
    let result = download(&setup, &file).and_then(|()| {
        note_installing(Some(setup.version))?;
        Command::new(&file).arg("/UPDATE").spawn().map(drop)
    });
    if result.is_err() {
        let _ = note_installing(None);
        remove_download();
    }
    result
}

/// Remembers the version being installed, so the next start can tell what became of it.
fn note_installing(version: Option<String>) -> io::Result<()> {
    let mut state = UpdateState::load();
    state.installing = version;
    state.save()
}

fn download(setup: &Setup, file: &Path) -> io::Result<()> {
    curl(&[
        "--max-time",
        "600",
        "--max-filesize",
        &setup.size.to_string(),
        "--output",
        &file.to_string_lossy(),
        &setup.url,
    ])?;
    let bytes = fs::read(file)?;
    if bytes.len() as u64 != setup.size || crate::runtime::sha256(&bytes)? != setup.sha256 {
        return Err(io::Error::other(
            "the downloaded installer is not the file GitHub describes",
        ));
    }
    Ok(())
}

fn download_folder() -> io::Result<PathBuf> {
    Ok(data_dir()?.join("update"))
}

/// Removes a downloaded installer. Returns false while Windows still has it open.
pub fn remove_download() -> bool {
    download_folder().is_ok_and(|folder| !folder.exists() || fs::remove_dir_all(folder).is_ok())
}

/// Removes the download after a start. The installer opens GearDot just before it closes, so
/// its own file can be busy for a moment.
pub fn remove_download_after_start() {
    if !remove_download() {
        std::thread::spawn(|| {
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_secs(1));
                if remove_download() {
                    return;
                }
            }
        });
    }
}
