//! Read-only collection capture. Restrict probing to vendor-defined HID input.
use batteryhub::hid::{self, HidDev};
use std::{
    collections::BTreeMap,
    io,
    time::{Duration, Instant},
};
use wireless_battery_monitor::{
    hid_calibration::{Calibration, Candidate, Field},
    preferences::{local_id, InputBattery, InputCharge, InputPeripheral, InputStatus},
};

fn channel_id(path: &str) -> u64 {
    u64::from_str_radix(&local_id("", path.to_ascii_lowercase().as_bytes()), 16).unwrap()
}

fn run<T: serde::de::DeserializeOwned>(argument: &str) -> io::Result<T> {
    crate::bluetooth::run_probe(
        &std::env::current_exe()?,
        &[argument],
        Duration::from_secs(12),
        256 * 1024,
        None,
    )
}

pub(crate) fn read(ids: (u16, u16)) -> io::Result<Vec<Candidate>> {
    run(&format!("--listen-hid-battery={:04X}:{:04X}", ids.0, ids.1))
}

fn eligible(c: &hid::HidColl, ids: (u16, u16)) -> bool {
    (c.vid, c.pid) == ids && c.page() >= 0xff00 && (2..=128).contains(&c.in_len())
}

fn listen(c: &hid::HidColl, ms: u64, mut accept: impl FnMut(&[u8]) -> bool) {
    let Some(device) = HidDev::open_read_only(c) else {
        return;
    };
    let deadline = Instant::now() + Duration::from_millis(ms);
    for _ in 0..128 {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let Some(frame) = device.read_with_report_id(remaining.as_millis().max(1) as u32) else {
            break;
        };
        if accept(&frame) {
            break;
        }
    }
}

pub(crate) fn write_candidates(id: &str) -> io::Result<()> {
    let (vid, pid) = id
        .split_once(':')
        .and_then(|(v, p)| {
            Some((
                u16::from_str_radix(v, 16).ok()?,
                u16::from_str_radix(p, 16).ok()?,
            ))
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Expected VID:PID"))?;
    let mut results = Vec::new();
    if !batteryhub::device::is_ignored(vid, pid) {
        for c in hid::enum_hid()
            .iter()
            .filter(|c| eligible(c, (vid, pid)))
            .take(6)
        {
            let channel = channel_id(&c.path);
            let mut samples = BTreeMap::<Field, (u8, bool, u16)>::new();
            listen(c, 1450, |frame| {
                let Some((&report, payload)) = frame.split_first() else {
                    return false;
                };
                for (index, &value) in payload.iter().enumerate() {
                    let field = Field {
                        channel,
                        report,
                        length: frame.len() as u8,
                        offset: index as u8 + 1,
                    };
                    let entry = samples.entry(field).or_insert((value, true, 0));
                    entry.1 &= entry.0 == value;
                    entry.2 += 1;
                }
                false
            });
            results.extend(
                samples
                    .into_iter()
                    .filter_map(|(field, (value, consistent, count))| {
                        (consistent && count >= 2 && value <= 100)
                            .then_some(Candidate { field, value })
                    })
                    .take(256),
            );
        }
    }
    Ok(serde_json::to_writer(io::stdout().lock(), &results)?)
}

pub(crate) fn write_levels(json: &str) -> io::Result<()> {
    let rules: Vec<Calibration> = serde_json::from_str(json)?;
    let collections = hid::enum_hid();
    let levels: Vec<_> = rules
        .into_iter()
        .take(4)
        .map(|rule| {
            if !rule.field.valid() || batteryhub::device::is_ignored(rule.ids.0, rule.ids.1) {
                return None;
            }
            let c = collections
                .iter()
                .find(|c| eligible(c, rule.ids) && channel_id(&c.path) == rule.field.channel)?;
            let mut previous = None;
            let mut confirmed = None;
            listen(c, 1000, |frame| {
                if let Some(level) = rule.field.level(frame) {
                    if previous == Some(level) {
                        confirmed = Some(level);
                        return true;
                    }
                    previous = Some(level);
                }
                false
            });
            confirmed
        })
        .collect();
    Ok(serde_json::to_writer(io::stdout().lock(), &levels)?)
}

pub(crate) fn apply(devices: &mut [InputPeripheral], profiles: &BTreeMap<String, Calibration>) {
    let work: Vec<_> = devices
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let rule = profiles.get(&d.id)?;
            (d.battery.is_none()
                && d.status != InputStatus::WiredOnly
                && d.usb_ids == Some(rule.ids))
            .then_some((i, *rule))
        })
        .take(4)
        .collect();
    if work.is_empty() {
        return;
    }
    let Ok(json) = serde_json::to_string(&work.iter().map(|(_, rule)| rule).collect::<Vec<_>>())
    else {
        return;
    };
    let Ok(levels) = run::<Vec<Option<u8>>>(&format!("--read-hid-calibration={json}")) else {
        return;
    };
    for ((i, _), level) in work.into_iter().zip(levels) {
        if let Some(percent) = level.filter(|p| *p <= 100) {
            devices[i].battery = Some(InputBattery {
                percent,
                charge: InputCharge::Unknown,
                estimated: false,
                checked_at: 0,
                stale: false,
            });
        }
    }
}
