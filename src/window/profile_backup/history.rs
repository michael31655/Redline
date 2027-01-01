use super::*;

fn valid(section: Section, bytes: &[u8]) -> bool {
    let Ok(preset) = Preset::parse(bytes) else {
        return false;
    };
    preset.section == section && preset.merge(&mut vec![None; FILES.len()]).is_ok()
}

pub(super) fn remember(dir: &Path, section: Section, bytes: &[u8]) -> Result<()> {
    if section == HeadsetLogo || !valid(section, bytes) {
        return Ok(());
    }
    let folder = dir.join("Backups");
    fs::create_dir_all(&folder)?;
    let meta = folder.symlink_metadata()?;
    if !meta.is_dir() || meta.is_symlink() || fs::read_link(&folder).is_ok() {
        return Err("Check the Redline Backups folder. Expected a local directory.".into());
    }
    let path = |slot| folder.join(format!("{slot}-{}", section.filename()));
    let mut older = Vec::new();
    for slot in 1..=3 {
        let file = path(slot);
        if !file.try_exists()? {
            continue;
        }
        if !file.symlink_metadata()?.is_file() {
            return Err("Invalid preset history file.".into());
        }
        let data = read_preset(&file)?;
        if slot == 1 && data == bytes {
            return Ok(());
        }
        if data != bytes && valid(section, &data) && !older.contains(&data) {
            older.push(data);
        }
    }
    for (index, data) in older.iter().take(2).enumerate().rev() {
        atomic_write(&path(index + 2), data)?;
    }
    atomic_write(&path(1), bytes)?;
    Ok(())
}

#[test]
fn history_keeps_three_valid_changes_and_recovers_with_normal_review() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/validation/astra")
        .join(format!("history-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join(FILES[14]);
    for value in [10, 20, 30, 40, 50, 50] {
        fs::write(&file, value.to_string()).unwrap();
        save_sections(&dir, &[Brightness]).unwrap();
    }
    let history = dir.join("Backups");
    let preset = dir.join(PRESET_FOLDER).join(Brightness.filename());
    fs::write(&preset, b"broken").unwrap();
    save_sections(&dir, &[Brightness]).unwrap();
    assert_eq!(fs::read_dir(&history).unwrap().count(), 3);
    for (slot, value) in [(1, 40), (2, 30), (3, 20)] {
        let path = history.join(format!("{slot}-{}", Brightness.filename()));
        let data = read_preset(&path).unwrap();
        assert!(!valid(System, &data));
        let plan = prepare_import(&dir, Preset::parse(&data).unwrap()).unwrap();
        assert_eq!(
            plan.after[14].as_deref(),
            Some(value.to_string().as_bytes())
        );
        assert_eq!(fs::read(&file).unwrap(), b"50");
        if slot == 3 {
            plan.commit(&dir).unwrap();
        }
        fs::remove_file(path).unwrap();
    }
    assert_eq!(fs::read(&file).unwrap(), b"20");
    for path in [file, preset, dir.join("before-restore.rgbtool")] {
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(history).unwrap();
    fs::remove_dir(dir.join(PRESET_FOLDER)).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[cfg(windows)]
#[test]
fn a_locked_history_slot_never_blocks_the_preset_save() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/validation/astra")
        .join(format!("history-locked-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(FILES[14]);
    for value in ["10", "20"] {
        fs::write(&file, value).unwrap();
        save_sections(&dir, &[Brightness]).unwrap();
    }
    let slot = dir.join("Backups").join(format!("1-{}", Brightness.filename()));
    let before = fs::read(&slot).unwrap();
    let saved = || Preset::saved(&dir, Brightness).unwrap().unwrap().fields;
    let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&slot).unwrap();
    fs::write(&file, "30").unwrap();
    save_sections(&dir, &[Brightness]).unwrap();
    assert_eq!(saved(), [Some(b"30".to_vec())]);
    drop(lock);
    assert_eq!(fs::read(&slot).unwrap(), before);
    fs::write(&file, "40").unwrap();
    save_sections(&dir, &[Brightness]).unwrap();
    assert_eq!(saved(), [Some(b"40".to_vec())]);
    assert_ne!(fs::read(&slot).unwrap(), before);
    fs::remove_dir_all(dir).unwrap();
}
