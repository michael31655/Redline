use super::{wide, HWND};
use crate::{
    aura_argb_first, aura_topology_unlocked, devices, format_color, lock_aura_reports, write,
    settings::AURA_FIRMWARE_COLOR,
    Color, Result,
};
use hidapi::HidApi;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn saved_color() -> Option<Color> {
    let path = crate::profile_path().ok()?.with_file_name(AURA_FIRMWARE_COLOR);
    crate::parse_color(std::fs::read_to_string(path).ok()?.trim()).ok()
}

pub fn save_logo(window: HWND, color: Color) -> Result<bool> {
    let api = HidApi::new()?;
    let device = devices::device(&api, 0x0b05, 0x19af)?;
    let packets = {
        let _reports = lock_aura_reports()?;
        let topology = aura_topology_unlocked(&device)?;
        if !aura_argb_first(&device)? {
            return Err("Firmware logo writes are unavailable for this Aura firmware.".into());
        }
        logo_packets(topology.logo_effect(true), topology.onboard, color)?
    };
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
    {
        let _reports = lock_aura_reports()?;
        for report in packets {
            write(&device, &report)?;
        }
    }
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

// Effect RGB packs onboard LEDs into a 16-bit mask. Shutdown uses the
// same logo channel with the low-power flag. See OpenRGB's Aura USB docs.
fn logo_packets(channel: u8, count: u8, color: Color) -> Result<[[u8; 65]; 5]> {
    if !(1..=16).contains(&count) || !(1..=4).contains(&channel) {
        return Err("Aura returned an unsupported firmware logo layout.".into());
    }
    let mut output = [[0; 65]; 5];
    let mask = ((1u32 << count) - 1) as u16;
    let [upper, lower] = mask.to_be_bytes();
    for flag in [0u8, 1] {
        let index = usize::from(flag) * 2;
        output[index][..6].copy_from_slice(&[0xec, 0x35, channel, 0, flag, 1]);
        output[index + 1][..5].copy_from_slice(&[0xec, 0x36, upper, lower, flag]);
        for led in output[index + 1][5..5 + 3 * usize::from(count)]
            .as_chunks_mut::<3>()
            .0
        {
            *led = color;
        }
    }
    output[4][..3].copy_from_slice(&[0xec, 0x3f, 0x55]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_and_shutdown_packets_address_only_the_firmware_logo() {
        let packets = logo_packets(3, 2, [255, 17, 49]).unwrap();
        assert_eq!(&packets[0][..6], &[0xec, 0x35, 3, 0, 0, 1]);
        assert_eq!(&packets[2][..6], &[0xec, 0x35, 3, 0, 1, 1]);
        assert_eq!(
            &packets[3][..11],
            &[0xec, 0x36, 0, 3, 1, 255, 17, 49, 255, 17, 49]
        );
        assert!(packets[3][11..].iter().all(|&value| value == 0));
        assert_eq!(&packets[4][..3], &[0xec, 0x3f, 0x55]);
        assert!(logo_packets(3, 17, [0; 3]).is_err());
    }
}
