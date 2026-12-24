//! Soundcore Life P2 Mini (A3944), documented by OpenSCQ30's model-specific state reader.
use wireless_battery_monitor::preferences::{EarbudBatteries, PartBattery};

fn state_response(stream: &[u8]) -> Option<EarbudBatteries> {
    stream.windows(9).enumerate().find_map(|(offset, header)| {
        if header[..7] != [0x09, 0xff, 0, 0, 1, 1, 1] {
            return None;
        }
        let length = usize::from(u16::from_le_bytes([header[7], header[8]]));
        let frame = stream.get(offset..offset + length)?;
        let (&expected, data) = frame.split_last()?;
        if data.iter().copied().fold(0u8, u8::wrapping_add) != expected {
            return None;
        }
        let [host @ 0..=1, connected @ 0..=1, left, right, left_charging, right_charging] =
            *data.get(9..15)?
        else {
            return None;
        };
        let part = |side, level, charging| {
            if level > 5 || (connected == 0 && host != side) {
                return None;
            }
            Some(PartBattery {
                percent: level * 20,
                charging: charging == 1,
                estimated: true,
            })
        };
        let parts = EarbudBatteries {
            left: part(0, left, left_charging),
            right: part(1, right, right_charging),
            case: None,
        };
        (parts != EarbudBatteries::default()).then_some(parts)
    })
}

// A common Soundcore two-component reply. K20i has no captured PC reply yet.
fn dual_level_response(stream: &[u8]) -> Option<EarbudBatteries> {
    stream.windows(12).find_map(|frame| {
        if frame[..9] != [9, 255, 0, 0, 1, 1, 3, 12, 0]
            || frame[..11].iter().copied().fold(0u8, u8::wrapping_add) != frame[11]
            || !frame[9..11]
                .iter()
                .all(|level| *level <= 5 || *level == 255)
        {
            return None;
        }
        let part = |level: u8| {
            (level <= 5).then(|| PartBattery {
                percent: level * 20,
                charging: false,
                estimated: true,
            })
        };
        let parts = EarbudBatteries {
            left: part(frame[9]),
            right: part(frame[10]),
            case: None,
        };
        (parts != EarbudBatteries::default()).then_some(parts)
    })
}

#[cfg(windows)]
pub mod windows {
    use super::{dual_level_response, state_response, EarbudBatteries};
    use crate::bt_serial::{Socket, SERIAL_PORT};
    use windows::{
        Devices::Bluetooth::{BluetoothCacheMode, BluetoothDevice},
        Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    };
    use wireless_battery_monitor::preferences::normalized_device_name;

    const QUERY: &[u8] = &[0x08, 0xee, 0, 0, 0, 1, 1, 0x0a, 0, 2];
    const READ_DUAL: &[u8] = &[8, 0xee, 0, 0, 0, 1, 3, 10, 0, 4];
    const VENDOR: u128 = 0x0cf12d31_fac3_4553_bd80_d6832e700000;
    const MASK: u128 = 0xffffffff_ffff_ffff_ffff_fffffff00000;

    pub fn is_supported(name: &str) -> bool {
        matches!(
            normalized_device_name(name).as_str(),
            "soundcorelifep2mini" | "lifep2mini" | "soundcorek20i" | "k20i"
        )
    }

    fn vendor_service(address: u64) -> Option<u128> {
        let device = BluetoothDevice::FromBluetoothAddressAsync(address)
            .ok()?
            .get()
            .ok()?;
        let services = device
            .GetRfcommServicesWithCacheModeAsync(BluetoothCacheMode::Cached)
            .ok()?
            .get()
            .ok()?
            .Services()
            .ok()?;
        (0..services.Size().ok()?)
            .filter_map(|index| {
                let id = services.GetAt(index).ok()?.ServiceId().ok()?.Uuid().ok()?;
                Some(id.to_u128())
            })
            .find(|id| id & MASK == VENDOR)
    }

    pub fn probe(address: u64, name: &str) -> Option<EarbudBatteries> {
        wireless_battery_monitor::devices::keep_runtime_loaded();
        let vendor = if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok() {
            let service = vendor_service(address);
            unsafe { RoUninitialize() };
            service
        } else {
            None
        };
        vendor.into_iter().chain([SERIAL_PORT]).find_map(|service| {
            let socket = Socket::open(address, service, None)?;
            if normalized_device_name(name).ends_with("k20i") {
                socket.exchange(READ_DUAL, dual_level_response)
            } else {
                socket.exchange(QUERY, state_response)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(body: [u8; 6]) -> Vec<u8> {
        let mut packet = vec![9, 255, 0, 0, 1, 1, 1, 16, 0];
        packet.extend(body);
        packet.push(packet.iter().copied().fold(0u8, u8::wrapping_add));
        packet
    }

    #[test]
    fn dual_request_accepts_two_stepped_levels_but_no_overall_value() {
        let sample = [9, 255, 0, 0, 1, 1, 3, 12, 0, 3, 4, 0x20];
        assert_eq!(
            dual_level_response(&sample).unwrap().summary(),
            "L ~60% · R ~80%"
        );
        assert!(dual_level_response(&sample[..11]).is_none());
    }

    #[test]
    fn stepped_reads_are_labelled_estimates_and_do_not_create_a_case_reading() {
        let parts = state_response(&fixture([0, 1, 4, 3, 0, 1])).unwrap();
        assert_eq!(parts.summary(), "L ~80% · R ~60% ⚡");
        assert!(parts.case.is_none());
    }

    #[test]
    fn ignores_missing_bud_and_rejects_corrupt_or_incomplete_packets() {
        let mut packet = fixture([1, 0, 255, 5, 0, 0]);
        assert!(state_response(&packet[..packet.len() - 1]).is_none());
        assert_eq!(state_response(&packet).unwrap().summary(), "R ~100%");
        packet[14] ^= 1;
        assert!(state_response(&packet).is_none());
    }
}
