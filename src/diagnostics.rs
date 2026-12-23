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

/// Windows documents that some long addresses are cut at 2,083 characters.
const MAX_REPORT_URL: usize = 2000;

/// The maintainer's report form, for people without a GitHub account. Each field is the form's
/// own question number, taken from its pre-filled link.
#[derive(Clone, Copy)]
pub struct ReportForm {
    /// Ends in `/viewform`.
    pub url: &'static str,
    pub device: &'static str,
    pub problem: &'static str,
    pub connection: &'static str,
    pub version: &'static str,
    pub report: &'static str,
}

/// Reports go to a GitHub issue until a form is set here.
pub const REPORT_FORM: Option<ReportForm> = None;

/// Must match the answer in the report form and in `.github/ISSUE_TEMPLATE/device-report.yml`.
const NOT_SHOWN: &str = "Device not shown";

/// Address of a filled-in report about one device card. Nothing is sent until the person submits
/// the page that opens. The name comes from the scrubbed report, never from a private alias.
pub fn device_report_url(connection: Connection, report: &str) -> String {
    let name = report
        .lines()
        .find_map(|line| line.strip_prefix("- ")?.split(" | ").next())
        .unwrap_or_default();
    let connection = match connection {
        Connection::Dongle => Some("2.4 GHz receiver (dongle)"),
        Connection::Usb | Connection::Wired => Some("USB cable"),
        Connection::Bluetooth => Some("Bluetooth"),
        Connection::Wireless | Connection::Unknown => None,
    };
    report_url(REPORT_FORM, Some(name), None, connection, report)
}

/// Address of a report about a device GearDot does not show. The person names the device.
pub fn unlisted_report_url(report: &str) -> String {
    report_url(REPORT_FORM, None, Some(NOT_SHOWN), None, report)
}

fn report_url(
    form: Option<ReportForm>,
    device: Option<&str>,
    problem: Option<&str>,
    connection: Option<&str>,
    report: &str,
) -> String {
    let version = Some(env!("CARGO_PKG_VERSION"));
    let title = device.map(|name| format!("Device: {name}"));
    let (mut url, fields, report_field) = match form {
        Some(form) => (
            format!("{}?usp=pp_url", form.url),
            vec![
                (form.device, device),
                (form.problem, problem),
                (form.connection, connection),
                (form.version, version),
            ],
            form.report,
        ),
        None => (
            "https://github.com/SymbianDevAhmed/GearDot/issues/new?template=device-report.yml"
                .to_owned(),
            vec![
                ("title", title.as_deref()),
                ("model", device),
                ("result", problem),
                ("connection", connection),
                ("shown-name", device),
                ("version", version),
            ],
            "diagnostics",
        ),
    };
    for (field, value) in fields {
        if let Some(value) = value {
            url.push_str(&format!("&{field}={}", percent_encode(value)));
        }
    }
    url.push_str(&format!("&{report_field}="));
    let room = MAX_REPORT_URL.saturating_sub(url.len());
    let encoded = percent_encode(report);
    if encoded.len() <= room {
        url.push_str(&encoded);
        return url;
    }
    // Drop whole lines from the end, so no device is cut in half.
    let note = percent_encode("[shortened]");
    let room = room.saturating_sub(note.len());
    let mut used = 0;
    for line in report.split_inclusive('\n') {
        let line = percent_encode(line);
        used += line.len();
        if used > room {
            break;
        }
        url.push_str(&line);
    }
    url.push_str(&note);
    url
}

/// One connected USB device, as listed in a report about a device GearDot does not show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsbDevice {
    pub ids: (u16, u16),
    pub name: Option<String>,
    /// HID usage page and usage of every interface, which decide how a device can be read.
    pub usages: Vec<(u16, u16)>,
}

/// Lists connected USB devices by model name and ID, those GearDot does not show first.
pub fn unlisted_report(snapshot: &LiveSnapshot, now: u64, devices: &[UsbDevice]) -> String {
    use std::fmt::Write as _;
    let shown = |device: &UsbDevice| {
        DeviceKind::ALL.iter().any(|kind| {
            let reading = snapshot.reading(*kind, now);
            reading.online() && reading.usb_ids == Some(device.ids)
        }) || snapshot
            .preferred_inputs(now)
            .into_iter()
            .any(|input| input.usb_ids == Some(device.ids))
    };
    let mut report = format!("GearDot {} · USB devices\n", env!("CARGO_PKG_VERSION"));
    if devices.is_empty() {
        report.push_str("No USB devices found.\n");
    }
    let (listed, missing): (Vec<_>, Vec<_>) = devices.iter().partition(|device| shown(device));
    for (devices, suffix) in [(missing, ""), (listed, " shown")] {
        for device in devices {
            let (vid, pid) = device.ids;
            let name = device
                .name
                .as_deref()
                .map_or_else(|| "(no name)".into(), report_name);
            let _ = write!(report, "- {vid:04X}:{pid:04X} {name}");
            for (page, usage) in &device.usages {
                let _ = write!(report, " {page:04X}/{usage:04X}");
            }
            let _ = writeln!(report, "{suffix}");
        }
    }
    report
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

    const FORM: ReportForm = ReportForm {
        url: "https://docs.google.com/forms/d/e/example/viewform",
        device: "entry.1",
        problem: "entry.2",
        connection: "entry.3",
        version: "entry.4",
        report: "entry.5",
    };

    #[test]
    fn device_report_link_fills_the_github_form() {
        let report = "GearDot · Device diagnostics\n- VXE MAD R | Dongle | 95%\n";
        let url = report_url(
            None,
            Some("VXE MAD R"),
            None,
            Some("2.4 GHz receiver (dongle)"),
            report,
        );
        assert!(url.starts_with(
            "https://github.com/SymbianDevAhmed/GearDot/issues/new?template=device-report.yml&"
        ));
        assert!(url.contains("&model=VXE%20MAD%20R"));
        assert!(url.contains("&connection=2.4%20GHz%20receiver%20%28dongle%29"));
        assert!(url.contains("-%20VXE%20MAD%20R%20%7C%20Dongle%20%7C%2095%25"));
        assert!(url.contains(&format!("&version={}", env!("CARGO_PKG_VERSION"))));
        assert!(device_report_url(Connection::Dongle, report).contains("VXE%20MAD%20R"));
        assert!(!device_report_url(Connection::Unknown, "").contains("GHz"));
        assert_eq!(percent_encode("é&"), "%C3%A9%26");
    }

    #[test]
    fn report_form_link_needs_no_github_account() {
        let url = report_url(Some(FORM), None, Some(NOT_SHOWN), None, "- 047F:C05F RIG\n");
        assert_eq!(
            url,
            format!(
                "https://docs.google.com/forms/d/e/example/viewform?usp=pp_url\
                 &entry.2=Device%20not%20shown&entry.4={}&entry.5=-%20047F%3AC05F%20RIG%0A",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn long_reports_keep_whole_lines_within_the_address_limit() {
        let report = "- 1234:5678 Some receiver · 0001/0006\n".repeat(80);
        for form in [None, Some(FORM)] {
            let url = report_url(form, None, Some(NOT_SHOWN), None, &report);
            assert!(url.len() <= MAX_REPORT_URL);
            assert!(url.ends_with("0006%0A%5Bshortened%5D"));
        }
    }

    #[test]
    fn the_github_template_offers_the_prefilled_answer() {
        let template = include_str!("../.github/ISSUE_TEMPLATE/device-report.yml");
        let option = format!("- {NOT_SHOWN}");
        assert!(template.lines().any(|line| line.trim() == option));
        assert!(template.contains("id: result"));
    }

    #[test]
    fn unlisted_report_puts_missing_devices_first_without_serials() {
        use crate::preferences::{InputKind, InputPeripheral, InputStatus};
        let snapshot = LiveSnapshot {
            inputs_checked_at: 100,
            input_peripherals: vec![InputPeripheral {
                container: None,
                earbuds: None,
                id: "hid-1".into(),
                name: "Keyboard".into(),
                kind: InputKind::Keyboard,
                status: InputStatus::Usb,
                connection_override: None,
                usb_ids: Some((0x258a, 0x0016)),
                battery: None,
            }],
            ..Default::default()
        };
        let device = |ids, name: Option<&str>, usages: &[(u16, u16)]| UsbDevice {
            ids,
            name: name.map(str::to_owned),
            usages: usages.to_vec(),
        };
        let report = unlisted_report(
            &snapshot,
            105,
            &[
                device((0x258a, 0x0016), Some("Keyboard"), &[(1, 6)]),
                device((0x047f, 0xc05f), Some("RIG WX1 SN:12345"), &[(0xc, 1)]),
                device((1, 2), None, &[]),
            ],
        );
        let lines: Vec<_> = report.lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "- 047F:C05F RIG WX1 [redacted] 000C/0001",
                "- 0001:0002 (no name)",
                "- 258A:0016 Keyboard 0001/0006 shown",
            ]
        );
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
