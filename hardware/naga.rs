use super::put_file;
use crate::{profile_path, Result};
use std::{fs, io};
#[path = "naga/src/wire.rs"]
mod wire;
use wire::*;
pub use wire::DPI_SLOTS;
#[cfg(any(test, not(windows)))]
#[path = "naga/src/model.rs"]
mod model;
#[path = "naga/src/descriptor.rs"]
mod descriptor;
pub use descriptor::{mouse_model, MouseModel};
use descriptor::plan;
#[path = "naga/src/profiles.rs"]
mod profiles;
pub use profiles::{parse_dpi, DpiProfiles};
use profiles::naga_dpi_stages;
#[cfg(windows)]
pub use wire::{PREVIEW_HEIGHT, PREVIEW_WIDTH};
#[cfg(any(test, not(windows)))]
#[path = "naga/src/art.rs"]
mod art;
#[cfg(any(test, not(windows)))]
#[path = "naga/src/button_map.rs"]
mod button_map;
#[cfg(windows)]
#[path = "naga/src/editor.rs"]
mod editor;
#[cfg(windows)]
pub use editor::{naga_button_map, ButtonMap};
#[cfg(all(windows, test))]
pub use editor::fixture as naga_map_fixture;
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
            return Err("Incompatible mouse module".into());
        }
        descriptor::verify(&backend)?;
        Ok(backend)
    }

    fn call(&self, op: u32, data: &[u8], output: &mut [u8]) -> Result<usize> {
        #[cfg(windows)]
        return self.module.call(op, data, output);
        #[cfg(not(windows))]
        protocol::dispatch(op, data, output)
    }
}

#[cfg(windows)]
pub struct MousePreview {
    backend: Backend,
}

#[cfg(windows)]
impl MousePreview {
    pub fn load() -> Result<Self> {
        Ok(Self { backend: Backend::load()? })
    }

    pub fn render(&self, [r, g, b]: [u8; 3], pixels: &mut [u8]) -> Result<()> {
        if pixels.len() != (PREVIEW_WIDTH * PREVIEW_HEIGHT * 4) as usize {
            return Err("Invalid mouse preview size".into());
        }
        for (index, strip) in pixels.as_chunks_mut::<STRIP_BYTES>().0.iter_mut().enumerate() {
            let request = [index as u8, r, g, b];
            let count = self.backend.call(PREVIEW, &request, strip)?;
            if count != STRIP_BYTES { return Err("Incomplete mouse preview".into()); }
        }
        Ok(())
    }
}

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
    let model = mouse_model()?;
    Ok(format!("VID_{:04X}&PID_{:04X}",model.vendor,model.product))
}

#[cfg(windows)]
pub fn detect_naga() -> Result<Option<u16>> {
    let mouse = Mouse::open()?;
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

pub fn apply_dpi_if([x, y]: [u16; 2], current: impl Fn() -> bool) -> Result<bool> {
    if !current() {
        return Ok(false);
    }
    let model = mouse_model()?;
    model.validate(x)?;
    model.validate(y)?;
    let mouse = Mouse::open()?;
    let _report = crate::lock_razer_reports()?;
    if !current() {
        return Ok(false);
    }
    set_dpi_locked(&mouse, x, y)?;
    Ok(true)
}

fn set_dpi_locked(mouse: &Mouse, x: u16, y: u16) -> Result<()> {
    let [a, b] = x.to_le_bytes();
    let [c, d] = y.to_le_bytes();
    mouse.request::<0>(SET_DPI, &[a, b, c, d])?;
    Ok(())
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

const DPI_PROFILE_FILE: &str = "naga-profiles.txt";

impl DpiProfiles {
    pub fn read() -> Result<Option<Self>> {
        let path = profile_path()?.with_file_name(DPI_PROFILE_FILE);
        let file = match fs::read_to_string(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        Self::parse(&file).map(Some)
    }

    pub fn save(&self) -> Result<()> {
        self.validate_for(mouse_model()?)?;
        put_file(DPI_PROFILE_FILE, &self.encode())
    }
}

pub fn probe_naga_onboard() -> Result<()> {
    let mouse = Mouse::open()?;
    let _report = crate::lock_razer_reports()?;
    println!("DPI up mapping: {:02x?}", &naga_binding(&mouse, 1, mouse_model()?.pair.1)?[..8]);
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
            return Err("Invalid mouse onboard backup".into());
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
        let mut data = [0; 78];
        data[..38].copy_from_slice(&self.stages);
        data[38..].copy_from_slice(self.bindings.as_flattened());
        plan::<0>(CHECK_SNAPSHOT, &data)?;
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
    decode_replacements(&file).map(Some)
}

#[cfg(windows)]
fn decode_replacements(file: &str) -> Result<(String, Vec<Replacement>)> {
    let mut lines = file.lines();
    if lines.next() != Some("NAGAR1") { return Err("Unrecognized mouse recovery file".into()); }
    let serial = lines.next().filter(|serial| !serial.trim().is_empty()).ok_or("Missing mouse identity")?;
    let model = mouse_model()?;
    let mut entries: Vec<Replacement> = Vec::new();
    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        let [source, key, original_code, first, second] = fields.as_slice() else {
            return Err("Invalid mouse replacement recovery data".into());
        };
        let source = source.parse::<u8>()?;
        let key = key.parse::<u8>()?;
        let original_code = original_code.parse::<u32>()?;
        if !model.assignable(source) || key >= model.markers || original_code == 0
            || entries.iter().any(|entry| entry.source == source || entry.key == key) {
            return Err("Invalid or repeated mouse replacement".into());
        }
        let decode = |data: &str| -> Result<[u8; 10]> {
            if data.len() != 20 || !data.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err("Invalid mouse recovery packet".into());
            }
            let mut original = [0; 10];
            for (byte, chunk) in original.iter_mut().zip(data.as_bytes().as_chunks::<2>().0) {
                *byte = u8::from_str_radix(std::str::from_utf8(chunk)?, 16)?;
            }
            Ok(original)
        };
        let original = [decode(first)?, decode(second)?];
        entries.push(Replacement { source, key, original_code, original });
    }
    validate_replacements(&entries)?;
    Ok((serial.to_owned(), entries))
}

#[cfg(windows)]
pub fn active_replacements() -> Result<Vec<Replacement>> {
    let Some((serial, entries)) = replacement_file()? else { return Ok(Vec::new()) };
    let mouse = Mouse::open()?;
    if naga_serial(&mouse)? != serial { return Err("Mouse replacement belongs to a different mouse".into()); }
    Ok(entries)
}

#[cfg(windows)]
pub fn replace_naga_button(source: u8, key: u8, original_code: u32) -> Result<()> {
    let _transaction = crate::lock_razer_reports()?;
    let model = mouse_model()?;
    if !model.assignable(source) || key >= model.markers || original_code == 0 {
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
    let replacement = Replacement { source, key, original_code, original: old };
    validate_replacements(&[replacement])?;
    let converted = marker_bindings(source, key)?;
    let prior = replacement_file()?;
    let mut entries = match &prior {
        Some((device, entries)) if device == &serial => entries.clone(),
        Some(_) => return Err("The replacement recovery file belongs to another mouse.".into()),
        None => Vec::new(),
    };
    let existing = entries.iter().find(|entry| entry.source == source || entry.key == key || entry.original_code == original_code);
    if existing.is_some_and(|entry| (entry.source, entry.key, entry.original_code) != (source, key, original_code)) {
        return Err("This button or trigger already has a different replacement.".into());
    }
    let updated = existing.is_none();
    if updated {
        entries.push(replacement);
        save_replacements(&serial, &entries)?;
    }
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
fn validate_replacements(entries: &[Replacement]) -> Result<()> {
    if entries.is_empty() || entries.len() > usize::from(MAX_MARKERS) {
        return Err("Invalid number of mouse replacements".into());
    }
    let mut data = [[0; 22]; MAX_MARKERS as usize];
    for (bytes, entry) in data.iter_mut().zip(entries) {
        bytes[..2].copy_from_slice(&[entry.source, entry.key]);
        bytes[2..].copy_from_slice(entry.original.as_flattened());
    }
    plan::<0>(CHECK_REPLACEMENT, data[..entries.len()].as_flattened())?;
    Ok(())
}

#[cfg(windows)]
fn marker_bindings(source: u8, key: u8) -> Result<[[u8; 10]; 2]> {
    Ok(plan::<20>(MARKER, &[source, key])?.as_chunks::<10>().0.try_into()?)
}

fn pair_bindings(previous: u8, next: u8) -> Result<[[u8; 10]; 4]> {
    Ok(plan::<40>(DPI_PAIR, &[previous, next])?.as_chunks::<10>().0.try_into()?)
}

#[cfg(all(windows, test))]
#[test]
fn replacement_writes_the_same_reserved_key_to_both_mouse_slots() {
    assert_eq!(marker_bindings(0x40, 0).unwrap(), [
        [2, 0x40, 0, 2, 2, 0, 0x68, 0, 0, 0],
        [1, 0x40, 0, 2, 2, 0, 0x68, 0, 0, 0],
    ]);
    assert_eq!(marker_bindings(0x4b, 11).unwrap()[1][6], 0x73);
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
    let mut rollback = entries.clone();
    for entry in &mut rollback {
        entry.original = [naga_binding(&mouse, 2, entry.source)?, naga_binding(&mouse, 1, entry.source)?];
    }
    validate_replacements(&rollback)?;
    let current: Vec<_> = rollback.into_iter().flat_map(|entry| entry.original).collect();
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
    let _transaction = crate::lock_razer_reports()?;
    onboard_dpi_device_locked()
}

#[cfg(windows)]
fn onboard_dpi_device_locked() -> Result<Option<Mouse>> {
    let saved = fs::read_to_string(profile_path()?.with_file_name(NAGA_BACKUP))?;
    let mouse = Mouse::open()?;
    let backup = read_naga_backup(&saved, &naga_serial(&mouse)?)?;
    let previous = naga_binding(&mouse, 1, backup.bindings[0][1])?;
    let next = naga_binding(&mouse, 1, backup.bindings[1][1])?;
    let mut data = [0; 22];
    data[..2].copy_from_slice(&[backup.bindings[0][1], backup.bindings[1][1]]);
    data[2..].copy_from_slice([previous, next].as_flattened());
    if plan::<1>(CHECK_PAIR, &data)? == [1] {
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
    let model = mouse_model()?;
    if previous == next || !model.assignable(previous) || !model.assignable(next) {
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
    let config = NagaOnboard { stages: naga_dpi_stages(profiles)?, bindings: pair_bindings(previous, next)? };
    config.validate()?;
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
    if let Err(error) = naga_write(&mouse, &config) {
        return match naga_write(&mouse, &old) {
            Ok(()) => Err(format!("{error}. The prior onboard settings were restored.").into()),
            Err(restore) => Err(format!("{error}. Automatic restore failed: {restore}. The original backup is still available.").into()),
        };
    }
    Ok(())
}

#[cfg(windows)]
pub fn apply_saved_naga_dpi(profiles: DpiProfiles) -> Result<()> {
    profiles.validate_for(mouse_model()?)?;
    let dpi = profiles.current()?;
    if !profile_path()?.with_file_name(NAGA_BACKUP).try_exists()? {
        return apply_dpi([dpi; 2]);
    }
    let _transaction = crate::lock_razer_reports()?;
    let Some(mouse) = onboard_dpi_device_locked()? else {
        return Err("The onboard DPI buttons changed. Reapply the DPI-only pair to update them.".into());
    };
    let previous = naga_stages(&mouse)?;
    if plan::<0>(CHECK_STAGES, &previous).is_err() {
        return Err("Cannot update DPI safely. The previous stages cannot be restored.".into());
    }
    let requested = naga_dpi_stages(profiles)?;
    commit_stages(previous, requested,
        |stages| write_naga_stages(&mouse, stages),
        || set_dpi_locked(&mouse, dpi, dpi))
}

#[cfg(windows)]
fn commit_stages(
    previous: [u8; 38],
    requested: [u8; 38],
    mut write: impl FnMut(&[u8; 38]) -> Result<()>,
    activate: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if previous == requested {
        return activate();
    }
    if let Err(error) = write(&requested).and_then(|_| activate()) {
        write(&previous).map_err(|restore| {
            format!("{error}. The prior DPI stages could not be restored: {restore}")
        })?;
        return Err(error);
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn unchanged_dpi_stages_activate_without_writing_onboard_memory() {
    let stages = naga_dpi_stages(DpiProfiles::defaults(800, false)).unwrap();
    let mut activated = false;
    commit_stages(stages, stages, |_| panic!("unexpected device write"), || {
        activated = true;
        Ok(())
    }).unwrap();
    assert!(activated);
    let error = commit_stages(stages, stages, |_| panic!("unexpected rollback"), || {
        Err("activation failed".into())
    }).unwrap_err();
    assert_eq!(error.to_string(), "activation failed");
}

#[cfg(windows)]
#[test]
fn rollback_covers_stage_and_activation_failure_and_reports_restore_failure() {
    for activation in [false, true] {
        let mut calls = Vec::new();
        let result = commit_stages([1; 38], [2; 38], |stage| {
            calls.push(stage[0]);
            if !activation && stage[0] == 2 { return Err("write failed".into()); }
            Ok(())
        }, || { assert!(activation); Err("activation failed".into()) });
        assert_eq!(calls, [2, 1]);
        assert_eq!(result.unwrap_err().to_string(), if activation { "activation failed" } else { "write failed" });
    }
    let error = commit_stages([1; 38], [2; 38], |stage| {
        if stage[0] == 1 { return Err("restore failed".into()); }
        Ok(())
    }, || Err("activation failed".into())).unwrap_err().to_string();
    assert!(error.contains("activation failed") && error.contains("restore failed"));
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

#[cfg(all(test, windows))]
pub fn render_fixture([r, g, b]: [u8; 3], pixels: &mut [u8]) -> Result<()> {
    for (index, strip) in pixels.as_chunks_mut::<STRIP_BYTES>().0.iter_mut().enumerate() {
        art::render(&[index as u8, r, g, b], strip)?;
    }
    Ok(())
}

#[cfg(all(test, windows))]
pub fn verify_preview() {
    let preview = MousePreview::load().unwrap();
    let mut expected = vec![0; (PREVIEW_WIDTH * PREVIEW_HEIGHT * 4) as usize];
    let mut actual = expected.clone();
    for color in [[9, 125, 212], [254, 10, 47], [0; 3], [255; 3]] {
        render_fixture(color, &mut expected).unwrap();
        preview.render(color, &mut actual).unwrap();
        assert!(expected == actual, "Preview mismatch for {color:?}");
    }
}

#[cfg(all(test, windows))]
pub fn verify_mouse_rules() {
    let model = mouse_model().unwrap();
    assert_eq!(model.name, "Razer Naga Trinity");
    assert_eq!(model.pair, (0x0c, 0x0b));
    assert_eq!((model.min, model.max, model.markers), (100, 16000, 12));
    let profiles = DpiProfiles::parse("2\n1\n800\n\n1234\n9000\n16000\ncount=3").unwrap();
    let stages = naga_dpi_stages(profiles).unwrap();
    assert_eq!(&stages[..3], &[1, 2, 2]);
    assert_eq!(&stages[10..15], &[2, 4, 210, 4, 210]);
    assert!(plan::<0>(CHECK_STAGES, &stages).is_ok());
    assert!(plan::<0>(CHECK_STAGES, &[0; 38]).is_err());
    let (down, up) = model.pair;
    let bindings = pair_bindings(down, up).unwrap();
    assert!(pair_bindings(down, down).is_err());
    assert!(pair_bindings(1, up).is_err());
    let mut snapshot = NagaOnboard { stages, bindings };
    let backup = format!("NAGA2\nmouse-A\n{}", snapshot.serialize());
    assert!(read_naga_backup(&backup, "mouse-A").is_ok());
    assert!(read_naga_backup(&backup, "mouse-B").is_err());
    snapshot.bindings[2][1] = 3;
    assert!(snapshot.validate().is_err());
    let mut pair = [0; 22];
    pair[..2].copy_from_slice(&[down, up]);
    pair[2..].copy_from_slice(bindings[2..].as_flattened());
    assert_eq!(plan::<1>(CHECK_PAIR, &pair).unwrap(), [1]);
    pair[7] = 1;
    assert_eq!(plan::<1>(CHECK_PAIR, &pair).unwrap(), [0]);
    let markers = marker_bindings(0x40, 11).unwrap();
    assert_eq!(markers[0][6], 0x73);
    assert!(marker_bindings(0x40, 12).is_err());
    assert!(marker_bindings(1, 0).is_err());
    let entry = Replacement { source: 0x40, key: 11, original_code: 4, original: markers };
    validate_replacements(&[entry]).unwrap();
    assert!(validate_replacements(&[Replacement { source: 3, ..entry }]).is_err());
}

#[test]
#[cfg(windows)]
fn offline_mouse_plans_and_recovery_are_consistent() {
    verify_mouse_rules();
    let record = "64\t1\t4\t02400002020068000000\t01400002020068000000";
    let backup = format!("NAGAR1\nmouse-A\n{record}");
    assert_eq!(decode_replacements(&backup).unwrap().1.len(), 1);
    for broken in [
        format!("{backup}\n{record}"),
        backup.replace("014000", "014100"),
        backup.replace("024000", "014000"),
        backup.replace("02020068", "02060068"),
        backup.replace("64\t1", "64\t12"),
        "NAGAR1\nmouse-A\n".into(),
    ] {
        assert_ne!(broken, backup);
        assert!(decode_replacements(&broken).is_err());
    }
}
