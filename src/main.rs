#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod background;
#[cfg(windows)]
mod bluetooth;
#[cfg(windows)]
mod bt_serial;
#[cfg(windows)]
mod details;
#[cfg(any(windows, test))]
mod driver_bridge;
#[cfg(windows)]
mod earbud_actions;
#[cfg(windows)]
mod edge_hover;
#[cfg(windows)]
mod hid_discovery;
#[cfg(any(windows, test))]
mod huawei_earbuds;
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod runtime;
#[cfg(any(windows, test))]
mod soundcore_earbuds;
#[cfg(windows)]
mod taskbar;
#[cfg(any(windows, test))]
mod taskbar_anchor;
#[cfg(windows)]
mod update_check;
#[cfg(any(windows, test))]
mod window_motion;

#[cfg(windows)]
fn main() {
    use wireless_battery_monitor::{crash_restart::Restarts, diagnostics::Log};

    if std::env::args().any(|arg| arg == "--clear-installed-startup") {
        if matches!(runtime::startup_enabled(), Ok(true)) {
            let _ = runtime::set_startup(false);
        }
        return;
    }

    let mut args = std::env::args().skip_while(|arg| arg != "--earbud-action");
    if args.next().is_some() {
        let result = args
            .next()
            .zip(args.next())
            .is_some_and(|(id, action)| earbud_actions::respond(&id, &action).is_ok());
        if !result {
            std::process::exit(1);
        }
        return;
    }

    if let Some(probe) = std::env::args().find(|arg| {
        matches!(
            arg.as_str(),
            "--batteryhub-g435-probe"
                | "--older-g435-probe"
                | "--batteryhub-probe"
                | "--moto-buds-probe"
                | "--baseus-probe"
                | "--huawei-earbuds-probe"
                | "--soundcore-earbuds-probe"
        )
    }) {
        if driver_bridge::write_batteryhub_response(&probe).is_err() {
            std::process::exit(1);
        }
        return;
    }
    if let Some(id) = std::env::args()
        .find_map(|arg| arg.strip_prefix("--listen-hid-battery=").map(str::to_owned))
    {
        if hid_discovery::write_candidates(&id).is_err() {
            std::process::exit(1);
        }
        return;
    }
    if let Some(rules) = std::env::args().find_map(|arg| {
        arg.strip_prefix("--read-hid-calibration=")
            .map(str::to_owned)
    }) {
        if hid_discovery::write_levels(&rules).is_err() {
            std::process::exit(1);
        }
        return;
    }
    let probe = std::env::args().any(|arg| arg == "--bluetooth-probe");
    std::panic::set_hook(Box::new(move |panic| {
        let _ = Log::Monitor.event(
            if probe { "bluetooth-panic" } else { "panic" },
            &panic.to_string(),
        );
    }));
    if probe {
        if let Err(error) = bluetooth::write_probe_response() {
            let _ = Log::Monitor.event("bluetooth-probe", &error.to_string());
            std::process::exit(1);
        }
        return;
    }
    let background = std::env::args().any(|arg| arg == "--background");
    let settings = std::env::args().any(|arg| arg == "--settings");
    let demo = std::env::args().any(|arg| arg == "--demo");
    let window = demo || settings || std::env::args().any(|arg| arg == "--details");
    let restarts = Restarts::from_args(std::env::args());
    let result: Result<(), Box<dyn std::error::Error>> = (|| {
        let guard = if restarts.is_some() && !window {
            runtime::InstanceGuard::acquire_after_crash()?
        } else {
            runtime::InstanceGuard::acquire(window)?
        };
        let Some(_guard) = guard else {
            if !background && !demo {
                let page = if settings {
                    runtime::DetailsPage::Settings
                } else {
                    runtime::DetailsPage::Devices
                };
                if !runtime::focus_details(page) {
                    if window {
                        // Allow an existing details process to finish creating its window.
                        for _ in 0..12 {
                            std::thread::sleep(std::time::Duration::from_millis(50));
                            if runtime::focus_details(page) {
                                break;
                            }
                        }
                    } else {
                        std::process::Command::new(std::env::current_exe()?)
                            .arg("--details")
                            .spawn()?;
                    }
                }
            }
            return Ok(());
        };
        if window {
            if !demo && !runtime::monitor_running() {
                std::process::Command::new(std::env::current_exe()?)
                    .arg("--background")
                    .spawn()?;
            }
            details::show(settings, demo)
        } else {
            std::panic::catch_unwind(|| app::TrayApp::run(!background, restarts)).unwrap_or_else(
                |_| {
                    // The panic hook has logged the cause.
                    runtime::restart_after_crash();
                    std::process::exit(101);
                },
            )
        }
    })();
    if let Err(error) = result {
        let _ = Log::Monitor.event("runtime-error", &error.to_string());
        if window && !demo {
            explain_window_error(&error.to_string());
        }
        eprintln!("{error}");
        // Release builds have no console; preserve a readable local startup log.
        if let Ok(dir) = wireless_battery_monitor::preferences::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join("startup-error.txt"), error.to_string());
        }
    }
}

#[cfg(not(windows))]
fn main() {
    println!("The tray application runs on Windows. Run cargo test to test the protocol.");
}

#[cfg(windows)]
use wireless_battery_monitor::history;

/// Without this, a window that cannot start (for example on a PC without OpenGL 2.0, as in
/// Remote Desktop or some virtual machines) would simply never appear.
#[cfg(windows)]
fn explain_window_error(error: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};
    let cause = if error.to_ascii_lowercase().contains("opengl") {
        "This PC's graphics driver does not support OpenGL 2.0, which the window needs. \
         Updating the graphics driver usually fixes this. Remote Desktop and some virtual \
         machines cannot show the window."
    } else {
        "The details are in startup-error.txt in the GearDot data folder."
    };
    let text = format!(
        "GearDot could not open its window.\n\n{cause}\n\nBattery levels on the taskbar keep working."
    );
    let wide = |value: &str| value.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(&text).as_ptr(),
            wide("GearDot").as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
}
