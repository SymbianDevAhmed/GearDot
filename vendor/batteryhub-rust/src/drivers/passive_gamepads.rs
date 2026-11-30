//! Read unsolicited battery reports for exact controller endpoints.
//! Report formats cross-checked with Battery Hub's MIT-licensed controllers.js.
use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::HidDev;
use crate::util::Deadline;

#[derive(Clone, Copy)]
enum Report {
    Steam2015,
    Luna,
    SInput,
}

impl Report {
    fn parse(self, data: &[u8]) -> Option<(i32, bool)> {
        match self {
            Self::Steam2015 if data.starts_with(&[1, 0, 4]) => {
                let level = i32::from(*data.get(14)?);
                (1..=100).contains(&level).then_some((level, false))
            }
            Self::Luna if data.first() == Some(&4) => {
                let raw = i32::from(*data.get(1)?);
                (raw != 0).then_some(((raw * 100 + 127) / 255, false))
            }
            Self::SInput if data.first() == Some(&1) => {
                let state = *data.get(1)?;
                let level = i32::from(*data.get(2)?);
                match state {
                    3 => Some((100, false)),
                    2 | 4 if (1..=100).contains(&level) => Some((level, state == 2)),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

const ENDPOINTS: &[(u16, u16, Report, &str, &str)] = &[
    (0x28de, 0x1142, Report::Steam2015, "Steam Controller (2015)", "2.4 GHz receiver"),
    (0x0171, 0x0419, Report::Luna, "Amazon Luna Controller", "Bluetooth"),
    (0x2e8a, 0x10c6, Report::SInput, "SInput controller", ""),
    (0x2e8a, 0x10df, Report::SInput, "SInput controller", ""),
    (0x2e8a, 0x10dd, Report::SInput, "SInput controller", ""),
    (0x2e8a, 0x10e0, Report::SInput, "SInput controller", ""),
    (0x2e8a, 0x10e5, Report::SInput, "SInput controller", ""),
    (0x38d2, 0x1014, Report::SInput, "SInput controller", ""),
];

pub fn poll(ctx: &mut PollContext) {
    // A combined budget keeps a silent receiver from delaying unrelated devices.
    let budget = Deadline::in_ms(1800);
    for &(vid, pid, report, name, via) in ENDPOINTS {
        if ctx.is_claimed(vid, pid) {
            continue;
        }
        let colls = ctx.find(vid, pid, |c| match report {
            Report::Steam2015 => c.page() == 0xff00 && c.in_len() >= 15,
            _ => c.page() == 1 && matches!(c.usage(), 4 | 5) && c.in_len() >= 3,
        });
        for collection in colls {
            let Some(handle) = HidDev::open_read_only(&collection) else { continue };
            let deadline = Deadline::in_ms(900);
            loop {
                let remaining = deadline.left_ms().min(budget.left_ms());
                if remaining == 0 {
                    break;
                }
                let Some(data) = handle.read(remaining) else { break };
                if matches!(report, Report::Steam2015) && data.starts_with(&[1, 0, 3]) && data.get(4) == Some(&1) {
                    break;
                }
                let Some((percent, charging)) = report.parse(&data) else { continue };
                ctx.add(
                    DeviceStatus {
                        key: format!("passive-controller:{}", collection.path),
                        name: name.into(),
                        kind: DeviceKind::Gamepad,
                        via: via.into(),
                        hw: Some((vid, pid)),
                        percent,
                        charging,
                        ..Default::default()
                    },
                    vid,
                    pid,
                );
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_the_documented_battery_report_shapes() {
        let mut steam = [0; 15];
        steam[..3].copy_from_slice(&[1, 0, 4]);
        steam[14] = 77;
        assert_eq!(Report::Steam2015.parse(&steam), Some((77, false)));
        steam[2] = 3;
        assert_eq!(Report::Steam2015.parse(&steam), None);
        assert_eq!(Report::Luna.parse(&[4, 128]), Some((50, false)));
        assert_eq!(Report::Luna.parse(&[4]), None);
        assert_eq!(Report::SInput.parse(&[1, 2, 80]), Some((80, true)));
        assert_eq!(Report::SInput.parse(&[1, 4, 101]), None);
    }
}
