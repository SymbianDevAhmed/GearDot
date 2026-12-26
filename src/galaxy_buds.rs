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

/// The last noise mode in a stream of frames from the earbuds.
fn reported_mode(mut stream: &[u8]) -> Option<u8> {
    let mut last = None;
    while let Some(start) = stream.iter().position(|byte| *byte == 0xfd) {
        stream = &stream[start..];
        let Some((id, payload, rest)) = read_frame(stream) else {
            stream = &stream[1..];
            continue;
        };
        let mode = match id {
            EXTENDED_STATUS_UPDATED => payload.get(12),
            NOISE_CONTROLS_UPDATE => payload.first(),
            _ => None,
        };
        last = mode.copied().filter(|mode| *mode <= 3).or(last);
        stream = rest;
    }
    last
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

#[cfg(windows)]
pub mod windows {
    use super::{frame, reported_mode, NOISE_CONTROLS};
    use crate::{
        bt_serial::{Socket, Turn},
        earbud_actions::Action,
    };
    use std::time::Duration;

    /// Samsung's own serial service on Galaxy Buds2 and later.
    const SERVICE: u128 = 0x2e73a4ad_332d_41fc_90e2_16bef06523f2;

    fn action(mode: u8) -> Option<Action> {
        Some(match mode {
            0 => Action::Off,
            1 => Action::NoiseCancelling,
            2 => Action::Transparency,
            3 => Action::Adaptive,
            _ => return None,
        })
    }

    /// Reads the mode, or sets it and returns it once the earbuds report it.
    pub fn noise_mode(address: u64, wanted: Action) -> Option<Action> {
        // The earbuds describe themselves as soon as the connection opens. Nothing is sent before
        // that, so only Galaxy Buds ever get a command.
        let connect = || {
            let socket = Socket::open(address, SERVICE, None)?;
            let current = socket.listen(Duration::from_millis(2500), reported_mode)?;
            Some((socket, action(current)?))
        };
        let _turn = Turn::wait(address);
        let (socket, current) = connect()?;
        if wanted == Action::ReadNoise || wanted == current {
            return Some(current);
        }
        let mode = (0..=3).find(|mode| action(*mode) == Some(wanted))?;
        if !socket.write(&frame(NOISE_CONTROLS, &[mode])) {
            return None;
        }
        let confirmed = socket.listen(Duration::from_millis(800), |stream| {
            reported_mode(stream).filter(|reported| *reported == mode)
        });
        drop(socket);
        if confirmed.is_some() {
            return Some(wanted);
        }
        // They may change the mode without a report: connect again and read it.
        connect()
            .map(|(_, current)| current)
            .filter(|current| *current == wanted)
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
