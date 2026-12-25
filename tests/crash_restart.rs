//! Crashes the real monitor from outside, as a faulty driver would, and checks that it comes back.
#![cfg(windows)]

use std::{
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{CreateRemoteThread, OpenProcess, PROCESS_ALL_ACCESS},
    UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId},
};

const EXE: &str = "GearDot-crash-test.exe";

struct Folder(PathBuf);

impl Folder {
    fn log(&self) -> String {
        std::fs::read_to_string(self.0.join("data/monitor.log")).unwrap_or_default()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = Command::new("taskkill").args(["/F", "/IM", EXE]).output();
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn wait_for<T>(what: &str, folder: &Folder, mut found: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        if let Some(value) = found() {
            return value;
        }
        assert!(
            Instant::now() < deadline,
            "No {what}. Log:\n{}",
            folder.log()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The process behind the monitor's notification window, which it creates once it is running.
fn monitor(crashed: &[u32]) -> Option<u32> {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
    let (class, title) = (wide("STATIC"), wide("GearDot"));
    let mut window = null_mut();
    loop {
        let mut process = 0;
        unsafe {
            window = FindWindowExW(null_mut(), window, class.as_ptr(), title.as_ptr());
            if window.is_null() {
                return None;
            }
            GetWindowThreadProcessId(window, &mut process);
        }
        if process != 0 && !crashed.contains(&process) {
            return Some(process);
        }
    }
}

/// Starts a thread at address zero in the process, which is an access violation there.
fn crash(process: u32) {
    unsafe {
        let handle = OpenProcess(PROCESS_ALL_ACCESS, 0, process);
        assert!(!handle.is_null());
        let thread = CreateRemoteThread(handle, null(), 0, None, null(), 0, null_mut());
        assert!(!thread.is_null());
        CloseHandle(thread);
        CloseHandle(handle);
    }
}

#[test]
fn a_crashed_monitor_restarts_three_times() {
    // It shows tray icons and would meet a GearDot that is in use on a developer's PC.
    if std::env::var_os("CI").is_none() {
        return;
    }
    let folder = Folder(std::env::temp_dir().join(format!("geardot-crash-{}", std::process::id())));
    std::fs::create_dir_all(&folder.0).unwrap();
    let exe = folder.0.join(EXE);
    std::fs::copy(
        Path::new(env!("CARGO_BIN_EXE_wireless-battery-monitor")),
        &exe,
    )
    .unwrap();
    std::fs::write(folder.0.join("portable.flag"), "").unwrap();
    let mut first = Command::new(&exe).arg("--background").spawn().unwrap();

    let mut crashed = Vec::new();
    for _ in 0..4 {
        let process = wait_for("running monitor", &folder, || monitor(&crashed));
        crash(process);
        crashed.push(process);
    }
    assert_eq!(crashed[0], first.id());
    wait_for("end of the restarts", &folder, || {
        folder.log().contains("Not restarting").then_some(())
    });
    let _ = first.wait();
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(monitor(&crashed), None);

    let log = folder.log();
    for (text, count) in [
        ("[crash] code C0000005", 4),
        ("Started v", 4),
        ("Restarting after a crash (1)", 1),
        ("Restarting after a crash (2)", 1),
        ("Restarting after a crash (3)", 1),
    ] {
        assert_eq!(log.matches(text).count(), count, "{text} in:\n{log}");
    }
}
