use super::{lighting_interface, parse_color, profile_path, razer_exchange, write, Color, Result};
use hidapi::{HidApi, HidDevice};
use std::{fs, io};

pub const KEY_COUNT: usize = 144;
pub type KeyColors = [Color; KEY_COUNT];

pub fn device(api: &HidApi, vid: u16, pid: u16) -> Result<HidDevice> {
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
    let brightness = super::lighting_brightness();
    corsair_write(device, &[0x07, 0x05, 0x02])?;
    for plane in 0..3 {
        for (index, length) in [(1, 60), (2, 60), (3, 48)] {
            let mut packet = [0; 64];
            packet[..3].copy_from_slice(&[0x7f, index, length]);
            let offset = usize::from(index - 1) * 60;
            for (position, color) in colors.iter().skip(offset).take(length.into()).enumerate() {
                packet[4 + position] = super::dim_color(*color, brightness)[plane];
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
pub const MIN_DPI: u16 = 100;
pub const MAX_DPI: u16 = 16_000;

pub fn parse_dpi(text: &str) -> Result<u16> {
    let value: u16 = text
        .trim()
        .parse()
        .map_err(|_| "Enter a whole-number DPI")?;
    if !(MIN_DPI..=MAX_DPI).contains(&value) {
        return Err("DPI must be between 100 and 16000".into());
    }
    Ok(value)
}

pub fn read_dpi() -> Result<[u16; 2]> {
    let api = HidApi::new()?;
    let mouse = device(&api, 0x1532, 0x0067)?;
    let _report = super::lock_razer_reports()?;
    read_dpi_locked(&mouse)
}

fn read_dpi_locked(mouse: &HidDevice) -> Result<[u16; 2]> {
    let report = super::razer_exchange_locked(mouse, 0xff, 4, 0x85, &[0; 7])?;
    let x = u16::from_be_bytes([report[10], report[11]]);
    let y = u16::from_be_bytes([report[12], report[13]]);
    if !(100..=16_000).contains(&x) || !(100..=16_000).contains(&y) {
        return Err("Mouse returned an invalid DPI".into());
    }
    Ok([x, y])
}

#[cfg(windows)]
pub fn try_read_dpi(mouse: &HidDevice) -> Result<Option<[u16; 2]>> {
    match super::RAZER_REPORT_LOCK.try_lock() {
        Ok(_report) => read_dpi_locked(mouse).map(Some),
        Err(std::sync::TryLockError::WouldBlock) => Ok(None),
        Err(_) => Err("Razer report access was interrupted.".into()),
    }
}

pub fn apply_dpi([x, y]: [u16; 2]) -> Result<()> {
    if ![x,y].into_iter().all(|dpi| (MIN_DPI..=MAX_DPI).contains(&dpi)) {
        return Err("DPI must be between 100 and 16000".into());
    }
    let api = HidApi::new()?;
    let mouse = device(&api, 0x1532, 0x0067)?;
    let [xh, xl] = x.to_be_bytes();
    let [yh, yl] = y.to_be_bytes();
    // Runtime changes, including hotkeys and sign-in, use volatile storage.
    let _report = super::lock_razer_reports()?;
    super::razer_exchange_locked(&mouse, 0xff, 4, 5, &[0, xh, xl, yh, yl, 0, 0])?;
    if read_dpi_locked(&mouse)? != [x, y] {
        return Err("DPI did not match on readback".into());
    }
    Ok(())
}

pub fn load_dpi() -> Result<[u16; 2]> {
    if let Some(profiles) = DpiProfiles::read()? {
        if profiles.startup {
            return profiles.current().map(|dpi| [dpi; 2]);
        }
        return Err(io::Error::new(io::ErrorKind::NotFound, "DPI sign-in disabled").into());
    }
    let text = fs::read_to_string(profile_path()?.with_file_name("naga-dpi.txt"))?;
    let (x, _) = text.trim().split_once(',').ok_or("Invalid DPI settings")?;
    Ok([parse_dpi(x)?; 2])
}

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

pub const DPI_SLOTS: usize = 5;
const DPI_PROFILE_FILE: &str = "naga-profiles.txt";

#[derive(Clone, Copy)]
pub struct DpiProfiles {
    pub slots: [Option<u16>; DPI_SLOTS],
    pub count: usize,
    pub active: usize,
    pub startup: bool,
}

impl DpiProfiles {
    pub fn defaults(current: u16, startup: bool) -> Self {
        let mut slots = [800, 1800, 4500, 9000, 16000].map(Some);
        let active = slots
            .iter()
            .position(|&value| value == Some(current))
            .unwrap_or(2);
        slots[active] = Some(current);
        Self {
            slots,
            count: DPI_SLOTS,
            active,
            startup,
        }
    }

    pub fn read() -> Result<Option<Self>> {
        let path = profile_path()?.with_file_name(DPI_PROFILE_FILE);
        let file = match fs::read_to_string(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        Self::parse(&file).map(Some)
    }

    pub fn parse(file: &str) -> Result<Self> {
        let mut lines = file.split('\n').map(|line| line.trim_end_matches('\r'));
        let active: usize = lines.next().ok_or("Missing active DPI profile")?.parse()?;
        let startup = match lines.next() {
            Some("1") => true,
            Some("0") => false,
            _ => return Err("Invalid DPI sign-in setting".into()),
        };
        let mut slots = [None; DPI_SLOTS];
        for slot in &mut slots {
            let text = lines.next().ok_or("Incomplete DPI profile list")?;
            if !text.is_empty() {
                let dpi = text
                    .split_once(',')
                    .map_or(text, |(horizontal, _)| horizontal);
                *slot = Some(parse_dpi(dpi)?);
            }
        }
        let count = match lines.find_map(|line| line.strip_prefix("count=")) {
            Some(count) => count.parse().ok().filter(|count| (1..=DPI_SLOTS).contains(count))
                .ok_or("DPI profile count must be between 1 and 5")?,
            None => DPI_SLOTS,
        };
        let profiles = Self {
            slots,
            count,
            active,
            startup,
        };
        profiles.current()?;
        Ok(profiles)
    }

    pub fn current(&self) -> Result<u16> {
        self.enabled_slots()
            .get(self.active)
            .copied()
            .flatten()
            .ok_or_else(|| "Enter a DPI value for the active profile".into())
    }

    pub fn save(&self) -> Result<()> {
        self.current()?;
        put_file(DPI_PROFILE_FILE, &self.encode())
    }

    fn encode(&self) -> String {
        let mut lines = vec![self.active.to_string(), u8::from(self.startup).to_string()];
        lines.extend(
            self.slots
                .map(|slot| slot.map_or_else(String::new, |dpi| dpi.to_string())),
        );
        lines.push(format!("count={}", self.count));
        lines.join("\n")
    }

    fn enabled_slots(&self) -> &[Option<u16>] {
        self.slots.get(..self.count).unwrap_or(&[])
    }

    pub fn shifted(mut self, forward: bool) -> Self {
        let count = self.enabled_slots().len();
        for distance in 1..count {
            let step = if forward { distance } else { count - distance };
            let candidate = (self.active + step) % count;
            if self.slots[candidate].is_some() {
                self.active = candidate;
                break;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::DpiProfiles;

    #[test]
    fn dpi_cycle_wraps_and_skips_unconfigured_slots() {
        let start = DpiProfiles {
            slots: [Some(800), None, Some(1800), None, Some(4500)],
            count: 5,
            active: 0,
            startup: false,
        };
        let next = start.shifted(true);
        assert_eq!(next.current().unwrap(), 1800);
        let last = next.shifted(true);
        assert_eq!(last.current().unwrap(), 4500);
        assert_eq!(last.shifted(true).active, start.active);
        assert_eq!(start.shifted(false).active, last.active);
        assert_eq!(last.shifted(false).active, next.active);
    }

    #[test]
    fn dpi_count_round_trips_without_erasing_hidden_slots() {
        let old = DpiProfiles::parse("0\r\n0\r\n800\r\n1800\r\n4500\r\n9000\r\n16000").unwrap();
        assert_eq!(old.count, 5);
        for count in 1..=5 {
            let reduced = DpiProfiles { count, ..old };
            let restored = DpiProfiles::parse(&reduced.encode()).unwrap();
            assert_eq!(restored.count, count);
            assert_eq!(restored.slots, old.slots);
            assert_eq!(restored.shifted(false).active, count - 1);
            assert_eq!(restored.shifted(false).shifted(true).active, 0);
        }
    }
}

pub fn probe_naga_onboard() -> Result<()> {
    let api = HidApi::new()?;
    let mouse = device(&api, 0x1532, 0x0067)?;
    let mut args = [0; 10];
    args[..2].copy_from_slice(&[1, 0x0b]);
    let button = razer_exchange(&mouse, 0x1f, 2, 0x8c, &args)?;
    println!("DPI up mapping: {:02x?}", &button[9..17]);
    let mut args = [0; 38];
    args[0] = 1;
    let stages = razer_exchange(&mouse, 0x1f, 4, 0x86, &args)?;
    println!("Stored DPI stages: {:02x?}", &stages[9..47]);
    Ok(())
}

#[derive(Clone, Copy)]
pub struct NagaOnboard {
    stages: [u8; 38],
    bindings: [[u8; 10]; 4],
}

fn naga_stages(mouse: &HidDevice) -> Result<[u8; 38]> {
    let mut args = [0; 38];
    args[0] = 1;
    let response = razer_exchange(mouse, 0x1f, 4, 0x86, &args)?;
    let mut stages = [0; 38];
    stages.copy_from_slice(&response[9..47]);
    if !(1..=5).contains(&stages[2]) || !(1..=stages[2]).contains(&stages[1]) {
        return Err("Unrecognized Naga DPI stage response".into());
    }
    Ok(stages)
}

fn naga_binding(mouse: &HidDevice, slot: u8, source: u8) -> Result<[u8; 10]> {
    let mut query = [0; 10];
    query[..2].copy_from_slice(&[slot, source]);
    let response = razer_exchange(mouse, 0x1f, 2, 0x8c, &query)?;
    let mut data: [u8; 10] = response[9..19].try_into()?;
    if data[..2] != query[..2] || data[4] > 5 {
        return Err("Unrecognized Naga button mapping response".into());
    }
    // The read report echoes a layer marker here. Set reports use zero.
    data[2] = 0;
    Ok(data)
}

fn naga_set(mouse: &HidDevice, transaction: u8, class: u8, command: u8, args: &[u8]) -> Result<()> {
    let _report = super::lock_razer_reports()?;
    mouse.send_feature_report(&super::razer_report(transaction, class, command, args))?;
    std::thread::sleep(std::time::Duration::from_millis(30));
    Ok(())
}

fn naga_write(mouse: &HidDevice, config: &NagaOnboard) -> Result<()> {
    config.validate()?;
    write_naga_stages(mouse, &config.stages)?;
    write_naga_bindings(mouse, &config.bindings)
}

fn write_naga_stages(mouse: &HidDevice, stages: &[u8; 38]) -> Result<()> {
    let count = usize::from(stages[2]);
    let end = 3 + count * 7;
    if naga_stages(mouse)?[1..end] != stages[1..end] {
        naga_set(mouse, 0x3f, 4, 6, &stages[..end - 1])?;
        if naga_stages(mouse)?[1..end] != stages[1..end] {
            return Err("Naga did not verify the written DPI stages".into());
        }
    }
    Ok(())
}

fn write_naga_bindings(mouse: &HidDevice, bindings: &[[u8; 10]]) -> Result<()> {
    for entry in bindings {
        let end = 5 + usize::from(entry[4]);
        if naga_binding(mouse, entry[0], entry[1])?[..end] == entry[..end] {
            continue;
        }
        let mut result = Err("Naga did not verify a button mapping".into());
        for _ in 0..3 {
            result = naga_set(mouse, 0x1f, 2, 0x0c, entry).and_then(|_| {
                let actual = naga_binding(mouse, entry[0], entry[1])?;
                if actual[..end] != entry[..end] {
                    return Err("Naga did not verify a button mapping".into());
                }
                Ok(())
            });
            if result.is_ok() {
                break;
            }
        }
        result?;
    }
    Ok(())
}

impl NagaOnboard {
    fn snapshot(mouse: &HidDevice, previous: u8, next: u8) -> Result<Self> {
        let snapshot = Self {
            stages: naga_stages(mouse)?,
            bindings: [
                naga_binding(mouse, 2, previous)?,
                naga_binding(mouse, 2, next)?,
                naga_binding(mouse, 1, previous)?,
                naga_binding(mouse, 1, next)?,
            ],
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    fn serialize(&self) -> String {
        use std::fmt::Write;
        let mut text = String::new();
        for value in self.stages.iter().chain(self.bindings.iter().flatten()) {
            write!(text, "{value:02x}").expect("write to String");
        }
        text
    }

    fn deserialize(text: &str) -> Result<Self> {
        let hex = text.trim().as_bytes();
        if hex.len() != 156 || !hex.iter().all(u8::is_ascii_hexdigit) {
            return Err("Invalid Naga onboard backup".into());
        }
        let bytes: Vec<u8> = hex
            .as_chunks::<2>().0.iter()
            .map(|byte| u8::from_str_radix(std::str::from_utf8(byte).unwrap(), 16))
            .collect::<std::result::Result<_, _>>()?;
        let stages: [u8; 38] = bytes[..38].try_into()?;
        let bindings = std::array::from_fn::<[u8; 10], 4, _>(|i| {
            bytes[38 + i * 10..48 + i * 10].try_into().unwrap()
        });
        let result = Self { stages, bindings };
        result.validate()?;
        Ok(result)
    }

    fn validate(&self) -> Result<()> {
        let Self { stages, bindings } = self;
        if stages[0] != 1
            || !(1..=5).contains(&stages[2])
            || !(1..=stages[2]).contains(&stages[1])
            || bindings.iter().enumerate().any(|(i, data)| {
                data[0] != if i < 2 { 2 } else { 1 }
                    || !naga_assignable(data[1])
                    || data[2] != 0
                    || data[4] > 5
            })
            || bindings[0][1] != bindings[2][1]
            || bindings[1][1] != bindings[3][1]
            || bindings[0][1] == bindings[1][1]
        {
            return Err("Invalid Naga onboard backup".into());
        }
        for stage in stages[3..].as_chunks::<7>().0.iter().take(usize::from(stages[2])) {
            for axis in [1,3] {
                let dpi = u16::from_be_bytes([stage[axis], stage[axis+1]]);
                if !(MIN_DPI..=MAX_DPI).contains(&dpi) {
                    return Err("Mouse recovery data contains an invalid DPI".into());
                }
            }
        }
        Ok(())
    }
}

fn naga_assignable(source: u8) -> bool {
    matches!(source, 3..=5 | 0x0b..=0x0c | 0x34..=0x35 | 0x40..=0x4b | 0x50..=0x56)
}

#[cfg(windows)]
const NAGA_REPLACEMENTS: &str = "naga-replacements.txt";

#[cfg(windows)]
#[derive(Clone, Copy)]
pub struct Replacement {
    pub source: u8,
    pub key: u8,
    pub original_code: u32,
    original: [[u8; 10]; 2],
}

#[cfg(windows)]
fn replacement_file() -> Result<Option<(String, Vec<Replacement>)>> {
    let path = profile_path()?.with_file_name(NAGA_REPLACEMENTS);
    let file = match fs::read_to_string(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut lines = file.lines();
    if lines.next() != Some("NAGAR1") { return Err("Unrecognized mouse recovery file".into()); }
    let serial = lines.next().filter(|serial| !serial.trim().is_empty()).ok_or("Missing mouse identity")?;
    let mut entries: Vec<Replacement> = Vec::new();
    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        let [source, key, original_code, first, second] = fields.as_slice() else {
            return Err("Invalid mouse replacement recovery data".into());
        };
        let source = source.parse::<u8>()?;
        let key = key.parse::<u8>()?;
        let original_code = original_code.parse::<u32>()?;
        if !naga_assignable(source) || key >= 12 || original_code == 0
            || entries.iter().any(|entry| entry.source == source || entry.key == key) {
            return Err("Invalid or repeated mouse replacement".into());
        }
        let decode = |data: &str, slot| -> Result<[u8; 10]> {
            if data.len() != 20 || !data.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err("Invalid mouse recovery packet".into());
            }
            let mut original = [0; 10];
            for (byte, chunk) in original.iter_mut().zip(data.as_bytes().chunks_exact(2)) {
                *byte = u8::from_str_radix(std::str::from_utf8(chunk)?, 16)?;
            }
            if original[..3] != [slot, source, 0] || original[4] > 5 {
                return Err("Invalid mouse recovery packet".into());
            }
            Ok(original)
        };
        entries.push(Replacement { source, key, original_code, original: [decode(first, 2)?, decode(second, 1)?] });
    }
    Ok(Some((serial.to_owned(), entries)))
}

#[cfg(windows)]
pub fn active_replacements() -> Result<Vec<Replacement>> {
    let Some((serial, entries)) = replacement_file()? else { return Ok(Vec::new()) };
    let api = HidApi::new()?;
    let mouse = device(&api, 0x1532, 0x0067)?;
    if naga_serial(&mouse)? != serial { return Err("Mouse replacement belongs to a different Naga".into()); }
    Ok(entries)
}

#[cfg(windows)]
pub fn replace_naga_button(source: u8, key: u8, original_code: u32) -> Result<()> {
    if !naga_assignable(source) || key >= 12 || original_code == 0 {
        return Err("Choose a supported mouse button.".into());
    }
    let api = HidApi::new()?;
    let mouse = device(&api, 0x1532, 0x0067)?;
    let serial = naga_serial(&mouse)?;
    if let Ok(backup) = fs::read_to_string(profile_path()?.with_file_name(NAGA_BACKUP)) {
        let saved = read_naga_backup(&backup, &serial)?;
        if saved.bindings.iter().any(|entry| entry[1] == source) {
            return Err("Restore the onboard DPI pair before replacing this button.".into());
        }
    }
    let old = [naga_binding(&mouse, 2, source)?, naga_binding(&mouse, 1, source)?];
    let prior = replacement_file()?;
    let mut entries = match &prior {
        Some((device, entries)) if device == &serial => entries.clone(),
        Some(_) => return Err("The replacement recovery file belongs to another mouse.".into()),
        None => Vec::new(),
    };
    let existing = entries.iter().find(|entry| entry.source == source || entry.key == key);
    if existing.is_some_and(|entry| (entry.source, entry.key, entry.original_code) != (source, key, original_code)) {
        return Err("This button or trigger already has a different replacement.".into());
    }
    let updated = existing.is_none();
    if updated {
        entries.push(Replacement { source, key, original_code, original: old });
        save_replacements(&serial, &entries)?;
    }
    let converted = marker_bindings(source, key);
    if let Err(error) = write_naga_bindings(&mouse, &converted) {
        write_naga_bindings(&mouse, &old).map_err(|rollback| format!(
            "{error}. Rollback could not be verified: {rollback}. The recovery file was kept."
        ))?;
        if updated {
            match prior {
                Some((serial, entries)) => save_replacements(&serial, &entries)?,
                None => fs::remove_file(profile_path()?.with_file_name(NAGA_REPLACEMENTS))?,
            };
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(windows)]
fn marker_bindings(source: u8, key: u8) -> [[u8; 10]; 2] {
    [2, 1].map(|slot| [slot, source, 0, 2, 2, 0, 0x68 + key, 0, 0, 0])
}

#[cfg(all(windows, test))]
#[test]
fn replacement_writes_the_same_reserved_key_to_both_mouse_slots() {
    assert_eq!(marker_bindings(0x40, 0), [
        [2, 0x40, 0, 2, 2, 0, 0x68, 0, 0, 0],
        [1, 0x40, 0, 2, 2, 0, 0x68, 0, 0, 0],
    ]);
    assert_eq!(marker_bindings(0x4b, 11)[1][6], 0x73);
}

#[cfg(windows)]
fn save_replacements(serial: &str, entries: &[Replacement]) -> Result<()> {
    use std::fmt::Write;
    let mut file = format!("NAGAR1\n{serial}\n");
    for entry in entries {
        write!(file, "{}\t{}\t{}", entry.source, entry.key, entry.original_code)?;
        for packet in entry.original {
            file.push('\t');
            for byte in packet { write!(file, "{byte:02x}")?; }
        }
        file.push('\n');
    }
    put_file(NAGA_REPLACEMENTS, &file)?;
    if fs::read_to_string(profile_path()?.with_file_name(NAGA_REPLACEMENTS))? != file {
        return Err("Could not verify the mouse recovery file.".into());
    }
    Ok(())
}

#[cfg(windows)]
pub fn restore_naga_replacements() -> Result<bool> {
    let Some((serial, entries)) = replacement_file()? else { return Ok(false) };
    let api = HidApi::new()?;
    let mouse = device(&api, 0x1532, 0x0067)?;
    if naga_serial(&mouse)? != serial { return Err("The replacement recovery file belongs to another mouse.".into()); }
    let mut current = Vec::new();
    for entry in &entries {
        current.extend([naga_binding(&mouse, 2, entry.source)?, naga_binding(&mouse, 1, entry.source)?]);
    }
    let desired: Vec<_> = entries.iter().flat_map(|entry| entry.original).collect();
    if let Err(error) = write_naga_bindings(&mouse, &desired) {
        write_naga_bindings(&mouse, &current).map_err(|rollback| format!(
            "{error}. Rollback could not be verified: {rollback}. The recovery file was kept."
        ))?;
        return Err(error);
    }
    fs::remove_file(profile_path()?.with_file_name(NAGA_REPLACEMENTS))?;
    Ok(true)
}

const NAGA_BACKUP: &str = "naga-onboard-backup.txt";

#[cfg(windows)]
pub fn has_onboard_dpi_backup() -> bool {
    profile_path().is_ok_and(|path| path.with_file_name(NAGA_BACKUP).is_file())
}

#[cfg(windows)]
pub fn onboard_dpi_device() -> Result<Option<HidDevice>> {
    let saved = fs::read_to_string(profile_path()?.with_file_name(NAGA_BACKUP))?;
    let api = HidApi::new()?;
    let mouse = device(&api, 0x1532, 0x0067)?;
    let backup = read_naga_backup(&saved, &naga_serial(&mouse)?)?;
    let previous = naga_binding(&mouse, 1, backup.bindings[0][1])?;
    let next = naga_binding(&mouse, 1, backup.bindings[1][1])?;
    if previous[3..6] == [6, 1, 2] && next[3..6] == [6, 1, 1] {
        Ok(Some(mouse))
    } else {
        Ok(None)
    }
}

fn naga_serial(mouse: &HidDevice) -> Result<String> {
    mouse.get_serial_number_string()?
        .filter(|serial| !serial.trim().is_empty() && !serial.contains(['\r', '\n']))
        .ok_or_else(|| "Windows did not report a stable mouse serial. Onboard writes are unavailable for this connection.".into())
}

fn read_naga_backup(text: &str, serial: &str) -> Result<NagaOnboard> {
    let (stored, encoded) = text.strip_prefix("NAGA2\n").and_then(|text| text.split_once('\n'))
        .ok_or("This older recovery file cannot be tied to a specific mouse. Redline preserved it and did not write to the mouse.")?;
    if stored != serial {
        return Err("The onboard recovery file belongs to a different mouse".into());
    }
    NagaOnboard::deserialize(encoded)
}

pub fn set_naga_dpi_only(previous: u8, next: u8, profiles: DpiProfiles) -> Result<()> {
    if previous == next || !naga_assignable(previous) || !naga_assignable(next) {
        return Err("Choose two different physical buttons".into());
    }
    #[cfg(windows)]
    if replacement_file()?.is_some_and(|(_, entries)| entries.iter().any(|entry| [previous, next].contains(&entry.source))) {
        return Err("Restore the replacement buttons before choosing this onboard DPI pair.".into());
    }
    profiles.current()?;
    if profiles.enabled_slots().iter().flatten().count() < 2 {
        return Err("Save at least two DPI profiles first".into());
    }
    let api = HidApi::new()?;
    let mouse = device(&api, 0x1532, 0x0067)?;
    let serial = naga_serial(&mouse)?;
    let old = NagaOnboard::snapshot(&mouse, previous, next)?;
    let path = profile_path()?.with_file_name(NAGA_BACKUP);
    match fs::read_to_string(&path) {
        Ok(backup) => {
            let stored = read_naga_backup(&backup, &serial)?;
            if [stored.bindings[0][1], stored.bindings[1][1]] != [previous, next] {
                return Err("Restore the original buttons before choosing a different pair".into());
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let recovery = format!("NAGA2\n{serial}\n{}", old.serialize());
            put_file(NAGA_BACKUP, &recovery)?;
            if fs::read_to_string(&path)? != recovery {
                return Err("Could not verify the mouse recovery file".into());
            }
        }
        Err(error) => return Err(error.into()),
    }
    let mut config = old;
    config.stages = naga_dpi_stages(profiles)?;
    for (index, binding) in config.bindings.iter_mut().enumerate() {
        binding[3..].copy_from_slice(&[6, 1, if index % 2 == 0 { 2 } else { 1 }, 0, 0, 0, 0]);
    }
    if let Err(error) = naga_write(&mouse, &config) {
        return match naga_write(&mouse, &old) {
            Ok(()) => Err(format!("{error}. The prior onboard settings were restored.").into()),
            Err(restore) => Err(format!("{error}. Automatic restore failed: {restore}. The original backup is still available.").into()),
        };
    }
    Ok(())
}

fn naga_dpi_stages(profiles: DpiProfiles) -> Result<[u8; 38]> {
    profiles.current()?;
    let mut stages = [0; 38];
    stages[0] = 1;
    for (index, dpi) in profiles.enabled_slots().iter().enumerate() {
        let Some(dpi) = dpi else { continue };
        let stage = stages[2] + 1;
        stages[2] = stage;
        if index == profiles.active {
            stages[1] = stage;
        }
        let start = 3 + usize::from(stage - 1) * 7;
        let [hi, lo] = dpi.to_be_bytes();
        stages[start..start + 5].copy_from_slice(&[stage, hi, lo, hi, lo]);
    }
    Ok(stages)
}

#[cfg(windows)]
pub fn update_naga_dpi_stages(profiles: DpiProfiles) -> Result<()> {
    let Some(mouse) = onboard_dpi_device()? else {
        return Err("The onboard DPI buttons changed. Reapply the DPI-only pair to update them.".into());
    };
    let previous = naga_stages(&mouse)?;
    let requested = naga_dpi_stages(profiles)?;
    if let Err(error) = write_naga_stages(&mouse, &requested) {
        write_naga_stages(&mouse, &previous).map_err(|restore| {
            format!("{error}. The prior DPI stages could not be restored: {restore}")
        })?;
        return Err(error);
    }
    Ok(())
}

pub fn restore_naga_buttons() -> Result<()> {
    let path = profile_path()?.with_file_name(NAGA_BACKUP);
    let api = HidApi::new()?;
    let mouse = device(&api, 0x1532, 0x0067)?;
    let original = read_naga_backup(&fs::read_to_string(&path)?, &naga_serial(&mouse)?)?;
    let current = NagaOnboard::snapshot(&mouse, original.bindings[0][1], original.bindings[1][1])?;
    if let Err(error) = naga_write(&mouse, &original) {
        return match naga_write(&mouse, &current) {
            Ok(()) => Err(format!("{error}. The prior settings were restored.").into()),
            Err(rollback) => Err(format!("{error}. Rollback could not be verified: {rollback}. The recovery file is still available.").into()),
        };
    }
    fs::remove_file(path)?;
    Ok(())
}
