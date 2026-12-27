//! Samsung Galaxy Buds noise controls, for the models that take the NOISE_CONTROLS message.
//!
//! The frames, the place of the mode in them and the models are those of GalaxyBudsClient
//! (timschneeb/GalaxyBudsClient). BudsControl (gevichiatto/BudsControl) confirmed the messages on
//! Galaxy Buds2 Pro. The battery levels come from the W.D.B.M probe, which reads the same frames.
use crate::huawei_earbuds::crc;
use wireless_battery_monitor::preferences::normalized_device_name;

/// Sent by the earbuds with all their settings when the connection opens.
const EXTENDED_STATUS_UPDATED: u8 = 0x61;
/// Sent by the earbuds when their mode changes.
const NOISE_CONTROLS_UPDATE: u8 = 0x77;
/// Sent to the earbuds to choose a mode.
const NOISE_CONTROLS: u8 = 0x78;
/// Their answer to a message: its ID, then the value in use now. Seen on Galaxy Buds3 by Silverbud
/// (Sliv3er/Silverbud, docs/PROTOCOL.md).
const ACKNOWLEDGED: u8 = 0x42;

/// Whether these Galaxy Buds also have the Adaptive mode, or `None` for all other earbuds and for
/// older Galaxy Buds, which use other messages.
pub fn has_adaptive_mode(name: &str) -> Option<bool> {
    // "Galaxy Buds2 Pro (5F2A)" ends with a part of the address.
    let name = name
        .split('(')
        .next()?
        .to_lowercase()
        .replace('\u{2019}', "'");
    let (owner, model) = name.rsplit_once("buds")?;
    // Other brands sell "Buds 3 Pro" too. Samsung writes "Galaxy" or the owner's name before it.
    let owner = owner.trim_end();
    if !(owner.is_empty() || owner.ends_with("galaxy") || owner.ends_with("'s")) {
        return None;
    }
    match normalized_device_name(model).as_str() {
        "2" | "2pro" | "fe" | "3" | "3fe" => Some(false),
        "3pro" | "4" | "4pro" => Some(true),
        _ => None,
    }
}

fn frame(id: u8, payload: &[u8]) -> Vec<u8> {
    let mut body = vec![id];
    body.extend_from_slice(payload);
    body.extend(crc(&body).to_le_bytes());
    let mut frame = vec![0xfd];
    frame.extend((body.len() as u16).to_le_bytes());
    frame.extend(body);
    frame.push(0xdd);
    frame
}

/// The complete messages in a stream from the earbuds, with what they carry.
fn messages(mut stream: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    std::iter::from_fn(move || {
        while let Some(start) = stream.iter().position(|byte| *byte == 0xfd) {
            stream = &stream[start..];
            if let Some((id, payload, rest)) = read_frame(stream) {
                stream = rest;
                return Some((id, payload));
            }
            stream = &stream[1..];
        }
        None
    })
}

/// The last noise mode in a stream of frames from the earbuds.
fn reported_mode(stream: &[u8]) -> Option<u8> {
    messages(stream)
        .filter_map(|(id, payload)| match (id, payload) {
            (EXTENDED_STATUS_UPDATED, _) => payload.get(12),
            (NOISE_CONTROLS_UPDATE, _) => payload.first(),
            (ACKNOWLEDGED, [NOISE_CONTROLS, mode, ..]) => Some(mode),
            _ => None,
        })
        .copied()
        .filter(|mode| *mode <= 3)
        .last()
}

/// What the earbuds sent, for the log.
fn heard(stream: &[u8]) -> String {
    if stream.is_empty() {
        return "nothing".into();
    }
    let ids: String = messages(stream)
        .take(20)
        .map(|(id, _)| format!(" {id:02X}"))
        .collect();
    if ids.is_empty() {
        format!("{} bytes that are no message", stream.len())
    } else {
        format!("messages{ids}")
    }
}

/// The message at the start of the stream, and what follows it.
fn read_frame(stream: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let header = u16::from_le_bytes([*stream.get(1)?, *stream.get(2)?]);
    // Messages in several parts only carry firmware data.
    if header & 0x2000 != 0 {
        return None;
    }
    let (body, rest) = stream[3..].split_at_checked(usize::from(header & 0x3ff))?;
    let (message, checksum) = body.split_at_checked(body.len().checked_sub(2)?)?;
    let (id, payload) = message.split_first()?;
    let rest = rest.strip_prefix(&[0xdd])?;
    (crc(message).to_le_bytes() == checksum).then_some((*id, payload, rest))
}

/// A connection to one pair of earbuds.
trait Earbuds {
    /// Opens a new connection and returns the mode they report on it.
    fn connect(&mut self) -> Result<u8, String>;
    /// Sends the mode and returns whether they report it as theirs.
    fn ask(&mut self, mode: u8) -> Result<bool, String>;
}

/// Sets the mode over an open connection and returns whether the earbuds use it now. Buds3 Pro
/// missed the command 10 seconds after they connected to the PC (issue 20), so it is sent twice.
fn set_mode(earbuds: &mut impl Earbuds, mode: u8) -> Result<bool, String> {
    for _ in 0..2 {
        // They may also change the mode without a report.
        if earbuds.ask(mode)? || earbuds.connect()? == mode {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(windows)]
pub mod windows {
    use super::{frame, heard, reported_mode, set_mode, Earbuds, NOISE_CONTROLS};
    use crate::{
        bt_serial::{Socket, Turn, SERIAL_PORT},
        earbud_actions::Action,
    };
    use std::time::{Duration, Instant};

    /// Samsung's own serial service on Galaxy Buds2 and later.
    const SERVICE: u128 = 0x2e73a4ad_332d_41fc_90e2_16bef06523f2;
    /// The earbuds need a moment between two connections.
    const PAUSE: Duration = Duration::from_millis(300);

    fn action(mode: u8) -> Option<Action> {
        Some(match mode {
            0 => Action::Off,
            1 => Action::NoiseCancelling,
            2 => Action::Transparency,
            3 => Action::Adaptive,
            _ => return None,
        })
    }

    struct Link {
        address: u64,
        deadline: Instant,
        socket: Option<Socket>,
        /// What came after the last command, for the log.
        received: String,
    }

    impl Link {
        fn within(&self, seconds: u64) -> Duration {
            let left = self.deadline.saturating_duration_since(Instant::now());
            Duration::from_secs(seconds).min(left)
        }
    }

    impl Earbuds for Link {
        /// Waits until the earbuds have described themselves, which they do as soon as the
        /// connection opens. Nothing is sent before that, so only Galaxy Buds ever get a command.
        /// The services and waits are those of the battery reader (galaxy_buds.cpp).
        fn connect(&mut self) -> Result<u8, String> {
            let mut pause = self.socket.take().is_some();
            let mut failures = Vec::new();
            for (name, service) in [
                ("Samsung service", SERVICE),
                ("serial port", SERIAL_PORT),
                ("Samsung service", SERVICE),
            ] {
                if std::mem::replace(&mut pause, true) {
                    std::thread::sleep(PAUSE);
                }
                if self.within(1) < Duration::from_secs(1) {
                    break;
                }
                let failure = match Socket::connect(self.address, service, None, self.within(4)) {
                    Ok(socket) => {
                        let mut received = heard(&[]);
                        let mode = socket.listen(self.within(3), |stream| {
                            received = heard(stream);
                            reported_mode(stream)
                        });
                        if let Some(mode) = mode {
                            self.socket = Some(socket);
                            return Ok(mode);
                        }
                        format!("connected, received {received}")
                    }
                    Err(code) => format!("not connected, error {code}"),
                };
                failures.push(format!("{name}: {failure}"));
            }
            Err(if failures.is_empty() {
                "no time left to connect".into()
            } else {
                failures.join("; ")
            })
        }

        fn ask(&mut self, mode: u8) -> Result<bool, String> {
            let socket = self.socket.as_ref().ok_or("not connected")?;
            if !socket.write(&frame(NOISE_CONTROLS, &[mode])) {
                return Err("the mode could not be sent".into());
            }
            let mut received = heard(&[]);
            let confirmed = socket.listen(Duration::from_secs(2), |stream| {
                received = heard(stream);
                reported_mode(stream).filter(|reported| *reported == mode)
            });
            self.received = received;
            Ok(confirmed.is_some())
        }
    }

    /// Reads the mode, or sets it and returns it once the earbuds report it.
    pub fn noise_mode(address: u64, wanted: Action) -> Result<Action, String> {
        // The battery reader can need up to 7 seconds for its first service.
        let _turn = Turn::wait(address, Duration::from_secs(8));
        // A read repeats by itself and must not keep the battery reader waiting; a click is worth
        // more tries.
        let seconds = if wanted == Action::ReadNoise { 7 } else { 15 };
        let mut link = Link {
            address,
            deadline: Instant::now() + Duration::from_secs(seconds),
            socket: None,
            received: String::new(),
        };
        let current = action(link.connect()?).ok_or("an unknown mode")?;
        if wanted == Action::ReadNoise || wanted == current {
            return Ok(current);
        }
        let mode = (0..=3)
            .find(|mode| action(*mode) == Some(wanted))
            .ok_or("not a noise mode")?;
        if set_mode(&mut link, mode)? {
            Ok(wanted)
        } else {
            Err(format!(
                "asked for {wanted:?} twice, still {current:?}, received {}",
                link.received
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings the earbuds send first, with the noise mode at its place.
    fn status(mode: u8) -> Vec<u8> {
        let mut payload = [0; 58];
        payload[..13].copy_from_slice(&[12, 0, 100, 100, 1, 1, 0x11, 70, 0, 0, 0, 0, mode]);
        frame(EXTENDED_STATUS_UPDATED, &payload)
    }

    #[test]
    fn a_mode_is_sent_in_a_samsung_frame() {
        // CRC-16/XMODEM of 78 01 is 0x91D1, sent low byte first.
        assert_eq!(
            frame(NOISE_CONTROLS, &[1]),
            [0xfd, 4, 0, 0x78, 1, 0xd1, 0x91, 0xdd]
        );
    }

    #[test]
    fn the_newest_complete_report_gives_the_mode() {
        assert_eq!(reported_mode(&[]), None);
        let mut stream = status(2);
        assert_eq!(reported_mode(&stream[..stream.len() - 1]), None);
        assert_eq!(reported_mode(&stream), Some(2));
        // A battery message says nothing about the mode; a touch on the earbuds does.
        stream.extend(frame(0x60, &[0, 90, 90, 1, 1, 0x11, 70]));
        assert_eq!(reported_mode(&stream), Some(2));
        stream.extend(frame(NOISE_CONTROLS_UPDATE, &[3, 0]));
        assert_eq!(reported_mode(&stream), Some(3));
    }

    /// Earbuds that miss the first commands, and may say nothing about the one they follow.
    struct Deaf {
        misses: u8,
        silent: bool,
        asked: u8,
        mode: u8,
    }

    impl Earbuds for Deaf {
        fn connect(&mut self) -> Result<u8, String> {
            Ok(self.mode)
        }

        fn ask(&mut self, mode: u8) -> Result<bool, String> {
            self.asked += 1;
            if self.asked <= self.misses {
                return Ok(false);
            }
            self.mode = mode;
            Ok(!self.silent)
        }
    }

    #[test]
    fn a_missed_command_is_sent_once_more() {
        for silent in [false, true] {
            for (misses, asked, set) in [(0, 1, true), (1, 2, true), (2, 2, false)] {
                let mut earbuds = Deaf {
                    misses,
                    silent,
                    asked: 0,
                    mode: 0,
                };
                assert_eq!(set_mode(&mut earbuds, 2), Ok(set));
                assert_eq!(earbuds.asked, asked);
            }
        }
    }

    #[test]
    fn an_acknowledged_mode_is_the_one_in_use() {
        let mut stream = status(0);
        // ACK of another message, then of NOISE_CONTROLS with the mode the earbuds use now.
        stream.extend(frame(ACKNOWLEDGED, &[0x88, 1]));
        assert_eq!(reported_mode(&stream), Some(0));
        stream.extend(frame(ACKNOWLEDGED, &[NOISE_CONTROLS, 1]));
        assert_eq!(reported_mode(&stream), Some(1));
        stream.extend(frame(ACKNOWLEDGED, &[NOISE_CONTROLS]));
        assert_eq!(reported_mode(&stream), Some(1));
    }

    #[test]
    fn a_failed_read_tells_what_was_heard() {
        assert_eq!(heard(&[]), "nothing");
        assert_eq!(heard(&[1, 2, 3]), "3 bytes that are no message");
        let mut stream = frame(0x60, &[0, 90, 90, 1, 1, 0x11, 70]);
        stream.extend(frame(ACKNOWLEDGED, &[NOISE_CONTROLS, 1]));
        assert_eq!(heard(&stream), "messages 60 42");
        // A log line is cut after 300 characters.
        assert!(heard(&stream.repeat(200)).len() < 120);
    }

    #[test]
    fn damaged_short_and_unknown_reports_are_ignored() {
        let mut damaged = status(1);
        damaged[15] ^= 1;
        assert_eq!(reported_mode(&damaged), None);
        // The start byte inside a damaged frame does not hide the next good one.
        damaged[4] = 0xfd;
        damaged.extend(status(1));
        assert_eq!(reported_mode(&damaged), Some(1));
        assert_eq!(
            reported_mode(&frame(EXTENDED_STATUS_UPDATED, &[1; 12])),
            None
        );
        assert_eq!(reported_mode(&frame(NOISE_CONTROLS_UPDATE, &[4])), None);
        assert_eq!(reported_mode(&frame(NOISE_CONTROLS_UPDATE, &[])), None);
    }

    #[test]
    fn only_galaxy_buds_with_these_messages_are_recognised() {
        for (name, adaptive) in [
            ("Galaxy Buds2 (5F2A)", false),
            ("Galaxy Buds2 Pro", false),
            ("Galaxy Buds FE (AB12)", false),
            ("Galaxy Buds3", false),
            ("Buds3 FE", false),
            // The name Samsung gives them with the owner's name in it, as in issue 20.
            ("Ahmed's Buds3 Pro", true),
            ("Ahmed’s Buds3 Pro", true),
            ("Galaxy Buds3 Pro (0C1D)", true),
            ("Galaxy Buds4", true),
            ("Galaxy Buds4 Pro", true),
        ] {
            assert_eq!(has_adaptive_mode(name), Some(adaptive), "{name}");
        }
        for name in [
            "",
            "Buds",
            "Galaxy Buds (2F10)",
            "Galaxy Buds+ (2F10)",
            "Galaxy Buds Live",
            "Galaxy Buds Pro",
            "Galaxy S24",
            "Redmi Buds 3 Pro",
            "OnePlus Buds 3",
            "HUAWEI FreeBuds 4",
            "HUAWEI FreeBuds Pro 4",
        ] {
            assert_eq!(has_adaptive_mode(name), None, "{name}");
        }
    }
}
