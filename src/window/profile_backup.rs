use crate::{profile_path, Result};
use std::{fs, io, path::Path};

const FILES: [&str; 11] = [
    "profile.txt",
    "keyboard-0.txt",
    "keyboard-1.txt",
    "keyboard-2.txt",
    "keyboard-3.txt",
    "naga-dpi.txt",
    "naga-profiles.txt",
    "naga-buttons.txt",
    "macro-sequences.txt",
    "macros.txt",
    "argb-confirmed.txt",
];
const MAGIC: &[u8] = b"RGBTOOL\x01";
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

fn decode(mut bytes: &[u8]) -> Result<Snapshot> {
    bytes = bytes
        .strip_prefix(MAGIC)
        .ok_or("Unrecognized Redline profile backup")?;
    let mut result = Vec::with_capacity(FILES.len());
    for _ in FILES {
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

fn replace(path: &Path, data: &[u8]) -> Result<()> {
    let temporary = path.with_extension(format!("rgb-{}.tmp", std::process::id()));
    fs::write(&temporary, data)?;
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(temporary);
        return Err(error.into());
    }
    Ok(())
}

fn write_snapshot(dir: &Path, snapshot: &Snapshot) -> Result<()> {
    for (name, data) in FILES.iter().zip(snapshot) {
        let path = dir.join(name);
        if let Some(data) = data {
            replace(&path, data)?;
        } else if let Err(error) = fs::remove_file(&path) {
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error.into());
            }
        }
    }
    Ok(())
}

pub fn backup() -> Result<std::path::PathBuf> {
    let path = profile_path()?.with_file_name("profile-backup.rgbtool");
    let dir = path.parent().ok_or("Profile directory unavailable")?;
    fs::create_dir_all(dir)?;
    replace(&path, &encode(&capture(dir)?))?;
    Ok(path)
}

pub fn restore() -> Result<()> {
    let path = profile_path()?.with_file_name("profile-backup.rgbtool");
    let dir = path.parent().ok_or("Profile directory unavailable")?;
    if fs::metadata(&path)?.len() > (FILES.len() * (MAX_FILE + 4) + MAGIC.len()) as u64 {
        return Err("Backup is too large".into());
    }
    let backup = decode(&fs::read(path.clone())?)?;
    let current = capture(dir)?;
    replace(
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
