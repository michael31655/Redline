use super::{Device, Module};
use crate::Result;
use std::sync::OnceLock;

#[path = "../../hardware/ram/src/wire.rs"]
mod wire;
pub(crate) use wire::PRESET_ONLY;

static INVENTORY: OnceLock<Option<[u8; 4]>> = OnceLock::new();

pub(crate) fn open() -> Result<Module> {
    let module = Device::Ram.module()?;
    let mut meta = [0; 17];
    if module.call(14, &4u32.to_le_bytes(), &mut meta)? != meta.len() || !valid(&meta) {
        return Err("Incompatible RAM editor. Use the matching RAM module.".into());
    }
    Ok(module)
}

pub(crate) fn apply(frame: &[[u8; 3]; 24], mask: u8) -> Result<()> {
    if !crate::admin::active() || !Device::Ram.enabled() { return Err(PRESET_ONLY.into()); }
    let mut request = [0u8; 73];
    request[0] = mask;
    request[1..].copy_from_slice(frame.as_flattened());
    open()?.call(wire::APPLY, &request, &mut [])?;
    Ok(())
}

fn valid(meta: &[u8; 17]) -> bool {
    meta[..4] == 178u32.to_le_bytes()
        && meta[4] == Device::Ram as u8
        && meta[5..9] == 0x1040u32.to_le_bytes()
        && meta[9..13] == 0x4910u32.to_le_bytes()
        && meta[13..] == wire::VERSION.to_le_bytes()
}

fn scan_once(cache: &OnceLock<Option<[u8; 4]>>, read: impl FnOnce(&mut [u8; 4]) -> Result<usize>) {
    cache.get_or_init(|| {
        let mut slots = [0; 4];
        (read(&mut slots).ok() == Some(4) && slots.iter().all(|&state| state <= 3)).then_some(slots)
    });
}

pub(crate) fn scan() {
    if Device::Ram.enabled() {
        scan_once(&INVENTORY, |slots| open()?.call(3, &[], slots));
    }
}

pub(crate) fn inventory() -> Option<Option<[u8; 4]>> {
    INVENTORY.get().copied()
}

#[cfg(test)]
pub(crate) fn simulate_inventory(values: [u8; 4]) {
    assert!(INVENTORY.get().is_none());
    scan_once(&INVENTORY, |slots| {
        *slots = values;
        Ok(values.len())
    });
}

#[test]
fn every_ram_identity_field_must_match() {
    let mut data = [
        178, 0, 0, 0, 2, 0x40, 0x10, 0, 0, 0x10, 0x49, 0, 0, 3, 0, 0, 0,
    ];
    assert!(valid(&data));
    for i in 0..data.len() {
        data[i] ^= 1;
        assert!(!valid(&data));
        data[i] ^= 1;
    }
}

#[test]
fn inventory_survives_the_scanner_without_reopening_it() {
    for (bytes, length, expected) in [
        ([0, 1, 2, 3], 4, Some([0, 1, 2, 3])),
        ([0, 1, 2, 3], 3, None),
        ([1, 2, 3, 4], 4, None),
    ] {
        let cache = OnceLock::new();
        scan_once(&cache, |out| {
            *out = bytes;
            Ok(length)
        });
        scan_once(&cache, |_| panic!("duplicate scan"));
        assert_eq!(cache.get(), Some(&expected));
    }
}
