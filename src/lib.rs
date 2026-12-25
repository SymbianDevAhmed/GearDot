pub mod battery;
pub mod crash_restart;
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

/// True for a name that does not identify a model, such as "2.4G Wireless Receiver".
pub fn generic_device_name(vid: u16, name: &str) -> bool {
    device_catalog::generic_name(name) || device_catalog::borrowed_xbox_name(vid, name)
}
