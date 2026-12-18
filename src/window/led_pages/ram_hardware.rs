use super::RAM_LEDS;
use crate::{hardware::{Device, Module}, Color, Result};
use std::{fmt::Write, io, os::windows::{ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}}};
use windows_sys::Win32::{
    Foundation::{ERROR_CANCELLED, HWND, WAIT_OBJECT_0},
    System::Threading::{GetExitCodeProcess, WaitForSingleObject},
    UI::{Shell::{ShellExecuteExW, SHELLEXECUTEINFOW, SEE_MASK_NOCLOSEPROCESS}, WindowsAndMessaging::SW_HIDE},
};

const APPLY_SUCCESS: u32 = 16;

pub(crate) mod preview;

pub(crate) fn check_ram_driver() -> Result<()> {
    let module = Device::Ram.module()?;
    module.call(0, &[], &mut [])?;
    println!("Signed SMBus module verified against the official package.");
    module.call(2, &[], &mut [])?;
    println!("PawnIO device is accessible. No SMBus transactions were sent.");
    Ok(())
}

pub(crate) fn apply_from_editor(frame: &[Color], requested: [bool; 4], owner: HWND) -> Result<usize> {
    let module = Device::Ram.module()?;
    if elevation_required(&module)? {
        elevate(frame, requested, owner)
    } else {
        apply_with(&module, frame, requested)
    }
}

fn elevation_required(module: &Module) -> Result<bool> {
    let mut status = [0];
    if module.call(4, &[], &mut status)? != 1 || status[0] > 1 {
        return Err("The RAM module returned an invalid permission status.".into());
    }
    Ok(status[0] == 1)
}

fn slot_mask(flags: [bool; 4]) -> u8 {
    flags.into_iter().enumerate().fold(0, |out, (i, present)| out | (u8::from(present) << i))
}

fn elevate(frame: &[Color], requested: [bool; 4], owner: HWND) -> Result<usize> {
    if frame.len() != RAM_LEDS {
        return Err("The RAM preset needs four six-LED slots.".into());
    }
    let mut argument = format!("--apply-ram-lighting {} ", slot_mask(requested));
    for color in frame {
        for channel in color {
            write!(argument, "{channel:02x}")?;
        }
    }
    let process = launch_elevated(&argument, owner)?;
    let mut exit = 0;
    let finished = unsafe {
        let wait = WaitForSingleObject(process.as_raw_handle(), 30_000);
        wait == WAIT_OBJECT_0 && GetExitCodeProcess(process.as_raw_handle(), &mut exit) != 0
    };
    if !finished {
        return Err("The elevated RAM lighting request did not finish in time. See Logs.".into());
    }
    if (APPLY_SUCCESS..=APPLY_SUCCESS + 4).contains(&exit) {
        return Ok((exit - APPLY_SUCCESS) as usize);
    }
    Err("The elevated RAM lighting request failed. See Logs for the DIMM and error.".into())
}

fn launch_elevated(argument: &str, owner: HWND) -> Result<OwnedHandle> {
    let exe = std::env::current_exe()?;
    let exe: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    let arguments = super::super::wide(argument);
    let mut request = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: owner,
        lpVerb: windows_sys::core::w!("runas"),
        lpFile: exe.as_ptr(),
        lpParameters: arguments.as_ptr(),
        nShow: SW_HIDE,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe { ShellExecuteExW(&mut request) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_CANCELLED as i32) {
            return Err("Windows approval for RAM lighting was canceled.".into());
        }
        return Err(format!("Windows could not start the RAM lighting helper. {error}").into());
    }
    if request.hProcess.is_null() {
        return Err("Windows did not return a RAM lighting helper handle.".into());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(request.hProcess) })
}

fn decode_frame(mask: &str, encoded: &str) -> Result<([bool; 4], Vec<Color>)> {
    let mask: u8 = mask.parse()?;
    if !(1..=15).contains(&mask) || encoded.len() != RAM_LEDS * 6
        || !encoded.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("Invalid RAM lighting request.".into());
    }
    let mut colors = Vec::with_capacity(RAM_LEDS);
    for index in (0..encoded.len()).step_by(6) {
        colors.push([
            u8::from_str_radix(&encoded[index..index + 2], 16)?,
            u8::from_str_radix(&encoded[index + 2..index + 4], 16)?,
            u8::from_str_radix(&encoded[index + 4..index + 6], 16)?,
        ]);
    }
    Ok((std::array::from_fn(|slot| mask & (1 << slot) != 0), colors))
}

pub(crate) fn apply_elevated(mask: &str, encoded: &str) -> Result<()> {
    let (selected, colors) = decode_frame(mask, encoded)?;
    match apply(&colors, selected) {
        Ok(count) => {
            crate::settings::log("ram", &format!("Elevated RAM lighting applied to {count} DIMMs."));
            std::process::exit((APPLY_SUCCESS + count as u32) as i32);
        }
        Err(error) => {
            crate::settings::log("ram", &format!("Elevated RAM lighting failed. {error}"));
            Err(error)
        }
    }
}

#[test]
fn elevated_command_accepts_only_the_exact_ram_frame_and_mask() {
    let frame = "102030".repeat(RAM_LEDS);
    let (slots, colors) = decode_frame("5", &frame).unwrap();
    assert_eq!(slots, [true, false, true, false]);
    assert_eq!(colors, [[16, 32, 48]; RAM_LEDS]);
    assert!(decode_frame("0", &frame).is_err());
    assert!(decode_frame("16", &frame).is_err());
    assert!(decode_frame("1", &frame[..frame.len() - 1]).is_err());
    assert!(decode_frame("1", &"Z".repeat(frame.len())).is_err());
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
    module.call(3, &[], &mut states)?;
    if states.contains(&0) || states.contains(&3) || !states.contains(&2) {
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