pub mod battery;
pub mod protocol;

#[cfg(windows)]
pub mod receiver;

pub mod mouse;
pub mod palette;

pub mod preferences;

#[cfg(windows)]
pub mod devices;

pub mod diagnostics;

#[cfg_attr(not(windows), allow(dead_code))]
mod usb_inventory;

#[cfg_attr(not(windows), allow(dead_code))]
mod device_catalog;
#[cfg(any(windows, test))]
mod dualsense;

pub mod history;

pub mod hid_calibration;

pub mod edge_motion;

pub mod update;

pub mod device_links;

/// The name to show for a USB ID whatever a battery reader calls it, for an ID that several brands
/// use or that the readers name differently.
pub fn registry_name(vid: u16, pid: u16) -> Option<&'static str> {
    device_catalog::lookup(vid, pid)
        .filter(|profile| profile.name_wins)
        .map(|profile| profile.name.as_str())
}

/// True for a name that does not identify a model, such as "2.4G Wireless Receiver".
pub fn generic_device_name(vid: u16, name: &str) -> bool {
    device_catalog::generic_name(name) || device_catalog::borrowed_xbox_name(vid, name)
}
