//! Local battery history and conservative discharge estimates.
use crate::{
    battery::{BatteryReading, DeviceKind},
    preferences::data_dir,
};
use std::{
    fs, io,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

const RETENTION: u64 = 48 * 3600;

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize)]
pub struct Sample {
    pub at: u64,
    pub percent: u8,
    pub millivolts: u16,
    pub charging: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatteryStats {
    pub count: usize,
    pub minimum: u8,
    pub maximum: u8,
    pub net_change: i16,
}

#[derive(Default)]
pub struct BatteryHistory {
    samples: Vec<Sample>,
    device: DeviceKind,
}

impl BatteryHistory {
    pub fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    fn path(device: DeviceKind) -> io::Result<PathBuf> {
        Ok(data_dir()?.join(match device {
            DeviceKind::Headset => "history.csv",
            DeviceKind::Mouse => "mad-r-history.csv",
        }))
    }

    pub fn load(device: DeviceKind) -> Self {
        let data = Self::path(device)
            .and_then(fs::read_to_string)
            .unwrap_or_default();
        let now = Self::now();
        let mut samples: Vec<_> = data
            .lines()
            .filter_map(|line| {
                let mut parts = line.split(',');
                let at: u64 = parts.next()?.parse().ok()?;
                let percent: u8 = parts.next()?.parse().ok()?;
                let millivolts: u16 = parts.next()?.parse().ok()?;
                if !(2500..=4500).contains(&millivolts)
                    || percent > 100
                    || at > now
                    || now - at > RETENTION
                {
                    return None;
                }
                let charging = match parts.next() {
                    Some("1") => Some(true),
                    Some("0") => Some(false),
                    _ => None,
                };
                Some(Sample {
                    at,
                    percent,
                    millivolts,
                    charging,
                })
            })
            .collect();
        samples.sort_by_key(|s| s.at);
        Self { samples, device }
    }

    pub fn record(&mut self, reading: BatteryReading) -> io::Result<()> {
        let now = Self::now();
        self.samples
            .retain(|s| s.at <= now && now - s.at <= RETENTION);
        if self
            .samples
            .last()
            .is_some_and(|s| now.saturating_sub(s.at) < 60 && s.charging == reading.charging())
        {
            return Ok(());
        }
        self.samples.push(Sample {
            at: now,
            percent: reading.percentage(),
            millivolts: reading.millivolts(),
            charging: reading.charging(),
        });
        let path = Self::path(self.device)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let csv: String = self
            .samples
            .iter()
            .map(|s| {
                format!(
                    "{},{},{},{}\n",
                    s.at,
                    s.percent,
                    s.millivolts,
                    match s.charging {
                        Some(true) => "1",
                        Some(false) => "0",
                        None => "",
                    }
                )
            })
            .collect();
        // Write then rename, so a crash or power loss mid-write cannot truncate the history.
        let temporary = path.with_extension(format!("csv.{}.tmp", std::process::id()));
        let result = fs::write(&temporary, csv).and_then(|()| fs::rename(&temporary, &path));
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }

    pub fn export_csv(&self) -> io::Result<PathBuf> {
        let dir = data_dir()?.join("exports");
        fs::create_dir_all(&dir)?;
        let model = if self.device == DeviceKind::Headset {
            "g435"
        } else {
            "mad-r"
        };
        let mut csv = String::from("unix_timestamp,percentage,millivolts,charging\n");
        use std::fmt::Write;
        for sample in &self.samples {
            let _ = writeln!(
                csv,
                "{},{},{},{}",
                sample.at,
                sample.percent,
                sample.millivolts,
                match sample.charging {
                    Some(true) => "true",
                    Some(false) => "false",
                    None => "unknown",
                }
            );
        }
        write_new_export(
            &dir,
            &format!("{model}-history-{}", Self::now()),
            csv.as_bytes(),
        )
    }

    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }
    pub fn latest(&self) -> Option<Sample> {
        self.samples.last().copied()
    }

    pub fn statistics(&self, now: u64, hours: u8) -> Option<BatteryStats> {
        let start = now.saturating_sub(u64::from(hours.clamp(1, 48)) * 3600);
        let mut samples = self.samples.iter().filter(|s| s.at >= start && s.at <= now);
        let first = samples.next()?;
        let mut stats = BatteryStats {
            count: 1,
            minimum: first.percent,
            maximum: first.percent,
            net_change: 0,
        };
        for sample in samples {
            stats.count += 1;
            stats.minimum = stats.minimum.min(sample.percent);
            stats.maximum = stats.maximum.max(sample.percent);
            stats.net_change = i16::from(sample.percent) - i16::from(first.percent);
        }
        Some(stats)
    }

    /// Fit a linear regression to recent uninterrupted falling samples, not just endpoints.
    pub fn hours_remaining(&self, now: u64) -> Option<f64> {
        estimate_hours(&self.samples, now)
    }
}

/// Writes `<stem>.csv`, or `<stem>-2.csv`, `<stem>-3.csv`… so an export never replaces another.
fn write_new_export(dir: &std::path::Path, stem: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    use std::io::Write;
    for attempt in 1..=100u32 {
        let name = if attempt == 1 {
            format!("{stem}.csv")
        } else {
            format!("{stem}-{attempt}.csv")
        };
        let target = dir.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
        {
            Ok(mut file) => {
                file.write_all(bytes)?;
                return Ok(target);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "too many exports with the same name",
    ))
}

/// Short card text for the forecast: "Full in 1 h 10 min", "About 6 h left" or "About 40 min left".
pub fn forecast_label(samples: &[Sample], now: u64) -> Option<String> {
    if let Some(minutes) = minutes_until_full(samples, now) {
        return Some(if minutes >= 60 {
            format!("Full in {} h {:02} min", minutes / 60, minutes % 60)
        } else {
            format!("Full in {minutes} min")
        });
    }
    let hours = estimate_hours(samples, now)?;
    Some(if hours >= 1.0 {
        format!("About {} h left", hours.round() as u64)
    } else {
        format!("About {} min left", ((hours * 60.0).round() as u64).max(1))
    })
}

pub fn estimate_hours(samples: &[Sample], now: u64) -> Option<f64> {
    let last = *samples.last()?;
    if last.charging == Some(true) || now < last.at || now - last.at > 180 {
        return None;
    }
    let mut segment = vec![last];
    for older in samples.iter().rev().skip(1) {
        let newer = *segment.last()?;
        if older.charging == Some(true)
            || newer.at - older.at > 600
            || newer.percent > older.percent.saturating_add(2)
            || last.at - older.at > 12 * 3600
        {
            break;
        }
        segment.push(*older);
    }
    let first = *segment.last()?;
    let duration = last.at - first.at;
    if segment.len() < 4 || duration < 7200 || first.percent < last.percent.saturating_add(4) {
        return None;
    }
    let n = segment.len() as f64;
    let (sum_x, sum_y, sum_xy, sum_x2) =
        segment
            .iter()
            .fold((0.0, 0.0, 0.0, 0.0), |(sx, sy, sxy, sxx), sample| {
                let x = (sample.at - first.at) as f64 / 3600.0;
                let y = f64::from(sample.percent);
                (sx + x, sy + y, sxy + x * y, sxx + x * x)
            });
    let denominator = n * sum_x2 - sum_x * sum_x;
    if denominator <= f64::EPSILON {
        return None;
    }
    let rate = -(n * sum_xy - sum_x * sum_y) / denominator;
    if rate <= 0.0 {
        return None;
    }
    let hours = f64::from(last.percent) / rate;
    if hours.is_finite() && hours <= 48.0 {
        Some(hours)
    } else {
        None
    }
}

/// Estimates charge time from a recent, uninterrupted charging segment.
pub fn minutes_until_full(samples: &[Sample], now: u64) -> Option<u64> {
    let last = samples.last()?;
    if last.charging != Some(true) || last.percent >= 100 || now.checked_sub(last.at)? > 180 {
        return None;
    }
    let mut previous = last;
    let mut count = 1;
    for sample in samples[..samples.len() - 1].iter().rev() {
        if sample.charging != Some(true)
            || previous.at.checked_sub(sample.at)? > 600
            || last.at.checked_sub(sample.at)? > 30 * 60
            || sample.percent > previous.percent.saturating_add(1)
        {
            break;
        }
        previous = sample;
        count += 1;
    }
    let elapsed = last.at.checked_sub(previous.at)?;
    let gained = u64::from(last.percent.checked_sub(previous.percent)?);
    if count < 4 || elapsed < 300 || gained < 3 {
        return None;
    }
    let minutes = (u64::from(100 - last.percent) * elapsed).div_ceil(gained * 60);
    (minutes <= 24 * 60).then_some(minutes)
}

const HISTORY_FILE: &str = "device-history.json";
const WEEK: u64 = 7 * 24 * 3600;
const MAX_SAMPLES: usize = 10_081;
const MAX_DEVICES: usize = 64;

#[derive(Default, serde::Deserialize, serde::Serialize)]
pub struct DeviceHistory {
    samples: std::collections::BTreeMap<String, Vec<Sample>>,
    #[serde(skip)]
    saved_at: u64,
    #[serde(skip)]
    dirty: bool,
}

impl DeviceHistory {
    pub fn load(now: u64) -> Self {
        let mut history: Self = data_dir()
            .ok()
            .and_then(|dir| fs::File::open(dir.join(HISTORY_FILE)).ok())
            .and_then(|file| {
                use io::Read;
                serde_json::from_reader(file.take(64 * 1024 * 1024)).ok()
            })
            .unwrap_or_default();
        history.prune(now);
        history
    }

    fn prune(&mut self, now: u64) {
        self.samples.retain(|id, samples| {
            samples.retain(|s| s.at <= now && now - s.at <= WEEK && s.percent <= 100);
            samples.sort_by_key(|sample| sample.at);
            samples.dedup_by_key(|sample| sample.at);
            if samples.len() > MAX_SAMPLES {
                samples.drain(..samples.len() - MAX_SAMPLES);
            }
            !id.is_empty() && id.len() <= 64 && !samples.is_empty()
        });
        while self.samples.len() > MAX_DEVICES {
            self.remove_oldest_device();
        }
    }

    fn remove_oldest_device(&mut self) {
        if let Some(id) = self
            .samples
            .iter()
            .min_by_key(|(_, samples)| samples.last().map_or(0, |s| s.at))
            .map(|(id, _)| id.clone())
        {
            self.samples.remove(&id);
        }
    }

    pub fn device(&self, id: &str) -> &[Sample] {
        self.samples.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn record(&mut self, id: &str, sample: Sample, now: u64) {
        if id.is_empty()
            || id.len() > 64
            || id.starts_with("xinput-")
            || sample.percent > 100
            || sample.at == 0
            || sample.at > now
            || now - sample.at > 180
        {
            return;
        }
        if !self.samples.contains_key(id) && self.samples.len() >= MAX_DEVICES {
            self.remove_oldest_device();
        }
        let samples = self.samples.entry(id.to_owned()).or_default();
        if samples.last().is_some_and(|previous| {
            let elapsed = sample.at.saturating_sub(previous.at);
            elapsed < 60
                || (elapsed < 600
                    && previous.percent == sample.percent
                    && previous.charging == sample.charging)
        }) {
            return;
        }
        samples.push(sample);
        self.dirty = true;
    }

    pub fn flush(&mut self, now: u64, force: bool) -> io::Result<()> {
        if self.dirty && (force || now.saturating_sub(self.saved_at) >= 60) {
            self.prune(now);
            crate::preferences::write_json(HISTORY_FILE, self)?;
            self.saved_at = now;
            self.dirty = false;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracked_history_rejects_stale_samples_and_retains_recent_changes() {
        let mut history = DeviceHistory::default();
        let sample = |at, percent| Sample {
            at,
            percent,
            millivolts: 0,
            charging: None,
        };
        history.record("mouse", sample(100, 80), 300);
        assert!(history.device("mouse").is_empty());
        history.record("mouse", sample(300, 80), 300);
        history.record("mouse", sample(330, 79), 330);
        history.record("mouse", sample(360, 79), 360);
        assert_eq!(
            history
                .device("mouse")
                .iter()
                .map(|s| s.percent)
                .collect::<Vec<_>>(),
            [80, 79]
        );
        history.prune(WEEK + 301);
        assert_eq!(history.device("mouse")[0].percent, 79);
    }

    #[test]
    fn estimates_only_from_sustained_discharge() {
        let samples = (0..=24)
            .map(|i| Sample {
                at: 10_000 + i * 300,
                percent: 90 - i as u8,
                millivolts: 4000,
                charging: None,
            })
            .collect();
        let history = BatteryHistory {
            samples,
            device: DeviceKind::Headset,
        };
        let now = 17_200;
        assert!((history.hours_remaining(now).unwrap() - 5.5).abs() < 1e-8);
        assert_eq!(history.hours_remaining(now + 181), None);
        let insufficient = BatteryHistory {
            samples: history.samples[..3].to_vec(),
            device: DeviceKind::Headset,
        };
        assert_eq!(insufficient.hours_remaining(10_600), None);
        assert_eq!(
            history.statistics(now, 3),
            Some(BatteryStats {
                count: 25,
                minimum: 66,
                maximum: 90,
                net_change: -24
            })
        );
    }

    #[test]
    fn estimates_time_to_full_only_from_a_recent_charging_segment() {
        let mut samples: Vec<_> = (0..4)
            .map(|i| Sample {
                at: 100 + 120 * i,
                percent: 82 + 2 * i as u8,
                millivolts: 0,
                charging: Some(true),
            })
            .collect();
        assert_eq!(minutes_until_full(&samples, 460), Some(12));
        assert_eq!(minutes_until_full(&samples, 641), None);
        samples[1].charging = Some(false);
        assert_eq!(minutes_until_full(&samples, 460), None);
    }

    #[test]
    fn forecast_labels_are_short_and_rounded() {
        let sample = |at: u64, percent: u8, charging: bool| Sample {
            at,
            percent,
            millivolts: 3800,
            charging: Some(charging),
        };
        let discharge: Vec<_> = (0..=36u64)
            .map(|step| sample(step * 400, 90 - step as u8, false))
            .collect();
        let now = discharge.last().unwrap().at;
        // 9% an hour with 54% left.
        assert_eq!(
            forecast_label(&discharge, now).as_deref(),
            Some("About 6 h left")
        );
        let charge: Vec<_> = (0..=15u64)
            .map(|step| sample(step * 120, 50 + step as u8, true))
            .collect();
        let now = charge.last().unwrap().at;
        assert_eq!(
            forecast_label(&charge, now).as_deref(),
            Some("Full in 1 h 10 min")
        );
        let nearly: Vec<_> = (0..=15u64)
            .map(|step| sample(step * 120, 80 + step as u8, true))
            .collect();
        let now = nearly.last().unwrap().at;
        assert_eq!(
            forecast_label(&nearly, now).as_deref(),
            Some("Full in 10 min")
        );
        assert_eq!(forecast_label(&[], 0), None);
    }

    #[test]
    fn exports_in_the_same_second_get_distinct_files() {
        let dir = std::env::temp_dir().join(format!("geardot-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let first = write_new_export(&dir, "g435-history-1", b"a").unwrap();
        let second = write_new_export(&dir, "g435-history-1", b"b").unwrap();
        assert_ne!(first, second);
        assert!(second.ends_with("g435-history-1-2.csv"));
        assert_eq!(fs::read(&first).unwrap(), b"a");
        assert_eq!(fs::read(&second).unwrap(), b"b");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_forecast_while_charging_or_after_data_gap() {
        let samples = vec![
            Sample {
                at: 100,
                percent: 90,
                millivolts: 4000,
                charging: None,
            },
            Sample {
                at: 7_300,
                percent: 70,
                millivolts: 3800,
                charging: Some(true),
            },
        ];
        let history = BatteryHistory {
            samples,
            device: DeviceKind::Mouse,
        };
        assert_eq!(history.hours_remaining(7_300), None);
        assert_eq!(history.statistics(100_000, 3), None);
    }
}
