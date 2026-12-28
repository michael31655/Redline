use super::put_file;
use crate::{profile_path, Result};
use std::{fs, io};
#[path = "naga/src/wire.rs"]
mod wire;
use wire::*;
pub use wire::{MAX_DPI, MIN_DPI};
#[path = "naga/src/button_map.rs"]
mod button_map;
pub use button_map::{naga_map_source, naga_physical_buttons, naga_plate_count};
#[cfg(not(windows))]
#[path = "naga/src/protocol.rs"]
mod protocol;

struct Backend {
    #[cfg(windows)]
    module: crate::hardware::Module,
}

impl Backend {
    fn load() -> Result<Self> {
        let backend = Self {
            #[cfg(windows)]
            module: crate::hardware::Device::Mouse.module()?,
        };
        let mut magic = [0; 8];
        if backend.call(IDENTIFY, &[], &mut magic)? != magic.len() || &magic != MAGIC {
            return Err("Incompatible Naga module".into());
        }
        Ok(backend)
    }

    fn call(&self, op: u32, data: &[u8], output: &mut [u8]) -> Result<usize> {
        #[cfg(windows)]
        return self.module.call(op, data, output);
        #[cfg(not(windows))]
        protocol::dispatch(op, data, output)
    }
}

// Keep the module loaded until the last call releases the device handle.
pub struct Mouse {
    backend: Backend,
    token: [u8; 8],
}

impl Mouse {
    fn open() -> Result<Self> {
        let backend = Backend::load()?;
        let mut token = [0; 8];
        if backend.call(OPEN, &[], &mut token)? != token.len() || token == [0; 8] {
            return Err("Invalid mouse session".into());
        }
        Ok(Self { backend, token })
    }

    fn request<const N: usize>(&self, op: u32, payload: &[u8]) -> Result<[u8; N]> {
        if payload.len() > MAX_BATCH {
            return Err("Too many mouse assignments".into());
        }
        let mut input = [0; 8 + MAX_BATCH];
        let end = 8 + payload.len();
        input[..8].copy_from_slice(&self.token);
        input[8..end].copy_from_slice(payload);
        let mut reply = [0; N];
        if self.backend.call(op, &input[..end], &mut reply)? != N {
            return Err("Invalid mouse reply".into());
        }
        Ok(reply)
    }
}

impl Drop for Mouse {
    fn drop(&mut self) {
        let _ = self.backend.call(CLOSE, &self.token, &mut []);
    }
}

#[cfg(windows)]
pub fn naga_raw_id() -> Result<String> {
    let mut data = [0; 4];
    if Backend::load()?.call(RAW_ID, &[], &mut data)? != data.len() {
        return Err("Invalid mouse identity".into());
    }
    let [a, b, c, d] = data;
    let (vid, pid) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
    Ok(format!("VID_{vid:04X}&PID_{pid:04X}"))
}

#[cfg(windows)]
pub fn detect_naga() -> Result<Option<u16>> {
    let mouse = Mouse::open()?;
    // First-run seed only. Never wait for another report or override a saved profile.
    let needs_seed = profile_path().is_ok_and(|path| {
        [DPI_PROFILE_FILE, "naga-dpi.txt"].iter().all(|name| matches!(path.with_file_name(name).try_exists(), Ok(false)))
    });
    Ok(if needs_seed {
        try_read_dpi(&mouse).ok().flatten().map(|[dpi, _]| dpi)
    } else {
        None
    })
}

pub fn light_naga(color: [u8; 3]) -> Result<()> {
    let mouse = Mouse::open()?;
    let _report = crate::lock_razer_reports()?;
    mouse.request::<0>(RGB, &color)?;
    Ok(())
}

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
    let mouse = Mouse::open()?;
    let _report = crate::lock_razer_reports()?;
    read_dpi_locked(&mouse)
}

fn read_dpi_locked(mouse: &Mouse) -> Result<[u16; 2]> {
    let [a,b,c,d] = mouse.request(DPI, &[])?;
    Ok([u16::from_le_bytes([a,b]), u16::from_le_bytes([c,d])])
}

#[cfg(windows)]
pub fn try_read_dpi(mouse: &Mouse) -> Result<Option<[u16; 2]>> {
    match crate::RAZER_REPORT_LOCK.try_lock() {
        Ok(_report) => read_dpi_locked(mouse).map(Some),
        Err(std::sync::TryLockError::WouldBlock) => Ok(None),
        Err(_) => Err("Razer report access was interrupted.".into()),
    }
}

pub fn apply_dpi(axes: [u16; 2]) -> Result<()> {
    apply_dpi_if(axes, || true).map(|_| ())
}

// A manual DPI change wins over an earlier game switch that was still
// applying lighting. Check again under the same lock as the hardware write.
pub fn apply_dpi_if([x, y]: [u16; 2], current: impl Fn() -> bool) -> Result<bool> {
    if !current() {
        return Ok(false);
    }
    if ![x,y].into_iter().all(|dpi| (MIN_DPI..=MAX_DPI).contains(&dpi)) {
        return Err("DPI must be between 100 and 16000".into());
    }
    let mouse = Mouse::open()?;
    let _report = crate::lock_razer_reports()?;
    if !current() {
        return Ok(false);
    }
    let [a, b] = x.to_le_bytes();
    let [c, d] = y.to_le_bytes();
    mouse.request::<0>(SET_DPI, &[a, b, c, d])?;
    Ok(true)
}

#[test]
fn superseded_dpi_never_opens_the_mouse() {
    assert!(!apply_dpi_if([1600; 2], || false).unwrap());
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

    // Readback provides axes, not a slot index. Never guess between two
    // identical stages or match a disabled stage retained in the preset.
    pub fn matching_slot(&self, [x, y]: [u16; 2]) -> Option<usize> {
        if x != y { return None; }
        let mut matches = self.enabled_slots().iter().enumerate()
            .filter_map(|(index, &dpi)| (dpi == Some(x)).then_some(index));
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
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
    fn readback_identifies_only_unique_enabled_dpi_stages() {
        let mut profiles = DpiProfiles::defaults(4500, false);
        profiles.count = 3;
        profiles.slots[1] = None;
        assert_eq!(profiles.matching_slot([4500; 2]), Some(2));
        assert_eq!(profiles.matching_slot([9000; 2]), None);
        assert_eq!(profiles.matching_slot([800, 4500]), None);
        profiles.slots[4] = Some(800);
        assert_eq!(profiles.matching_slot([800; 2]), Some(0));
        profiles.slots[1] = Some(800);
        assert_eq!(profiles.matching_slot([800; 2]), None);
    }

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
    let mouse = Mouse::open()?;
    let _report = crate::lock_razer_reports()?;
    println!("DPI up mapping: {:02x?}", &naga_binding(&mouse, 1, 0x0b)?[..8]);
    println!("Stored DPI stages: {:02x?}", naga_stages(&mouse)?);
    Ok(())
}

#[derive(Clone, Copy)]
pub struct NagaOnboard {
    stages: [u8; 38],
    bindings: [[u8; 10]; 4],
}

fn naga_stages(mouse: &Mouse) -> Result<[u8; 38]> {
    mouse.request(STAGES, &[])
}

fn naga_binding(mouse: &Mouse, slot: u8, source: u8) -> Result<[u8; 10]> {
    mouse.request(BINDING, &[slot, source])
}

fn naga_write(mouse: &Mouse, config: &NagaOnboard) -> Result<()> {
    config.validate()?;
    write_naga_stages(mouse, &config.stages)?;
    write_naga_bindings(mouse, &config.bindings)
}

fn write_naga_stages(mouse: &Mouse, stages: &[u8; 38]) -> Result<()> {
    mouse.request::<0>(SET_STAGES, stages)?;
    Ok(())
}

fn write_naga_bindings(mouse: &Mouse, bindings: &[[u8; 10]]) -> Result<()> {
    mouse.request::<0>(SET_BINDINGS, bindings.as_flattened())?;
    Ok(())
}

impl NagaOnboard {
    fn snapshot(mouse: &Mouse, previous: u8, next: u8) -> Result<Self> {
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
            for (byte, chunk) in original.iter_mut().zip(data.as_bytes().as_chunks::<2>().0) {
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
    let mouse = Mouse::open()?;
    if naga_serial(&mouse)? != serial { return Err("Mouse replacement belongs to a different Naga".into()); }
    Ok(entries)
}

#[cfg(windows)]
pub fn replace_naga_button(source: u8, key: u8, original_code: u32) -> Result<()> {
    let _transaction = crate::lock_razer_reports()?;
    if !naga_assignable(source) || key >= 12 || original_code == 0 {
        return Err("Choose a supported mouse button.".into());
    }
    let mouse = Mouse::open()?;
    let serial = naga_serial(&mouse)?;
    match fs::read_to_string(profile_path()?.with_file_name(NAGA_BACKUP)) {
        Ok(backup) => {
            let saved = read_naga_backup(&backup, &serial)?;
            if saved.bindings.iter().any(|entry| entry[1] == source) {
                return Err("Restore the onboard DPI pair before replacing this button.".into());
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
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
    let _transaction = crate::lock_razer_reports()?;
    let Some((serial, entries)) = replacement_file()? else { return Ok(false) };
    let mouse = Mouse::open()?;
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
pub fn onboard_dpi_device() -> Result<Option<Mouse>> {
    let saved = fs::read_to_string(profile_path()?.with_file_name(NAGA_BACKUP))?;
    let mouse = Mouse::open()?;
    let backup = read_naga_backup(&saved, &naga_serial(&mouse)?)?;
    let previous = naga_binding(&mouse, 1, backup.bindings[0][1])?;
    let next = naga_binding(&mouse, 1, backup.bindings[1][1])?;
    if previous[3..6] == [6, 1, 2] && next[3..6] == [6, 1, 1] {
        Ok(Some(mouse))
    } else {
        Ok(None)
    }
}

fn naga_serial(mouse: &Mouse) -> Result<String> {
    let mut serial = [0; SERIAL_BYTES];
    let count = mouse.backend.call(SERIAL, &mouse.token, &mut serial)?;
    let value = std::str::from_utf8(&serial[..count])?;
    if value.trim().is_empty() || value.contains(['\r', '\n']) {
        return Err("Invalid mouse serial".into());
    }
    Ok(value.to_owned())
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
    let _transaction = crate::lock_razer_reports()?;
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
    let mouse = Mouse::open()?;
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
    let _transaction = crate::lock_razer_reports()?;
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
    let _transaction = crate::lock_razer_reports()?;
    let path = profile_path()?.with_file_name(NAGA_BACKUP);
    let mouse = Mouse::open()?;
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

#[test]
fn onboard_recovery_requires_same_serial_and_a_valid_snapshot() {
    let stages = naga_dpi_stages(DpiProfiles::defaults(800, true)).unwrap();
    let bindings = [(2, 3), (2, 4), (1, 3), (1, 4)]
        .map(|(slot, key)| [slot, key, 0, 6, 1, 1, 0, 0, 0, 0]);
    let snapshot = NagaOnboard { stages, bindings };
    let file = format!("NAGA2\nsample\n{}", snapshot.serialize());
    let recovered = read_naga_backup(&file, "sample").unwrap();
    assert_eq!(recovered.serialize(), snapshot.serialize());
    assert!(read_naga_backup(&file, "other").is_err());
    assert!(read_naga_backup(&file[..file.len() - 2], "sample").is_err());
}
