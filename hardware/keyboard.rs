use super::put_file;
use crate::{parse_color, profile_path, Color, Result};
use std::fs;
#[cfg(windows)]
use std::io;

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

#[cfg(not(windows))]
#[path = "keyboard/src/protocol.rs"]
mod protocol;

pub fn write_keys(colors: &KeyColors) -> Result<()> {
    let brightness = crate::lighting_brightness();
    let frame = colors.map(|color| crate::dim_color(color, brightness));
    #[cfg(windows)]
    let sent = crate::hardware::keyboard::dispatch(1, frame.as_flattened());
    #[cfg(not(windows))]
    let sent = protocol::apply_frame(&protocol::open()?, frame.as_flattened().try_into()?);
    sent
}

#[cfg(windows)]
pub fn hardware_playback() -> Result<()> {
    crate::hardware::keyboard::dispatch(2, &[])?;
    let path = profile_path()?.with_file_name(name(0));
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}
