use crate::{lighting_interface, profile_path, Result};
use hidapi::{HidApi, HidDevice};

#[path = "../hardware/keyboard.rs"]
mod keyboard;
pub use keyboard::*;
#[path = "../hardware/naga.rs"]
mod naga;
pub use naga::*;

pub fn device(api: &HidApi, vid: u16, pid: u16) -> Result<HidDevice> {
    if super::DEVICES[..4].iter().position(|entry| (entry.0, entry.1) == (vid, pid))
        .is_some_and(|index| !crate::hardware::Device::LIGHTING[index].enabled())
    {
        return Err("This device module was omitted during setup.".into());
    }
    let mut matches = api.device_list().filter(|info| {
        info.vendor_id() == vid && info.product_id() == pid && lighting_interface(pid, info)
    });
    match (matches.next(), matches.next()) {
        (Some(info), None) => Ok(info.open_device(api)?),
        (None, _) => Err("Device lighting interface unavailable".into()),
        _ => Err("Multiple matching devices connected".into()),
    }
}

pub fn put_file(name: &str, text: &str) -> Result<()> {
    crate::settings::atomic_write(&profile_path()?.with_file_name(name), text.as_bytes())
}
