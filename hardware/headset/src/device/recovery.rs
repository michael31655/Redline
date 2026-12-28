//! Local crash receipt. Keep it out of importable profiles. The file lock
//! lasts exactly as long as the active session, including normal handback.
use crate::{wire, Result};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
fn boot_epoch() -> Result<u64> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount64() -> u64;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    now.checked_sub(unsafe { GetTickCount64() } / 1000)
        .ok_or_else(|| "Cannot identify the Windows boot.".into())
}

#[cfg(not(windows))]
fn boot_epoch() -> Result<u64> {
    Err("Mic recovery is available only on Windows.".into())
}

fn receipt(receiver: u64, boot: u64) -> [u8; 24] {
    let mut bytes = [0; 24];
    bytes[..8].copy_from_slice(b"RLMIC001");
    bytes[8..16].copy_from_slice(&receiver.to_le_bytes());
    bytes[16..].copy_from_slice(&boot.to_le_bytes());
    bytes
}

pub(super) struct Lease {
    path: PathBuf,
    file: File,
}

impl Lease {
    fn read(path: &Path) -> Result<Option<(Self, [u8; 24])>> {
        let meta = match path.symlink_metadata() {
            Ok(meta) => meta,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        if !meta.is_file() || meta.len() != 24 {
            return Err("Unexpected microphone recovery file.".into());
        }
        let mut file = File::open(path)?;
        file.try_lock()
            .map_err(|_| "Another Redline mic session is active.")?;
        let mut bytes = [0; 24];
        file.read_exact(&mut bytes)?;
        if &bytes[..8] != b"RLMIC001" || file.metadata()?.len() != 24 {
            return Err("Invalid microphone recovery file.".into());
        }
        Ok(Some((
            Self {
                path: path.into(),
                file,
            },
            bytes,
        )))
    }

    fn begin_at(path: &Path, receiver: u64, boot: u64) -> Result<Self> {
        // Only called after confirming firmware mode. An orphaned file
        // can be retired here without changing anything on the headset.
        if let Some((old, _)) = Self::read(path)? {
            old.clear()?;
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)?;
        file.try_lock()?;
        if let Err(error) = file
            .write_all(&receipt(receiver, boot))
            .and_then(|_| file.sync_data())
        {
            drop(file);
            let _ = fs::remove_file(path);
            return Err(error.into());
        }
        Ok(Self {
            path: path.into(),
            file,
        })
    }

    pub(super) fn begin(receiver: u64) -> Result<Option<Self>> {
        let Some(path) = wire::recovery_path() else {
            return Ok(None);
        };
        fs::create_dir_all(path.parent().ok_or("Missing local Redline folder.")?)?;
        Self::begin_at(&path, receiver, boot_epoch()?).map(Some)
    }

    pub(super) fn interrupted(receiver: u64) -> Result<Option<Self>> {
        let Some(path) = wire::recovery_path() else {
            return Ok(None);
        };
        Self::matching(&path, receiver, boot_epoch()?)
    }

    fn matching(path: &Path, receiver: u64, boot: u64) -> Result<Option<Self>> {
        let Some((lease, bytes)) = Self::read(path)? else {
            return Ok(None);
        };
        let saved_boot = u64::from_le_bytes(bytes[16..].try_into()?);
        if saved_boot.abs_diff(boot) > 2 || bytes != receipt(receiver, saved_boot) {
            return Ok(None);
        }
        Ok(Some(lease))
    }

    pub(super) fn clear(self) -> Result<()> {
        // Windows file sharing permits deletion while the lock is held.
        let result = fs::remove_file(&self.path);
        drop(self.file);
        result.map_err(Into::into)
    }
}

#[test]
fn only_a_matching_abandoned_session_can_be_recovered() {
    let path = std::env::temp_dir().join(format!(
        "redline-mic-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    assert!(Lease::matching(&path, 11, 101).unwrap().is_none());
    let held = Lease::begin_at(&path, 11, 101).unwrap();
    assert!(Lease::matching(&path, 11, 101).is_err());
    assert!(Lease::begin_at(&path, 11, 101).is_err());
    drop(held); // Simulate a killed process. The receipt survives but the lock does not.
    assert!(Lease::matching(&path, 12, 101).unwrap().is_none());
    assert!(Lease::matching(&path, 11, 105).unwrap().is_none());
    Lease::matching(&path, 11, 102)
        .unwrap()
        .unwrap()
        .clear()
        .unwrap();
    assert!(!path.exists());
    let normal = Lease::begin_at(&path, 11, 101).unwrap();
    normal.clear().unwrap();
    assert!(Lease::matching(&path, 11, 101).unwrap().is_none());
}
