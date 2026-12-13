use super::{device, put_file};
use crate::{parse_color, profile_path, write, Color, Result};
use hidapi::{HidApi, HidDevice};
use std::{fs, io};

pub const KEY_COUNT: usize = 144;
pub type KeyColors = [Color; KEY_COUNT];

fn name(slot: u8) -> String {
    format!("keyboard-{slot}.txt")
}

pub fn encode_keys(colors: &KeyColors) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(KEY_COUNT * 7);
    for [r, g, b] in colors {
        writeln!(text, "{r:02X}{g:02X}{b:02X}").expect("writing to String");
    }
    text
}

pub fn load_keys(slot: u8) -> Result<KeyColors> {
    let content = fs::read_to_string(profile_path()?.with_file_name(name(slot)))?;
    decode_keys(&content)
}

pub fn decode_keys(content: &str) -> Result<KeyColors> {
    let mut colors = [[0; 3]; KEY_COUNT];
    let mut lines = content.lines();
    for color in &mut colors {
        *color = parse_color(lines.next().ok_or("Incomplete key profile")?)?;
    }
    if lines.next().is_some() {
        return Err("Unexpected data in key profile".into());
    }
    Ok(colors)
}

pub fn save_keys(slot: u8, colors: &KeyColors) -> Result<()> {
    put_file(&name(slot), &encode_keys(colors))
}

fn corsair_write(device: &HidDevice, data: &[u8]) -> Result<()> {
    let mut report = [0; 65];
    report[1..1 + data.len()].copy_from_slice(data);
    write(device, &report)
}

pub fn write_keys(device: &HidDevice, colors: &KeyColors) -> Result<()> {
    let _reports = KEYBOARD_REPORT_LOCK.lock().map_err(|_| "Keyboard report access was interrupted.")?;
    let brightness = crate::lighting_brightness();
    corsair_write(device, &[0x07, 0x05, 0x02])?;
    for plane in 0..3 {
        for (index, length) in [(1, 60), (2, 60), (3, 48)] {
            let mut packet = [0; 64];
            packet[..3].copy_from_slice(&[0x7f, index, length]);
            let offset = usize::from(index - 1) * 60;
            for (position, color) in colors.iter().skip(offset).take(length.into()).enumerate() {
                packet[4 + position] = crate::dim_color(*color, brightness)[plane];
            }
            corsair_write(device, &packet)?;
        }
        let channel = plane as u8 + 1;
        corsair_write(
            device,
            &[0x07, 0x28, channel, 3, if channel == 3 { 2 } else { 1 }],
        )?;
    }
    Ok(())
}

static KEYBOARD_REPORT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn hardware_playback() -> Result<()> {
    let _reports = KEYBOARD_REPORT_LOCK.lock().map_err(|_| "Keyboard report access was interrupted.")?;
    let api = HidApi::new()?;
    let keyboard = device(&api, 0x1b1c, 0x1b49)?;
    corsair_write(&keyboard, &[0x07, 0x05, 0x01])?;
    let path = profile_path()?.with_file_name(name(0));
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}
