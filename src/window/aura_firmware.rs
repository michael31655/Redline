use super::{wide, HWND};
use crate::{
    devices, format_color, parse_color, settings::AURA_FIRMWARE_COLOR, Color, Result,
};
use std::{io, sync::mpsc};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub(super) type ShutdownColors = [Option<Color>; 2];
pub(super) type Support = std::result::Result<u8, String>;
pub(super) const SUPPORT_READY: u32 = WM_APP + 22;

pub(super) fn parse_profile(file: &str) -> Result<ShutdownColors> {
    let mut lines = file.lines();
    let mut colors = [None; 2];
    for slot in &mut colors {
        if let Some(value) = lines.next().map(str::trim).filter(|value| !value.is_empty()) {
            *slot = Some(parse_color(value)?);
        }
    }
    if colors == [None; 2] || lines.any(|line| !line.trim().is_empty()) {
        return Err("Invalid shutdown lighting profile.".into());
    }
    Ok(colors)
}

pub(super) fn encode_profile([logo, header3]: ShutdownColors) -> String {
    let logo = format_color(logo);
    if header3.is_some() {
        format!("{logo}\n{}", format_color(header3))
    } else {
        logo
    }
}

pub(super) fn load() -> Result<ShutdownColors> {
    let path = crate::profile_path()?.with_file_name(AURA_FIRMWARE_COLOR);
    match std::fs::read_to_string(path) {
        Ok(file) => parse_profile(&file),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok([None; 2]),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn request_support(owner: HWND) -> io::Result<mpsc::Receiver<Support>> {
    let (send, receive) = mpsc::channel();
    let owner = owner as usize;
    std::thread::Builder::new().name("redline-shutdown-support".into()).spawn(move || {
        let result = std::panic::catch_unwind(|| {
            crate::aura::open()
                .and_then(|aura| aura.shutdown_snapshot())
                .map(|token| token[10])
                .map_err(|error| error.to_string())
        })
        .unwrap_or_else(|_| Err("Could not check shutdown lighting support.".into()));
        if send.send(result).is_ok() {
            unsafe { PostMessageW(owner as HWND, SUPPORT_READY, 0, 0) };
        }
    })?;
    Ok(receive)
}

pub(super) fn save(window: HWND, colors: ShutdownColors) -> Result<bool> {
    if colors == [None; 2] {
        return Err("Choose a shutdown color before saving.".into());
    }
    let saved = load()?;
    let aura = crate::aura::open()?;
    let token = aura.shutdown_snapshot()?;
    for (index, color) in colors.iter().enumerate() {
        if color.is_some() && token[10] & (1 << index) == 0 {
            return Err("The connected Aura controller cannot save one of these shutdown colors.".into());
        }
    }
    let mut message = String::from("Store these colors for when the PC is shut down?");
    for (label, color) in ["Motherboard logo", "ARGB header 3"].into_iter().zip(colors) {
        if color.is_some() {
            message.push_str(&format!("\n{label}  {}", format_color(color)));
        }
    }
    message.push_str("\n\nShutdown lighting requires standby power.");
    if unsafe {
        MessageBoxW(window, wide(&message).as_ptr(), wide("Shutdown lighting").as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION)
    } != IDYES
    {
        return Ok(false);
    }
    aura.save_shutdown(token, colors)?;
    crate::settings::log("aura-firmware", "Shutdown colors sent to the Aura controller.");
    let merged = std::array::from_fn(|index| colors[index].or(saved[index]));
    devices::put_file(AURA_FIRMWARE_COLOR, &encode_profile(merged))
        .map_err(|error| format!("Shutdown colors sent. Their local copy could not be saved. {error}"))?;
    if let Err(error) = super::profile_backup::save_section(super::profile_backup::Section::System) {
        crate::settings::log("aura-firmware", &format!("Could not save the System preset: {error}"));
    }
    Ok(true)
}

#[cfg(test)]
#[test]
fn shutdown_profile_reads_legacy_logo_and_preserves_either_zone_independently() {
    let legacy = parse_profile("#115533\r\n").unwrap();
    assert_eq!(legacy, [Some([0x11, 0x55, 0x33]), None]);
    assert_eq!(encode_profile(legacy), "#115533");
    for colors in [
        [None, Some([4, 5, 6])],
        [Some([1, 2, 3]), Some([4, 5, 6])],
    ] {
        assert_eq!(parse_profile(&encode_profile(colors)).unwrap(), colors);
    }
    assert!(parse_profile("#010203\ninvalid").is_err());
}
