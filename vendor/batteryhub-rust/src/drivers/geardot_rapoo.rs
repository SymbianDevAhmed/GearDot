//! Battery-only Rapoo readers adapted from ferloom's Rapoo driver.
use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::drivers::sdi::container_of_interface;
use crate::hid::{HidColl, HidDev};
use crate::util::{Deadline, hex4, sleep_ms};

const VID: u16 = 0x24AE;
const VT3SE: u16 = 0x189F;
const VT3SE_STATUS: u8 = 0x06;
const VT3SE_SUBTYPE: u8 = 0x56;
const TRIGGER: [u8; 9] = [0, 0x80, 1, 0, 0, 0, 0, 0, 0x7E];

fn legacy(report: &[u8]) -> Option<i32> {
    match report {
        [0xBB, 0xB0, _, _, _, _, level @ 1..=100] => Some(i32::from(*level)),
        _ => None,
    }
}

pub fn decode_vt3se(r: &[u8]) -> Option<i32> {
    (r.len() >= 3 && r[0] == VT3SE_STATUS && r[1] == VT3SE_SUBTYPE && r[2] <= 100).then(|| r[2] as i32)
}

fn listen<T>(c: &HidColl, ms: u64, parse: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
    let d = HidDev::open_read_only(c)?;
    let end = Deadline::in_ms(ms);
    while !end.passed() {
        match d.read(end.left_ms()) {
            Some(r) => {
                if let Some(value) = parse(&r) {
                    return Some(value);
                }
            }
            None => sleep_ms(20), // timeout or read error: do not spin
        }
    }
    None
}

/// Asks a VT3SE for its level: one feature report out, one input report back.
fn read_vt3se(input: &HidColl, trigger: &HidColl, ms: u64) -> Option<i32> {
    let rx = HidDev::open_read_only(input).or_else(|| HidDev::open(input))?;
    let tx = HidDev::open_feature_only(trigger).or_else(|| HidDev::open(trigger))?;
    rx.flush();
    if !tx.set_feature(&TRIGGER) {
        return None;
    }
    let end = Deadline::in_ms(ms);
    while !end.passed() {
        if let Some(pct) = rx.read(end.left_ms()).and_then(|r| decode_vt3se(&r)) {
            return Some(pct);
        }
    }
    None
}

/// Pairs each input collection with the feature collection of the same interface (a dongle can
/// expose several), falling back to the only one when there is exactly one of each.
fn paired<'a>(inputs: &'a [HidColl], triggers: &'a [HidColl]) -> Vec<(&'a HidColl, &'a HidColl)> {
    if inputs.len() == 1 && triggers.len() == 1 {
        return vec![(&inputs[0], &triggers[0])];
    }
    let mut out = Vec::new();
    for input in inputs {
        let Some(ic) = container_of_interface(&input.path) else { continue };
        if let Some(trigger) = triggers.iter().find(|t| container_of_interface(&t.path).as_deref() == Some(ic.as_str())) {
            out.push((input, trigger));
        }
    }
    out
}

fn poll_vt3se(ctx: &mut PollContext) {
    if ctx.is_claimed(VID, VT3SE) {
        return;
    }
    let inputs = ctx.find(VID, VT3SE, |c| c.page() == 0xFF01 && c.usage() == 0x0001 && c.in_len() >= 8);
    let triggers = ctx.find(VID, VT3SE, |c| c.page() == 0xFF02 && c.usage() == 0x0001 && c.feat_len() == TRIGGER.len() as u16);
    let pairs = paired(&inputs, &triggers);
    if pairs.is_empty() {
        return;
    }
    let Some(percent) = pairs.iter().find_map(|(input, trigger)| read_vt3se(input, trigger, 2000)) else { return };
    ctx.add(
        DeviceStatus {
            key: "rapoo:vt3se".into(),
            name: "Rapoo VT3SE".into(),
            kind: DeviceKind::Mouse,
            via: "2.4 GHz receiver".into(),
            hw: Some((VID, VT3SE)),
            grace_sec: 1800,
            percent,
            ..Default::default()
        },
        VID,
        VT3SE,
    );
}

pub fn poll(ctx: &mut PollContext) {
    for (pid, name) in [(0x185A, "Rapoo VT9 PRO"), (0x1200, "Rapoo VT9 Air")] {
        if ctx.is_claimed(VID, pid) {
            continue;
        }
        let channels = ctx.find(VID, pid, |c| c.page() == 0xFF00 && c.usage() == 2 && c.in_len() == 7);
        if let Some(percent) = channels.iter().find_map(|c| listen(c, 3500, legacy)) {
            ctx.add(
                DeviceStatus {
                    key: format!("rapoo:{}", hex4(pid).to_lowercase()),
                    name: name.into(),
                    kind: DeviceKind::Mouse,
                    hw: Some((VID, pid)),
                    via: "2.4 GHz receiver".into(),
                    grace_sec: 1800,
                    percent,
                    ..Default::default()
                },
                VID,
                pid,
            );
        }
    }
    poll_vt3se(ctx);
}
