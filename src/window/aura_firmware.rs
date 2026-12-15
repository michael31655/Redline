use super::{wide, HWND};
use crate::{
    devices, format_color,
    settings::AURA_FIRMWARE_COLOR,
    Color, Result,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn saved_color() -> Option<Color> {
    let path = crate::profile_path().ok()?.with_file_name(AURA_FIRMWARE_COLOR);
    crate::parse_color(std::fs::read_to_string(path).ok()?.trim()).ok()
}

pub fn save_logo(window: HWND, color: Color) -> Result<bool> {
    let aura = crate::aura::open()?;
    let identity = aura.firmware_snapshot()?;
    let message = format!(
        "Store {} as the motherboard logo color during startup and after shutdown?\n\nThe logo can light up after shutdown only while the board supplies standby power.",
        format_color(Some(color)),
    );
    let title = wide("Firmware lighting");
    if unsafe {
        MessageBoxW(
            window,
            wide(&message).as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
        )
    } != IDYES
    {
        return Ok(false);
    }
    aura.save_firmware(identity, color)?;
    crate::settings::log(
        "aura-firmware",
        "Static logo effect sent to the Aura controller.",
    );
    devices::put_file(AURA_FIRMWARE_COLOR, &format_color(Some(color)))
        .map_err(|error| format!("Firmware color sent. Its local copy could not be saved. {error}"))?;
    if let Err(error) = super::profile_backup::save_section(super::profile_backup::Section::System) {
        crate::settings::log("aura-firmware", &format!("Could not save the System preset: {error}"));
    }
    Ok(true)
}
