use crate::{
    settings::{atomic_write, directory, PROFILE_FILES as FILES},
    Result,
};
use std::{fs, io, path::Path};

const LEGACY_MAGIC: &[u8] = b"RGBTOOL\x01";
const LEGACY_FILE_COUNT: usize = 11;
const LEGACY_V2_MAGIC: &[u8] = b"RGBTOOL\x02";
const LEGACY_V2_FILE_COUNT: usize = 13;
const MAGIC: &[u8] = b"RGBTOOL\x03";
const SAVED: &str = "Saved Profile.redline";
const MAX_FILE: usize = 2 * 1024 * 1024;

type Snapshot = Vec<Option<Vec<u8>>>;

fn capture(dir: &Path) -> Result<Snapshot> {
    FILES
        .iter()
        .map(|name| match fs::read(dir.join(name)) {
            Ok(data) if data.len() <= MAX_FILE => Ok(Some(data)),
            Ok(_) => Err(format!("{name} exceeds the backup size limit").into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        })
        .collect()
}

fn encode(snapshot: &Snapshot) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    for item in snapshot {
        match item {
            Some(item) => {
                bytes.extend((item.len() as u32).to_le_bytes());
                bytes.extend(item);
            }
            None => bytes.extend(u32::MAX.to_le_bytes()),
        }
    }
    bytes
}

fn decode(bytes: &[u8]) -> Result<Snapshot> {
    let (mut bytes, entries) = if let Some(rest) = bytes.strip_prefix(MAGIC) {
        (rest, FILES.len())
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_MAGIC) {
        (rest, LEGACY_FILE_COUNT)
    } else if let Some(rest) = bytes.strip_prefix(LEGACY_V2_MAGIC) {
        (rest, LEGACY_V2_FILE_COUNT)
    } else {
        return Err("Unrecognized Redline profile".into());
    };
    let mut result = Vec::with_capacity(entries);
    for _ in 0..entries {
        let size = u32::from_le_bytes(bytes.get(..4).ok_or("Incomplete backup")?.try_into()?);
        bytes = &bytes[4..];
        if size == u32::MAX {
            result.push(None);
        } else {
            let length = size as usize;
            if length > MAX_FILE {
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

fn write_snapshot(dir: &Path, snapshot: &Snapshot) -> Result<()> {
    for (name, data) in FILES.iter().zip(snapshot) {
        let path = dir.join(name);
        if let Some(data) = data {
            atomic_write(&path, data)?;
        } else if let Err(error) = fs::remove_file(&path) {
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error.into());
            }
        }
    }
    Ok(())
}

pub fn save() -> Result<std::path::PathBuf> {
    let dir = directory()?;
    let path = dir.join(SAVED);
    atomic_write(&path, &encode(&capture(dir)?))?;
    Ok(path)
}

pub fn load() -> Result<()> {
    let dir = directory()?;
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
    if fs::metadata(&path)?.len() > (FILES.len() * (MAX_FILE + 4) + MAGIC.len()) as u64 {
        return Err("Backup is too large".into());
    }
    let backup = decode(&fs::read(&path)?)?;
    let current = capture(dir)?;
    atomic_write(
        &path.with_file_name("before-restore.rgbtool"),
        &encode(&current),
    )?;
    if let Err(error) = write_snapshot(dir, &backup) {
        return match write_snapshot(dir, &current) {
            Ok(()) => Err(error),
            Err(rollback) => Err(format!("Restore failed: {error}. Rollback failed: {rollback}. A before-restore backup is available.").into()),
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
