use super::RAM_LEDS;
use crate::{hardware::{Device, Module}, Color, Result};
pub(crate) mod preview;

pub(crate) fn check_ram_driver() -> Result<()> {
    let module = Device::Ram.module()?;
    module.call(0, &[], &mut [])?;
    println!("Signed SMBus module verified against the official package.");
    module.call(2, &[], &mut [])?;
    println!("PawnIO device is accessible. No SMBus transactions were sent.");
    Ok(())
}

fn slot_mask(flags: [bool; 4]) -> u8 {
    flags.into_iter().enumerate().fold(0, |out, (i, present)| out | (u8::from(present) << i))
}

/// Guarded apply for the RAM preset (D16): the module owns SMBIOS detection
/// (op 3) and the SMBus write (op 1); the host keeps the frame check and the
/// iCUE/Aura competing-app guard.
pub(crate) fn apply(frame: &[Color], requested: [bool; 4]) -> Result<usize> {
    let module = Device::Ram.module()?;
    apply_with(&module, frame, requested)
}

fn apply_with(module: &Module, frame: &[Color], requested: [bool; 4]) -> Result<usize> {
    if frame.len() != RAM_LEDS {
        return Err("The RAM preset needs four six-LED slots.".into());
    }
    let apps = super::super::background::competing_apps();
    if apps.contains("iCUE") || apps.contains("Aura") {
        return Err("iCUE or Aura is running. The RAM preset can be applied during the isolated hardware test.".into());
    }
    // State bytes: 0 editable/unknown, 1 empty, 2 Corsair RGB, 3 other RAM.
    let mut states = [0u8; 4];
    let len = module.call(3, &[], &mut states)?;
    if !valid_layout(len, states) {
        return Err("The physical slot layout does not match four verified Corsair RGB or empty slots.".into());
    }
    let mut input = [0; 2 + RAM_LEDS * 3];
    input[0] = slot_mask(requested);
    input[1] = slot_mask(states.map(|state| state == 2));
    input[2..].copy_from_slice(frame.as_flattened());
    let mut written = [0];
    match module.call(1, &input, &mut written) {
        Ok(1) if written[0] <= 4 => Ok(usize::from(written[0])),
        Ok(len) => {
            crate::settings::log("ram", &format!("op 1 bad reply len={len}"));
            Err("RAM lighting module returned an invalid slot count.".into())
        }
        Err(error) => {
            crate::settings::log("ram", &format!("op 1 failed: {error}"));
            Err(error)
        }
    }
}
fn valid_layout(len: usize, states: [u8; 4]) -> bool {
    len == 4 && states.contains(&2) && states.iter().all(|state| matches!(state, 1 | 2))
}

#[test]
fn ram_requires_a_complete_known_layout() {
    assert!(valid_layout(4, [1, 2, 2, 2]));
    assert!(valid_layout(4, [2; 4]));
    assert!(!valid_layout(3, [2; 4]));
    assert!(!valid_layout(4, [1; 4]));
    for unknown in [0, 3, 4, 255] {
        assert!(!valid_layout(4, [unknown, 2, 2, 2]));
    }
}
