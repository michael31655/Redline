use super::{open, Device, Profile, Result, REPORTS};
use crate::settings;
use std::{fs, io::Read, path::Path, time::Duration};

const PREVIEW: &str = ".aura-boot-preview-v1";
const ENABLED: &str = ".aura-boot-handoff-v1";
const SAVED: &str = ".aura-boot-commit-v1";
type Frame = [u8; 14];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Action {
    Preview,
    Enable,
    Commit,
}

fn plan(identity: [u8; 8], profile: Profile, counts: [u8; 3], brightness: u8) -> Result<Frame> {
    let (Some(logo), Some(strip)) = (profile[0], profile[6]) else {
        return Err("Save both the motherboard logo and ARGB header 3 first.".into());
    };
    if !(1..=120).contains(&counts[2]) || brightness > 100 {
        return Err("Check the saved ARGB header 3 count and brightness.".into());
    }
    let mut frame = [0; 14];
    frame[..8].copy_from_slice(&identity);
    frame[8..11].copy_from_slice(&crate::dim_color(logo, brightness));
    frame[11..].copy_from_slice(&crate::dim_color(strip, brightness));
    if frame[8..] == [0; 6] {
        return Err("Both boot colors would be black.".into());
    }
    Ok(frame)
}

fn read_plan(dir: &Path) -> Result<Frame> {
    let (profile, counts) = crate::decode_lighting(&settings::read_setting(
        dir.join(settings::LIGHTING_PROFILE),
    )?)?;
    let brightness = match settings::read_setting(dir.join(crate::BRIGHTNESS_FILE)) {
        Ok(text) => crate::parse_brightness(&text)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => 100,
        Err(error) => return Err(error.into()),
    };
    plan([0; 8], profile, counts, brightness)
}

fn recorded(path: &Path) -> Result<Option<Frame>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && meta.len() == 14 => {
            let mut frame = [0; 14];
            fs::File::open(path)?.read_exact(&mut frame)?;
            Ok(Some(frame))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
        _ => Err("Unexpected local boot lighting record.".into()),
    }
}

fn transition(
    dir: &Path,
    frame: Frame,
    action: Action,
    send: impl FnOnce(u32, &Frame) -> Result<()>,
) -> Result<()> {
    let preview = dir.join(PREVIEW);
    if action == Action::Preview {
        send(10, &frame)?;
        return settings::atomic_write(&preview, &frame);
    }
    if recorded(&preview)? != Some(frame) {
        return Err("Preview the current colors on this controller first.".into());
    }
    if action == Action::Commit {
        let saved = dir.join(SAVED);
        if recorded(&saved)? == Some(frame) {
            return Err(
                "This controller save was already attempted. Verify before retrying.".into(),
            );
        }
        settings::atomic_write(&saved, &frame)?;
        send(11, &frame)?;
    }
    settings::atomic_write(&dir.join(ENABLED), &frame)
}

pub(crate) fn configure(action: Action) -> Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    if !unsafe { FindWindowW(windows_sys::core::w!("RgbToolSettings"), std::ptr::null()) }.is_null()
    {
        return Err("Exit Redline before testing motherboard startup lighting.".into());
    }
    use std::os::windows::fs::OpenOptionsExt;
    let dir = settings::existing_directory()?;
    let _exclusive = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .share_mode(0)
        .open(dir.join(".aura-boot-lock"))?;
    let _reports = REPORTS
        .lock()
        .map_err(|_| "Aura report access was interrupted.")?;
    let board = open()?;
    let mut frame = read_plan(&dir)?;
    frame[..8].copy_from_slice(&board.call::<8>(7, &[])?);
    transition(&dir, frame, action, |op, data| {
        board.call::<0>(op, data).map(|_| ())
    })
}

fn restore(dir: &Path, send: impl FnOnce(u32, &Frame) -> Result<()>) -> Result<()> {
    let Some(frame) = recorded(&dir.join(ENABLED))? else {
        return Ok(());
    };
    if frame[8..] == [0; 6] {
        return Err("Invalid boot lighting record.".into());
    }
    send(10, &frame)
}

pub(crate) fn end_session(flags: isize) {
    if flags != 0 || !Device::Aura.enabled() {
        return;
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    if std::thread::Builder::new()
        .spawn(move || {
            let result = settings::existing_directory().and_then(|dir| {
                restore(&dir, |op, data| {
                    let _reports = REPORTS
                        .try_lock()
                        .map_err(|_| "Aura busy during shutdown.")?;
                    open()?.call::<0>(op, data).map(|_| ())
                })
            });
            if let Err(error) = result {
                settings::log("aura-handoff", &error.to_string());
            }
            let _ = tx.send(());
        })
        .is_ok()
    {
        let _ = rx.recv_timeout(Duration::from_millis(350));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_uses_only_saved_board_outputs_and_global_brightness() {
        let mut profile = [Some([255; 3]); 7];
        profile[0] = Some([100, 50, 0]);
        profile[6] = Some([0, 1, 255]);
        let frame = plan([3; 8], profile, [0, 0, 10], 50).unwrap();
        assert_eq!(&frame[8..], &[50, 25, 0, 0, 1, 128]);
        assert!(plan([3; 8], profile, [0; 3], 50).is_err());
        assert!(plan([3; 8], profile, [10; 3], 0).is_err());
        profile[6] = None;
        assert!(plan([3; 8], profile, [10; 3], 50).is_err());
    }

    #[test]
    fn trial_does_not_guess_malformed_settings_or_replace_the_profile() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/validation/astra")
            .join(format!("boot-settings-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        assert!(read_plan(&dir).is_err());
        let input = crate::encode_lighting([Some([10, 22, 40]); 7], [0, 0, 20]);
        let profile = dir.join(settings::LIGHTING_PROFILE);
        fs::write(&profile, &input).unwrap();
        assert_eq!(&read_plan(&dir).unwrap()[8..11], &[10, 22, 40]);
        fs::write(dir.join(crate::BRIGHTNESS_FILE), "invalid").unwrap();
        assert!(read_plan(&dir).is_err());
        fs::write(dir.join(crate::BRIGHTNESS_FILE), "50").unwrap();
        let frame = read_plan(&dir).unwrap();
        assert_eq!(&frame[8..11], &[5, 11, 20]);
        transition(&dir, frame, Action::Preview, |_, _| {
            Err("test failure".into())
        })
        .unwrap_err();
        assert!(!dir.join(PREVIEW).exists());
        transition(&dir, frame, Action::Preview, |_, _| Ok(())).unwrap();
        transition(&dir, frame, Action::Commit, |op, data| {
            assert_eq!((op, *data), (11, frame));
            Ok(())
        })
        .unwrap();
        assert_eq!(recorded(&dir.join(ENABLED)).unwrap(), Some(frame));
        assert_eq!(fs::read_to_string(profile).unwrap(), input);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn profile_change_requires_new_preview_and_shutdown_never_commits() {
        use Action::*;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/validation/astra")
            .join(format!("boot-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dir = root.as_path();
        let frame = [7; 14];
        restore(dir, |_, _| panic!()).unwrap();
        assert!(transition(dir, frame, Commit, |_, _| panic!()).is_err());
        transition(dir, frame, Preview, |op, data| {
            assert_eq!((op, *data), (10, frame));
            Ok(())
        })
        .unwrap();
        restore(dir, |_, _| panic!()).unwrap();
        for index in [0, 8, 13] {
            let mut changed = frame;
            changed[index] += 1;
            assert!(transition(dir, changed, Commit, |_, _| panic!()).is_err());
        }
        transition(dir, frame, Enable, |_, _| panic!()).unwrap();
        for _ in 0..5 {
            restore(dir, |op, data| {
                assert_eq!((op, *data), (10, frame));
                Ok(())
            })
            .unwrap();
        }
        transition(dir, frame, Commit, |op, _| {
            assert_eq!(op, 11);
            Err("simulated interruption".into())
        })
        .unwrap_err();
        assert!(transition(dir, frame, Commit, |_, _| panic!()).is_err());
        fs::write(dir.join(ENABLED), b"broken").unwrap();
        assert!(restore(dir, |_, _| panic!()).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
