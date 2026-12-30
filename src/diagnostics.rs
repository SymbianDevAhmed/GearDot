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
        let Some(reading) = snapshot.reading_or_last(kind, now) else {
            continue;
        };
        if let Some(level) = reading.level {
            let mut battery = if reading.estimated {
                format!("~{level}% estimated")
            } else {
                format!("{level}% device-reported")
            };
            if reading.stale {
                let age = now.saturating_sub(reading.checked_at);
                let _ = write!(battery, " · last read {age}s ago");
            }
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
        let id = selection.map_or_else(
            || reading.profile_id(),
            |(_, settings)| snapshot.bluetooth_profile_id(reading, now, settings),
        );
        add(&id, &reading.name, Connection::Bluetooth, &battery, None);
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

/// "Ahmed's Buds3 Pro" without its owner.
fn without_owner(name: &str) -> &str {
    ["'s ", "’s "]
        .into_iter()
        .filter_map(|owner| name.split_once(owner))
        .map(|(_, device)| device.trim())
        .find(|device| !device.is_empty())
        .unwrap_or(name)
}

fn report_name(name: &str) -> String {
    let name = single_line(name);
    let name = without_owner(&name);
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

/// Without a form here, reports go to a GitHub issue only.
pub const REPORT_FORM: Option<ReportForm> = Some(ReportForm {
    url: "https://docs.google.com/forms/d/e/1FAIpQLSdIEZWjJ_rYy5hBWz_jQ4XjDXOyW87xjW5zNgtkze037EfXrw/viewform",
    device: "entry.1055807407",
    problem: "entry.16152339",
    connection: "entry.632870650",
    version: "entry.209812635",
    report: "entry.1632609521",
});

/// Must match the answer in the report form and in `.github/ISSUE_TEMPLATE/device-report.yml`.
const NOT_SHOWN: &str = "Device not shown";

/// What a person can report. Must match the answers in the report form.
pub const PROBLEMS: [&str; 7] = [
    NOT_SHOWN,
    "Device shown twice",
    "Wrong name",
    "Wrong battery level",
    "No battery level",
    "Everything works",
    "Something else",
];

/// The report form's answers, which are in English and Arabic.
const FORM_ARABIC: [(&str, &str); 10] = [
    (NOT_SHOWN, "الجهاز مش ظاهر"),
    ("Device shown twice", "الجهاز ظاهر مرتين"),
    ("Wrong name", "الاسم غلط"),
    ("Wrong battery level", "نسبة البطارية غلط"),
    ("No battery level", "نسبة البطارية مش ظاهرة"),
    ("Everything works", "كله شغال"),
    ("Something else", "حاجة تانية"),
    ("2.4 GHz receiver (dongle)", "ريسيفر"),
    ("USB cable", "كابل"),
    ("Bluetooth", "بلوتوث"),
];

/// The form fills in an answer only when it matches the whole text of a choice.
fn form_answer(answer: &str) -> String {
    FORM_ARABIC
        .iter()
        .find(|(english, _)| *english == answer)
        .map_or_else(
            || answer.to_owned(),
            |(english, arabic)| format!("{english} · {arabic}"),
        )
}

/// A report the person can check and change before a page opens with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportDraft {
    pub device: String,
    pub problem: Option<&'static str>,
    pub data: String,
    connection: Option<&'static str>,
    /// The detected name, when GearDot shows the device.
    shown_name: Option<String>,
}

impl ReportDraft {
    /// A report about one device card. The name comes from the scrubbed report, never from a
    /// private alias.
    pub fn for_device(connection: Connection, data: String) -> Self {
        let name = data
            .lines()
            .find_map(|line| line.strip_prefix("- ")?.split(" | ").next())
            .unwrap_or_default()
            .to_owned();
        Self {
            device: name.clone(),
            problem: None,
            data,
            connection: match connection {
                Connection::Dongle => Some("2.4 GHz receiver (dongle)"),
                Connection::Usb | Connection::Wired => Some("USB cable"),
                Connection::Bluetooth => Some("Bluetooth"),
                Connection::Wireless | Connection::Unknown => None,
            },
            shown_name: Some(name).filter(|name| !name.is_empty()),
        }
    }

    /// A report about a device GearDot does not show. The person names the device.
    pub fn unlisted(data: String) -> Self {
        Self {
            problem: Some(NOT_SHOWN),
            data,
            ..Default::default()
        }
    }

    /// Address of the filled-in report form, once there is one.
    pub fn form_url(&self) -> Option<String> {
        REPORT_FORM.map(|form| self.url(Some(form)))
    }

    /// Address of the filled-in GitHub issue.
    pub fn github_url(&self) -> String {
        self.url(None)
    }

    fn device(&self) -> Option<&str> {
        Some(self.device.trim()).filter(|name| !name.is_empty())
    }

    /// The whole report, to paste into a message.
    pub fn text(&self) -> String {
        let mut text = String::new();
        for (label, value) in [("Device", self.device()), ("Problem", self.problem)] {
            if let Some(value) = value {
                text.push_str(&format!("{label}: {value}\n"));
            }
        }
        text + &self.data
    }

    fn url(&self, form: Option<ReportForm>) -> String {
        report_url(form, self)
    }
}

fn report_url(form: Option<ReportForm>, draft: &ReportDraft) -> String {
    let version = Some(env!("CARGO_PKG_VERSION"));
    let device = draft.device();
    let title = device.map(|name| format!("Device: {name}"));
    let form_problem = draft.problem.map(form_answer);
    let form_connection = draft.connection.map(form_answer);
    let (mut url, fields, report_field) = match form {
        Some(form) => (
            format!("{}?usp=pp_url", form.url),
            vec![
                (form.device, device),
                (form.problem, form_problem.as_deref()),
                (form.connection, form_connection.as_deref()),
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
                // GitHub's own list words the other answers differently.
                (
                    "result",
                    draft.problem.filter(|problem| *problem == NOT_SHOWN),
                ),
                (
                    "notes",
                    draft.problem.filter(|problem| *problem != NOT_SHOWN),
                ),
                ("connection", draft.connection),
                ("shown-name", draft.shown_name.as_deref()),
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
    let encoded = percent_encode(&draft.data);
    if encoded.len() <= room {
        url.push_str(&encoded);
        return url;
    }
    // Drop whole lines from the end, so no device is cut in half.
    let note = percent_encode("[shortened]");
    let room = room.saturating_sub(note.len());
    let mut used = 0;
    for line in draft.data.split_inclusive('\n') {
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

/// Lists connected USB devices by model name and ID, those GearDot does not show first, and the
/// Bluetooth devices Windows reports as connected.
pub fn unlisted_report(snapshot: &LiveSnapshot, now: u64, devices: &[UsbDevice]) -> String {
    use std::fmt::Write as _;
    let shown = |device: &UsbDevice| {
        DeviceKind::ALL.iter().any(|kind| {
            snapshot
                .reading_or_last(*kind, now)
                .is_some_and(|reading| reading.usb_ids == Some(device.ids))
        }) || snapshot
            .preferred_inputs(now)
            .into_iter()
            .any(|input| input.usb_ids == Some(device.ids))
    };
    let mut report = format!(
        "GearDot {} · Connected devices\n",
        env!("CARGO_PKG_VERSION")
    );
    if devices.is_empty() {
        report.push_str("No USB devices found.\n");
    }
    let (listed, missing): (Vec<_>, Vec<_>) = devices.iter().partition(|device| shown(device));
    for device in missing {
        report.push_str(&usb_row(device, ""));
    }
    for reading in snapshot.bluetooth_devices(now) {
        let _ = write!(report, "- Bluetooth {}", report_name(&reading.name));
        if let Some(level) = reading.percent {
            let _ = write!(report, " {level}%");
        }
        report.push('\n');
    }
    for device in listed {
        report.push_str(&usb_row(device, " shown"));
    }
    report
}

fn usb_row(device: &UsbDevice, suffix: &str) -> String {
    let (vid, pid) = device.ids;
    let name = device
        .name
        .as_deref()
        .map_or_else(|| "(no name)".into(), report_name);
    let mut row = format!("- {vid:04X}:{pid:04X} {name}");
    for (page, usage) in &device.usages {
        row.push_str(&format!(" {page:04X}/{usage:04X}"));
    }
    row + suffix + "\n"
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
    fn device_report_fills_the_github_form() {
        let report = "GearDot · Device diagnostics\n- VXE MAD R | Dongle | 95%\n";
        let draft = ReportDraft::for_device(Connection::Dongle, report.into());
        assert_eq!(draft.device, "VXE MAD R");
        let url = draft.github_url();
        assert!(url.starts_with(
            "https://github.com/SymbianDevAhmed/GearDot/issues/new?template=device-report.yml&"
        ));
        assert!(url.contains("&title=Device%3A%20VXE%20MAD%20R&model=VXE%20MAD%20R"));
        assert!(url.contains("&connection=2.4%20GHz%20receiver%20%28dongle%29"));
        assert!(url.contains("-%20VXE%20MAD%20R%20%7C%20Dongle%20%7C%2095%25"));
        assert!(url.contains(&format!("&version={}", env!("CARGO_PKG_VERSION"))));
        assert!(!url.contains("&result="));
        let unknown = ReportDraft::for_device(Connection::Unknown, String::new());
        assert!(!unknown.github_url().contains("GHz"));
        assert_eq!(percent_encode("é&"), "%C3%A9%26");
    }

    #[test]
    fn a_corrected_name_keeps_the_name_geardot_shows() {
        let report = "GearDot\n- USB Receiver | Dongle | 95%\n";
        let mut draft = ReportDraft::for_device(Connection::Dongle, report.into());
        draft.device = " Redragon M914 ".into();
        let url = draft.github_url();
        assert!(url.contains("&model=Redragon%20M914&"));
        assert!(url.contains("&shown-name=USB%20Receiver&"));
    }

    #[test]
    fn a_problem_github_has_no_answer_for_goes_in_the_notes() {
        let mut draft = ReportDraft::unlisted("- 047F:C05F RIG\n".into());
        assert!(draft.github_url().contains("&result=Device%20not%20shown"));
        assert!(!draft.github_url().contains("&notes="));
        draft.problem = Some("Device shown twice");
        assert!(draft.github_url().contains("&notes=Device%20shown%20twice"));
        assert!(!draft.github_url().contains("&result="));
    }

    #[test]
    fn report_form_link_needs_no_github_account() {
        let mut draft = ReportDraft::unlisted("- 047F:C05F RIG\n".into());
        draft.device = "RIG WX1".into();
        assert_eq!(
            draft.url(Some(FORM)),
            format!(
                "https://docs.google.com/forms/d/e/example/viewform?usp=pp_url\
                 &entry.1=RIG%20WX1&entry.2={}&entry.4={}\
                 &entry.5=-%20047F%3AC05F%20RIG%0A",
                percent_encode("Device not shown · الجهاز مش ظاهر"),
                env!("CARGO_PKG_VERSION")
            )
        );
        assert_eq!(draft.form_url().is_some(), REPORT_FORM.is_some());
    }

    #[test]
    fn every_answer_is_in_both_languages_on_the_form() {
        let connections = [Connection::Dongle, Connection::Usb, Connection::Bluetooth]
            .map(|connection| ReportDraft::for_device(connection, String::new()).connection);
        for answer in PROBLEMS.into_iter().map(Some).chain(connections) {
            let answer = answer.unwrap();
            assert!(
                form_answer(answer).starts_with(&format!("{answer} · ")),
                "{answer}"
            );
        }
    }

    #[test]
    fn a_copied_report_names_the_device_and_the_problem() {
        let mut draft = ReportDraft::unlisted("- 047F:C05F RIG\n".into());
        assert_eq!(draft.text(), "Problem: Device not shown\n- 047F:C05F RIG\n");
        draft.device = "RIG WX1".into();
        assert_eq!(
            draft.text(),
            "Device: RIG WX1\nProblem: Device not shown\n- 047F:C05F RIG\n"
        );
    }

    #[test]
    fn the_owner_of_a_device_is_not_named() {
        assert_eq!(report_name("Ahmed's Buds3 Pro"), "Buds3 Pro");
        assert_eq!(report_name("Sam Lee’s AirPods Pro"), "AirPods Pro");
        assert_eq!(report_name("Sam's"), "Sam's");
        assert_eq!(report_name("Galaxy Buds2 Pro"), "Galaxy Buds2 Pro");
    }

    #[test]
    fn unlisted_report_includes_connected_bluetooth_devices() {
        use crate::preferences::BluetoothReading;
        let reading = |name: &str, percent| BluetoothReading {
            container: None,
            id: format!("private-{name}"),
            name: name.into(),
            percent,
            kind: None,
        };
        let snapshot = LiveSnapshot {
            bluetooth_checked_at: 100,
            bluetooth: vec![
                reading("Ahmed's Buds3 Pro 01:23:45:67:89:AB", Some(80)),
                reading("BT5.0 KB", None),
            ],
            ..Default::default()
        };
        let report = unlisted_report(&snapshot, 105, &[]);
        let lines: Vec<_> = report.lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "No USB devices found.",
                "- Bluetooth Buds3 Pro [redacted] 80%",
                "- Bluetooth BT5.0 KB",
            ]
        );
        assert!(!unlisted_report(&snapshot, 500, &[]).contains("KB"));
    }

    #[test]
    fn long_reports_keep_whole_lines_within_the_address_limit() {
        let report = "- 1234:5678 Some receiver · 0001/0006\n".repeat(80);
        for form in [None, Some(FORM)] {
            let url = ReportDraft::unlisted(report.clone()).url(form);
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
    fn a_bluetooth_card_known_by_its_container_has_a_report() {
        use crate::preferences::BluetoothReading;
        let settings = Settings::default();
        let snapshot = LiveSnapshot {
            bluetooth_checked_at: 100,
            bluetooth: vec![BluetoothReading {
                container: Some("unit-one".into()),
                id: "bt-one".into(),
                name: "Ahmed's Buds3 Pro".into(),
                percent: Some(80),
                kind: None,
            }],
            ..Default::default()
        };
        let card = snapshot.bluetooth_profile_id(&snapshot.bluetooth[0], 100, &settings);
        let text = report_for_device(&snapshot, 100, &settings, &card).unwrap();
        assert!(text.contains("- Buds3 Pro | Bluetooth | 80% Windows-reported"));
        assert!(!text.contains("unit-one"));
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
