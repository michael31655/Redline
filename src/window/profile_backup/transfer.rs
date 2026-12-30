use super::*;

pub const LIMIT: usize = 8 * 1024 * 1024;

fn validate(snapshot: &Snapshot) -> Result<()> {
    if snapshot.len() != FILES.len() {
        return Err("Incomplete settings transfer.".into());
    }
    lighting(snapshot)?;
    for section in SECTIONS {
        for &index in section.files() {
            validate_field(section, index, snapshot)?;
        }
    }
    Ok(())
}

pub fn collect(dir: &Path) -> Result<Vec<u8>> {
    let current = capture(dir)?;
    validate(&current)?;
    let mut saved = current.clone();
    let mut found = false;
    for section in SECTIONS {
        let path = dir.join(PRESET_FOLDER).join(section.filename());
        if !path.try_exists()? {
            continue;
        }
        let preset = Preset::parse(&read_preset(&path)?)?;
        if preset.section != section {
            return Err("A saved preset has the wrong category.".into());
        }
        preset.merge(&mut saved)?;
        found = true;
    }
    if !found
        && (dir.join(SAVED).try_exists()? || dir.join("profile-backup.rgbtool").try_exists()?)
    {
        for (field, old) in saved.iter_mut().zip(legacy(dir)?) {
            *field = old;
        }
    }
    if capture(dir)? != current {
        return Err("Settings changed. Please try again.".into());
    }
    let mut data = Vec::new();
    append_entries(&mut data, &current);
    append_entries(&mut data, &saved);
    if data.len() > LIMIT {
        return Err("The combined profile exceeds the 8 MiB transfer limit.".into());
    }
    Ok(data)
}

fn unpack(data: &[u8]) -> Result<(Snapshot, Snapshot)> {
    if data.len() > LIMIT {
        return Err("Transfer too large.".into());
    }
    let mut current = read_entries(data, 2 * FILES.len())?;
    let saved = current.split_off(FILES.len());
    validate(&current)?;
    validate(&saved)?;
    Ok((current, saved))
}

pub fn install(user: &Path, data: &[u8]) -> Result<()> {
    let dest = user.join("Redline");
    if dest.try_exists()? {
        return Ok(());
    }
    let (current, saved) = unpack(data)?;
    let staging = user.join(format!("first-run-{}", std::process::id()));
    fs::create_dir(&staging)?;
    let presets = staging.join(PRESET_FOLDER);
    let publish = (|| -> Result<()> {
        for (&name, bytes) in FILES.iter().zip(&current) {
            if let Some(bytes) = bytes {
                create_settings(&staging.join(name), bytes)?;
            }
        }
        fs::create_dir(&presets)?;
        for section in SECTIONS {
            create_settings(&presets.join(section.filename()), &export(section, &saved)?)?;
        }
        fs::rename(&staging, dest)?;
        Ok(())
    })();
    if publish.is_err() {
        for name in PRESET_FILES {
            let _ = fs::remove_file(presets.join(name));
        }
        for name in FILES {
            let _ = fs::remove_file(staging.join(name));
        }
        let _ = fs::remove_dir(presets);
        let _ = fs::remove_dir(staging);
    }
    publish
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/validation/astra")
                .join(format!(
                    "move-{}-{:?}",
                    std::process::id(),
                    std::thread::current().id()
                ));
            fs::create_dir_all(dir.join("source")).unwrap();
            Self(dir)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn setup_without_a_previous_profile_seeds_only_the_destination() {
        let base = Fixture::new();
        let source = base.0.join("absent");
        let data = collect(&source).unwrap();
        install(&base.0, &data).unwrap();
        assert!(!source.exists());
        let target = base.0.join("Redline");
        assert_eq!(fs::read_dir(target.join(PRESET_FOLDER)).unwrap().count(), 17);
        prepare_load(&target).unwrap();
    }

    #[test]
    fn moves_both_versions_without_recovery_files_or_later_overwrites() {
        let base = Fixture::new();
        let source = base.0.join("source");
        let target = base.0.join("Redline");
        let red = crate::encode_lighting([Some([255, 0, 0]); 7], [42; 3]);
        let blue = crate::encode_lighting([Some([0, 0, 255]); 7], [36; 3]);
        for (index, value) in [
            (0, red.as_str()),
            (7, "0\t4\tprevious"),
            (11, "1"),
            (17, "1 0 #123456 1"),
        ] {
            fs::write(source.join(FILES[index]), value).unwrap();
        }
        let ram = crate::window::led_pages::encode(&[[20, 30, 40]; 24]);
        fs::write(source.join(FILES[20]), &ram).unwrap();
        fs::write(source.join("mic-session-v1"), b"never").unwrap();
        fs::write(source.join("rogue.dll"), b"never").unwrap();
        ensure_presets(&source).unwrap();
        fs::write(source.join(FILES[0]), &blue).unwrap();
        let data = collect(&source).unwrap();
        install(&base.0, &data).unwrap();
        assert_eq!(capture(&target).unwrap(), capture(&source).unwrap());
        assert_eq!(
            fs::read_dir(target.join(PRESET_FOLDER)).unwrap().count(),
            17
        );
        assert!(!target.join("mic-session-v1").exists() && !target.join("rogue.dll").exists());
        assert_eq!(
            prepare_load(&target).unwrap().after[0].as_deref(),
            Some(red.as_bytes())
        );
        fs::write(target.join(FILES[11]), "0").unwrap();
        install(&base.0, &data).unwrap();
        assert_eq!(fs::read(target.join(FILES[11])).unwrap(), b"0");
        assert_eq!(fs::read(source.join(FILES[11])).unwrap(), b"1");
    }

    #[test]
    fn rejects_broken_input_before_creating_protected_settings() {
        let base = Fixture::new();
        let source = base.0.join("source");
        fs::write(source.join(FILES[11]), "2").unwrap();
        assert!(collect(&source).is_err());
        fs::write(source.join(FILES[11]), "1").unwrap();
        let data = collect(&source).unwrap();
        ensure_presets(&source).unwrap();
        fs::write(source.join(PRESET_FOLDER).join(Macros.filename()), b"bad").unwrap();
        assert!(collect(&source).is_err());
        for broken in [&data[..data.len() - 1], &[0; 64][..]] {
            assert!(install(&base.0, broken).is_err());
        }
        assert!(!base.0.join("Redline").exists());
    }
}
