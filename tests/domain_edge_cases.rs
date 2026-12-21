//! Edge-case tests for the hardware-independent domain logic.
//! None of these tests need Windows, USB or Bluetooth hardware.
use wireless_battery_monitor::{
    battery::{BatteryError, BatteryReading, Connection, DeviceKind},
    hid_calibration::{confirm, Candidate, Field},
    history::{estimate_hours, minutes_until_full, Sample},
    mouse::MadRProtocol,
    protocol::G435Protocol,
};

// ---------- Voltage curve ----------

#[test]
fn voltage_curve_never_decreases_across_the_full_range() {
    let mut previous = 0;
    for mv in 2500..=4500u16 {
        let level = BatteryReading::from_voltage(mv).unwrap().percentage();
        assert!(level >= previous, "level dropped at {mv} mV");
        assert!(level <= 100, "level above 100 at {mv} mV");
        previous = level;
    }
}

#[test]
fn voltage_curve_hits_every_calibration_point_exactly() {
    let points = [
        (3400, 0),
        (3500, 5),
        (3550, 10),
        (3600, 15),
        (3650, 25),
        (3700, 35),
        (3750, 45),
        (3800, 55),
        (3850, 62),
        (3900, 70),
        (3950, 75),
        (4000, 80),
        (4050, 85),
        (4100, 90),
        (4150, 95),
        (4200, 100),
    ];
    for (mv, expected) in points {
        assert_eq!(
            BatteryReading::from_voltage(mv).unwrap().percentage(),
            expected,
            "{mv} mV"
        );
    }
}

#[test]
fn voltage_boundaries_are_inclusive_and_clamped() {
    assert_eq!(
        BatteryReading::from_voltage(2499),
        Err(BatteryError::InvalidVoltage)
    );
    assert_eq!(
        BatteryReading::from_voltage(4501),
        Err(BatteryError::InvalidVoltage)
    );
    assert_eq!(
        BatteryReading::from_voltage(0),
        Err(BatteryError::InvalidVoltage)
    );
    assert_eq!(
        BatteryReading::from_voltage(u16::MAX),
        Err(BatteryError::InvalidVoltage)
    );
    assert_eq!(BatteryReading::from_voltage(2500).unwrap().percentage(), 0);
    assert_eq!(BatteryReading::from_voltage(3399).unwrap().percentage(), 0);
    assert_eq!(
        BatteryReading::from_voltage(4201).unwrap().percentage(),
        100
    );
    assert_eq!(
        BatteryReading::from_voltage(4500).unwrap().percentage(),
        100
    );
}

#[test]
fn voltage_readings_are_marked_as_estimates_without_charge_state() {
    let reading = BatteryReading::from_voltage(3861).unwrap();
    assert!(reading.estimated());
    assert_eq!(reading.charging(), None);
    assert_eq!(reading.connection(), Connection::Unknown);
    assert_eq!(reading.usb_ids(), None);
}

#[test]
fn reported_readings_validate_both_level_and_voltage() {
    let ok = BatteryReading::from_reported(4000, 100, true).unwrap();
    assert!(!ok.estimated());
    assert_eq!(ok.charging(), Some(true));
    assert_eq!(
        BatteryReading::from_reported(4000, 101, false),
        Err(BatteryError::InvalidVoltage)
    );
    assert_eq!(
        BatteryReading::from_reported(2499, 50, false),
        Err(BatteryError::InvalidVoltage)
    );
    assert_eq!(
        BatteryReading::from_reported(4501, 50, false),
        Err(BatteryError::InvalidVoltage)
    );
}

#[test]
fn builders_keep_connection_and_usb_ids() {
    let reading = BatteryReading::from_voltage(3900)
        .unwrap()
        .with_connection(Connection::Dongle)
        .with_usb_ids(0x373B, 0x1040);
    assert_eq!(reading.connection(), Connection::Dongle);
    assert_eq!(reading.usb_ids(), Some((0x373B, 0x1040)));
    assert_eq!(reading.percentage(), 70);
}

#[test]
fn connection_labels_and_device_kinds_are_consistent() {
    assert_eq!(Connection::default(), Connection::Unknown);
    assert_eq!(Connection::Usb.label(), "USB");
    for (position, kind) in DeviceKind::ALL.into_iter().enumerate() {
        assert_eq!(kind.index(), position);
        assert!(kind.profile_id().starts_with("usb:"));
        assert!(!kind.name().is_empty());
    }
}

// ---------- G435 protocol ----------

fn g435_reply(voltage: u16, marker_at: usize) -> Vec<u8> {
    let mut reply = vec![0u8; 64];
    reply[marker_at..marker_at + 6].copy_from_slice(&[0, 7, 0, 6, 0x85, 0]);
    reply[marker_at + 6..marker_at + 8].copy_from_slice(&voltage.to_le_bytes());
    reply
}

#[test]
fn g435_finds_the_marker_at_the_last_possible_position() {
    assert_eq!(
        G435Protocol::parse_voltage(&g435_reply(3861, 56)),
        Ok(Some(3861))
    );
}

#[test]
fn g435_rejects_out_of_range_voltage_after_a_valid_marker() {
    assert_eq!(
        G435Protocol::parse_voltage(&g435_reply(5000, 8)),
        Err(BatteryError::InvalidVoltage)
    );
    assert_eq!(
        G435Protocol::parse_voltage(&g435_reply(0, 8)),
        Err(BatteryError::InvalidVoltage)
    );
}

#[test]
fn g435_ignores_reports_with_the_wrong_length_or_report_id() {
    let reply = g435_reply(3861, 8);
    assert_eq!(G435Protocol::parse_voltage(&reply[..63]), Ok(None));
    let mut too_long = reply.clone();
    too_long.extend_from_slice(&[0, 0]);
    assert_eq!(G435Protocol::parse_voltage(&too_long), Ok(None));
    let mut numbered = vec![5];
    numbered.extend_from_slice(&reply);
    assert_eq!(G435Protocol::parse_voltage(&numbered), Ok(None));
    assert_eq!(G435Protocol::parse_voltage(&[]), Ok(None));
}

#[test]
fn g435_frames_have_a_zero_report_id_and_declared_body_length() {
    for (report, delay) in G435Protocol::setup() {
        assert_eq!(report[0], 0);
        assert!(usize::from(report[2]) <= 60);
        assert!(delay > 0);
    }
    let request = G435Protocol::battery_request();
    assert_eq!(request[1], 0x80);
    assert_eq!(request[2], 7);
}

// ---------- MAD R protocol ----------

#[test]
fn mad_r_request_checksum_sums_to_0x55() {
    let request = MadRProtocol::request();
    let sum = request
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    assert_eq!(sum, 0x55);
}

#[test]
fn mad_r_ignores_short_and_malformed_frames() {
    assert_eq!(MadRProtocol::parse(&[]), Ok(None));
    assert_eq!(
        MadRProtocol::parse(&[8, 4, 0, 0, 0, 0, 55, 0, 0x0f]),
        Ok(None)
    );
    // Charge flag must be 0 or 1.
    assert_eq!(
        MadRProtocol::parse(&[8, 4, 0, 0, 0, 0, 55, 2, 0x0f, 0xc6]),
        Ok(None)
    );
}

#[test]
fn mad_r_out_of_range_voltage_is_skipped_not_fatal() {
    // 0x1388 = 5000 mV. One malformed frame must not abort the read loop.
    assert_eq!(
        MadRProtocol::parse(&[8, 4, 0, 0, 0, 0, 55, 0, 0x13, 0x88]),
        Ok(None)
    );
}

#[test]
fn mad_r_reads_big_endian_voltage_and_discharging_state() {
    let reading = MadRProtocol::parse(&[8, 4, 0, 0, 0, 0, 12, 0, 0x0e, 0x10])
        .unwrap()
        .unwrap();
    assert_eq!(reading.millivolts(), 3600);
    assert_eq!(reading.percentage(), 12);
    assert_eq!(reading.charging(), Some(false));
}

// ---------- HID calibration ----------

const FIELD: Field = Field {
    channel: 7,
    report: 3,
    length: 8,
    offset: 4,
};

#[test]
fn field_validity_boundaries() {
    assert!(Field {
        length: 2,
        offset: 1,
        ..FIELD
    }
    .valid());
    assert!(Field {
        length: 128,
        offset: 127,
        ..FIELD
    }
    .valid());
    assert!(!Field {
        length: 1,
        offset: 0,
        ..FIELD
    }
    .valid());
    assert!(!Field {
        length: 129,
        offset: 1,
        ..FIELD
    }
    .valid());
    assert!(
        !Field { offset: 0, ..FIELD }.valid(),
        "offset 0 is the report id"
    );
    assert!(
        !Field { offset: 8, ..FIELD }.valid(),
        "offset must be inside the frame"
    );
}

#[test]
fn field_level_requires_exact_length_and_report_id() {
    assert_eq!(FIELD.level(&[3, 0, 0, 0, 64, 0, 0, 0]), Some(64));
    assert_eq!(FIELD.level(&[3, 0, 0, 0, 64, 0, 0]), None);
    assert_eq!(FIELD.level(&[3, 0, 0, 0, 64, 0, 0, 0, 0]), None);
    assert_eq!(FIELD.level(&[2, 0, 0, 0, 64, 0, 0, 0]), None);
    assert_eq!(FIELD.level(&[3, 0, 0, 0, 100, 0, 0, 0]), Some(100));
    assert_eq!(FIELD.level(&[3, 0, 0, 0, 101, 0, 0, 0]), None);
}

#[test]
fn confirmation_needs_a_change_of_at_least_five_points() {
    let first = [Candidate {
        field: FIELD,
        value: 40,
    }];
    let at = |value| {
        [Candidate {
            field: FIELD,
            value,
        }]
    };
    assert_eq!(confirm((40, &first), (45, &at(45))), Some(FIELD));
    assert_eq!(confirm((40, &first), (35, &at(35))), Some(FIELD));
    assert_eq!(confirm((40, &first), (44, &at(44))), None);
    assert_eq!(confirm((40, &first), (101, &at(101))), None);
}

#[test]
fn confirmation_requires_the_field_to_match_both_references() {
    let first = [Candidate {
        field: FIELD,
        value: 40,
    }];
    // Field present in the second capture but with a different value.
    assert_eq!(
        confirm(
            (40, &first),
            (
                60,
                &[Candidate {
                    field: FIELD,
                    value: 59
                }]
            )
        ),
        None
    );
    // Field missing from the second capture.
    let other = Field { offset: 5, ..FIELD };
    assert_eq!(
        confirm(
            (40, &first),
            (
                60,
                &[Candidate {
                    field: other,
                    value: 60
                }]
            )
        ),
        None
    );
    // Invalid field geometry is never confirmed.
    let invalid = Field { offset: 0, ..FIELD };
    assert_eq!(
        confirm(
            (
                40,
                &[Candidate {
                    field: invalid,
                    value: 40
                }]
            ),
            (
                60,
                &[Candidate {
                    field: invalid,
                    value: 60
                }]
            )
        ),
        None
    );
}

// ---------- Discharge and charge forecasts ----------

fn sample(at: u64, percent: u8, charging: Option<bool>) -> Sample {
    Sample {
        at,
        percent,
        millivolts: 3800,
        charging,
    }
}

/// Three hours of steady discharge: 1% every 5 minutes, from 90% to 54%.
fn steady_discharge() -> Vec<Sample> {
    (0..=36u64)
        .map(|step| sample(step * 300, 90 - step as u8, Some(false)))
        .collect()
}

#[test]
fn steady_discharge_produces_the_linear_estimate() {
    let samples = steady_discharge();
    let now = samples.last().unwrap().at;
    let hours = estimate_hours(&samples, now).unwrap();
    // 12% per hour with 54% left = 4.5 hours.
    assert!((hours - 4.5).abs() < 1e-9, "got {hours}");
}

#[test]
fn discharge_estimate_expires_when_the_last_sample_is_stale() {
    let samples = steady_discharge();
    let last = samples.last().unwrap().at;
    assert!(estimate_hours(&samples, last + 180).is_some());
    assert!(estimate_hours(&samples, last + 181).is_none());
    assert!(
        estimate_hours(&samples, last - 1).is_none(),
        "clock went backwards"
    );
}

#[test]
fn discharge_estimate_needs_two_hours_and_a_real_drop() {
    let short: Vec<_> = steady_discharge().into_iter().take(20).collect();
    let now = short.last().unwrap().at;
    assert!(
        estimate_hours(&short, now).is_none(),
        "under two hours of data"
    );

    let flat: Vec<_> = (0..=36u64)
        .map(|step| sample(step * 300, 80, Some(false)))
        .collect();
    assert!(estimate_hours(&flat, flat.last().unwrap().at).is_none());

    assert!(estimate_hours(&[], 0).is_none());
}

#[test]
fn discharge_estimate_stops_at_a_data_gap() {
    let mut samples = steady_discharge();
    // A 20-minute gap near the end leaves too little uninterrupted data.
    for later in samples.iter_mut().skip(30) {
        later.at += 1200;
    }
    let now = samples.last().unwrap().at;
    assert!(estimate_hours(&samples, now).is_none());
}

#[test]
fn charge_estimate_uses_the_recent_charging_rate() {
    // 1% every 2 minutes from 50% to 65% over 30 minutes.
    let samples: Vec<_> = (0..=15u64)
        .map(|step| sample(step * 120, 50 + step as u8, Some(true)))
        .collect();
    let now = samples.last().unwrap().at;
    // 35% left at 15% per 30 minutes = 70 minutes.
    assert_eq!(minutes_until_full(&samples, now), Some(70));
}

#[test]
fn charge_estimate_is_withheld_when_not_charging_full_or_stale() {
    let charging: Vec<_> = (0..=15u64)
        .map(|step| sample(step * 120, 50 + step as u8, Some(true)))
        .collect();
    let now = charging.last().unwrap().at;
    assert!(minutes_until_full(&charging, now + 181).is_none());

    let mut unplugged = charging.clone();
    unplugged.last_mut().unwrap().charging = Some(false);
    assert!(minutes_until_full(&unplugged, now).is_none());

    let mut full = charging.clone();
    full.last_mut().unwrap().percent = 100;
    assert!(minutes_until_full(&full, now).is_none());

    assert!(minutes_until_full(&[], 0).is_none());
}
