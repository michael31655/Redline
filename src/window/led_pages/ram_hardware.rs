use super::{installed_dimms, Dimm, RAM_LEDS};
use crate::{hardware::Device, Color, Result};

pub(crate) fn check_ram_driver() -> Result<()> {
    let module = Device::Ram.module()?;
    module.call(0, &[], &mut [])?;
    println!("Signed SMBus module verified against the official package.");
    module.call(2, &[], &mut [])?;
    println!("PawnIO device is accessible. No SMBus transactions were sent.");
    Ok(())
}

pub(super) fn apply(frame: &[Color], requested: [bool; 4]) -> Result<usize> {
    if frame.len() != RAM_LEDS {
        return Err("The RAM preset needs four six-LED slots.".into());
    }
    let apps = super::super::background::competing_apps();
    if apps.contains("iCUE") || apps.contains("Aura") {
        return Err("iCUE or Aura is running. The RAM preset can be applied during the isolated hardware test.".into());
    }
    let slots = installed_dimms().ok_or("Windows could not identify the DIMM slots.")?;
    if slots.contains(&Dimm::Unknown) || slots.contains(&Dimm::Unsupported) || !slots.contains(&Dimm::Rgb) {
        return Err("The physical slot layout does not match four verified Corsair RGB or empty slots.".into());
    }
    let mask = |flags: [bool; 4]| flags.into_iter().enumerate().fold(0u8, |out, (i, present)| {
        out | (u8::from(present) << i)
    });
    let mut input = [0; 2 + RAM_LEDS * 3];
    input[0] = mask(requested);
    input[1] = mask(slots.map(|slot| slot == Dimm::Rgb));
    input[2..].copy_from_slice(frame.as_flattened());
    let mut written = [0];
    if Device::Ram.module()?.call(1, &input, &mut written)? != 1 || written[0] > 4 {
        return Err("RAM lighting module returned an invalid slot count.".into());
    }
    Ok(usize::from(written[0]))
}
