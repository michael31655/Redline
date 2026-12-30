use super::*;
use std::{io::Read, os::windows::fs::OpenOptionsExt};
use windows_sys::Win32::{
    Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE},
    Storage::FileSystem::FILE_SHARE_DELETE,
};

const NAME: &str = ".redline-pending";
const HEADER: &[u8] = b"REDLINE-SAVE\x01";
const LIMIT: usize = 96 * 1024 * 1024;
const INVALID: &str =
    "Invalid recovery record. Keep a copy of the settings folder before restoring a backup.";

fn digest(data: &[u8]) -> Result<[u8; 32]> {
    let mut out = [0; 32];
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            data.as_ptr(),
            data.len().try_into()?,
            out.as_mut_ptr(),
            32,
        )
    };
    if status < 0 {
        return Err("Windows could not verify the recovery record.".into());
    }
    Ok(out)
}

fn encode_change(
    table: &[&str],
    names: &[&str],
    before: &Snapshot,
    after: &Snapshot,
) -> Result<Vec<u8>> {
    let mut bytes = HEADER.to_vec();
    bytes.extend(digest(table.join("\n").as_bytes())?);
    for name in table {
        if let Some(i) = names
            .iter()
            .position(|n| n == name)
            .filter(|&i| before[i] != after[i])
        {
            for data in [&before[i], &after[i]] {
                append_entries(&mut bytes, std::slice::from_ref(data));
            }
        } else {
            bytes.extend([255; 8]);
        }
        if bytes.len() > LIMIT - 32 {
            return Err("Profile changes exceed the recovery limit.".into());
        }
    }
    bytes.extend(digest(&bytes)?);
    Ok(bytes)
}

fn plain_file(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Ok(m) if m.is_file() => Ok(true),
        Ok(_) => Err(format!("Expected an ordinary settings file at {}", path.display()).into()),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn check_idle(dir: &Path) -> Result<()> {
    for path in [dir.join(NAME), dir.join(PRESET_FOLDER).join(NAME)] {
        if plain_file(&path)? {
            return Err(format!(
                "An unfinished save exists at {}. Restart Redline to recover it.",
                path.display()
            )
            .into());
        }
    }
    Ok(())
}

fn open(path: &Path) -> Result<(fs::File, Vec<u8>)> {
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_DELETE)
        .open(path)
        .map_err(|e| {
            format!(
                "Close other Redline sessions and reopen to recover {} ({e})",
                path.display()
            )
        })?;
    let mut bytes = Vec::new();
    (&file).take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err(INVALID.into());
    }
    Ok((file, bytes))
}

fn current(dir: &Path, name: &str) -> Result<Option<Vec<u8>>> {
    let path = dir.join(name);
    if !plain_file(&path)? {
        return Ok(None);
    }
    if PRESET_FILES.contains(&name) {
        Ok(Some(read_preset(&path)?))
    } else {
        capture_file(dir, name)
    }
}

pub(super) fn commit(
    dir: &Path,
    names: &[&str],
    before: &Snapshot,
    after: &Snapshot,
    apply: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let table = if names == FILES { FILES } else { &PRESET_FILES };
    if names.len() != before.len()
        || names.len() != after.len()
        || names
            .iter()
            .enumerate()
            .any(|(i, n)| !table.contains(n) || names[..i].contains(n))
    {
        return Err("Invalid settings group.".into());
    }
    let changed = || (0..names.len()).filter(|&i| before[i] != after[i]);
    for i in changed() {
        if current(dir, names[i])? != before[i] {
            return Err(format!(
                "{} changed during the save. Reopen Redline and try again.",
                names[i]
            )
            .into());
        }
    }
    if changed().count() < 2 {
        return apply();
    }
    let path = dir.join(NAME);
    let record = encode_change(table, names, before, after)?;
    crate::settings::create_exclusive(&path, &record)?;
    let (_guard, bytes) = open(&path)?;
    if bytes != record {
        return Err("Pending profile recovery. Restart Redline before saving.".into());
    }
    let result = apply();
    if result.is_ok()
        || changed().all(|i| current(dir, names[i]).is_ok_and(|data| data == before[i]))
    {
        fs::remove_file(path)?;
    }
    result
}

fn recover(dir: &Path, table: &[&str], limit: usize) -> Result<()> {
    let path = dir.join(NAME);
    if !plain_file(&path)? {
        return Ok(());
    }
    if dir.symlink_metadata()?.is_symlink() {
        return Err(INVALID.into());
    }
    let (_guard, bytes) = open(&path)?;
    let (payload, checksum) = bytes.split_at(bytes.len().checked_sub(32).ok_or(INVALID)?);
    if checksum != digest(payload)? {
        return Err(INVALID.into());
    }
    let prior = &table[..table.len() - 1];
    let prior_digest = digest(prior.join("\n").as_bytes())?;
    let table = if payload
        .strip_prefix(HEADER)
        .is_some_and(|v| v.starts_with(&prior_digest))
    {
        prior
    } else {
        table
    };
    let layout = digest(table.join("\n").as_bytes())?;
    let entries = payload
        .strip_prefix(HEADER)
        .and_then(|p| p.strip_prefix(layout.as_slice()))
        .ok_or(INVALID)?;
    let pairs = read_bounded_entries(entries, table.len() * 2, limit)?;
    let mut complete = true;
    let mut rollback = Vec::new();
    for (&name, pair) in table.iter().zip(pairs.as_chunks::<2>().0) {
        if pair[0] == pair[1] {
            continue;
        }
        let value = current(dir, name)?;
        if value == pair[0] {
            complete = false
        } else if value == pair[1] {
            rollback.push((name, &pair[0]))
        } else {
            return Err(format!("{} changed outside the interrupted save. Back up this folder before resolving the conflict.",name).into());
        }
    }
    if !complete {
        for (name, value) in rollback.into_iter().rev() {
            replace(&dir.join(name), value.as_deref())?
        }
    }
    fs::remove_file(path)?;
    Ok(())
}

pub(crate) fn recover_profiles(dir: &Path) -> Result<()> {
    for (folder, table, limit) in [
        (dir.to_path_buf(), FILES, MAX_FILE),
        (dir.join(PRESET_FOLDER), &PRESET_FILES[..], MAX_PRESET),
    ] {
        recover(&folder, table, limit)
            .map_err(|e| format!("Could not recover {}. {e}", folder.join(NAME).display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/validation/astra");
        fs::create_dir_all(&root).unwrap();
        let dir = root.join(format!(
            "journal-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn every_interruption_recovers_one_generation() {
        let root = fixture();
        let presets = root.join(PRESET_FOLDER);
        fs::create_dir(&presets).unwrap();
        for (dir, table) in [(&root, FILES), (&presets, &PRESET_FILES[..])] {
            let names = &table[..3];
            let before = vec![None, Some(vec![7]), Some(vec![2])];
            let after = vec![Some(vec![1]), Some(vec![8]), None];
            for count in 0..=3 {
                for (i, name) in names.iter().enumerate() {
                    let source = if i < count { &after } else { &before };
                    replace(&dir.join(name), source[i].as_deref()).unwrap();
                }
                fs::write(
                    dir.join(NAME),
                    encode_change(table, names, &before, &after).unwrap(),
                )
                .unwrap();
                assert!(check_idle(&root).is_err());
                assert!(transfer::collect(&root).is_err());
                recover_profiles(&root).unwrap();
                recover_profiles(&root).unwrap();
                let expected = if count == 3 { &after } else { &before };
                for (i, name) in names.iter().enumerate() {
                    assert_eq!(current(dir, name).unwrap(), expected[i]);
                    replace(&dir.join(name), None).unwrap();
                }
                check_idle(&root).unwrap();
            }
        }
        fs::remove_dir(presets).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn locked_damaged_or_conflicting_records_never_overwrite_edits() {
        let dir = fixture();
        let path = dir.join(NAME);
        let before = vec![None; FILES.len()];
        let mut after = before.clone();
        after[0] = Some(vec![1]);
        after[1] = Some(vec![2]);
        after[2] = Some(vec![3]);
        let data = encode_change(FILES, FILES, &before, &after).unwrap();
        fs::write(dir.join(FILES[0]), [1]).unwrap();
        fs::write(&path, &data[..data.len() - 1]).unwrap();
        assert!(recover_profiles(&dir).is_err());
        fs::write(&path, data).unwrap();
        let guard = open(&path).unwrap();
        assert!(recover_profiles(&dir).is_err());
        drop(guard);
        fs::write(dir.join(FILES[2]), [9]).unwrap();
        assert!(recover_profiles(&dir).is_err());
        assert_eq!(fs::read(dir.join(FILES[0])).unwrap(), [1]);
        assert_eq!(fs::read(dir.join(FILES[2])).unwrap(), [9]);
        fs::remove_file(dir.join(FILES[2])).unwrap();
        recover_profiles(&dir).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn commit_publishes_before_first_change_and_retains_failed_rollback() {
        let dir = fixture();
        let before = vec![None; FILES.len()];
        let mut after = before.clone();
        after[0] = Some(vec![1]);
        after[1] = Some(vec![2]);
        assert!(commit(&dir, FILES, &before, &after, || {
            assert!(dir.join(NAME).exists());
            assert!(recover_profiles(&dir).is_err());
            fs::write(dir.join(FILES[0]), [1])?;
            Err("simulated rollback failure".into())
        })
        .is_err());
        recover_profiles(&dir).unwrap();
        update_files(&dir, FILES, &before, &after).unwrap();
        check_idle(&dir).unwrap();
        update_files(&dir, FILES, &after, &before).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
