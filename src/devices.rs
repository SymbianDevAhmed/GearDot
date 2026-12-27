//! The device factory keeps protocol-specific construction out of the UI.
use crate::battery::{BatteryError, BatteryReading, BatterySource, Connection, DeviceKind};
use crate::{
    device_catalog::{self, generic_gamepad_name, Reader},
    mouse::MadRReceiver,
    receiver::G435Receiver,
};
use std::mem::size_of;
use windows_sys::{
    core::GUID,
    Win32::Devices::{DeviceAndDriverInstallation::*, Properties::*},
};

mod audio;

pub fn adapter(kind: DeviceKind) -> Box<dyn BatterySource> {
    match kind {
        DeviceKind::Headset => Box::new(G435Receiver::new()),
        DeviceKind::Mouse => Box::new(MadRReceiver),
    }
}

pub fn read(kind: DeviceKind) -> Result<BatteryReading, BatteryError> {
    adapter(kind).read_battery().map(|reading| match kind {
        DeviceKind::Headset => reading.with_connection(Connection::Dongle),
        DeviceKind::Mouse => reading,
    })
}

/// Keeps the Windows Runtime loaded for as long as this process runs.
///
/// Each scan runs on its own thread and leaves COM at the end. When no other thread uses COM,
/// Windows then unloads its libraries, but the `windows` crate still holds pointers into them, so
/// the next scan crashed: <https://github.com/microsoft/windows-rs/issues/1169>.
pub fn keep_runtime_loaded() {
    static KEPT: std::sync::Once = std::sync::Once::new();
    KEPT.call_once(|| {
        // Never released, on purpose: Windows cleans up when the process ends.
        let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
    });
}

pub struct InputScan {
    pub devices: Vec<crate::preferences::InputPeripheral>,
    pub hid_error: Option<String>,
    pub audio_error: Option<String>,
}

/// Enumerate connected inputs using Windows capabilities and HID descriptors.
pub fn connected_inputs() -> InputScan {
    use crate::preferences::{InputKind, InputPeripheral, InputStatus};
    use crate::usb_inventory::{collapse_interfaces, physical_bus, UsbInterface};
    use hidapi::HidApi;
    use windows_sys::Win32::UI::Input::XboxController::*;

    keep_runtime_loaded();
    let (mut devices, audio_error) = match audio::connected_headsets() {
        Ok(headsets) => (headsets, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    let controller_start = devices.len();
    for slot in 0..4 {
        let mut capabilities: XINPUT_CAPABILITIES = unsafe { std::mem::zeroed() };
        let mut state: XINPUT_STATE = unsafe { std::mem::zeroed() };
        if unsafe { XInputGetState(slot, &mut state) } != 0
            || unsafe { XInputGetCapabilities(slot, XINPUT_FLAG_GAMEPAD, &mut capabilities) } != 0
        {
            continue;
        }
        let wireless = capabilities.Flags & XINPUT_CAPS_WIRELESS != 0;
        let mut battery: XINPUT_BATTERY_INFORMATION = unsafe { std::mem::zeroed() };
        let status =
            if unsafe { XInputGetBatteryInformation(slot, BATTERY_DEVTYPE_GAMEPAD, &mut battery) }
                != 0
            {
                InputStatus::Unknown
            } else {
                match battery.BatteryType {
                    BATTERY_TYPE_WIRED => InputStatus::Wired,
                    BATTERY_TYPE_DISCONNECTED => continue,
                    BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH if wireless => {
                        match battery.BatteryLevel {
                            BATTERY_LEVEL_EMPTY => InputStatus::Empty,
                            BATTERY_LEVEL_LOW => InputStatus::Low,
                            BATTERY_LEVEL_MEDIUM => InputStatus::Medium,
                            BATTERY_LEVEL_FULL => InputStatus::Full,
                            _ => InputStatus::Unknown,
                        }
                    }
                    _ => InputStatus::Unknown,
                }
            };
        devices.push(InputPeripheral {
            container: None,
            earbuds: None,
            id: format!("xinput-{slot}"),
            name: format!("XInput controller {}", slot + 1),
            kind: InputKind::Gamepad,
            status,
            connection_override: (status != InputStatus::Wired && wireless)
                .then_some(Connection::Wireless),
            usb_ids: None,
            battery: None,
        });
    }
    let controller_end = devices.len();

    let api = match HidApi::new() {
        Ok(api) => api,
        Err(error) => {
            return InputScan {
                devices,
                hid_error: Some(error.to_string()),
                audio_error,
            }
        }
    };
    let mut interfaces = Vec::new();
    let controller_names = raw_controller_names();
    let mut passive_reads = 0;
    let mut xinput_devices = std::collections::BTreeMap::new();
    for device in api.device_list() {
        if device.usage_page() != 1 {
            continue;
        }
        let (kind, fallback) = match device.usage() {
            2 => (InputKind::Mouse, "USB mouse"),
            6 => (InputKind::Keyboard, "USB keyboard"),
            4 | 5 => (InputKind::Gamepad, "USB controller"),
            _ => continue,
        };
        let path = device.path().to_string_lossy().to_ascii_lowercase();
        let instance = hid_instance_id(&path);
        let nodes: Vec<_> = instance
            .as_deref()
            .into_iter()
            .flat_map(ancestors)
            .collect();
        let bus = physical_bus(hid_bus(device), nodes.iter().map(|(_, id)| id.as_str()));
        // Connected Bluetooth devices are enumerated independently by radio identity.
        if bus == Connection::Bluetooth {
            continue;
        }
        let is_xinput_interface = kind == InputKind::Gamepad && path.contains("&ig_");
        let product_name = device
            .product_string()
            .map(str::trim)
            .filter(|name| !name.is_empty());
        let ids = (device.vendor_id(), device.product_id());
        let profile = device_catalog::lookup(ids.0, ids.1);
        let reader = profile.map_or(Reader::Inventory, |profile| profile.reader);
        // The monitor publishes these devices only when their existing reader confirms presence.
        if matches!(reader, Reader::G435 | Reader::MadR) {
            continue;
        }
        // A laptop's own touchpad and keyboard have no battery to show. Keep the built-in controller
        // of a handheld console, and known models, in case a PC wrongly calls a USB port internal.
        if kind != InputKind::Gamepad
            && profile.is_none()
            && nodes
                .first()
                .and_then(|(node, _)| container_bytes(*node))
                .is_some_and(|bytes| crate::preferences::is_computer_container(&bytes))
        {
            continue;
        }
        let own_nodes =
            crate::usb_inventory::own_node_count(nodes.iter().map(|(_, id)| id.as_str()));
        let own_nodes = &nodes[..own_nodes];
        let whole_device = |id: &String| id.starts_with(r"usb\vid_") && !id.contains("&mi_");
        let usb = own_nodes
            .last()
            .filter(|(_, id)| whole_device(id))
            .or_else(|| nodes.iter().find(|(_, id)| whole_device(id)));
        if usb.as_ref().is_some_and(|(_, id)| {
            let audio_id = crate::preferences::local_id("audio-", id.as_bytes());
            devices.iter().any(|device| device.id == audio_id)
        }) {
            continue;
        }
        let bus_name = usb
            .as_ref()
            .and_then(|(node, _)| node_string(*node, &DEVPKEY_Device_BusReportedDeviceDesc));
        let product_name = product_name
            .filter(|name| !crate::usb_inventory::generic_composite(&name.to_ascii_lowercase()))
            .or(bus_name.as_deref())
            .or(product_name);
        let profile = profile.filter(|profile| profile.matches_kind(kind));
        let windows_names: Vec<String> = own_nodes
            .iter()
            .flat_map(|(node, _)| {
                [
                    node_string(*node, &DEVPKEY_Device_FriendlyName),
                    node_string(*node, &DEVPKEY_Device_BusReportedDeviceDesc),
                    node_string(*node, &DEVPKEY_Device_DeviceDesc),
                ]
            })
            .flatten()
            .collect();
        let windows_name = windows_names
            .iter()
            .find(|name| !generic_gamepad_name(name))
            .cloned();
        let raw_name = (kind == InputKind::Gamepad)
            .then(|| controller_names.get(&ids))
            .flatten()
            .and_then(Option::as_deref);
        let tac75_name = (kind == InputKind::Keyboard && ids == (0x3151, 0x502d))
            .then(|| {
                [product_name, bus_name.as_deref()]
                    .into_iter()
                    .flatten()
                    .find(|name| device_catalog::is_tac75_he(name))
            })
            .flatten()
            .map(|_| "Akko TAC75 HE");
        let name = device_catalog::display_name(&device_catalog::NameSources {
            raw: raw_name,
            windows: &windows_names,
            product: product_name,
            catalog: profile.map(|profile| profile.name.as_str()),
            confirmed: tac75_name,
            fallback,
            vid: ids.0,
        });
        let names = [
            Some(name),
            product_name,
            raw_name,
            windows_name.as_deref(),
            bus_name.as_deref(),
        ];
        let redragon = kind == InputKind::Gamepad
            && names
                .into_iter()
                .flatten()
                .any(device_catalog::is_redragon_g821);
        let wired = names
            .into_iter()
            .flatten()
            .any(|name| device_catalog::is_wired_only(kind, ids, name));
        let name = if redragon {
            "Redragon G821 Tophis"
        } else {
            name
        };
        let receiver = bus == Connection::Usb
            && device_catalog::usb_is_receiver(profile, &[bus_name.as_deref(), product_name]);
        let battery = if bus == Connection::Usb
            && reader == Reader::DualSenseUsb
            && kind == InputKind::Gamepad
            && passive_reads < 16
        {
            passive_reads += 1;
            let mut report = [0; 64];
            api.open_path(device.path())
                .ok()
                .and_then(|handle| handle.read_timeout(&mut report, 25).ok())
                .and_then(|size| report.get(..size))
                .and_then(crate::dualsense::usb_battery)
        } else {
            None
        };
        let identity = usb
            .map(|(_, id)| id.clone())
            .or_else(|| container_identity(&path))
            .unwrap_or(path.clone());
        if is_xinput_interface
            || (kind == InputKind::Gamepad
                && wired
                && controller_end == controller_start + 1
                && devices[controller_start].status == InputStatus::Wired)
        {
            xinput_devices
                .entry(identity.clone())
                .and_modify(|existing: &mut (String, (u16, u16), bool, bool)| {
                    if wired || !existing.3 && receiver {
                        *existing = (name.to_owned(), ids, wired, receiver);
                    }
                })
                .or_insert((name.to_owned(), ids, wired, receiver));
        }
        interfaces.push(UsbInterface {
            identity,
            container: nodes.first().and_then(|(node, _)| container_key(*node)),
            kind,
            name: name.chars().take(100).collect(),
            product_name: profile.is_some() || product_name.is_some(),
            catalogued: profile.is_some_and(|profile| profile.kind == kind),
            usb_ids: Some(ids),
            battery,
            receiver,
            bus,
            wired,
            primary: path.contains("&mi_00") || !path.contains("&mi_"),
        });
    }
    // XInput slot indices have no documented mapping to physical device paths.
    // Only transfer the name when there is a single candidate and a single slot.
    let mut inputs = collapse_interfaces(interfaces);
    if controller_end == controller_start + 1 && xinput_devices.len() == 1 {
        if let Some((identity, (name, ids, wired, receiver))) = xinput_devices.into_iter().next() {
            let controller = &mut devices[controller_start];
            controller.name = name.chars().take(100).collect();
            controller.usb_ids = Some(ids);
            if wired {
                controller.status = InputStatus::WiredOnly;
                controller.connection_override = None;
            } else if receiver {
                controller.connection_override = Some(Connection::Dongle);
            } else if controller.connection() == Connection::Unknown {
                controller.connection_override = Some(Connection::Usb);
            }
            // The pad's keyboard or mouse interface may stand for the same USB device.
            inputs.retain(|input| {
                input.id
                    != crate::preferences::local_id(
                        "hid-",
                        format!("{identity}:{:?}", input.kind).as_bytes(),
                    )
            });
        }
    }
    devices.extend(inputs);
    devices.sort_by(|a, b| a.name.cmp(&b.name));
    InputScan {
        devices,
        hid_error: None,
        audio_error,
    }
}

fn raw_controller_names() -> std::collections::BTreeMap<(u16, u16), Option<String>> {
    use windows::{
        Gaming::Input::RawGameController,
        Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    };
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                RoUninitialize();
            }
        }
    }

    let mut names = std::collections::BTreeMap::new();
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return names;
    }
    let _apartment = Apartment;
    let Ok(controllers) = RawGameController::RawGameControllers() else {
        return names;
    };
    for index in 0..controllers.Size().unwrap_or(0).min(64) {
        let Ok(controller) = controllers.GetAt(index) else {
            continue;
        };
        let (Ok(vid), Ok(pid), Ok(name)) = (
            controller.HardwareVendorId(),
            controller.HardwareProductId(),
            controller.DisplayName(),
        ) else {
            continue;
        };
        let name = name.to_string_lossy();
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        names
            .entry((vid, pid))
            .and_modify(|existing: &mut Option<String>| {
                if existing.as_deref() != Some(name) {
                    *existing = None;
                }
            })
            .or_insert_with(|| Some(name.to_owned()));
    }
    names
}

/// Every connected USB device with a HID interface, including those GearDot does not show, for a
/// report about a missing device. Bluetooth devices are left out: their owners name them.
pub fn usb_devices() -> Result<Vec<crate::diagnostics::UsbDevice>, String> {
    let api = hidapi::HidApi::new().map_err(|error| error.to_string())?;
    let mut devices = std::collections::BTreeMap::new();
    for device in api.device_list() {
        if !matches!(device.bus_type(), hidapi::BusType::Usb) {
            continue;
        }
        let ids = (device.vendor_id(), device.product_id());
        let entry = devices
            .entry(ids)
            .or_insert_with(|| crate::diagnostics::UsbDevice {
                ids,
                ..Default::default()
            });
        if entry.name.is_none() {
            entry.name = device
                .product_string()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned);
        }
        let usage = (device.usage_page(), device.usage());
        if !entry.usages.contains(&usage) {
            entry.usages.push(usage);
        }
    }
    Ok(devices.into_values().collect())
}

/// The physical units behind each USB ID of the connected Bluetooth HID devices. An ID that is also
/// in use over USB is left out: a reading that names only the ID could then be of either device.
pub fn bluetooth_units() -> std::collections::BTreeMap<(u16, u16), Vec<String>> {
    let Ok(api) = hidapi::HidApi::new() else {
        return Default::default();
    };
    let mut units = std::collections::BTreeMap::<_, Vec<String>>::new();
    let mut unclear = std::collections::BTreeSet::new();
    for device in api.device_list() {
        let ids = (device.vendor_id(), device.product_id());
        let path = device.path().to_string_lossy().to_ascii_lowercase();
        let nodes: Vec<_> = hid_instance_id(&path)
            .as_deref()
            .into_iter()
            .flat_map(ancestors)
            .collect();
        let bus = crate::usb_inventory::physical_bus(
            hid_bus(device),
            nodes.iter().map(|(_, id)| id.as_str()),
        );
        let unit = nodes
            .first()
            .filter(|_| bus == Connection::Bluetooth)
            .and_then(|(node, _)| container_key(*node));
        let Some(unit) = unit else {
            unclear.insert(ids);
            continue;
        };
        let units = units.entry(ids).or_default();
        if !units.contains(&unit) {
            units.push(unit);
        }
    }
    units.retain(|ids, _| !unclear.contains(ids));
    units
}

fn hid_bus(device: &hidapi::DeviceInfo) -> Connection {
    match device.bus_type() {
        hidapi::BusType::Usb => Connection::Usb,
        hidapi::BusType::Bluetooth => Connection::Bluetooth,
        _ => Connection::Unknown,
    }
}

fn hid_instance_id(path: &str) -> Option<String> {
    let mut segments = path.strip_prefix(r"\\?\")?.split('#');
    Some(format!(
        r"{}\{}\{}",
        segments.next()?,
        segments.next()?,
        segments.next()?
    ))
}

fn locate(instance: &str) -> Option<u32> {
    let instance: Vec<u16> = instance.encode_utf16().chain([0]).collect();
    let mut node = 0;
    (unsafe { CM_Locate_DevNodeW(&mut node, instance.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) }
        == CR_SUCCESS)
        .then_some(node)
}

fn ancestors(instance: &str) -> impl Iterator<Item = (u32, String)> {
    let mut next = locate(instance);
    std::iter::from_fn(move || {
        let node = next?;
        let mut parent = 0;
        next = (unsafe { CM_Get_Parent(&mut parent, node, 0) } == CR_SUCCESS).then_some(parent);
        let mut buffer = [0u16; 512];
        let result =
            unsafe { CM_Get_Device_IDW(node, buffer.as_mut_ptr(), buffer.len() as u32, 0) };
        let id = if result == CR_SUCCESS {
            utf16_text(&buffer).to_ascii_lowercase()
        } else {
            String::new()
        };
        Some((node, id))
    })
    .take(16)
}

fn node_string(node: u32, property: &DEVPROPKEY) -> Option<String> {
    let mut buffer = [0u16; 256];
    let mut length = size_of_val(&buffer) as u32;
    let mut kind = 0;
    let result = unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            property,
            &mut kind,
            buffer.as_mut_ptr().cast(),
            &mut length,
            0,
        )
    };
    (result == CR_SUCCESS && kind == DEVPROP_TYPE_STRING)
        .then(|| utf16_text(&buffer))
        .filter(|text| !text.is_empty())
}

fn utf16_text(buffer: &[u16]) -> String {
    let end = buffer
        .iter()
        .position(|&value| value == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end]).trim().to_owned()
}

fn container_identity(path: &str) -> Option<String> {
    let node = locate(&hid_instance_id(path)?)?;
    let mut guid = GUID::from_u128(0);
    let mut length = size_of::<GUID>() as u32;
    let mut kind = 0;
    let result = unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            &DEVPKEY_Device_ContainerId,
            &mut kind,
            (&mut guid as *mut GUID).cast(),
            &mut length,
            0,
        )
    };
    if result != CR_SUCCESS
        || kind != DEVPROP_TYPE_GUID
        || length != size_of::<GUID>() as u32
        || (guid.data1 == 0 && guid.data2 == 0 && guid.data3 == 0)
    {
        return None;
    }
    Some(format!(
        "{:08x}-{:04x}-{:04x}-{:02x?}",
        guid.data1, guid.data2, guid.data3, guid.data4
    ))
}

fn container_key(node: u32) -> Option<String> {
    crate::preferences::device_container_key(&container_bytes(node)?)
}

fn container_bytes(node: u32) -> Option<[u8; 16]> {
    let mut bytes = [0u8; 16];
    let mut length = bytes.len() as u32;
    let mut kind = 0;
    let result = unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            &DEVPKEY_Device_ContainerId,
            &mut kind,
            bytes.as_mut_ptr(),
            &mut length,
            0,
        )
    };
    (result == CR_SUCCESS && kind == DEVPROP_TYPE_GUID && length == 16).then_some(bytes)
}

#[cfg(test)]
mod tests {
    /// Alone in its process this crashed on the second scan on PCs where nothing else uses COM.
    #[test]
    fn scans_can_be_repeated_on_new_threads() {
        for _ in 0..3 {
            std::thread::spawn(super::connected_inputs).join().unwrap();
        }
    }
}
