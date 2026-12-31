use super::*;
use crate::hardware::Device;

pub(in crate::window) fn export() -> Result<PathBuf> {
    save_report(directory()?, Device::enabled)
}

fn save_report(dir: &Path, enabled: impl Fn(Device) -> bool) -> Result<PathBuf> {
    let mut report = format!(
        "Redline {} / local diagnostics v1\n\nModule selection\n",
        env!("CARGO_PKG_VERSION")
    );
    for device in Device::ALL {
        let status = if enabled(device) {
            "enabled"
        } else {
            "omitted"
        };
        report.push_str(&format!("{}: {status}\n", device.id()));
    }
    report.push_str("\nSaved presets\n");
    for section in SECTIONS {
        let status = match Preset::saved(dir, section) {
            Ok(None) => "missing",
            Ok(Some(preset)) => {
                if preset.merge(&mut vec![None; FILES.len()]).is_ok() {
                    "valid"
                } else {
                    "invalid"
                }
            }
            Err(_) => "invalid or unavailable",
        };
        report.push_str(&format!("{}: {status}\n", section.name()));
    }
    let path = dir.join("Redline-report.txt");
    atomic_write(&path, report.as_bytes())?;
    Ok(path)
}

#[test]
fn export_uses_only_fixed_labels_and_health_states() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/validation/astra")
        .join(format!("private-report-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join(FILES[14]), "87").unwrap();
    save_sections(&dir, &[Brightness]).unwrap();
    let private = b"private-user-name private-game.exe sensitive-macro-text";
    let broken = dir.join(PRESET_FOLDER).join(Macros.filename());
    fs::write(&broken, private).unwrap();
    fs::write(dir.join("private.log"), private).unwrap();
    let file = save_report(&dir, |d| d == Device::Headset).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("headset: enabled\n"));
    assert!(text.contains("ram: omitted\n"));
    assert!(text.contains("Macros: invalid or unavailable\n"));
    assert!(text.contains("Lighting brightness: valid\n"));
    assert!(text.contains("Cooling: missing\n"));
    assert!(
        !text.contains("private")
            && !text.contains("sensitive")
            && !text.contains("brightness: 87")
    );
    assert_eq!(fs::read(broken).unwrap(), private);
    assert_eq!(
        text.lines().filter(|l| l.contains(": ")).count(),
        Device::ALL.len() + SECTIONS.len()
    );
    fs::remove_dir_all(dir).unwrap();
}
