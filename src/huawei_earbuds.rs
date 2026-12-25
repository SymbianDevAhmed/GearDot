//! Huawei earbud telemetry and noise controls. The wire format is documented by the
//! HuaweiPods RFCOMM parser and the OpenFreebuds Huawei battery handler.
use wireless_battery_monitor::preferences::{EarbudBatteries, PartBattery};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub overall: Option<u8>,
    pub parts: EarbudBatteries,
    /// Left, right and case, as sent. 1 is charging.
    charging: [Option<u8>; 3],
    /// Left and right, as sent. 1 is in the case.
    in_case: [Option<u8>; 2],
}

impl Report {
    /// The charging and case flags for the log, "?" where the earbuds sent none.
    pub fn flags(&self) -> String {
        let list = |flags: &[Option<u8>]| {
            flags
                .iter()
                .map(|flag| flag.map_or_else(|| "?".into(), |flag| flag.to_string()))
                .collect::<Vec<_>>()
                .join(" ")
        };
        format!(
            "charging L R case = {} · in case L R = {}",
            list(&self.charging),
            list(&self.in_case)
        )
    }
}

fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |mut crc, byte| {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
        crc
    })
}

fn parse_report(mut fields: &[u8], pro_5: bool) -> Option<Report> {
    let mut overall = None;
    let mut levels = &[][..];
    let mut charging = &[][..];
    let mut reported_in_case = &[][..];
    while !fields.is_empty() {
        let (&tag, rest) = fields.split_first()?;
        let (&length, rest) = rest.split_first()?;
        let (value, remainder) = rest.split_at_checked(usize::from(length))?;
        match (tag, value) {
            (1, [percent @ 0..=100]) => overall = Some(*percent),
            (2, value) => levels = value,
            (3, value) => charging = value,
            (5, value) => reported_in_case = value,
            _ => {}
        }
        fields = remainder;
    }
    // Only the Pro 5 is known to report an empty bud, so the others leave zero as unknown.
    let in_case = if pro_5 { reported_in_case } else { &[] };
    let part = |index| {
        let percent = *levels.get(index)?;
        // Zero is ambiguous for a bud unless the Pro 5 confirms it is out of the case.
        if percent == 0 && index < 2 && in_case.get(index) != Some(&0) {
            return None;
        }
        PartBattery::from_report(i32::from(percent), charging.get(index) == Some(&1))
    };
    let parts = EarbudBatteries {
        left: part(0),
        right: part(1),
        case: part(2),
    };
    (overall.is_some() || parts != EarbudBatteries::default()).then_some(Report {
        overall,
        parts,
        charging: [0, 1, 2].map(|index| charging.get(index).copied()),
        in_case: [0, 1].map(|index| reported_in_case.get(index).copied()),
    })
}

fn frames<'a>(
    mut stream: &'a [u8],
    service: u8,
    commands: &'static [u8],
) -> impl Iterator<Item = &'a [u8]> {
    std::iter::from_fn(move || {
        while stream.len() >= 8 {
            if stream[0] == 0x5a {
                let length = usize::from(u16::from_be_bytes([stream[1], stream[2]]));
                if let Some(frame) = stream.get(..length + 5).filter(|frame| frame.len() >= 8) {
                    let (payload, checksum) = frame.split_at(frame.len() - 2);
                    if crc(payload).to_be_bytes() == checksum {
                        stream = &stream[frame.len()..];
                        if frame[3] == 0 && frame[4] == service && commands.contains(&frame[5]) {
                            return Some(&payload[6..]);
                        }
                        continue;
                    }
                }
            }
            stream = &stream[1..];
        }
        None
    })
}

fn battery_report(stream: &[u8], pro_5: bool) -> Option<Report> {
    frames(stream, 1, &[0x08, 0x27])
        .filter_map(|fields| parse_report(fields, pro_5))
        .last()
}

fn reported_noise_mode(stream: &[u8]) -> Option<u8> {
    frames(stream, 0x2b, &[0x2a])
        .filter_map(|mut fields| {
            while let Some((&tag, rest)) = fields.split_first() {
                let (&length, rest) = rest.split_first()?;
                let (value, remainder) = rest.split_at_checked(usize::from(length))?;
                if let (1, [_, mode @ 0..=2]) = (tag, value) {
                    return Some(*mode);
                }
                fields = remainder;
            }
            None
        })
        .last()
}

#[cfg(windows)]
pub mod windows {
    use super::{battery_report, reported_noise_mode, Report};
    use crate::bt_serial::{Socket, SERIAL_PORT};
    use wireless_battery_monitor::preferences::normalized_device_name;

    // Read the overall level, component levels and charging state.
    const QUERY: [u8; 14] = [0x5a, 0, 9, 0, 1, 8, 1, 0, 2, 0, 3, 0, 0xfb, 0xb9];

    pub fn supports_noise(name: &str) -> bool {
        matches!(
            normalized_device_name(name).as_str(),
            "huaweifreebuds6i"
                | "freebuds6i"
                | "huaweifreebudspro4"
                | "freebudspro4"
                | "huaweifreebudspro5"
                | "freebudspro5"
        )
    }

    pub fn is_supported(name: &str) -> bool {
        supports_noise(name)
            || matches!(
                normalized_device_name(name).as_str(),
                "huaweifreearc" | "freearc"
            )
    }

    pub fn noise_mode(
        address: u64,
        name: &str,
        action: crate::earbud_actions::Action,
    ) -> Option<crate::earbud_actions::Action> {
        use crate::earbud_actions::Action;
        const READ: [u8; 10] = [0x5a, 0, 5, 0, 0x2b, 0x2a, 1, 0, 0x42, 0x7e];
        let mut pro_read = [0x5a, 0, 7, 0, 0x2b, 0x2a, 1, 0, 2, 0, 0, 0];
        let checksum = super::crc(&pro_read[..10]).to_be_bytes();
        pro_read[10..].copy_from_slice(&checksum);
        let is_pro = !normalized_device_name(name).ends_with("freebuds6i");
        let query = if is_pro { &pro_read[..] } else { &READ[..] };
        let setting = match action {
            Action::Off => Some((0, 0)),
            Action::Transparency => Some((2, 0xff)),
            Action::NoiseCancelling => Some((1, 0xff)),
            Action::ReadNoise => None,
            Action::Disconnect => return None,
        };
        let read = |socket: &Socket, expected| {
            socket.exchange(query, |stream| {
                let mode = match reported_noise_mode(stream)? {
                    0 => Action::Off,
                    1 => Action::NoiseCancelling,
                    2 => Action::Transparency,
                    _ => return None,
                };
                (expected == Action::ReadNoise || expected == mode).then_some(mode)
            })
        };
        for channel in [Some(1), None] {
            let Some(socket) = Socket::open(address, SERIAL_PORT, channel) else {
                continue;
            };
            if setting.is_none() {
                if let Some(mode) = read(&socket, Action::ReadNoise) {
                    return Some(mode);
                }
                continue;
            }
            // Verify the Pro endpoint before sending a control command.
            if is_pro && read(&socket, Action::ReadNoise).is_none() {
                continue;
            }
            let (mode, level) = setting?;
            let mut packet = [0x5a, 0, 7, 0, 0x2b, 4, 1, 2, mode, level, 0, 0];
            let checksum = super::crc(&packet[..10]).to_be_bytes();
            packet[10..].copy_from_slice(&checksum);
            return socket
                .write(&packet)
                .then(|| read(&socket, action))
                .flatten();
        }
        None
    }

    pub fn probe(address: u64, name: &str) -> Option<Report> {
        // OpenFreebuds documents channel 1 for the FreeBuds models.
        let direct_first = supports_noise(name);
        let pro_5 = normalized_device_name(name).ends_with("freebudspro5");
        let routes = if direct_first {
            [Some(1), None]
        } else {
            [None, Some(1)]
        };
        let mut overall = None;
        for channel in routes {
            let Some(socket) = Socket::open(address, SERIAL_PORT, channel) else {
                continue;
            };
            let result = socket.exchange(&QUERY, |stream| {
                let report = battery_report(stream, pro_5)?;
                if report.parts != Default::default() {
                    Some(report)
                } else {
                    overall = Some(report);
                    None
                }
            });
            if result.is_some() {
                return result;
            }
        }
        overall
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn captured(hex: &str) -> Vec<u8> {
        hex.as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn reads_captured_freearc_and_freebuds_6i_reports() {
        // Captures from HuaweiPods HuaweiRfcommResponseParserTest.
        for (hex, case) in [
            (
                "5A001B000108010164020364645203030000000402140A0502010106010A1648",
                82,
            ),
            (
                "5A001B000108010164020364646403030000000402140A0502010106010A5607",
                100,
            ),
        ] {
            let frame = captured(hex);
            assert!(battery_report(&frame[..frame.len() - 1], false).is_none());
            let report = battery_report(&frame, false).unwrap();
            assert_eq!(report.parts.left.unwrap().percent, 100);
            assert_eq!(report.parts.right.unwrap().percent, 100);
            assert_eq!(report.parts.case.unwrap().percent, case);
        }
    }

    #[test]
    fn reads_a_captured_report_of_earbuds_charging_in_their_case() {
        // Capture from HuaweiPods HuaweiRfcommResponseParserTest. The earbuds' own total (96) is the
        // weaker bud, which is also the level GearDot shows for the pair.
        let frame = captured("5A00180001080101600203606413030301010004020A140502010126EC");
        let report = battery_report(&frame, false).unwrap();
        assert_eq!(report.overall, Some(96));
        assert_eq!(report.parts.summary(), "L 96% ⚡ · R 100% ⚡ · Case 19%");
        assert_eq!(
            report.flags(),
            "charging L R case = 1 1 0 · in case L R = 1 1"
        );
    }

    #[test]
    fn reads_pro_5_components_and_preserves_a_confirmed_empty_earbud() {
        let frame = captured("5A001B0001080101640203646455030300000004020A140502000106010A4D9B");
        let parts = battery_report(&frame, true).unwrap().parts;
        assert_eq!(parts.summary(), "L 100% · R 100% · Case 85%");

        let mut frame =
            captured("5A001B0001080101640203006455030300000004020A140502000006010A0000");
        let payload_len = frame.len() - 2;
        let checksum = crc(&frame[..payload_len]).to_be_bytes();
        frame[payload_len..].copy_from_slice(&checksum);
        assert_eq!(
            battery_report(&frame, true)
                .unwrap()
                .parts
                .left
                .unwrap()
                .percent,
            0
        );
        assert!(battery_report(&frame, false).unwrap().parts.left.is_none());
    }

    #[test]
    fn reads_pro_5_noise_states_with_extra_fields_and_rejects_bad_checksums() {
        for (hex, mode) in [
            ("5A000A002B2A01020000020105B843", 0),
            ("5A000A002B2A010203010201052025", 1),
            ("5A000A002B2A0102020202010511A8", 2),
        ] {
            let mut frame = captured(hex);
            assert_eq!(reported_noise_mode(&frame), Some(mode));
            frame[10] ^= 1;
            assert_eq!(reported_noise_mode(&frame), None);
        }
        assert_eq!(
            reported_noise_mode(&captured("5A0007002B2A010203015043")),
            Some(1)
        );
    }

    #[test]
    fn ignores_corrupted_frames_and_keeps_only_available_parts() {
        let mut stream =
            captured("5A001B000108010164020364645203030000000402140A0502010106010A1648");
        stream[7] ^= 1;
        assert!(battery_report(&stream, false).is_none());
        stream.extend(captured(
            "5A001B000108010156020300563503030000000402140A0502000006010AEEEC",
        ));
        let report = battery_report(&stream, false).unwrap();
        assert!(report.parts.left.is_none());
        assert_eq!(report.parts.right.unwrap().percent, 86);
        assert_eq!(report.parts.case.unwrap().percent, 53);
    }
}
