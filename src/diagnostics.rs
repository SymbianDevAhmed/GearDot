//! Bounded local diagnostic event log. No telemetry or hardware identifiers.
use crate::{
    battery::{Connection, DeviceKind},
    preferences::{data_dir, InputCharge, LiveSnapshot, Settings},
};
use std::{
    fs, io,
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Clone, Copy)]
pub enum Log {
    Monitor,
    Ui,
}

impl Log {
    fn filename(self) -> &'static str {
        match self {
            Self::Monitor => "monitor.log",
            Self::Ui => "ui.log",
        }
    }
    pub fn event(self, category: &str, message: &str) -> io::Result<()> {
        let dir = data_dir()?;
        fs::create_dir_all(&dir)?;
        append(&dir, self.filename(), category, message)
    }
}

fn single_line(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(300)
        .collect()
}

pub fn report(snapshot: &LiveSnapshot, now: u64) -> String {
    use std::fmt::Write as _;
    let mut report = format!(
        "GearDot {} · Device diagnostics\n",
        env!("CARGO_PKG_VERSION")
    );
    let running = !snapshot.monitor_session.is_empty();
    let _ = writeln!(
        report,
        "Monitor: {}",
        if running { "running" } else { "unavailable" }
    );
    for (source, timestamp, limit) in [
        ("Bluetooth", snapshot.bluetooth_checked_at, 45),
        ("USB / Audio / XInput", snapshot.inputs_checked_at, 60),
    ] {
        let age = now.saturating_sub(timestamp);
        let status = if timestamp == 0 {
            "waiting for first scan".into()
        } else if age > limit {
            format!("last scan {age}s ago (stale)")
        } else {
            format!("last scan {age}s ago")
        };
        let _ = writeln!(report, "{source}: {status}");
    }
    for (source, error) in [
        ("Bluetooth", &snapshot.bluetooth_error),
        ("USB HID", &snapshot.inputs_hid_error),
        ("Windows Audio", &snapshot.audio_error),
    ] {
        if let Some(error) = error {
            let reason = if error.to_ascii_lowercase().contains("timed out") {
                "scan timed out"
            } else {
                "scan failed"
            };
            let _ = writeln!(report, "{source}: {reason}");
        }
    }

    if write_device_rows(&mut report, snapshot, now, None) == 0 {
        report.push_str("No connected devices detected.\n");
    }
    if let Some(phone) = snapshot.cached_phone.filter(|_| {
        snapshot.inputs_checked_at != 0 && now.saturating_sub(snapshot.inputs_checked_at) <= 90
    }) {
        let charge = if phone.charging {
            " · charging when cached"
        } else {
            ""
        };
        let _ = writeln!(
            report,
            "Phone Link cache: {}%{charge} · connection unconfirmed",
            phone.percent
        );
    }
    report
}

/// Copyable report for one selected card, using the same scrubbed fields as the full report.
pub fn report_for_device(
    snapshot: &LiveSnapshot,
    now: u64,
    settings: &Settings,
    id: &str,
) -> Option<String> {
    let mut report = format!(
        "GearDot {} · Device diagnostics\n",
        env!("CARGO_PKG_VERSION")
    );
    (write_device_rows(&mut report, snapshot, now, Some((id, settings))) == 1).then_some(report)
}

fn write_device_rows(
    report: &mut String,
    snapshot: &LiveSnapshot,
    now: u64,
    selection: Option<(&str, &Settings)>,
) -> usize {
    use std::fmt::Write as _;
    let mut count = 0;
    let mut add = |id: &str,
                   name: &str,
                   connection: Connection,
                   battery: &str,
                   usb_ids: Option<(u16, u16)>| {
        if selection.is_some_and(|(wanted, _)| wanted != id) {
            return;
        }
        count += 1;
        let _ = write!(
            report,
            "- {} | {} | {battery}",
            report_name(name),
            connection.label()
        );
        if let Some((vid, pid)) = usb_ids {
            let _ = write!(report, " | USB {vid:04X}:{pid:04X}");
        }
        report.push('\n');
    };
    for kind in DeviceKind::ALL {
        let reading = snapshot.reading(kind, now);
        if let Some(level) = reading.level.filter(|_| reading.online()) {
            let battery = if reading.estimated {
                format!("~{level}% estimated")
            } else {
                format!("{level}% device-reported")
            };
            let usb_ids = reading.usb_ids.or_else(|| {
                (kind == DeviceKind::Headset && reading.connection == Connection::Dongle)
                    .then_some((0x046d, 0x0adf))
            });
            add(
                kind.profile_id(),
                kind.name(),
                reading.connection,
                &battery,
                usb_ids,
            );
        }
    }
    for reading in snapshot.connected_bluetooth(now) {
        let battery = reading.percent.map_or_else(
            || "Battery unavailable".into(),
            |level| format!("{level}% Windows-reported"),
        );
        add(
            &reading.profile_id(),
            &reading.name,
            Connection::Bluetooth,
            &battery,
            None,
        );
    }
    for input in snapshot.preferred_inputs(now) {
        let mut battery = if let Some(reading) = input.battery {
            let source = if reading.estimated {
                "estimated from device level"
            } else {
                "device-reported"
            };
            let prefix = if reading.estimated { "~" } else { "" };
            let status = match reading.charge {
                InputCharge::Charging => "charging",
                InputCharge::Discharging => "not charging",
                InputCharge::Full => "full",
                InputCharge::Unknown => "charging status unavailable",
            };
            let freshness = if reading.stale {
                format!("last read {}s ago", now.saturating_sub(reading.checked_at))
            } else {
                status.to_owned()
            };
            format!("{prefix}{}% {source} · {freshness}", reading.percent)
        } else if input.status == crate::preferences::InputStatus::WiredOnly {
            "No battery".into()
        } else {
            input.status.level_label().map_or_else(
                || "Battery unavailable".into(),
                |level| format!("{level} (no percentage)"),
            )
        };
        if input.status == crate::preferences::InputStatus::Asleep {
            battery = if input.battery.is_some() {
                format!("Asleep · {battery}")
            } else {
                "Asleep · Battery unavailable".into()
            };
        }
        if let Some(parts) = input.earbuds {
            battery.push_str(" · ");
            battery.push_str(&parts.summary());
        }
        let id = selection.map_or_else(
            || input.profile_id(),
            |(_, settings)| snapshot.input_profile_id(input, now, settings),
        );
        add(
            &id,
            &input.name,
            input.connection(),
            &battery,
            input.usb_ids,
        );
    }
    count
}

fn report_name(name: &str) -> String {
    let name = single_line(name);
    let mut words = Vec::new();
    for word in name.split_whitespace() {
        let word_without_punctuation = word.trim_matches(|c: char| {
            matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '"' | ',' | ';')
        });
        let lower = word_without_punctuation.to_ascii_lowercase();
        if lower
            .split([':', '='])
            .next()
            .is_some_and(|label| matches!(label, "serial" | "s/n" | "sn" | "mac" | "address"))
        {
            words.push("[redacted]");
            break;
        }
        let hex_count = lower.bytes().filter(u8::is_ascii_hexdigit).count();
        if lower.contains(['#', '\\'])
            || (hex_count >= 12
                && lower
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() || matches!(byte, b':' | b'-' | b'.')))
        {
            words.push("[redacted]");
        } else {
            words.push(word);
        }
    }
    words.join(" ")
}

fn append(dir: &Path, name: &str, category: &str, message: &str) -> io::Result<()> {
    let path = dir.join(name);
    if fs::metadata(&path).is_ok_and(|file| file.len() >= MAX_BYTES) {
        let previous = dir.join(format!("{name}.previous"));
        fs::rename(&path, previous)?;
    }
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(
        file,
        "{time} [{}] {}",
        single_line(category),
        single_line(message)
    )
}

/// Address of a new GitHub device report with the model, connection, version and this
/// device's diagnostic report already filled in, so verifying a device takes one click.
pub fn device_report_url(
    name: &str,
    connection: crate::battery::Connection,
    report: &str,
) -> String {
    use crate::battery::Connection;
    let connection = match connection {
        Connection::Dongle => Some("2.4 GHz receiver (dongle)"),
        Connection::Usb | Connection::Wired => Some("USB cable"),
        Connection::Bluetooth => Some("Bluetooth"),
        Connection::Wireless | Connection::Unknown => None,
    };
    let mut url = String::from(
        "https://github.com/SymbianDevAhmed/GearDot/issues/new?template=device-report.yml",
    );
    let fields = [
        ("title", Some(format!("Device: {name}"))),
        ("model", Some(name.to_owned())),
        ("connection", connection.map(str::to_owned)),
        ("shown-name", Some(name.to_owned())),
        ("version", Some(env!("CARGO_PKG_VERSION").to_owned())),
        // Browsers and GitHub accept long addresses, but keep the report to a safe size.
        ("diagnostics", Some(report.chars().take(4000).collect())),
    ];
    for (field, value) in fields {
        if let Some(value) = value {
            url.push('&');
            url.push_str(field);
            url.push('=');
            url.push_str(&percent_encode(&value));
        }
    }
    url
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_report_link_fills_the_form() {
        let url = device_report_url(
            "VXE MAD R",
            crate::battery::Connection::Dongle,
            "- VXE MAD R | Dongle | 95%",
        );
        assert!(url.starts_with(
            "https://github.com/SymbianDevAhmed/GearDot/issues/new?template=device-report.yml&"
        ));
        assert!(url.contains("&model=VXE%20MAD%20R"));
        assert!(url.contains("&connection=2.4%20GHz%20receiver%20%28dongle%29"));
        assert!(url.contains("&diagnostics=-%20VXE%20MAD%20R%20%7C%20Dongle%20%7C%2095%25"));
        assert!(url.contains(&format!("&version={}", env!("CARGO_PKG_VERSION"))));
        let unknown = device_report_url("X", crate::battery::Connection::Unknown, "");
        assert!(!unknown.contains("&connection="));
        assert_eq!(percent_encode("é&"), "%C3%A9%26");
    }

    #[test]
    fn log_lines_cannot_inject_new_records() {
        assert_eq!(single_line("hello\nworld\t!"), "hello world !");
        assert_eq!(single_line(&"a".repeat(500)).len(), 300);
    }

    #[test]
    fn report_shares_model_ids_without_sharing_device_instance_ids() {
        use crate::preferences::{InputBattery, InputKind, InputPeripheral, InputStatus};
        let snapshot = LiveSnapshot {
            inputs_checked_at: 100,
            input_peripherals: vec![InputPeripheral {
                container: None,
                earbuds: None,
                id: "private-device-instance".into(),
                name: "DualSense".into(),
                kind: InputKind::Gamepad,
                status: InputStatus::Usb,
                connection_override: None,
                usb_ids: Some((0x054c, 0x0ce6)),
                battery: Some(InputBattery {
                    percent: 35,
                    charge: InputCharge::Charging,
                    estimated: true,
                    checked_at: 95,
                    stale: true,
                }),
            }],
            ..Default::default()
        };
        let text = report(&snapshot, 105);
        assert!(text.contains("USB 054C:0CE6"));
        assert!(text.contains("~35% estimated from device level · last read 10s ago"));
        assert!(!text.contains("private-device-instance"));
    }

    #[test]
    fn device_report_selects_by_identity_and_excludes_private_fields() {
        use crate::preferences::BluetoothReading;
        let mut settings = Settings::default();
        settings.set_display_name("first", "Private alias");
        let snapshot = LiveSnapshot {
            bluetooth_checked_at: 100,
            bluetooth: vec![
                BluetoothReading {
                    container: None,
                    id: "first".into(),
                    name: "Example headphones 01:23:45:67:89:AB".into(),
                    percent: Some(27),
                    kind: None,
                },
                BluetoothReading {
                    container: None,
                    id: "second".into(),
                    name: "Example headphones".into(),
                    percent: Some(75),
                    kind: None,
                },
            ],
            ..Default::default()
        };
        let text = report_for_device(&snapshot, 100, &settings, "first").unwrap();
        assert!(text.contains("Bluetooth | 27% Windows-reported"));
        for excluded in ["75%", "Private alias", "01:23", "first"] {
            assert!(!text.contains(excluded));
        }
        assert!(report_for_device(&snapshot, 100, &settings, "missing").is_none());
    }

    #[test]
    fn report_preserves_current_readings_without_addresses_or_raw_errors() {
        use crate::preferences::BluetoothReading;
        let snapshot = LiveSnapshot {
            monitor_session: "private-session".into(),
            bluetooth_checked_at: 100,
            bluetooth: vec![BluetoothReading {
                container: None,
                id: "private-device".into(),
                name: "Headphones 01:23:45:67:89:AB SN: ABC-UNIQUE".into(),
                percent: Some(17),
                kind: None,
            }],
            inputs_hid_error: Some(r"Failed to open C:\Users\private".into()),
            ..Default::default()
        };
        let report_text = report(&snapshot, 120);
        assert!(report_text.contains("17% Windows-reported"));
        assert!(report_text.contains("USB HID: scan failed"));
        for sensitive in ["01:23", "ABC-UNIQUE", "private", "Users"] {
            assert!(!report_text.contains(sensitive));
        }
        assert!(report(&snapshot, 146).contains("No connected devices detected"));
    }
}
