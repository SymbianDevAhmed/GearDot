//! Battery-only reports for selected known devices.
//! Protocols cross-checked against Battery Hub's MIT-licensed HID drivers.
use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::{HidColl, HidDev};
use crate::util::{Deadline, sleep_ms};

type Value = (i32, bool);

#[derive(Clone, Copy)]
struct Profile {
    vid: u16,
    pid: u16,
    name: &'static str,
    via: &'static str,
    kind: DeviceKind,
    channel: fn(&HidColl) -> bool,
    read: fn(&HidColl) -> Option<Value>,
}

fn gamepad(c: &HidColl) -> bool {
    c.page() == 1 && matches!(c.usage(), 4 | 5)
}

fn exchange(c: &HidColl, request: &[u8], parse: impl Fn(&[u8]) -> Option<Value>) -> Option<Value> {
    if (c.out_len() as usize) < request.len() || c.in_len() == 0 {
        return None;
    }
    let dev = HidDev::open(c)?;
    dev.flush();
    if !dev.write(request) {
        return None;
    }
    let end = Deadline::in_ms(1200);
    while !end.passed() {
        let reply = dev.read(end.left_ms())?;
        if let Some(value) = parse(&reply) {
            return Some(value);
        }
    }
    None
}

fn joycon(c: &HidColl) -> Option<Value> {
    exchange(c, &[1, 1, 0, 1, 0x40, 0x40, 0, 1, 0x40, 0x40, 2], |r| {
        let [0x21 | 0x30, _, flags, ..] = r else { return None };
        let level = [10, 25, 50, 75, 100].get((flags >> 5) as usize)?;
        Some((*level, flags & 0x10 != 0))
    })
}

fn shield(c: &HidColl) -> Option<Value> {
    exchange(c, &[4, 7, 1], |r| match r {
        [3, 7, _, _, _, level @ 0..=5, ..] => Some((i32::from(*level) * 20, false)),
        _ => None,
    })
}

fn elecom(c: &HidColl) -> Option<Value> {
    let reply = HidDev::open_read_only(c).and_then(|d| d.get_input_report(3)).or_else(|| HidDev::open(c)?.get_input_report(3))?;
    match reply.as_slice() {
        [3, level @ 1..=100, ..] => Some((i32::from(*level), false)),
        _ => None,
    }
}

fn sora(c: &HidColl) -> Option<Value> {
    let dev = HidDev::open_feature_only(c).or_else(|| HidDev::open(c))?;
    let request = |command| {
        if !dev.set_feature(&[6, command, 0, 0, 1]) {
            return None;
        }
        for _ in 0..4 {
            sleep_ms(30);
            if let Some(reply) = dev.get_feature(6)
                && let [6, op, _, _, _, _, _, _, value, ..] = reply.as_slice()
                && *op == command
            {
                return Some(*value);
            }
        }
        None
    };
    let level = request(0x12)?;
    (1..=100).contains(&level).then(|| (i32::from(level), request(0x11) == Some(1)))
}

fn sabre(c: &HidColl) -> Option<Value> {
    let (endpoint, length) = if c.pid == 0x2B42 { (1, 513) } else { (0, 65) };
    if c.out_len() != length {
        return None;
    }
    exchange(c, &[0, endpoint, 1, 1, 2, 0x0F], |r| {
        // Windows strips the leading zero report ID for unnumbered replies.
        let [ep, _, 1, 2, 0, lo, hi, ..] = r else { return None };
        let tenths = u16::from_le_bytes([*lo, *hi]);
        (*ep == endpoint && (1..=1000).contains(&tenths)).then(|| (i32::from((tenths + 5) / 10), false))
    })
}

fn g325(c: &HidColl) -> Option<Value> {
    exchange(c, &[0x50, 0x23, 0x0B, 0, 3, 0x1A, 0, 3, 0, 7, 0x0A], |r| match r {
        [0x50, 0x23, 0x0B, _, _, 0x10, _, _, _, 7, _, _, level @ 1..=100, state, ..] => Some((i32::from(*level), *state == 2)),
        _ => None,
    })
}

fn holtek(c: &HidColl) -> Option<Value> {
    let rx = HidDev::open_read_only(c)?;
    let tx = HidDev::open_feature_only(c)?;
    rx.flush();
    if !tx.set_feature(&[0, 0x82, 0, 0, 0, 0, 0, 0, 0]) {
        return None;
    }
    let end = Deadline::in_ms(1500);
    while !end.passed() {
        let reply = rx.read(end.left_ms())?;
        if let [0x82, _, _, _, _, _, _, _, flags, ..] = reply.as_slice() {
            let level = flags & 0x7F;
            return (1..=100).contains(&level).then(|| (i32::from(level), flags & 0x80 != 0));
        }
    }
    None
}

fn nearlink(c: &HidColl) -> Option<Value> {
    exchange(c, &[5, 1, 0, 0x1A], |r| match r {
        [5, 1, 0, _, _, _, _, _, level @ 1..=100, charging, ..] => Some((i32::from(*level), *charging != 0)),
        _ => None,
    })
}

fn fusion2(c: &HidColl) -> Option<Value> {
    let dev = HidDev::open_feature_only(c).or_else(|| HidDev::open(c))?;
    let read_register = |register| {
        let mut request = [0u8; 65];
        request[2..5].copy_from_slice(&[8, register, 1]);
        request[63..].copy_from_slice(&(9 + u16::from(register)).to_le_bytes());
        if !dev.set_feature(&request) {
            return None;
        }
        for _ in 0..50 {
            sleep_ms(20);
            if let Some(reply) = dev.get_feature(0)
                && let [0, status, 8, echoed, _, _, _, value, ..] = reply.as_slice()
                && *echoed == register
            {
                match status {
                    1 => return Some(*value),
                    5 => return None,
                    _ => {}
                }
            }
        }
        None
    };
    let level = read_register(0x81)?;
    (1..=100).contains(&level).then(|| (i32::from(level), read_register(0x83) == Some(1)))
}

const PROFILES: &[Profile] = &[
    Profile { vid: 0x057E, pid: 0x2006, name: "Nintendo Joy-Con (L)", via: "Bluetooth", kind: DeviceKind::Gamepad, channel: gamepad, read: joycon },
    Profile { vid: 0x057E, pid: 0x2007, name: "Nintendo Joy-Con (R)", via: "Bluetooth", kind: DeviceKind::Gamepad, channel: gamepad, read: joycon },
    Profile { vid: 0x0955, pid: 0x7210, name: "NVIDIA SHIELD Controller", via: "Wireless", kind: DeviceKind::Gamepad, channel: gamepad, read: shield },
    Profile { vid: 0x0955, pid: 0x7214, name: "NVIDIA SHIELD Controller", via: "Wireless", kind: DeviceKind::Gamepad, channel: gamepad, read: shield },
    Profile {
        vid: 0x056E,
        pid: 0x00E5,
        name: "ELECOM BlueLED",
        via: "Bluetooth",
        kind: DeviceKind::Mouse,
        channel: |c| c.page() == 0x0C && c.usage() == 1 && c.in_len() == 8,
        read: elecom,
    },
    Profile {
        vid: 0x093A,
        pid: 0xEB02,
        name: "Ninjutso Sora V3",
        via: "2.4 GHz receiver",
        kind: DeviceKind::Mouse,
        channel: |c| c.page() == 0xFF01 && c.feat_len() == 16,
        read: sora,
    },
    Profile {
        vid: 0x093A,
        pid: 0xE010,
        name: "Ninjutso Sora V3",
        via: "USB cable",
        kind: DeviceKind::Mouse,
        channel: |c| c.page() == 0xFF01 && c.feat_len() == 16,
        read: sora,
    },
    Profile {
        vid: 0x1B1C,
        pid: 0x2B42,
        name: "Corsair SABRE v3 PRO",
        via: "2.4 GHz receiver",
        kind: DeviceKind::Mouse,
        channel: |c| c.page() == 0xFF42 && c.usage() == 1,
        read: sabre,
    },
    Profile {
        vid: 0x1B1C,
        pid: 0x2B43,
        name: "Corsair SABRE v3 PRO",
        via: "USB cable",
        kind: DeviceKind::Mouse,
        channel: |c| c.page() == 0xFF42 && c.usage() == 1,
        read: sabre,
    },
    Profile {
        vid: 0x046D,
        pid: 0x0B21,
        name: "Logitech G325 LIGHTSPEED",
        via: "2.4 GHz receiver",
        kind: DeviceKind::Headset,
        channel: |c| c.page() == 0xFFA0 && c.usage() == 1 && c.iface == 3 && c.out_len() == 64,
        read: g325,
    },
];

const ATK_HOLTEK: &[(u16, &str)] = &[(0x10F0, "ATK 1K Dongle"), (0x10F1, "ATK 8K Dongle"), (0x1178, "ATK 8K Nano Dongle")];

const ATK_NEARLINK: &[(u16, &str)] = &[
    (0x108B, "ATK X1 NearLink"),
    (0x108C, "ATK X1 NearLink"),
    (0x1179, "ATK 8K NearLink Dongle"),
    (0x11B5, "ATK A9 Ultimate NearLink"),
    (0x1156, "ATK F1 NearLink"),
];

const PULSAR_FUSION2: &[(u16, &str)] = &[
    (0x5402, "Pulsar Fusion2"),
    (0x5403, "Pulsar Fusion2"),
    (0x5404, "Pulsar Fusion2 8K"),
    (0x3401, "Pulsar Fusion2"),
    (0x3409, "Pulsar Fusion2"),
    (0x3410, "Pulsar Fusion2"),
];

pub fn poll(ctx: &mut PollContext) {
    let new_mice = ATK_HOLTEK
        .iter()
        .map(|&(pid, name)| Profile {
            vid: 0x373B,
            pid,
            name,
            via: "2.4 GHz receiver",
            kind: DeviceKind::Mouse,
            channel: |c| c.page() == 0xFF10 && c.usage() == 1 && c.feat_len() == 9,
            read: holtek,
        })
        .chain(ATK_NEARLINK.iter().map(|&(pid, name)| Profile {
            vid: 0x373B,
            pid,
            name,
            via: "Wireless",
            kind: DeviceKind::Mouse,
            channel: |c| matches!(c.page(), 0xFFB1 | 0xFFB2) && c.out_len() == 64,
            read: nearlink,
        }))
        .chain(PULSAR_FUSION2.iter().map(|&(pid, name)| Profile {
            vid: 0x3710,
            pid,
            name,
            via: if pid >= 0x5400 { "2.4 GHz receiver" } else { "USB cable" },
            kind: DeviceKind::Mouse,
            channel: |c| c.iface == 3 && c.feat_len() == 65,
            read: fusion2,
        }));
    for p in PROFILES.iter().copied().chain(new_mice) {
        if ctx.is_claimed(p.vid, p.pid) || crate::device::is_ignored(p.vid, p.pid) {
            continue;
        }
        let Some((percent, charging)) = ctx.find(p.vid, p.pid, p.channel).iter().find_map(p.read) else { continue };
        ctx.add(
            DeviceStatus {
                key: format!("{:04x}:{:04x}", p.vid, p.pid),
                name: p.name.into(),
                via: p.via.into(),
                kind: p.kind,
                hw: Some((p.vid, p.pid)),
                percent,
                charging,
                ..Default::default()
            },
            p.vid,
            p.pid,
        );
    }
}
