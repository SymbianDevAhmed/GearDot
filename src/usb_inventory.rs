use crate::battery::Connection;
use crate::preferences::{local_id, InputBattery, InputKind, InputPeripheral, InputStatus};
use std::collections::BTreeMap;

pub(crate) struct UsbInterface {
    pub identity: String,
    pub container: Option<String>,
    pub kind: InputKind,
    pub name: String,
    pub product_name: bool,
    /// The registry lists this USB ID as this kind of device.
    pub catalogued: bool,
    pub receiver: bool,
    pub bus: Connection,
    pub wired: bool,
    pub primary: bool,
    pub usb_ids: Option<(u16, u16)>,
    pub battery: Option<InputBattery>,
}

fn priority(interface: &UsbInterface) -> (bool, bool, bool, bool, bool, bool, u8) {
    let name = interface.name.to_ascii_lowercase();
    let named_kind = interface.product_name
        && match interface.kind {
            InputKind::Keyboard => name.contains("keyboard"),
            InputKind::Mouse => name.contains("mouse"),
            InputKind::Gamepad => ["controller", "gamepad", "joystick"]
                .iter()
                .any(|word| name.contains(word)),
            InputKind::Headset => name.contains("headset") || name.contains("headphone"),
            InputKind::Other => false,
        };
    let fallback = match interface.kind {
        InputKind::Keyboard => 0,
        InputKind::Mouse => 1,
        InputKind::Gamepad => 2,
        InputKind::Headset => 3,
        InputKind::Other => 4,
    };
    (
        interface.battery.is_some(),
        interface.wired,
        interface.product_name && !generic_composite(&name),
        interface.catalogued || named_kind,
        interface.product_name,
        interface.primary,
        fallback,
    )
}

pub(crate) fn generic_composite(name: &str) -> bool {
    name.contains("composite")
        && (name.contains("2.4g") || name.contains("2.4 g") || name.starts_with("usb composite"))
}

pub(crate) fn is_receiver(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("dongle") || name.contains("receiver") || name.contains("wireless adapter")
}

/// How many of a HID device's ancestors, nearest first, belong to the device itself. The rest are
/// the hubs it is plugged into, whose names and identities are not the device's.
pub(crate) fn own_node_count<'a>(ancestors: impl IntoIterator<Item = &'a str>) -> usize {
    let mut device = None;
    ancestors
        .into_iter()
        .take_while(|id| {
            if id.starts_with(r"hid\") {
                return device.is_none();
            }
            // One USB device can span several nodes: its interfaces, then the device itself.
            let ids = crate::device_catalog::usb_ids(id);
            ids.is_some() && *device.get_or_insert(ids) == ids
        })
        .count()
}

pub(crate) fn physical_bus<'a>(
    hid_bus: Connection,
    ancestors: impl IntoIterator<Item = &'a str>,
) -> Connection {
    // The closest transport wins. A Bluetooth radio can itself be a USB device.
    for id in ancestors {
        let enumerator = id.split('\\').next().unwrap_or_default();
        match enumerator {
            "bthenum" | "bthle" | "bthledevice" | "bth" | "bthhf" => {
                return Connection::Bluetooth;
            }
            "usb" if id.starts_with(r"usb\vid_") => {
                return if hid_bus == Connection::Bluetooth {
                    hid_bus
                } else {
                    Connection::Usb
                };
            }
            _ => {}
        }
    }
    hid_bus
}

pub(crate) fn collapse_interfaces(interfaces: Vec<UsbInterface>) -> Vec<InputPeripheral> {
    let mut devices = BTreeMap::<String, UsbInterface>::new();
    for interface in interfaces {
        if devices
            .get(&interface.identity)
            .is_none_or(|existing| priority(&interface) > priority(existing))
        {
            devices.insert(interface.identity.clone(), interface);
        }
    }
    // A generic composite interface describes the USB transport. It cannot
    // identify the peripheral attached to it and would appear as another card.
    devices
        .into_values()
        .filter(|device| !generic_composite(&device.name.to_ascii_lowercase()))
        .map(|device| InputPeripheral {
            container: device.container,
            earbuds: None,
            // Preserve the existing profile key for the selected interface.
            id: local_id(
                "hid-",
                format!("{}:{:?}", device.identity, device.kind).as_bytes(),
            ),
            status: if device.wired {
                InputStatus::WiredOnly
            } else if device.bus == Connection::Bluetooth {
                InputStatus::Bluetooth
            } else if device.bus == Connection::Usb && device.receiver {
                InputStatus::Receiver
            } else if device.bus == Connection::Usb {
                InputStatus::Usb
            } else {
                InputStatus::Unknown
            },
            connection_override: None,
            name: device.name,
            kind: device.kind,
            usb_ids: device.usb_ids,
            battery: device.battery,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn akko(identity: &str, kind: InputKind) -> UsbInterface {
        UsbInterface {
            identity: identity.into(),
            container: None,
            kind,
            name: "Akko Keyboard".into(),
            product_name: true,
            catalogued: false,
            receiver: false,
            bus: Connection::Usb,
            wired: false,
            primary: false,
            usb_ids: None,
            battery: None,
        }
    }

    #[test]
    fn keyboard_mouse_collection_does_not_create_a_duplicate_card() {
        let devices = collapse_interfaces(vec![
            akko("same", InputKind::Mouse),
            akko("same", InputKind::Keyboard),
        ]);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].kind, InputKind::Keyboard);
        assert_eq!(devices[0].name, "Akko Keyboard");
    }

    #[test]
    fn a_hub_does_not_lend_its_name_to_the_devices_behind_it() {
        // Reported with a Cyclone 2 and a keyboard receiver shown as "USB2.1 Hub".
        let hub = r"usb\vid_05e3&pid_0610\5";
        let receiver = [
            r"hid\vid_25a7&pid_fa17&mi_00\1",
            r"usb\vid_25a7&pid_fa17&mi_00\2",
            r"usb\vid_25a7&pid_fa17\3",
            hub,
            r"usb\root_hub30\4",
        ];
        assert_eq!(own_node_count(receiver), 3);
        let simple = [r"hid\vid_1&pid_2\1", r"usb\vid_0001&pid_0002\3", hub];
        assert_eq!(own_node_count(simple), 2);
        assert_eq!(own_node_count([r"hid\x\1", r"bthledevice\y\2"]), 1);
    }

    #[test]
    fn a_pads_xbox_node_belongs_to_the_same_usb_device() {
        let pad = [
            r"hid\vid_3537&pid_100b&ig_00\1",
            r"usb\vid_3537&pid_100b&ig_00\2",
            r"usb\vid_3537&pid_100b\3",
            r"usb\vid_05e3&pid_0610\5",
        ];
        assert_eq!(own_node_count(pad), 3);
        // Pads on one Xbox 360 wireless receiver have IDs of their own and stay separate.
        let wireless = [
            r"hid\vid_045e&pid_02a1&ig_00\1",
            r"usb\vid_045e&pid_02a1&ig_00\2",
            r"usb\vid_045e&pid_0719\3",
        ];
        assert_eq!(own_node_count(wireless), 2);
    }

    #[test]
    fn a_catalogued_controller_is_not_listed_as_its_keyboard_interface() {
        // A Cyclone 2 (3537:100B) also has keyboard and mouse interfaces, and its own name does
        // not say "controller".
        let make = |kind, name: &str, primary, catalogued| UsbInterface {
            name: name.into(),
            primary,
            catalogued,
            ..akko("pad", kind)
        };
        let windows = "Xbox 360 Controller for Windows";
        let devices = collapse_interfaces(vec![
            make(InputKind::Keyboard, windows, true, false),
            make(InputKind::Mouse, windows, false, false),
            make(InputKind::Gamepad, "GameSir Cyclone 2", false, true),
        ]);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].name, "GameSir Cyclone 2");
        assert_eq!(devices[0].kind, InputKind::Gamepad);
    }

    #[test]
    fn distinct_physical_devices_can_share_a_model_name() {
        let devices = collapse_interfaces(vec![
            akko("first", InputKind::Keyboard),
            akko("second", InputKind::Keyboard),
        ]);
        assert_eq!(devices.len(), 2);
        assert_ne!(devices[0].id, devices[1].id);
    }

    #[test]
    fn usb_receiver_is_classified_separately_from_a_wired_input() {
        assert!(!is_receiver("2.4G Wireless Gamepad"));
        assert!(is_receiver("2.4G Gamepad Receiver"));
        let receiver = UsbInterface {
            name: "USB Receiver".into(),
            receiver: true,
            ..akko("receiver", InputKind::Mouse)
        };
        let devices = collapse_interfaces(vec![receiver, akko("keyboard", InputKind::Keyboard)]);
        assert_eq!(
            devices
                .iter()
                .find(|device| device.name == "USB Receiver")
                .unwrap()
                .status,
            InputStatus::Receiver
        );
        assert_eq!(
            devices
                .iter()
                .find(|device| device.name == "Akko Keyboard")
                .unwrap()
                .status,
            InputStatus::Usb
        );
    }

    #[test]
    fn devnode_ancestry_distinguishes_usb_from_bluetooth_and_virtual_inputs() {
        assert_eq!(
            physical_bus(
                Connection::Unknown,
                [r"hid\vid_0001", r"bthledevice\dev_123", r"usb\vid_0002"]
            ),
            Connection::Bluetooth
        );
        assert_eq!(
            physical_bus(Connection::Unknown, [r"hid\vid_0001", r"usb\vid_0002"]),
            Connection::Usb
        );
        assert_eq!(
            physical_bus(Connection::Unknown, [r"root\virtual_hid"]),
            Connection::Unknown
        );
        assert_eq!(
            physical_bus(Connection::Bluetooth, [r"usb\vid_0002"]),
            Connection::Bluetooth
        );
    }

    #[test]
    fn model_name_does_not_determine_connection() {
        let make = |identity, bus, receiver| UsbInterface {
            name: "Example Wireless Pro".into(),
            bus,
            receiver,
            ..akko(identity, InputKind::Mouse)
        };
        let devices = collapse_interfaces(vec![
            make("a", Connection::Usb, false),
            make("b", Connection::Bluetooth, false),
            make("c", Connection::Usb, true),
            make("d", Connection::Unknown, false),
        ]);
        assert_eq!(
            devices
                .iter()
                .map(InputPeripheral::connection)
                .collect::<Vec<_>>(),
            [
                Connection::Usb,
                Connection::Bluetooth,
                Connection::Dongle,
                Connection::Unknown
            ]
        );
    }

    #[test]
    fn last_battery_does_not_follow_a_controller_to_a_different_connection() {
        let [mut device] = collapse_interfaces(vec![akko("endpoint", InputKind::Gamepad)])
            .try_into()
            .ok()
            .unwrap();
        let previous = device.clone();
        assert!(device.retains_battery_from(&previous));
        device.connection_override = Some(Connection::Dongle);
        assert!(!device.retains_battery_from(&previous));
        device.connection_override = None;
        device.status = InputStatus::WiredOnly;
        assert!(!device.retains_battery_from(&previous));
        device.status = InputStatus::Usb;
        device.id = "xinput-0".into();
        assert!(!device.retains_battery_from(&device));
    }

    #[test]
    fn generic_composite_entries_do_not_create_extra_cards() {
        let generic = |identity| UsbInterface {
            name: "2.4G Composite Devic".into(),
            ..akko(identity, InputKind::Keyboard)
        };
        let devices = collapse_interfaces(vec![
            generic("same"),
            generic("unmatched"),
            akko("same", InputKind::Keyboard),
        ]);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].name, "Akko Keyboard");
    }
}
