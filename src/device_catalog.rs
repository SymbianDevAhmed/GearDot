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

/// How far a catalogue entry has been confirmed on real hardware.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Status {
    /// Tested with GearDot on the physical device; `evidence` says how.
    Verified,
    /// Reported working by an upstream reader or a user report; `evidence` links it.
    Reported,
    /// Listed from published IDs only. No hardware confirmation yet.
    #[default]
    Unverified,
}

impl Status {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Verified => "Verified",
            Self::Reported => "Reported",
            Self::Unverified => "Unverified",
        }
    }
}

/// One USB endpoint (a receiver or a cable) in the bundled registry.
#[derive(Deserialize)]
pub(crate) struct Profile {
    /// The exact USB vendor and product ID, `VVVV:PPPP`.
    pub id: String,
    /// The display name used when Windows only supplies a generic name.
    pub name: String,
    pub kind: InputKind,
    /// The battery readers' own names for this USB ID are replaced by `name`: several brands use
    /// it, or the readers disagree, and each different name would be listed as another device.
    #[serde(default)]
    pub name_wins: bool,
    #[serde(default)]
    pub receiver: bool,
    #[serde(default)]
    pub reader: Reader,
    /// Stable model code shared by every endpoint of one model. Derived from `name` when absent.
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub model: Option<String>,
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub status: Status,
    /// What the status rests on: a test date and firmware, or a link to a report.
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub evidence: Option<String>,
    /// Other names the same hardware is sold or enumerated under.
    #[serde(default)]
    #[cfg_attr(not(test), allow(dead_code))]
    pub aliases: Vec<String>,
}

impl Profile {
    /// The stable model code, for example `vxe-mad-r-series` for all three MAD R endpoints.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn model_id(&self) -> String {
        self.model.clone().unwrap_or_else(|| slug(&self.name))
    }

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

#[cfg_attr(not(test), allow(dead_code))]
fn slug(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_owned()
}

/// Words that say what a device is without saying which device it is.
const GENERIC_WORDS: &[&str] = &[
    "2",
    "4",
    "4g",
    "2.4",
    "2.4g",
    "2.4ghz",
    "1k",
    "4k",
    "8k",
    "adapter",
    "bluetooth",
    "composite",
    "device",
    "dongle",
    "dual",
    "gaming",
    "ghz",
    "hid",
    "input",
    "keyboard",
    "mini",
    "mode",
    "mouse",
    "nano",
    "optical",
    "receiver",
    "rf",
    "the",
    "usb",
    "wireless",
];

/// True for names such as "USB Receiver", "2.4G Wireless Mouse" or "HID-compliant mouse".
pub(crate) fn generic_name(name: &str) -> bool {
    if generic_gamepad_name(name) {
        return true;
    }
    let lower = name.trim().to_ascii_lowercase();
    let mut words = lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .map(|word| word.trim_matches('.'))
        .filter(|word| !word.is_empty())
        .peekable();
    words.peek().is_none() || words.all(|word| GENERIC_WORDS.contains(&word))
}

/// The name Windows gives any pad that uses its Xbox 360 driver. Only Microsoft's own pads are
/// really called that, so on another vendor's USB ID it says nothing about the model.
pub(crate) fn borrowed_xbox_name(vid: u16, name: &str) -> bool {
    vid != 0x045e
        && name
            .trim()
            .to_ascii_lowercase()
            .starts_with("xbox 360 controller")
}

pub(crate) fn generic_gamepad_name(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    [
        "hid-compliant",
        "usb input device",
        "usb composite",
        "hid keyboard",
        "hid mouse",
        "standard ps/2",
        "usb controller",
        "controller (xbox",
        "xinput compatible",
        "xinput controller",
        "xbox gaming device",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
        || matches!(
            name.as_str(),
            "controller" | "game controller" | "gamepad" | "usb gamepad"
        )
}

/// Every name source for one HID device, best first.
#[derive(Default)]
pub(crate) struct NameSources<'a> {
    /// The name the game-controller API reports.
    pub raw: Option<&'a str>,
    /// Friendly, bus-reported and driver names from the Windows device tree, nearest node first.
    pub windows: &'a [String],
    /// The HID product string.
    pub product: Option<&'a str>,
    /// The registry name for the exact USB ID.
    pub catalog: Option<&'a str>,
    /// A model confirmed by a name rule, such as the Akko TAC75 HE.
    pub confirmed: Option<&'a str>,
    /// Shown when nothing else names the device.
    pub fallback: &'a str,
    /// The USB vendor ID, or 0 when unknown.
    pub vid: u16,
}

/// Picks the display name: a specific name from the device or Windows, then the registry name,
/// then any generic name, so a "USB Receiver" never hides a known model.
pub(crate) fn display_name<'a>(sources: &NameSources<'a>) -> &'a str {
    let generic = |name: &str| generic_name(name) || borrowed_xbox_name(sources.vid, name);
    let specific = |name: &Option<&'a str>| name.filter(|name| !generic(name));
    let windows_specific = sources
        .windows
        .iter()
        .map(String::as_str)
        .find(|name| !generic(name));
    let windows_any = sources
        .windows
        .iter()
        .map(String::as_str)
        .find(|name| !name.trim().is_empty());
    specific(&sources.raw)
        .or(windows_specific)
        .or(specific(&sources.product))
        .or(sources.catalog)
        .or(sources.confirmed)
        .or(sources.raw.filter(|name| !generic_gamepad_name(name)))
        .or(windows_any.filter(|name| !generic_gamepad_name(name)))
        .or(sources.product)
        .or(sources.raw)
        .unwrap_or(sources.fallback)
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
    fn generic_names_are_recognised_without_hiding_brand_names() {
        for generic in [
            "USB Receiver",
            "2.4G Wireless Receiver",
            "2.4 GHz Wireless Receiver",
            "Wireless Mouse",
            "Gaming Mouse",
            "USB Gaming Keyboard",
            "Nano Receiver",
            "HID-compliant mouse",
            "USB Input Device",
            "   ",
        ] {
            assert!(generic_name(generic), "{generic:?} should be generic");
        }
        for specific in [
            "VXE 8K Receiver",
            "Pulsar X2",
            "Keychron Link",
            "Logitech G Pro Wireless",
            "ATK Mercury",
            "Razer Viper V3 Pro",
        ] {
            assert!(!generic_name(specific), "{specific:?} names a product");
        }
    }

    fn windows(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn registry_name_replaces_a_generic_windows_name() {
        let names = windows(&["USB Receiver", "HID-compliant mouse"]);
        let sources = NameSources {
            windows: &names,
            product: Some("2.4G Mouse"),
            catalog: Some("VXE MAD R series"),
            fallback: "USB mouse",
            vid: 0,
            ..NameSources::default()
        };
        assert_eq!(display_name(&sources), "VXE MAD R series");
    }

    #[test]
    fn a_specific_device_name_wins_over_the_registry_family_name() {
        let names = windows(&["USB Receiver", "Razer Viper V3 Pro"]);
        let sources = NameSources {
            windows: &names,
            catalog: Some("Razer wireless receiver"),
            fallback: "USB mouse",
            vid: 0,
            ..NameSources::default()
        };
        assert_eq!(display_name(&sources), "Razer Viper V3 Pro");
        let sources = NameSources {
            product: Some("Logitech G Pro Wireless"),
            catalog: Some("Logitech LIGHTSPEED receiver"),
            fallback: "USB mouse",
            vid: 0,
            ..NameSources::default()
        };
        assert_eq!(display_name(&sources), "Logitech G Pro Wireless");
    }

    #[test]
    fn another_vendors_pad_is_not_named_after_the_xbox_driver() {
        let windows = windows(&["Xbox 360 Controller for Windows"]);
        let name = |vid, pid| {
            display_name(&NameSources {
                raw: Some("Xbox 360 Controller for Windows"),
                windows: &windows,
                product: None,
                catalog: lookup(vid, pid).map(|profile| profile.name.as_str()),
                confirmed: None,
                fallback: "USB controller",
                vid,
            })
        };
        assert_eq!(name(0x3537, 0x100b), "GameSir Cyclone 2");
        assert_eq!(name(0x045e, 0x028e), "Xbox 360 Controller for Windows");
        // Without a registry entry, the Windows name is still better than none.
        assert_eq!(name(0x3537, 0xffff), "Xbox 360 Controller for Windows");
    }

    #[test]
    fn unknown_devices_keep_their_windows_name_or_the_fallback() {
        let names = windows(&["Wireless Mouse"]);
        let sources = NameSources {
            windows: &names,
            fallback: "USB mouse",
            vid: 0,
            ..NameSources::default()
        };
        assert_eq!(display_name(&sources), "Wireless Mouse");
        let names = windows(&["HID-compliant mouse"]);
        let sources = NameSources {
            windows: &names,
            fallback: "USB mouse",
            vid: 0,
            ..NameSources::default()
        };
        assert_eq!(display_name(&sources), "USB mouse");
        let sources = NameSources {
            product: Some("2.4G Mouse"),
            fallback: "USB mouse",
            vid: 0,
            ..NameSources::default()
        };
        assert_eq!(display_name(&sources), "2.4G Mouse");
    }

    #[test]
    fn controller_names_skip_xbox_compatibility_labels() {
        let names = windows(&["Xbox Gaming Device", "GameSir G7 Pro"]);
        let sources = NameSources {
            raw: Some("Controller (Xbox One For Windows)"),
            windows: &names,
            fallback: "USB controller",
            vid: 0,
            ..NameSources::default()
        };
        assert_eq!(display_name(&sources), "GameSir G7 Pro");
        // With nothing better, the controller API's own label is kept, as before.
        let sources = NameSources {
            raw: Some("Controller (Xbox One For Windows)"),
            fallback: "USB controller",
            vid: 0,
            ..NameSources::default()
        };
        assert_eq!(display_name(&sources), "Controller (Xbox One For Windows)");
    }

    #[test]
    fn a_mouse_on_a_receiver_many_brands_use_is_not_named_after_one_of_them() {
        // Its receiver, and the mouse itself on its cable.
        for (pid, product) in [
            (0xfa7c, "2.4G Wireless Receiver"),
            (0xfa7b, "2.4G Dual Mode Mouse"),
        ] {
            let names = windows(&["USB Input Device", product]);
            let sources = NameSources {
                windows: &names,
                product: Some(product),
                catalog: lookup(0x25a7, pid).map(|profile| profile.name.as_str()),
                fallback: "USB mouse",
                vid: 0x25a7,
                ..NameSources::default()
            };
            assert_eq!(display_name(&sources), "Wireless gaming mouse");
        }
    }

    #[test]
    fn a_name_rule_applies_when_windows_only_has_generic_names() {
        let names = windows(&["USB Input Device"]);
        let sources = NameSources {
            windows: &names,
            product: Some("USB Keyboard"),
            confirmed: Some("Akko TAC75 HE"),
            fallback: "USB keyboard",
            vid: 0,
            ..NameSources::default()
        };
        assert_eq!(display_name(&sources), "Akko TAC75 HE");
    }

    #[test]
    fn every_registry_model_has_one_code_one_kind_and_justified_status() {
        let mut kinds = std::collections::BTreeMap::new();
        for profile in catalog() {
            assert_eq!(profile.name.trim(), profile.name, "{}", profile.id);
            assert!(
                profile.name_wins || !generic_name(&profile.name),
                "{} has a generic name",
                profile.id
            );
            let model = profile.model_id();
            assert!(!model.is_empty());
            assert!(
                model
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{model}"
            );
            let kind = *kinds.entry(model.clone()).or_insert(profile.kind);
            assert_eq!(kind, profile.kind, "{model} mixes device kinds");
            if profile.status != Status::Unverified {
                assert!(
                    profile
                        .evidence
                        .as_deref()
                        .is_some_and(|e| !e.trim().is_empty()),
                    "{} needs evidence for its status",
                    profile.id
                );
            }
            for alias in &profile.aliases {
                assert!(
                    !alias.trim().is_empty(),
                    "{} has an empty alias",
                    profile.id
                );
            }
        }
    }

    fn render_registry() -> String {
        use std::collections::BTreeMap;
        use std::fmt::Write;
        struct Model<'a> {
            name: &'a str,
            receivers: Vec<&'a str>,
            cables: Vec<&'a str>,
            reader: Reader,
            status: Status,
            endpoints: usize,
            verified: usize,
        }
        let sections = [
            (InputKind::Mouse, "Mice"),
            (InputKind::Keyboard, "Keyboards"),
            (InputKind::Other, "Mice and keyboards on shared receivers"),
            (InputKind::Headset, "Headsets and earbuds"),
            (InputKind::Gamepad, "Controllers"),
        ];
        let mut models: BTreeMap<String, Model> = BTreeMap::new();
        for profile in catalog() {
            let model = models.entry(profile.model_id()).or_insert(Model {
                name: &profile.name,
                receivers: Vec::new(),
                cables: Vec::new(),
                reader: profile.reader,
                status: profile.status,
                endpoints: 0,
                verified: 0,
            });
            model.endpoints += 1;
            if profile.status == Status::Verified {
                model.verified += 1;
            }
            if profile.receiver {
                model.receivers.push(&profile.id);
            } else {
                model.cables.push(&profile.id);
            }
            if profile.reader != Reader::Inventory {
                model.reader = profile.reader;
            }
            // A model is only as confirmed as its least confirmed endpoint.
            if profile.status == Status::Unverified
                || (profile.status == Status::Reported && model.status == Status::Verified)
            {
                model.status = profile.status;
            }
        }
        let count = |status| {
            models
                .values()
                .filter(|model| {
                    model.status == status && (status == Status::Verified || model.verified == 0)
                })
                .count()
        };
        let partly = models
            .values()
            .filter(|model| model.verified > 0 && model.status != Status::Verified)
            .count();
        let mut out = String::new();
        let _ = write!(
            out,
            "# Device registry\n\n\
             This page is generated from `assets/devices/catalog.json`. Do not edit it by hand: \
             run `GEARDOT_UPDATE_DOCS=1 cargo test` after changing the catalogue.\n\n\
             The registry holds {} USB endpoints for {} models. {} models are verified on \
             hardware, {} more are partly verified, {} are reported working and {} are \
             unverified.\n\n\
             - **Model code** is shared by every receiver and cable of one model.\n\
             - **Battery** names GearDot's built-in reader. *Shared readers* means the bundled \
             BatteryHub, W.D.B.M or HeadsetControl readers, or Windows, supply the level; \
             see [Device compatibility](device-support.md).\n\
             - **Status**: *Verified* was tested with GearDot on the device, *Reported* has an \
             upstream or user report, and *Unverified* is listed from published IDs only. \
             *Partly verified* means some of the model's USB IDs were tested.\n\n\
             Bluetooth devices are identified by radio identity and are not listed here.\n",
            catalog().len(),
            models.len(),
            count(Status::Verified),
            partly,
            count(Status::Reported),
            count(Status::Unverified),
        );
        for (kind, title) in sections {
            let mut rows: Vec<_> = models
                .iter()
                .filter(|(_, model)| {
                    catalog()
                        .iter()
                        .find(|profile| profile.name == model.name)
                        .is_some_and(|profile| profile.kind == kind)
                })
                .collect();
            if rows.is_empty() {
                continue;
            }
            rows.sort_by_key(|(_, model)| model.name.to_ascii_lowercase());
            let _ = write!(
                out,
                "\n## {title}\n\n| Model | Model code | Receiver IDs | Cable IDs | Battery | Status |\n|---|---|---|---|---|---|\n"
            );
            for (code, model) in rows {
                let ids = |ids: &[&str]| {
                    if ids.is_empty() {
                        "—".to_owned()
                    } else {
                        ids.iter()
                            .map(|id| format!("`{id}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                };
                let reader = match model.reader {
                    Reader::Inventory => "Shared readers",
                    Reader::G435 => "GearDot G435",
                    Reader::MadR => "GearDot MAD R",
                    Reader::DualSenseUsb => "GearDot DualSense USB",
                };
                let status = if model.verified > 0 && model.status != Status::Verified {
                    format!(
                        "Partly verified ({} of {})",
                        model.verified, model.endpoints
                    )
                } else {
                    model.status.label().to_owned()
                };
                let _ = writeln!(
                    out,
                    "| {} | `{code}` | {} | {} | {reader} | {status} |",
                    model.name,
                    ids(&model.receivers),
                    ids(&model.cables),
                );
            }
        }
        out
    }

    #[test]
    fn registry_page_matches_the_catalogue() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/device-registry.md");
        let expected = render_registry();
        if std::env::var_os("GEARDOT_UPDATE_DOCS").is_some() {
            std::fs::write(path, &expected).unwrap();
        }
        let actual = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            actual.replace("\r\n", "\n") == expected,
            "docs/device-registry.md is out of date: run GEARDOT_UPDATE_DOCS=1 cargo test"
        );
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
