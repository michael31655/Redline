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
    journal::check_idle(dir)?;
    let current = capture(dir)?;
    validate(&current)?;
    let mut saved = current.clone();
    let mut found = false;
    for section in SECTIONS {
        if let Some(preset) = Preset::saved(dir, section)? {
            preset.merge_saved(&mut saved)?;
            found = true;
        }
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
        assert_eq!(fs::read_dir(target.join(PRESET_FOLDER)).unwrap().count(), SECTIONS.len());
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
        fs::write(source.join("mic-session-usb-v1"), b"never").unwrap();
        fs::write(source.join("rogue.dll"), b"never").unwrap();
        ensure_presets(&source).unwrap();
        fs::write(source.join(FILES[0]), &blue).unwrap();
        let data = collect(&source).unwrap();
        install(&base.0, &data).unwrap();
        assert_eq!(capture(&target).unwrap(), capture(&source).unwrap());
        assert_eq!(
            fs::read_dir(target.join(PRESET_FOLDER)).unwrap().count(),
            SECTIONS.len()
        );
        assert!(!target.join("mic-session-usb-v1").exists());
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
    fn partial_preset_repair_reads_only_required_settings() {
        let base = Fixture::new();
        let dir = base.0.join("source");
        let folder = dir.join(PRESET_FOLDER);
        let lighting_file = dir.join(FILES[0]);
        let ram_file = dir.join(FILES[20]);
        let original = crate::encode_lighting([Some([99, 80, 42]); 7], [24, 32, 48]);
        fs::write(&lighting_file, original).unwrap();
        fs::write(&ram_file, crate::window::led_pages::encode(&[[9, 1, 8]; 24])).unwrap();
        ensure_presets(&dir).unwrap();
        let saved = SECTIONS.map(|s| fs::read(folder.join(s.filename())).unwrap());
        fs::File::create(&ram_file).unwrap().set_len(MAX_FILE as u64 + 1).unwrap();
        for section in SECTIONS {
            if section == RamLighting { continue; }
            let path = folder.join(section.filename());
            fs::remove_file(&path).unwrap();
            ensure_presets(&dir).unwrap();
            assert_eq!(fs::read(&path).unwrap(), saved[section as usize]);
        }
        assert!(save_sections(&dir, &[RamLighting]).is_err());
        assert_eq!(fs::read(folder.join(RamLighting.filename())).unwrap(), saved[RamLighting as usize]);
        for section in [RamLighting, MouseLight] {
            fs::remove_file(folder.join(section.filename())).unwrap();
        }
        assert!(ensure_presets(&dir).is_err());
        assert!(!folder.join(MouseLight.filename()).exists());
        assert!(!folder.join(RamLighting.filename()).exists());
        fs::write(&ram_file, crate::window::led_pages::encode(&[[9, 1, 8]; 24])).unwrap();
        ensure_presets(&dir).unwrap();
        fs::File::create(&lighting_file).unwrap().set_len(MAX_FILE as u64 + 1).unwrap();
        fs::remove_file(folder.join(RamLighting.filename())).unwrap();
        ensure_presets(&dir).unwrap();
        for section in SECTIONS {
            let path = folder.join(section.filename());
            assert_eq!(fs::read(&path).unwrap(), saved[section as usize]);
        }
    }

    #[test]
    fn damaged_presets_are_named_and_preserved_during_load_and_transfer() {
        let base = Fixture::new();
        let source = base.0.join("source");
        ensure_presets(&source).unwrap();
        let path = source.join(PRESET_FOLDER).join(Dpi.filename());
        let empty = vec![None; FILES.len()];
        let invalid = vec![Some(b"bad".to_vec()), None];
        let mut bad_dpi = PRESET_MAGIC.to_vec();
        bad_dpi.push(Dpi as u8);
        append_entries(&mut bad_dpi, &invalid);
        for broken in [b"truncated".to_vec(), export(MouseLight, &empty).unwrap(), bad_dpi] {
            fs::write(&path, &broken).unwrap();
            ensure_presets(&source).unwrap();
            let load_error = prepare_load(&source).err().unwrap();
            let transfer_error = collect(&source).unwrap_err();
            for error in [load_error, transfer_error] {
                assert!(error.to_string().contains(Dpi.filename()), "{error}");
            }
            assert_eq!(fs::read(&path).unwrap(), broken);
            assert!(!source.join("before-restore.rgbtool").exists());
            assert!(!base.0.join("Redline").exists());
        }
    }

    #[test]
    fn damaged_logo_preset_points_to_the_page_that_replaces_it() {
        let base = Fixture::new();
        let source = base.0.join("source");
        ensure_presets(&source).unwrap();
        let path = source.join(PRESET_FOLDER).join(HeadsetLogo.filename());
        fs::write(&path, b"broken").unwrap();
        let error = prepare_load(&source).err().unwrap().to_string();
        assert!(error.contains(HeadsetLogo.filename()) && error.contains("Headset Lighting"), "{error}");
        assert!(!error.contains("Backups"), "{error}");
        save_headset_at(&source, "1 0 #FFFFFF", true).unwrap();
        assert!(prepare_load(&source).is_ok());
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
