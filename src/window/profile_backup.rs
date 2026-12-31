use crate::{
    settings::{atomic_write, create_settings, directory, PRESET_FILES, PRESET_FOLDER, PROFILE_FILES as FILES},
    Result,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const LEGACY_MAGIC: &[u8] = b"RGBTOOL\x01";
const LEGACY_FILE_COUNT: usize = 11;
const LEGACY_V2_MAGIC: &[u8] = b"RGBTOOL\x02";
const LEGACY_V2_FILE_COUNT: usize = 13;
const LEGACY_V3_MAGIC: &[u8] = b"RGBTOOL\x03";
const LEGACY_V3_FILE_COUNT: usize = 14;
const LEGACY_V4_MAGIC: &[u8] = b"RGBTOOL\x04";
const LEGACY_V4_FILE_COUNT: usize = 17;
const LEGACY_V5_MAGIC: &[u8] = b"RGBTOOL\x05";
const LEGACY_V5_FILE_COUNT: usize = 18;
const LEGACY_V6_MAGIC: &[u8] = b"RGBTOOL\x06";
const LEGACY_V6_FILE_COUNT: usize = 19;
const LEGACY_V7_MAGIC: &[u8] = b"RGBTOOL\x07";
const LEGACY_V7_FILE_COUNT: usize = 22;
const LEGACY_V8_MAGIC: &[u8] = b"RGBTOOL\x08";
const LEGACY_V8_FILE_COUNT: usize = 23;
const LEGACY_V9_MAGIC: &[u8] = b"RGBTOOL\x09";
const MAGIC: &[u8] = b"RGBTOOL\x0a";
const SAVED: &str = "Saved Profile.redline";
const MAX_FILE: usize = crate::settings::MAX_PROFILE_BYTES;

mod history;
pub(super) mod report;
mod journal;
pub(crate) use journal::recover_profiles;
pub(crate) mod transfer;

type Snapshot = Vec<Option<Vec<u8>>>;

fn capture(dir: &Path) -> Result<Snapshot> {
    FILES.iter().map(|name| capture_file(dir, name)).collect()
}

fn capture_file(dir: &Path, name: &str) -> Result<Option<Vec<u8>>> {
    use std::io::Read;
    let file = match fs::File::open(dir.join(name)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut data = Vec::new();
    file.take(MAX_FILE as u64 + 1).read_to_end(&mut data)?;
    if data.len() > MAX_FILE {
        return Err(format!("{name} exceeds the backup size limit").into());
    }
    Ok(Some(data))
}

fn encode(snapshot: &Snapshot) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    append_entries(&mut bytes, snapshot);
    bytes
}

fn append_entries(bytes: &mut Vec<u8>, snapshot: &[Option<Vec<u8>>]) {
    for item in snapshot {
        match item {
            Some(item) => {
                bytes.extend((item.len() as u32).to_le_bytes());
                bytes.extend(item);
            }
            None => bytes.extend(u32::MAX.to_le_bytes()),
        }
    }
}

fn decode(bytes: &[u8]) -> Result<Snapshot> {
    let old_shutdown = bytes.starts_with(LEGACY_V8_MAGIC);
    let (bytes, entries) = if let Some(rest) = bytes.strip_prefix(MAGIC) {
        (rest, FILES.len())
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_V9_MAGIC) {
        (rest, 22)
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_MAGIC) {
        (rest, LEGACY_FILE_COUNT)
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_V2_MAGIC) {
        (rest, LEGACY_V2_FILE_COUNT)
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_V3_MAGIC) {
        (rest, LEGACY_V3_FILE_COUNT)
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_V4_MAGIC) {
        (rest, LEGACY_V4_FILE_COUNT)
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_V5_MAGIC) {
        (rest, LEGACY_V5_FILE_COUNT)
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_V6_MAGIC) {
        (rest, LEGACY_V6_FILE_COUNT)
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_V7_MAGIC) {
        (rest, LEGACY_V7_FILE_COUNT)
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_V8_MAGIC) {
        (rest, LEGACY_V8_FILE_COUNT)
    } else {
        return Err("Unrecognized Redline profile".into());
    };
    let mut snapshot = read_entries(bytes, entries)?;
    if old_shutdown { snapshot.truncate(22); }
    Ok(snapshot)
}

fn read_entries(bytes: &[u8], entries: usize) -> Result<Snapshot> {
    read_bounded_entries(bytes, entries, MAX_FILE)
}

fn read_bounded_entries(mut bytes: &[u8], entries: usize, limit: usize) -> Result<Snapshot> {
    let mut result = Vec::with_capacity(entries);
    for _ in 0..entries {
        let size = u32::from_le_bytes(bytes.get(..4).ok_or("Incomplete backup")?.try_into()?);
        bytes = &bytes[4..];
        if size == u32::MAX {
            result.push(None);
        } else {
            let length = size as usize;
            if length > limit {
                return Err("Backup entry is too large".into());
            }
            let data = bytes.get(..length).ok_or("Incomplete backup entry")?;
            result.push(Some(data.to_vec()));
            bytes = &bytes[length..];
        }
    }
    if !bytes.is_empty() {
        return Err("Unexpected data after the backup".into());
    }
    Ok(result)
}

fn replace(path: &Path, data: Option<&[u8]>) -> Result<()> {
    if let Some(data) = data {
        atomic_write(path, data)?;
    } else if let Err(error) = fs::remove_file(path) {
        if error.kind() != io::ErrorKind::NotFound {
            return Err(error.into());
        }
    }
    Ok(())
}

fn update_files(dir: &Path, names: &[&str], before: &Snapshot, after: &Snapshot) -> Result<()> {
    journal::commit(dir, names, before, after, || {
        update_batch(names, before, after, |name, data| replace(&dir.join(name), data))
    })
}

fn update_batch(
    names: &[&str],
    before: &Snapshot,
    after: &Snapshot,
    mut apply: impl FnMut(&str, Option<&[u8]>) -> Result<()>,
) -> Result<()> {
    if names.len() != before.len() || names.len() != after.len() {
        return Err("Incomplete profile batch.".into());
    }
    let mut changed: Vec<usize> = Vec::new();
    for (i, (previous, next)) in before.iter().zip(after).enumerate() {
        if previous == next {
            continue;
        }
        if let Err(error) = apply(names[i], next.as_deref()) {
            let mut failures = Vec::new();
            for j in changed.into_iter().rev() {
                if let Err(rollback) = apply(names[j], before[j].as_deref()) {
                    failures.push(format!("{} ({rollback})", names[j]));
                }
            }
            if !failures.is_empty() {
                return Err(format!("Save failed: {error}. Could not recover {}", failures.join(", ")).into());
            }
            return Err(error);
        }
        changed.push(i);
    }
    Ok(())
}

fn legacy(dir: &Path) -> Result<Snapshot> {
    let path = dir.join(SAVED);
    let path = if path.exists() {
        path
    } else {
        dir.join("profile-backup.rgbtool")
    };
    if !path.exists() {
        return Err(format!(
            "No saved profile exists in {}. Use Save Profile first.",
            dir.display()
        )
        .into());
    }
    use std::io::Read;
    let limit = LEGACY_V8_FILE_COUNT * (MAX_FILE + 4) + MAGIC.len();
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err("Backup is too large".into());
    }
    let snapshot = decode(&bytes)?;
    lighting(&snapshot)?;
    for (index, field) in snapshot.iter().enumerate().skip(1) {
        if let Some(data) = field {
            validate_setting(index, std::str::from_utf8(data)?)?;
        }
    }
    Ok(snapshot)
}

const PRESET_MAGIC: &[u8] = b"REDLINE-PRESET\x01";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Section {
    System = 0,
    Keyboard = 1,
    MouseLight = 2,
    Mousepad = 3,
    Dpi = 4,
    HotKeys = 5,
    Macros = 6,
    Cooling = 7,
    Preferences = 8,
    Brightness = 9,
    GameProfiles = 10,
    CoolerLighting = 11,
    Headset = 12,
    HeadsetEq = 13,
    HeadsetBoost = 14,
    RamLighting = 15,
    PumpLighting = 16,
    HeadsetLogo = 17,
}
use Section::*;
const SECTIONS: [Section; 18] = [
    System,
    Keyboard,
    MouseLight,
    Mousepad,
    Dpi,
    HotKeys,
    Macros,
    Cooling,
    Preferences,
    Brightness,
    GameProfiles,
    CoolerLighting,
    Headset,
    HeadsetEq,
    HeadsetBoost,
    RamLighting,
    PumpLighting,
    HeadsetLogo,
];

impl Section {
    pub fn name(self) -> &'static str {
        match self {
            System => "System lighting",
            Keyboard => "Keyboard lighting",
            MouseLight => "Mouse lighting",
            Mousepad => "Mousepad lighting",
            Dpi => "Mouse DPI",
            HotKeys => "Mouse hot keys",
            Macros => "Macros",
            Cooling => "Cooling",
            Preferences => "Preferences",
            Brightness => "Lighting brightness",
            GameProfiles => "Game profiles",
            CoolerLighting => "Cooler lighting",
            Headset => "Headset preferences",
            HeadsetEq => "Headset EQ",
            HeadsetBoost => "Headset mic boost",
            RamLighting => "RAM lighting",
            PumpLighting => "Pump lighting",
            HeadsetLogo => "Headset logo control",
        }
    }
    fn filename(self) -> &'static str {
        PRESET_FILES[self as usize]
    }
    pub fn colors(self) -> &'static [usize] {
        match self {
            System => &[0, 4, 5, 6],
            Keyboard => &[1],
            MouseLight => &[2],
            Mousepad => &[3],
            _ => &[],
        }
    }
    fn files(self) -> &'static [usize] {
        match self {
            Keyboard => &[1, 2, 3, 4, 12],
            Dpi => &[5, 6],
            HotKeys => &[7],
            Macros => &[8, 9],
            Cooling => &[13],
            Preferences => &[10, 11],
            Brightness => &[14],
            GameProfiles => &[15],
            CoolerLighting => &[16],
            Headset => &[17],
            HeadsetEq => &[18],
            HeadsetBoost => &[19],
            RamLighting => &[20],
            PumpLighting => &[21],
            HeadsetLogo => &[22],
            _ => &[],
        }
    }
}

fn lighting(snapshot: &Snapshot) -> Result<(crate::Profile, [u8; 3])> {
    match &snapshot[0] {
        Some(data) => crate::decode_lighting(std::str::from_utf8(data)?),
        None => Ok(([None; 7], crate::settings::DEFAULT_HEADER_COUNTS)),
    }
}

fn validate_setting(index: usize, file: &str) -> Result<()> {
    match index {
        1..=4 => {
            crate::devices::decode_keys(file)?;
        }
        5 => {
            let (x, y) = file
                .trim()
                .split_once(',')
                .ok_or("Invalid legacy DPI settings")?;
            crate::devices::parse_dpi(x)?;
            crate::devices::parse_dpi(y)?;
        }
        6 => {
            crate::devices::DpiProfiles::parse(file)?;
        }
        7 => super::panels::naga::validate_bindings(file)?,
        8 | 9 => super::panels::validate_macros(file, index == 9)?,
        10 if !file.trim().parse::<u8>().is_ok_and(|flags| flags <= 7) => {
            return Err("Invalid header confirmation setting".into())
        }
        11 if !matches!(file.trim(), "0" | "1") => return Err("Invalid tray setting".into()),
        12 if !matches!(file.trim(), "keys" | "solid") => {
            return Err("Invalid keyboard lighting mode".into())
        }
        13 if !super::cooling::valid_plans(file) => return Err("Invalid cooling profile".into()),
        14 => { crate::parse_brightness(file)?; }
        15 => super::game_profiles::validate(file)?,
        16 if !file.is_empty() => { crate::parse_color(file)?; }
        17 => super::headset::validate(file)?,
        22 if !matches!(file, "0" | "1") => return Err("Invalid headset logo control choice.".into()),
        18 => { super::headset::eq::Profile::parse(file)?; }
        19 => { super::headset::eq::parse_boost(file)?; }
        20 | 21 => { super::led_pages::parse_colors(file, index == 20)?; }
        _ => {}
    }
    Ok(())
}

fn validate_field(section: Section, index: usize, current: &Snapshot) -> Result<()> {
    if let Some(bytes) = &current[index] {
        let valid = std::str::from_utf8(bytes)
            .map_err(|_| "Invalid text encoding".into())
            .and_then(|text| validate_setting(index, text));
        valid.map_err(|error| format!("Cannot save {}. {} is invalid. {error}", section.name(), FILES[index]))?;
    }
    Ok(())
}

fn export(section: Section, current: &Snapshot) -> Result<Vec<u8>> {
    let mut fields = Vec::new();
    if !section.colors().is_empty() {
        let (colors, counts) = lighting(current)?;
        fields.extend(
            section
                .colors()
                .iter()
                .map(|&i| colors[i].map(|rgb| rgb.to_vec())),
        );
        if section == System {
            fields.push(Some(counts.to_vec()));
        }
    }
    for &index in section.files() {
        validate_field(section, index, current)?;
        fields.push(current[index].clone());
    }
    let mut bytes = PRESET_MAGIC.to_vec();
    bytes.push(section as u8);
    append_entries(&mut bytes, &fields);
    Ok(bytes)
}

struct Preset {
    section: Section,
    fields: Snapshot,
}

impl Preset {
    fn saved(dir: &Path, section: Section) -> Result<Option<Self>> {
        let name = section.filename();
        let path = dir.join(PRESET_FOLDER).join(name);
        if !path.try_exists().map_err(|error| format!("Cannot check {name}. {error}"))? {
            return Ok(None);
        }
        let preset = read_preset(&path)
            .and_then(|bytes| Self::parse(&bytes))
            .map_err(|error| format!("Cannot read {name}. Try Import Preset from Backups. {error}"))?;
        if preset.section != section {
            return Err(format!("{name} contains a different preset category").into());
        }
        Ok(Some(preset))
    }

    fn merge_saved(self, settings: &mut Snapshot) -> Result<()> {
        let name = self.section.filename();
        self.merge(settings).map_err(|error| format!("Cannot load {name}. {error}").into())
    }

    fn parse(bytes: &[u8]) -> Result<Self> {
        let (id, payload) = bytes
            .strip_prefix(PRESET_MAGIC)
            .and_then(|b| b.split_first())
            .ok_or("Unrecognized Redline preset")?;
        let section = *SECTIONS
            .get(*id as usize)
            .ok_or("Unknown preset category")?;
        let count = section.colors().len() + usize::from(section == System) + section.files().len();
        let fields = read_entries(payload, count).or_else(|error| {
            if section == System {
                let mut previous = read_entries(payload, count + 1)?;
                previous.pop();
                Ok(previous)
            } else {
                Err(error)
            }
        })?;
        Ok(Self { section, fields })
    }

    fn merge(self, settings: &mut Snapshot) -> Result<()> {
        let section = self.section;
        let mut fields = self.fields.into_iter();
        if !section.colors().is_empty() {
            let (mut colors, mut counts) = lighting(settings)?;
            for &i in section.colors() {
                colors[i] = fields
                    .next()
                    .unwrap()
                    .map(|rgb| rgb.try_into().map_err(|_| "Invalid RGB preset"))
                    .transpose()?;
            }
            if section == System {
                counts = fields
                    .next()
                    .flatten()
                    .ok_or("Missing header counts")?
                    .try_into()
                    .map_err(|_| "Invalid header counts")?;
                if counts.iter().any(|&n| n > 120) {
                    return Err("Invalid header LED count".into());
                }
            }
            settings[0] = Some(crate::encode_lighting(colors, counts).into_bytes());
        }
        for (&i, field) in section.files().iter().zip(fields) {
            if let Some(bytes) = &field {
                validate_setting(i, std::str::from_utf8(bytes)?)?;
            }
            settings[i] = field;
        }
        Ok(())
    }
}

const MAX_PRESET: usize = 6 * (MAX_FILE + 4) + PRESET_MAGIC.len() + 1;

fn read_preset(path: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    let limit = MAX_PRESET;
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err("Preset exceeds the size limit".into());
    }
    Ok(bytes)
}

pub(crate) fn ensure_presets(dir: &Path) -> Result<()> {
    let folder = dir.join(PRESET_FOLDER);
    let mut missing = Vec::new();
    for section in SECTIONS {
        if !folder.join(section.filename()).try_exists()? {
            missing.push(section);
        }
    }
    if missing.is_empty() {
        return Ok(());
    }

    let mut current = capture_sections(dir, &missing)?;
    if missing.len() == SECTIONS.len() && (dir.join(SAVED).try_exists()? || dir.join("profile-backup.rgbtool").try_exists()?) {
        for (slot, saved) in current.iter_mut().zip(legacy(dir)?) {
            *slot = saved;
        }
    }
    let pending = missing.into_iter().map(|section| {
        Ok((section.filename(), export(section, &current)?))
    }).collect::<Result<Vec<_>>>()?;
    for (name, data) in pending {
        create_settings(&folder.join(name), &data)?;
    }
    Ok(())
}

fn capture_sections(dir: &Path, sections: &[Section]) -> Result<Snapshot> {
    let mut current = vec![None; FILES.len()];
    for (i, (slot, name)) in current.iter_mut().zip(FILES).enumerate() {
        if sections
            .iter()
            .any(|section| section.files().contains(&i) || i == 0 && !section.colors().is_empty())
        {
            *slot = capture_file(dir, name)?;
        }
    }
    Ok(current)
}

fn save_sections(dir: &Path, sections: &[Section]) -> Result<PathBuf> {
    journal::check_idle(dir)?;
    let current = capture_sections(dir, sections)?;
    let folder = dir.join(PRESET_FOLDER);
    let names: Vec<_> = sections.iter().map(|s| s.filename()).collect();
    let mut previous = Vec::new();
    let mut next = Vec::new();
    for (section, name) in sections.iter().zip(&names) {
        let path = folder.join(name);
        previous.push(if path.try_exists()? {
            Some(read_preset(&path)?)
        } else {
            None
        });
        next.push(Some(export(*section, &current)?));
    }
    for (index, section) in sections.iter().copied().enumerate() {
        if previous[index] != next[index] {
            if let Some(bytes) = &previous[index] {
                history::remember(dir, section, bytes)?;
            }
        }
    }
    update_files(&folder, &names, &previous, &next)?;
    Ok(folder)
}

pub(super) fn check_editor_inputs(dir: &Path, opened: Option<crate::Profile>) -> Result<[u8; 3]> {
    let current = capture(dir)?;
    let (colors, counts) = lighting(&current)?;
    if opened != Some(colors) {
        return Err("Lighting changed or was unavailable when the editor opened. Reopen the editor or load a saved profile before saving.".into());
    }
    for section in SECTIONS {
        for &index in section.files() {
            validate_field(section, index, &current)?;
        }
    }
    Ok(counts)
}

pub fn save() -> Result<PathBuf> {
    save_sections(directory()?, &SECTIONS)
}

pub fn save_section(section: Section) -> Result<()> {
    save_sections(directory()?, &[section]).map(|_| ())
}

pub(super) fn save_headset(value: &str, logos: bool) -> Result<()> {
    save_headset_at(directory()?, value, logos)
}

fn save_headset_at(dir: &Path, value: &str, logos: bool) -> Result<()> {
    journal::check_idle(dir)?;
    super::headset::validate(value)?;
    let before = capture_sections(dir, &[Headset, HeadsetLogo])?;
    let mut after = before.clone();
    after[17] = Some(value.as_bytes().to_vec());
    after[22] = Some(if logos { b"1" } else { b"0" }.to_vec());
    update_files(dir, FILES, &before, &after)?;
    save_sections(dir, &[Headset, HeadsetLogo]).map(|_| ())
}

fn restore(dir: &Path, before: &Snapshot, after: &Snapshot) -> Result<()> {
    journal::check_idle(dir)?;
    if before.iter().zip(after).all(|(previous, next)| previous == next) {
        return Ok(());
    }
    atomic_write(&dir.join("before-restore.rgbtool"), &encode(before))?;
    update_files(dir, FILES, before, after)
}

pub(super) struct Restore {
    before: Snapshot,
    after: Snapshot,
}

impl Restore {
    #[cfg(test)]
    pub(super) fn fixture() -> Self {
        Self { before: vec![None; FILES.len()], after: vec![None; FILES.len()] }
    }

    fn commit(self, dir: &Path) -> Result<()> {
        if capture(dir)? != self.before {
            return Err("Settings changed during review. Please try again.".into());
        }
        restore(dir, &self.before, &self.after)
    }

    pub(super) fn review_text(&self, question: &str) -> Result<String> {
        let mut changes = automation_changes(&self.before, &self.after)?;
        let mic = |snapshot: &Snapshot| super::headset::wants_mic_light(
            snapshot.get(Headset.files()[0]).and_then(Option::as_deref)
        );
        let logo = |snapshot: &Snapshot| snapshot.get(22).and_then(Option::as_deref) == Some(b"1");
        if (!mic(&self.before) && mic(&self.after)) || (!logo(&self.before) && logo(&self.after)) {
            changes.insert_str(0, "\nRedline will handle the mute button on wireless and USB for headset lighting.");
        }
        let text = format!("{question}\nUnsaved editor changes will be discarded.{changes}");
        Ok(text.replace('\n', "\r\n"))
    }
}

fn automation_changes(before: &Snapshot, after: &Snapshot) -> Result<String> {
    use std::fmt::Write;
    let mut result = String::new();
    let mut shown = 0;
    let mut total = 0;
    for (i, label) in [(7, "Mouse hot keys"), (8, "Macros"), (9, "Legacy macros"), (15, "Game profiles")] {
        let Some(field) = after.get(i) else { continue };
        if before[i] == *field { continue; }
        if result.is_empty() {
            result.push_str("\n\nThese changes can send input when triggered. Only load trusted settings.");
        }
        write!(result, "\n{label} will be replaced.")?;
        let data = std::str::from_utf8(field.as_deref().unwrap_or_default())?;
        for (n, line) in data.lines().enumerate() {
            if line.is_empty() { continue; }
            total += 1;
            if shown >= 10 { continue; }
            let fields: Vec<_> = line.split('\t').take(5).collect();
            let detail = match (i, fields.as_slice()) {
                (7, ["active", slot]) => format!("Active profile {}", slot.parse::<usize>()? + 1),
                (7, [slot, button, action]) => format!("Profile {}, button {button} → {action}", slot.parse::<usize>()? + 1),
                (7, [button, action]) => format!("Button {button} → {action}"),
                (8, [name, key, ..]) => {
                    let game = if fields.len() >= 4 { fields[2] } else { "" };
                    let trigger = if key.is_empty() { "Mouse assignment" } else { key };
                    let repeat = if fields.get(4) == Some(&"repeat") { " (repeat)" } else { "" };
                    format!("{trigger} → {name}{repeat} {game}")
                }
                (9, _) => format!("Ctrl+Alt+{} → legacy macro", n + 1),
                (15, [name, dpi, color, mouse]) => format!("{name} → DPI {dpi}, color {color}, mouse {mouse}"),
                _ => return Err("Invalid automation entry.".into()),
            };
            let safe: String = detail.chars().filter(|ch| !ch.is_control()
                && !matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(96).collect();
            write!(result, "\n  {safe}")?;
            shown += 1;
        }
    }
    if total > shown { write!(result, "\n… and {} more entries.", total - shown)?; }
    Ok(result)
}

fn prepare_load(dir: &Path) -> Result<Restore> {
    journal::check_idle(dir)?;
    let before = capture(dir)?;
    let mut presets = Vec::new();
    for section in SECTIONS {
        if let Some(preset) = Preset::saved(dir, section)? {
            presets.push(preset);
        }
    }
    if presets.is_empty() {
        let mut after = before.clone();
        for (slot, value) in after.iter_mut().zip(legacy(dir)?) {
            *slot = value;
        }
        return Ok(Restore { before, after });
    }
    let mut after = before.clone();
    if SECTIONS.iter().filter(|section| !section.colors().is_empty())
        .all(|section| presets.iter().any(|preset| preset.section == *section))
    {
        after[0] = None;
    }
    for preset in presets {
        preset.merge_saved(&mut after)?;
    }
    Ok(Restore { before, after })
}

#[cfg(test)]
fn load_sections(dir: &Path) -> Result<()> {
    prepare_load(dir)?.commit(dir)
}

pub(super) fn review(path: Option<PathBuf>) -> Result<(Restore, String, String)> {
    let dir = directory()?;
    if let Some(path) = path {
        let preset = Preset::parse(&read_preset(&path)?)?;
        let name = preset.section.name();
        let prompt = format!("Replace your {name} settings with the preset from {}?",
            path.file_name().unwrap_or_default().to_string_lossy());
        Ok((prepare_import(dir, preset)?, prompt, format!("Imported {name}.")))
    } else {
        Ok((prepare_load(dir)?, "Load the saved preset files and replace the matching settings?".into(),
            "Profile loaded.".into()))
    }
}

pub(super) fn commit(plan: Restore) -> Result<()> {
    plan.commit(directory()?)
}

fn prepare_import(dir: &Path, preset: Preset) -> Result<Restore> {
    let before = capture(dir)?;
    let mut after = before.clone();
    if preset.section == HeadsetLogo {
        return Err("Choose logo control on Headset Lighting. A shared preset cannot grant button control.".into());
    }
    let headset = preset.section == Headset;
    preset.merge(&mut after)?;
    if headset {
        let i = Headset.files()[0];
        if let Some(value) = &after[i] {
            after[i] = Some(super::headset::imported_preferences(
                std::str::from_utf8(value)?, before[i].as_deref(),
            )?.into_bytes());
        }
    }
    Ok(Restore { before, after })
}

pub(super) fn choose_import(window: super::HWND) -> Result<Option<PathBuf>> {
    if crate::admin::active() { return Err("Open this from standard Redline outside administrator mode.".into()); }
    use std::{
        ffi::OsString,
        os::windows::ffi::{OsStrExt, OsStringExt},
    };
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let dir = directory()?;
    let folder = dir.join(PRESET_FOLDER);
    let initial: Vec<_> = (if folder.is_dir() {
        folder.as_path()
    } else {
        dir
    })
    .as_os_str()
    .encode_wide()
    .chain([0])
    .collect();
    let filter = super::wide("Redline presets (*.redpreset)\0*.redpreset\0");
    let title = super::wide("Import a Redline preset");
    let mut path = vec![0u16; 32768];
    let mut picker = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: window,
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        lpstrInitialDir: initial.as_ptr(),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut picker) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        if error == 0 {
            return Ok(None);
        }
        return Err(format!("Could not open the preset picker ({error:#x})").into());
    }
    let length = path
        .iter()
        .position(|&c| c == 0)
        .ok_or("Invalid file name")?;
    Ok(Some(PathBuf::from(OsString::from_wide(&path[..length]))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_rollback_does_not_abandon_other_settings() {
        let before = vec![None, Some(vec![2]), Some(vec![3]), None];
        let after = vec![Some(vec![8]); 4];
        let names = ["a", "b", "c", "d"];
        for failure in 0..4 {
            let mut state = before.clone();
            assert!(update_batch(&names, &before, &after, |name, data| {
                let i = names.iter().position(|v| *v == name).unwrap();
                if i == failure { return Err("interrupted".into()); }
                state[i] = data.map(Vec::from);
                Ok(())
            }).is_err());
            assert_eq!(state, before);
        }
        let mut order = Vec::new();
        let error = update_batch(&names, &before, &after, |name, _| {
            order.push(name.to_owned());
            if (4..=6).contains(&order.len()) { return Err("blocked".into()); }
            Ok(())
        }).unwrap_err().to_string();
        assert_eq!(order, ["a", "b", "c", "d", "c", "b", "a"]);
        assert!(error.contains("c (blocked)") && error.contains("b (blocked)"));
        assert!(update_batch(&names[..3], &before, &after, |_, _| panic!()).is_err());
    }

    #[test]
    fn full_editor_save_checks_original_files_before_drafts_are_written() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target")
            .join(format!("redline-save-preflight-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let blank = [None; 7];
        assert_eq!(check_editor_inputs(&dir, Some(blank)).unwrap(), crate::settings::DEFAULT_HEADER_COUNTS);
        let colors = [Some([8, 0, 0]); 7];
        let file = dir.join(FILES[0]);
        let dpi = dir.join(FILES[6]);
        fs::write(&file, crate::encode_lighting(colors, [12, 34, 56])).unwrap();
        assert!(check_editor_inputs(&dir, Some(blank)).is_err());
        assert!(check_editor_inputs(&dir, None).is_err());
        assert_eq!(check_editor_inputs(&dir, Some(colors)).unwrap(), [12, 34, 56]);
        fs::write(&dpi, b"invalid dpi").unwrap();
        assert!(check_editor_inputs(&dir, Some(colors)).is_err());
        assert_eq!(fs::read(&dpi).unwrap(), b"invalid dpi");
        fs::remove_file(dpi).unwrap();
        fs::write(&file, b"broken").unwrap();
        assert!(check_editor_inputs(&dir, Some(colors)).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"broken");
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn corrupt_settings_never_publish_starters_or_replace_good_presets() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target")
            .join(format!("redline-validated-presets-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let ram = dir.join(FILES[20]);
        fs::write(&ram, [0xff]).unwrap();
        assert!(ensure_presets(&dir).is_err());
        assert!(!dir.join(PRESET_FOLDER).exists());
        fs::write(&ram, super::super::led_pages::encode(&[[255, 0, 0]; 24])).unwrap();
        let folder = save_sections(&dir, &SECTIONS).unwrap();
        let snapshot = || SECTIONS.map(|section| fs::read(folder.join(section.filename())).unwrap());
        let previous = snapshot();
        fs::write(dir.join(FILES[0]), crate::encode_lighting([Some([9; 3]); 7], [30; 3])).unwrap();
        for broken in [b"invalid".as_slice(), &[0xff]] {
            fs::write(&ram, broken).unwrap();
            assert!(save_sections(&dir, &SECTIONS).is_err());
            assert!(save_sections(&dir, &[RamLighting]).is_err());
            assert_eq!(snapshot(), previous);
        }
        save_sections(&dir, &[System]).unwrap();
        assert_ne!(snapshot()[0], previous[0]);
        fs::remove_file(dir.join("Backups/1-System lighting.redpreset")).unwrap();
        fs::remove_dir(dir.join("Backups")).unwrap();
        for section in SECTIONS {
            fs::remove_file(folder.join(section.filename())).unwrap();
        }
        fs::remove_dir(folder).unwrap();
        fs::remove_file(ram).unwrap();
        fs::remove_file(dir.join(FILES[0])).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn full_lighting_restore_recovers_corrupt_runtime_but_partial_restore_refuses() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target")
            .join(format!("redline-recover-lighting-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join(FILES[0]);
        let colors = std::array::from_fn(|i| Some([i as u8, 10, 90]));
        let good = crate::encode_lighting(colors, [13, 25, 70]);
        fs::write(&file, &good).unwrap();
        let sections = [System, Keyboard, MouseLight, Mousepad];
        let folder = save_sections(&dir, &sections).unwrap();
        let backup = dir.join("before-restore.rgbtool");
        fs::write(&file, b"truncated").unwrap();
        for section in sections {
            let path = folder.join(section.filename());
            let bytes = fs::read(&path).unwrap();
            fs::remove_file(&path).unwrap();
            assert!(prepare_load(&dir).is_err());
            assert!(prepare_import(&dir, Preset::parse(&bytes).unwrap()).is_err());
            assert!(!backup.exists());
            fs::write(path, &bytes).unwrap();
        }
        load_sections(&dir).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), good);
        load_sections(&dir).unwrap();
        assert_eq!(decode(&fs::read(&backup).unwrap()).unwrap()[0].as_deref(), Some(&b"truncated"[..]));
        for section in sections {
            fs::remove_file(folder.join(section.filename())).unwrap();
        }
        fs::remove_dir(folder).unwrap();
        fs::remove_file(file).unwrap();
        fs::remove_file(backup).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn invalid_legacy_data_cannot_seed_or_restore() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target")
            .join(format!("invalid-legacy-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILES[11]), b"1").unwrap();
        for index in [0, 7, 8, 11, 13, 20, 21] {
            let mut snapshot = vec![None; FILES.len()];
            snapshot[index] = Some(b"invalid".to_vec());
            fs::write(dir.join(SAVED), encode(&snapshot)).unwrap();
            assert!(ensure_presets(&dir).is_err(), "{index}");
            assert!(prepare_load(&dir).is_err(), "{index}");
            assert!(!dir.join(PRESET_FOLDER).exists());
            assert!(!dir.join("before-restore.rgbtool").exists());
            assert_eq!(fs::read(dir.join(FILES[11])).unwrap(), b"1");
        }
        for name in [FILES[11], SAVED] { fs::remove_file(dir.join(name)).unwrap(); }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn review_displays_triggers_and_excludes_macro_payload() {
        let before = vec![None; FILES.len()];
        let mut after = before.clone();
        after[8] = Some(b"Test\tCtrl+A\tgame.exe\ttext private".to_vec());
        after[7] = Some(b"0\t4\tmacro:Test".to_vec());
        let text = automation_changes(&before, &after).unwrap();
        assert!(text.contains("Ctrl+A") && text.contains("game.exe") && text.contains("button 4"));
        assert!(!text.contains("private"));
        assert_eq!(automation_changes(&after, &after).unwrap(), "");
    }

    #[test]
    fn headset_profile_restores_led_choice_but_external_presets_cannot_grant_it() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target")
            .join(format!("headset-restore-{}", std::process::id()));
        fs::create_dir_all(dir.join(PRESET_FOLDER)).unwrap();
        let i = Headset.files()[0];
        let mut saved = vec![None; FILES.len()];
        saved[i] = Some(b"0 0 #123456 1".to_vec());
        let preset = export(Headset, &saved).unwrap();
        fs::write(dir.join(PRESET_FOLDER).join(Headset.filename()), &preset).unwrap();
        let restore = prepare_load(&dir).unwrap();
        assert_eq!(restore.after[i], saved[i]);
        assert!(restore.review_text("Load?").unwrap().contains("mute button on wireless and USB"));
        let import = prepare_import(&dir, Preset::parse(&preset).unwrap()).unwrap();
        assert_eq!(import.after[i].as_deref(), Some(b"0 0 #123456".as_slice()));
        restore.commit(&dir).unwrap();
        assert_eq!(capture(&dir).unwrap()[i], saved[i]);
        saved[i] = Some(b"1 0 #ABCDEF".to_vec());
        let other = Preset::parse(&export(Headset, &saved).unwrap()).unwrap();
        let import = prepare_import(&dir, other).unwrap();
        assert!(super::super::headset::wants_mic_light(import.after[i].as_deref()));
        fs::remove_file(dir.join(PRESET_FOLDER).join(Headset.filename())).unwrap();
        fs::remove_dir(dir.join(PRESET_FOLDER)).unwrap();
        fs::remove_file(dir.join(FILES[i])).unwrap();
        fs::remove_file(dir.join("before-restore.rgbtool")).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn logo_control_is_separate_from_legacy_files_and_requires_local_consent() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/validation/astra")
            .join(format!("logo-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        save_headset_at(&dir, "1 0 #123456 1", true).unwrap();
        let data = capture(&dir).unwrap();
        assert_eq!(data[17].as_deref(), Some(b"1 0 #123456 1".as_slice()));
        let preset = Preset::saved(&dir, Headset).unwrap().unwrap();
        assert_eq!(preset.fields, [data[17].clone()]);
        let grant = Preset::saved(&dir, HeadsetLogo).unwrap().unwrap();
        assert!(prepare_import(&dir, grant).is_err());
        fs::write(dir.join(FILES[22]), b"0").unwrap();
        let load = prepare_load(&dir).unwrap();
        assert!(load.review_text("Load?").unwrap().contains("mute button"));
        load.commit(&dir).unwrap();
        assert_eq!(data, capture(&dir).unwrap());
        let mut v9 = LEGACY_V9_MAGIC.to_vec();
        append_entries(&mut v9, &data[..22]);
        assert_eq!(decode(&v9).unwrap(), data[..22]);
        let mut old = data[..22].to_vec();
        old[17] = Some(b"1 0 #112233".to_vec());
        let mut v9 = LEGACY_V9_MAGIC.to_vec();
        append_entries(&mut v9, &old);
        fs::write(dir.join(SAVED), v9).unwrap();
        for section in [Headset, HeadsetLogo] {
            fs::remove_file(dir.join(PRESET_FOLDER).join(section.filename())).unwrap();
        }
        load_sections(&dir).unwrap();
        let restored = capture(&dir).unwrap();
        assert_eq!(restored[17], old[17]);
        assert_eq!(restored[22], data[22]);
        for file in [FILES[17], FILES[22], SAVED] { fs::remove_file(dir.join(file)).unwrap(); }
        fs::remove_dir(dir.join(PRESET_FOLDER)).unwrap();
        fs::remove_file(dir.join("before-restore.rgbtool")).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn stress_batch_errors_restore_each_partial_update() {
        let before = (0..FILES.len()).map(|i| Some(vec![i as u8])).collect::<Snapshot>();
        for seed in 0..2048usize {
            let mut state = before.clone();
            let changed = seed % FILES.len();
            let mut after = before.clone();
            for (i, value) in after.iter_mut().enumerate() {
                if i == changed || (i + seed).is_multiple_of(3) {
                    *value = if i % 2 == 0 { None } else { Some(vec![255]) };
                }
            }
            let failed = update_batch(FILES, &before, &after, |name, data| {
                let index = FILES.iter().position(|&n| n == name).unwrap();
                if index == changed { return Err("Injected write failure".into()); }
                state[index] = data.map(<[u8]>::to_vec);
                Ok(())
            });
            assert!(failed.is_err());
            assert_eq!(state, before);
        }
    }

    #[test]
    fn current_profile_round_trips_all_settings() {
        let mut entries = vec![None; FILES.len()];
        entries[0] = Some(b"#FF0000".to_vec());
        entries[11] = Some(b"1".to_vec());
        assert_eq!(decode(&encode(&entries)).unwrap(), entries);
    }

    #[test]
    fn legacy_profile_leaves_newer_settings_out_of_restore() {
        let mut legacy = LEGACY_MAGIC.to_vec();
        for _ in 0..LEGACY_FILE_COUNT {
            legacy.extend(u32::MAX.to_le_bytes());
        }
        assert_eq!(decode(&legacy).unwrap().len(), LEGACY_FILE_COUNT);
        legacy.push(0);
        assert!(decode(&legacy).is_err());
    }

    #[test]
    fn changed_led_presets_round_trip_and_stale_review_cannot_commit() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target")
            .join(format!("led-restore-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut draft = vec![None; FILES.len()];
        draft[20] = Some(super::super::led_pages::encode(&[[1,2,3];24]).into_bytes());
        draft[21] = Some(b"aio-model capellix-xt\n1\n#123456\n".to_vec());
        for section in [RamLighting,PumpLighting] {
            let preset = Preset::parse(&export(section,&draft).unwrap()).unwrap();
            let restore = prepare_import(&dir,preset).unwrap();
            let i = section.files()[0];
            assert_eq!(restore.after[i],draft[i]);
            fs::write(dir.join(FILES[i]),b"edited during review").unwrap();
            assert!(restore.commit(&dir).is_err());
            assert_eq!(fs::read(dir.join(FILES[i])).unwrap(),b"edited during review");
            fs::remove_file(dir.join(FILES[i])).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn keyboard_preset_preserves_other_device_colors_and_settings() {
        let mut shared = vec![None; FILES.len()];
        let red = Some([255, 0, 0]);
        shared[0] = Some(crate::encode_lighting([red; 7], [30; 3]).into_bytes());
        shared[1] = Some(
            crate::devices::encode_keys(&[[255, 0, 0]; crate::devices::KEY_COUNT]).into_bytes(),
        );
        shared[12] = Some(b"keys".to_vec());

        let blue = Some([0, 0, 255]);
        let mut current = vec![None; FILES.len()];
        current[0] = Some(crate::encode_lighting([blue; 7], [90; 3]).into_bytes());
        current[8] = Some(b"Test macro\t\t\tkey A".to_vec());
        let before = current.clone();
        Preset::parse(&export(Keyboard, &shared).unwrap())
            .unwrap()
            .merge(&mut current)
            .unwrap();

        let (colors, counts) = lighting(&current).unwrap();
        assert_eq!(counts, [90; 3]);
        assert_eq!(colors, [blue, red, blue, blue, blue, blue, blue]);
        assert_eq!(current[1], shared[1]);
        assert_eq!(current[12], shared[12]);
        assert_eq!(current[8], before[8]);
    }

    #[test]
    fn system_presets_ignore_a_legacy_shutdown_color() {
        let mut shared = vec![None; FILES.len()];
        let red = Some([255, 0, 0]);
        shared[0] = Some(crate::encode_lighting([red; 7], [30; 3]).into_bytes());
        let preset = export(System, &shared).unwrap();
        let mut legacy = preset.clone();
        append_entries(&mut legacy, &[Some(b"#0000FF".to_vec())]);
        for data in [&preset, &legacy] {
            let parsed = Preset::parse(data).unwrap();
            assert_eq!(parsed.fields.len(), 5);
            let mut current = vec![None; FILES.len()];
            parsed.merge(&mut current).unwrap();
            let (colors, counts) = lighting(&current).unwrap();
            assert_eq!(colors[0], red);
            assert_eq!(counts, [30; 3]);
        }
    }

    #[test]
    fn legacy_v8_backup_drops_only_the_shutdown_setting() {
        let mut entries = vec![None; 22];
        entries[0] = Some(b"#FF0000".to_vec());
        entries[21] = Some(b"pump colors".to_vec());
        let mut legacy = LEGACY_V8_MAGIC.to_vec();
        let mut with_shutdown = entries.clone();
        with_shutdown.push(Some(b"#0000FF".to_vec()));
        append_entries(&mut legacy, &with_shutdown);
        assert_eq!(decode(&legacy).unwrap(), entries);
    }

    #[test]
    fn missing_presets_are_created_without_replacing_existing_presets() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("redline-starter-presets-{}", std::process::id()));
        let folder = dir.join(PRESET_FOLDER);
        fs::create_dir_all(&folder).unwrap();

        let selected_color = Some([80, 0, 24]);
        let settings = crate::encode_lighting([selected_color; 7], [21, 30, 35]);
        fs::write(dir.join(FILES[0]), &settings).unwrap();
        ensure_presets(&dir).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), SECTIONS.len());

        let system = folder.join(System.filename());
        let starter = fs::read(&system).unwrap();
        let newer = Some([25, 67, 103]);
        fs::write(dir.join(FILES[0]), crate::encode_lighting([newer; 7], [3; 3])).unwrap();
        let mouse = folder.join(MouseLight.filename());
        fs::remove_file(&mouse).unwrap();
        ensure_presets(&dir).unwrap();
        assert_eq!(fs::read(&system).unwrap(), starter);
        let mut snapshot = vec![None; FILES.len()];
        Preset::parse(&starter).unwrap().merge(&mut snapshot).unwrap();
        Preset::parse(&read_preset(&mouse).unwrap()).unwrap().merge(&mut snapshot).unwrap();
        let (colors, counts) = lighting(&snapshot).unwrap();
        assert_eq!(colors[0], selected_color);
        assert_eq!(colors[2], newer);
        assert_eq!(counts, [21, 30, 35]);
        for section in SECTIONS {
            let path = folder.join(section.filename());
            assert_eq!(Preset::parse(&read_preset(&path).unwrap()).unwrap().section, section);
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(folder).unwrap();
        fs::remove_file(dir.join(FILES[0])).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn splitting_a_legacy_backup_preserves_its_values_for_load_profile() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("redline-legacy-presets-{}", std::process::id()));
        let folder = dir.join(PRESET_FOLDER);
        fs::create_dir_all(&dir).unwrap();
        let legacy = dir.join(SAVED);
        let mut snapshot = vec![None; FILES.len()];
        let saved_logo = Some([16, 32, 64]);
        snapshot[0] = Some(crate::encode_lighting([saved_logo; 7], [29; 3]).into_bytes());
        snapshot[11] = Some(b"1".to_vec());
        fs::write(&legacy, encode(&snapshot)).unwrap();
        let live = crate::encode_lighting([None; 7], [120; 3]);
        fs::write(dir.join(FILES[0]), &live).unwrap();

        ensure_presets(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join(FILES[0])).unwrap(), live);
        assert_eq!(fs::read(&legacy).unwrap(), encode(&snapshot));
        load_sections(&dir).unwrap();
        let saved = capture(&dir).unwrap();
        assert_eq!(lighting(&saved).unwrap(), ([saved_logo; 7], [29; 3]));
        assert_eq!(saved[11], snapshot[11]);
        for section in SECTIONS {
            fs::remove_file(folder.join(section.filename())).unwrap();
        }
        fs::remove_dir(folder).unwrap();
        for name in [FILES[0], FILES[11], SAVED, "before-restore.rgbtool"] {
            fs::remove_file(dir.join(name)).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn preset_folder_round_trips_and_imports_one_section() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("redline-presets-{}", std::process::id()));
        let red = Some([255, 0, 0]);
        let blue = Some([0, 0, 255]);
        let original = crate::encode_lighting([red; 7], [50; 3]);
        let updated = crate::encode_lighting([blue; 7], [60; 3]);
        atomic_write(&dir.join(FILES[0]), original.as_bytes()).unwrap();
        let folder = save_sections(&dir, &SECTIONS).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), SECTIONS.len());
        atomic_write(&dir.join(FILES[0]), updated.as_bytes()).unwrap();
        let mouse = Preset::parse(&fs::read(folder.join(MouseLight.filename())).unwrap()).unwrap();
        prepare_import(&dir, mouse).unwrap().commit(&dir).unwrap();
        let partial = capture(&dir).unwrap();
        let (colors, counts) = lighting(&partial).unwrap();
        assert_eq!(colors, [blue, blue, red, blue, blue, blue, blue]);
        assert_eq!(counts, [60; 3]);
        assert_eq!(
            decode(&fs::read(dir.join("before-restore.rgbtool")).unwrap()).unwrap()[0],
            Some(updated.into_bytes())
        );
        load_sections(&dir).unwrap();
        assert_eq!(capture(&dir).unwrap()[0], Some(original.into_bytes()));
        for section in SECTIONS {
            fs::remove_file(folder.join(section.filename())).unwrap();
        }
        fs::remove_dir(folder).unwrap();
        fs::remove_file(dir.join(FILES[0])).unwrap();
        fs::remove_file(dir.join("before-restore.rgbtool")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
