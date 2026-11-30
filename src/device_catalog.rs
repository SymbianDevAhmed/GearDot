//! The bundled catalogue names observed hardware and selects compiled readers.
use crate::preferences::InputKind;
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) enum Reader {
    #[default]
    Inventory,
    G435,
    MadR,
    DualSenseUsb,
}

#[derive(Deserialize)]
pub(crate) struct Profile {
    pub id: String,
    pub name: String,
    pub kind: InputKind,
    #[serde(default)]
    pub receiver: bool,
    #[serde(default)]
    pub reader: Reader,
}

impl Profile {
    pub(crate) fn matches_kind(&self, kind: InputKind) -> bool {
        self.kind == kind
            || (self.kind == InputKind::Other
                && matches!(kind, InputKind::Mouse | InputKind::Keyboard))
    }
}

pub(crate) fn usb_is_receiver(profile: Option<&Profile>, names: &[Option<&str>]) -> bool {
    profile.map_or_else(
        || {
            names
                .iter()
                .flatten()
                .any(|name| crate::usb_inventory::is_receiver(name))
        },
        |profile| profile.receiver,
    )
}

fn catalog() -> &'static [Profile] {
    static CATALOG: OnceLock<Vec<Profile>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/devices/catalog.json"))
            .expect("bundled device catalogue is valid")
    })
}

pub(crate) fn lookup(vid: u16, pid: u16) -> Option<&'static Profile> {
    let id = format!("{vid:04X}:{pid:04X}");
    catalog().iter().find(|profile| profile.id == id)
}

pub(crate) fn usb_ids(instance: &str) -> Option<(u16, u16)> {
    let ids = instance.strip_prefix(r"usb\vid_")?;
    let (vid, ids) = ids.split_once("&pid_")?;
    let pid = ids.get(..4)?;
    Some((
        u16::from_str_radix(vid, 16).ok()?,
        u16::from_str_radix(pid, 16).ok()?,
    ))
}

fn contains_model(name: &str, model: &[&str]) -> bool {
    let words: Vec<_> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.windows(model.len()).any(|words| {
        words
            .iter()
            .zip(model)
            .all(|(found, expected)| found.eq_ignore_ascii_case(expected))
    })
}

pub(crate) fn is_tac75_he(name: &str) -> bool {
    contains_model(name, &["TAC75", "HE"])
}

pub(crate) fn is_abkoncore_b780(name: &str) -> bool {
    contains_model(name, &["B780"])
}

fn is_gamesir_g7_se(name: &str) -> bool {
    contains_model(name, &["GameSir", "G7", "SE"])
}

pub(crate) fn is_redragon_g821(name: &str) -> bool {
    contains_model(name, &["G821"]) || contains_model(name, &["Tophis"])
}

pub(crate) fn is_wired_only(kind: InputKind, ids: (u16, u16), name: &str) -> bool {
    match (kind, ids) {
        (InputKind::Keyboard, (0x3151, 0x502d)) => is_tac75_he(name),
        // Other Xbox-compatible devices may share this USB ID.
        (InputKind::Gamepad, (0x045e | 0x3537, _)) => is_gamesir_g7_se(name),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_usb_ids_require_an_explicit_model_name() {
        let akko = (0x3151, 0x502d);
        assert!(lookup(akko.0, akko.1).is_none());
        assert!(is_wired_only(InputKind::Keyboard, akko, "Akko TAC75 HE"));
        assert!(!is_wired_only(InputKind::Keyboard, akko, "Akko Keyboard"));
        assert!(!is_wired_only(
            InputKind::Keyboard,
            akko,
            "MonsGeek FUN60 Pro"
        ));
        let xbox = (0x045e, 0x02ff);
        assert!(is_wired_only(
            InputKind::Gamepad,
            xbox,
            "GameSir-G7 SE Controller for Xbox"
        ));
        assert!(!is_wired_only(
            InputKind::Gamepad,
            xbox,
            "Controller (Xbox One For Windows)"
        ));
        assert!(!is_wired_only(InputKind::Gamepad, xbox, "GameSir G7 Pro"));
        assert!(is_redragon_g821("Redragon G821 Tophis Gamepad"));
        assert!(is_redragon_g821("Redragon Tophis"));
        assert!(is_redragon_g821("Controller (G821)"));
        assert!(!is_redragon_g821("Redragon G8210"));
        assert!(!is_redragon_g821("Redragon G812"));
        assert!(is_abkoncore_b780("Speakers (ABKONCORE B780)"));
        assert!(!is_abkoncore_b780("USB Audio Device"));
        assert!(!is_abkoncore_b780("B7800"));
    }

    #[test]
    fn catalogue_uses_unique_exact_hardware_ids() {
        let mut ids = std::collections::BTreeSet::new();
        for profile in catalog() {
            let (vid, pid) = profile.id.split_once(':').unwrap();
            assert_eq!((vid.len(), pid.len()), (4, 4));
            let key = (
                u16::from_str_radix(vid, 16).unwrap(),
                u16::from_str_radix(pid, 16).unwrap(),
            );
            assert!(ids.insert(key));
            let record = lookup(key.0, key.1).unwrap();
            assert!(!record.name.is_empty());
            if record.reader == Reader::DualSenseUsb {
                assert_eq!(record.kind, InputKind::Gamepad);
                assert!(!record.receiver);
            }
        }
        assert!(lookup(0x046d, 0x0acb).is_none());
        assert!(lookup(0x37d7, 0x2502).is_none()); // Flydigi shares it between cable and receiver.
        assert!(lookup(0x05ac, 0x024f).is_none()); // Also used by an Apple USB keyboard.
        assert_eq!(
            usb_ids(r"usb\vid_046d&pid_0adf\private"),
            Some((0x046d, 0x0adf))
        );
    }

    #[test]
    fn profiles_distinguish_verified_cables_from_receivers() {
        for (receiver, cable, kind) in [
            ((0x0b05, 0x1b84), (0x0b05, 0x1b82), InputKind::Headset),
            ((0x373b, 0x11cb), (0x373b, 0x11ca), InputKind::Headset),
            ((0x1e71, 0x2101), (0x1e71, 0x2129), InputKind::Mouse),
            ((0x3710, 0x5406), (0x3710, 0x3415), InputKind::Mouse),
            ((0x3554, 0xf58a), (0x3554, 0xf58c), InputKind::Mouse),
            ((0x320f, 0x5088), (0x320f, 0x5055), InputKind::Keyboard),
            ((0x3837, 0x4245), (0x3837, 0x418c), InputKind::Mouse),
        ] {
            let receiver = lookup(receiver.0, receiver.1).unwrap();
            let cable = lookup(cable.0, cable.1).unwrap();
            assert!(receiver.matches_kind(kind));
            assert!(cable.matches_kind(kind));
            assert!(usb_is_receiver(Some(receiver), &[Some("USB device")]));
            assert!(!usb_is_receiver(Some(cable), &[Some("Wireless receiver")]));
        }
        assert!(usb_is_receiver(None, &[Some("Wireless receiver")]));
        assert!(!usb_is_receiver(None, &[Some("Wireless mouse")]));
    }

    #[test]
    fn shared_keychron_receivers_apply_to_mice_and_keyboards() {
        for pid in [0xd030, 0xd031] {
            let profile = lookup(0x3434, pid).unwrap();
            assert!(profile.matches_kind(InputKind::Mouse));
            assert!(profile.matches_kind(InputKind::Keyboard));
            assert!(!profile.matches_kind(InputKind::Gamepad));
            assert!(!profile.matches_kind(InputKind::Headset));
        }
    }
}
