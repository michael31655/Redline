use crate::Result;
use std::{
    env, fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Mutex, OnceLock,
    },
    time::{SystemTime, UNIX_EPOCH},
};

pub const LIGHTING_PROFILE: &str = "profile.txt";
pub const DEFAULT_HEADER_COUNTS: [u8; 3] = [120; 3];
pub const PROFILE_FILES: &[&str] = &[
    LIGHTING_PROFILE,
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
    "background-mode.txt",
    "keyboard-mode.txt",
    "cooling-plans.txt",
    "lighting-brightness.txt",
    "game-profiles.txt",
    "cooler-lighting.txt",
    "headset-preferences.txt",
    "headset-eq.txt",
    "headset-mic-boost.txt",
    "ram-leds.txt",
    "pump-leds.txt",
    "headset-logo-control.txt",
];
pub const PRESET_FOLDER: &str = "Presets";
pub const PRESET_FILES: [&str; 18] = [
    "System lighting.redpreset",
    "Keyboard lighting.redpreset",
    "Mouse lighting.redpreset",
    "Mousepad lighting.redpreset",
    "Mouse DPI.redpreset",
    "Mouse hot keys.redpreset",
    "Macros.redpreset",
    "Cooling.redpreset",
    "Preferences.redpreset",
    "Lighting brightness.redpreset",
    "Game profiles.redpreset",
    "Cooler lighting.redpreset",
    "Headset preferences.redpreset",
    "Headset EQ.redpreset",
    "Headset mic boost.redpreset",
    "RAM lighting.redpreset",
    "Pump lighting.redpreset",
    "Headset logo control.redpreset",
];

static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
static DIRECTORY_INIT: Mutex<()> = Mutex::new(());
#[cfg(windows)]
static PROVISIONAL: OnceLock<PathBuf> = OnceLock::new();
#[cfg(windows)]
static RECOVERY_REPORTED: AtomicBool = AtomicBool::new(false);
static WRITES_HELD: Mutex<Option<PathBuf>> = Mutex::new(None);
static TEMP_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
fn documents() -> Result<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr::null_mut};
    use windows_sys::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath},
    };
    let mut value = null_mut();
    let status = unsafe { SHGetKnownFolderPath(&FOLDERID_Documents, 0, null_mut(), &mut value) };
    if status < 0 || value.is_null() {
        return Err(format!("Windows could not locate Documents ({status:#010x}).").into());
    }
    let mut len = 0;
    unsafe {
        while *value.add(len) != 0 {
            len += 1;
        }
        let path = PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(value, len)));
        CoTaskMemFree(value.cast());
        Ok(path)
    }
}

#[cfg(not(windows))]
fn documents() -> Result<PathBuf> {
    Ok(PathBuf::from(env::var_os("HOME").ok_or("Home folder is unavailable")?).join("Documents"))
}

#[cfg(windows)]
pub fn existing_directory() -> Result<PathBuf> {
    if let Some(path) = DIRECTORY.get() { return Ok(path.clone()); }
    let fallback = env::var_os("LOCALAPPDATA").map(|root| PathBuf::from(root).join("Redline"));
    if let Some(path) = marked_location(fallback.as_deref())? { return Ok(path.to_owned()); }
    Ok(documents()?.join("Redline"))
}

fn marked_location(local: Option<&Path>) -> Result<Option<&Path>> {
    match local {
        Some(path) if path.join(".local-storage").try_exists()? => Ok(Some(path)),
        _ => Ok(None),
    }
}

pub fn directory() -> Result<&'static Path> {
    if let Some(path) = DIRECTORY.get() {
        return Ok(path);
    }
    let _initialize = DIRECTORY_INIT.lock().map_err(|_| "Redline settings initialization was interrupted.")?;
    if let Some(path) = DIRECTORY.get() {
        return Ok(path);
    }
    #[cfg(windows)]
    let protected = crate::admin::profile();
    #[cfg(not(windows))]
    let protected: Option<&Path> = None;
    #[cfg(windows)]
    let earlier = PROVISIONAL.get();
    #[cfg(not(windows))]
    let earlier: Option<&PathBuf> = None;
    let path = match (earlier, protected) {
        (Some(path), _) => path.clone(),
        (_, Some(path)) => path.to_path_buf(),
        _ => choose_location(documents().map(|path| path.join("Redline")))?,
    };
    #[cfg(windows)]
    match finish_recovery(&path, if earlier.is_none() { &[50, 100, 200, 400, 800, 1000] } else { &[] }) {
        Ok(true) if earlier.is_some() => log_at(&path, "recovery", "Finished the interrupted save. Saving is available again."),
        Ok(true) => {}
        Ok(false) => {
            if earlier.is_none() {
                log_at(&path, "recovery", "Another program is using the recovery file. Settings loaded and saving is paused until it is released.");
            }
            return Ok(PROVISIONAL.get_or_init(|| path));
        }
        Err(error) => {
            if !RECOVERY_REPORTED.swap(true, Ordering::Relaxed) {
                log_at(&path, "recovery", &error.to_string());
            }
            return Err(error);
        }
    }
    initialize_defaults(&path)?;
    #[cfg(windows)]
    if let Err(error) = crate::window::ensure_presets(&path) {
        log_at(&path, "preset-defaults", &error.to_string());
    }
    Ok(DIRECTORY.get_or_init(|| path))
}

fn hold_writes(folder: Option<&Path>) {
    *WRITES_HELD.lock().unwrap_or_else(|e| e.into_inner()) = folder.map(Path::to_path_buf);
}

#[cfg(windows)]
fn finish_recovery(path: &Path, waits: &[u64]) -> Result<bool> {
    hold_writes(None);
    let mut waits = waits.iter();
    loop {
        match crate::window::recover_profiles(path) {
            Ok(()) => return Ok(true),
            Err(error) if !error.is::<crate::window::RecoveryBusy>() => return Err(error),
            Err(_) => match waits.next() {
                Some(&ms) => std::thread::sleep(std::time::Duration::from_millis(ms)),
                None => {
                    hold_writes(Some(path));
                    return Ok(false);
                }
            },
        }
    }
}

#[cfg(windows)]
#[test]
fn a_locked_recovery_file_keeps_settings_readable_and_pauses_writes() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/validation/astra")
        .join(format!("startup-locked-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let setting = dir.join("naga-dpi.txt");
    atomic_write(&setting, b"800").unwrap();
    let record = dir.join(".redline-pending");
    fs::write(&record, b"").unwrap();
    let reader = fs::File::open(&record).unwrap();
    assert!(!finish_recovery(&dir, &[1, 1]).unwrap());
    assert_eq!(read_setting(&setting).unwrap(), "800");
    assert!(atomic_write(&setting, b"900").is_err());
    drop(reader);
    assert!(finish_recovery(&dir, &[]).unwrap());
    assert!(!record.exists());
    atomic_write(&setting, b"900").unwrap();
    fs::write(&record, b"damaged").unwrap();
    assert!(finish_recovery(&dir, &[]).is_err());
    fs::remove_dir_all(dir).unwrap();
}

fn choose_location(preferred: Result<PathBuf>) -> Result<PathBuf> {
    let fallback = env::var_os("LOCALAPPDATA").map(|root| PathBuf::from(root).join("Redline"));
    if let Some(local) = marked_location(fallback.as_deref())? {
        return Ok(local.to_owned());
    }
    let result = match &preferred {
        Ok(path) => probe_folder(path),
        Err(error) => Err(io::Error::other(error.to_string()).into()),
    };
    match result {
        Ok(()) => preferred,
        Err(error) => {
            let Some(local) = fallback else {
                return Err(error);
            };
            probe_folder(&local).map_err(|fallback_error| {
                io::Error::other(format!(
                    "Documents: {error}\nLocal AppData: {fallback_error}"
                ))
            })?;
            if let Ok(path) = preferred {
                copy_settings(&path, &local)?;
            }
            atomic_write(&local.join(".local-storage"), b"1")?;
            log_at(
                &local,
                "storage",
                &format!("Using local settings because Documents failed. {error}"),
            );
            Ok(local)
        }
    }
}

fn initialize_defaults(path: &Path) -> Result<()> {
    let lighting = path.join(LIGHTING_PROFILE);
    if !lighting.try_exists()? {
        let defaults = crate::encode_lighting([None; 7], DEFAULT_HEADER_COUNTS);
        create_settings(&lighting, defaults.as_bytes())?;
    }
    Ok(())
}

fn copy_settings(old: &Path, path: &Path) -> Result<()> {
    let files = PROFILE_FILES.iter().chain(&[
        "naga-onboard-backup.txt",
        "naga-replacements.txt",
        "profile-backup.rgbtool",
        "Saved Profile.redline",
        "before-restore.rgbtool",
    ]).map(PathBuf::from);
    let presets = PRESET_FILES.iter().map(|name| Path::new(PRESET_FOLDER).join(name));
    for name in files.chain(presets) {
        let destination = path.join(&name);
        if destination.exists() {
            continue;
        }
        let bytes = match fs::read(old.join(&name)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        create_settings(&destination, &bytes)?;
    }
    Ok(())
}

fn path_error(task: &str, path: &Path, source: io::Error) -> io::Error {
    io::Error::new(
        source.kind(),
        format!("Could not {task} at {}. {source}", path.display()),
    )
}

pub(crate) const MAX_PROFILE_BYTES: usize = 2 * 1024 * 1024;

pub(crate) fn read_setting(path: impl AsRef<Path>) -> io::Result<String> {
    use std::io::Read;
    let mut text = String::new();
    fs::File::open(path)?.take(MAX_PROFILE_BYTES as u64 + 1).read_to_string(&mut text)?;
    if text.len() > MAX_PROFILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Setting exceeds the profile size limit."));
    }
    Ok(text)
}

#[cfg(all(test, windows))]
#[test]
fn automation_files_obey_the_backup_limit() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/validation/astra");
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("bounded-{}.txt", std::process::id()));
    fs::write(&path, vec![b'a'; MAX_PROFILE_BYTES]).unwrap();
    assert_eq!(read_setting(&path).unwrap().len(), MAX_PROFILE_BYTES);
    fs::write(&path, vec![b'a'; MAX_PROFILE_BYTES + 1]).unwrap();
    assert_eq!(read_setting(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
    fs::remove_file(path).unwrap();
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    write_settings(path, data, true)
}

pub(crate) fn create_settings(path: &Path, data: &[u8]) -> Result<()> {
    write_settings(path, data, false)
}

#[cfg(windows)]
pub(crate) fn create_guarded(path: &Path, data: &[u8]) -> Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_DELETE;
    let folder = path.parent().ok_or("Settings directory unavailable")?;
    fs::create_dir_all(folder)
        .map_err(|error| path_error("open settings folder", folder, error))?;
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary = folder.join(format!("redline-{}-{sequence}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(FILE_SHARE_DELETE)
        .open(&temporary)
        .map_err(|error| path_error("create a recovery file", &temporary, error))?;
    let result = file
        .write_all(data)
        .and_then(|()| file.sync_all())
        .and_then(|()| retry_locked(|| create_from_temp(&temporary, path)));
    if let Err(error) = result {
        let _ = fs::remove_file(temporary);
        return Err(path_error("install the recovery file", path, error).into());
    }
    Ok(file)
}

pub(crate) fn locked(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(5 | 32 | 33))
}

pub(crate) fn retry_locked<T>(mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut attempt = 0;
    loop {
        match action() {
            Err(error) if attempt < 3 && locked(&error) => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(35 * attempt));
            }
            result => return result,
        }
    }
}

fn write_settings(path: &Path, data: &[u8], replace: bool) -> Result<()> {
    if WRITES_HELD.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|held| path.starts_with(held)) {
        return Err("Another program is using Redline's recovery file. Nothing was saved. Try again in a moment.".into());
    }
    let folder = path.parent().ok_or("Settings directory unavailable")?;
    fs::create_dir_all(folder)
        .map_err(|error| path_error("open settings folder", folder, error))?;
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary = folder.join(format!("redline-{}-{sequence}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| path_error("create a temporary settings file", &temporary, error))?;
    let result = (|| -> Result<()> {
        file.write_all(data)
            .and_then(|()| file.sync_all())
            .map_err(|error| path_error("write a temporary settings file", &temporary, error))?;
        drop(file);
        let installed = retry_locked(|| if replace {
            fs::rename(&temporary, path)
        } else {
            create_from_temp(&temporary, path)
        });
        match installed {
            Err(error) if !replace && error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            result => result.map_err(|error| path_error("install settings file", path, error).into()),
        }
    })();
    if !replace || result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(windows)]
fn create_from_temp(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;

    let from: Vec<u16> = from.as_os_str().encode_wide().chain([0]).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain([0]).collect();
    if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(windows))]
fn create_from_temp(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)
}

#[test]
fn fresh_settings_seed_a_valid_profile_without_overwriting_custom_colors() {
    let path = std::env::temp_dir().join(format!(
        "redline-default-settings-{}-{}", std::process::id(), TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    initialize_defaults(&path).unwrap();
    let profile = path.join(LIGHTING_PROFILE);
    let generated = fs::read_to_string(&profile).unwrap();
    assert_eq!(crate::decode_lighting(&generated).unwrap(), ([None; 7], DEFAULT_HEADER_COUNTS));

    let custom = crate::encode_lighting([Some([17, 34, 51]); 7], [42; 3]);
    atomic_write(&profile, custom.as_bytes()).unwrap();
    initialize_defaults(&path).unwrap();
    create_settings(&profile, generated.as_bytes()).unwrap();
    assert_eq!(fs::read_to_string(&profile).unwrap(), custom);
    fs::remove_file(profile).unwrap();
    fs::remove_dir(path).unwrap();
}

pub fn log(event: &str, detail: &str) {
    let Ok(directory) = directory() else { return };
    log_at(directory, event, detail);
}

fn log_at(directory: &Path, event: &str, detail: &str) {
    let folder = directory.join("Logs");
    if fs::create_dir_all(&folder).is_err() {
        return;
    }
    let path = folder.join("redline.log");
    if fs::metadata(&path).is_ok_and(|meta| meta.len() >= 256 * 1024)
        && fs::rename(&path, folder.join("redline.previous.log")).is_err()
    {
        return;
    }
    if let Ok(mut file) = fs::OpenOptions::new().append(true).create(true).open(path) {
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let line = detail
            .chars()
            .map(|ch| if ch.is_control() { ' ' } else { ch })
            .take(1500)
            .collect::<String>();
        let _ = writeln!(file, "{time} {event} {line}");
    }
}

pub fn check_storage() -> Result<PathBuf> {
    let directory = directory()?;
    probe_folder(directory)?;
    Ok(directory.to_path_buf())
}

fn probe_folder(directory: &Path) -> Result<()> {
    let test = directory.join(format!("redline-write-check-{}.txt", std::process::id()));
    atomic_write(&test, b"new")?;
    let result = atomic_write(&test, b"replace");
    let cleanup = fs::remove_file(&test);
    result?;
    cleanup.map_err(|error| path_error("remove the storage test file", &test, error))?;
    Ok(())
}

#[cfg(windows)]
mod startup {
    use std::{
        env,
        io,
        os::windows::ffi::OsStrExt,
        path::Path,
        ptr::null_mut,
    };
    use windows_sys::{
        core::w,
        Win32::{
            Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
            System::Registry::*,
        },
    };

    const KEY: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const NAME: *const u16 = w!("Redline");
    const LEGACY: *const u16 = w!("RgbTool");

    pub(super) fn startup_command(exe: &Path) -> Vec<u16> {
        let mut command = vec![b'"' as u16];
        command.extend(exe.as_os_str().encode_wide());
        command.extend("\" --startup".encode_utf16());
        command.push(0);
        command
    }

    pub(super) fn text(value: &[u16]) -> String {
        let end = value.iter().position(|&char| char == 0).unwrap_or(value.len());
        String::from_utf16_lossy(&value[..end])
    }

    fn read_wide(name: *const u16) -> Option<Vec<u16>> {
        let mut size = 0;
        let status = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, KEY, name, RRF_RT_REG_SZ, null_mut(), null_mut(), &mut size)
        };
        if status != ERROR_SUCCESS || !(2..=65_536).contains(&size) || !size.is_multiple_of(2) {
            return None;
        }
        let mut buffer = vec![0; size as usize / 2];
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                KEY,
                name,
                RRF_RT_REG_SZ,
                null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        (status == ERROR_SUCCESS).then_some(buffer)
    }

    pub fn enabled() -> bool {
        crate::admin::active() || read_wide(NAME).is_some() || read_wide(LEGACY).is_some()
    }

    pub(super) fn rewrite_needed(legacy: bool, current: Option<&str>, expected: &str) -> bool {
        if current.is_none() && !legacy {
            return false;
        }
        legacy || current != Some(expected)
    }

    pub(super) fn sync_allowed(exe: &Path) -> io::Result<bool> {
        Ok(!exe.with_file_name(".no-startup-sync").try_exists()?)
    }

    pub fn sync() -> io::Result<()> {
        if crate::admin::active() { return Ok(()); }
        let exe = env::current_exe()?;
        if !sync_allowed(&exe)? { return Ok(()); }
        let legacy = read_wide(LEGACY).is_some();
        let current = read_wide(NAME).as_deref().map(text);
        let expected = text(&startup_command(&exe));
        if rewrite_needed(legacy, current.as_deref(), &expected) {
            update(true)
        } else {
            Ok(())
        }
    }

    pub fn update(enabled: bool) -> io::Result<()> {
        if crate::admin::active() {
            return Err(io::Error::other("Manage administrator startup with the Redline setup script."));
        }
        let value = if enabled {
            Some(startup_command(&env::current_exe()?))
        } else {
            None
        };
        let mut key = null_mut();
        let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, KEY, 0, KEY_SET_VALUE, &mut key) };
        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let (status, legacy) = unsafe {
            let result = match &value {
                Some(value) => RegSetValueExW(
                    key,
                    NAME,
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                ),
                None => RegDeleteValueW(key, NAME),
            };
            let legacy = RegDeleteValueW(key, LEGACY);
            RegCloseKey(key);
            (result, legacy)
        };
        let ok = status == ERROR_SUCCESS || (!enabled && status == ERROR_FILE_NOT_FOUND);
        let legacy_ok = legacy == ERROR_SUCCESS || legacy == ERROR_FILE_NOT_FOUND;
        if ok && legacy_ok {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(
                if ok { legacy } else { status } as i32
            ))
        }
    }
}

#[cfg(windows)]
pub use startup::{enabled as startup_enabled, sync as startup_sync, update as set_startup};

#[cfg(all(test, windows))]
mod startup_tests {
    use super::startup::*;

    #[test]
    fn command_quotes_the_exe_and_marks_startup() {
        let command = startup_command(std::path::Path::new(r"C:\Apps\Redline.exe"));
        assert_eq!(
            text(&command),
            r#""C:\Apps\Redline.exe" --startup"#
        );
        assert_eq!(command.last(), Some(&0));
    }

    #[test]
    fn isolated_release_skips_automatic_run_entry_repair() {
        let folder = std::env::temp_dir().join(format!("redline-sync-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let exe = folder.join("Redline.exe");
        let flag = folder.join(".no-startup-sync");
        assert!(sync_allowed(&exe).unwrap());
        std::fs::write(&flag, []).unwrap();
        assert!(!sync_allowed(&exe).unwrap());
        std::fs::remove_file(flag).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn rewrite_skips_when_startup_is_off() {
        assert!(!rewrite_needed(false, None, r#""C:\Redline.exe" --startup"#));
    }

    #[test]
    fn rewrite_skips_when_the_current_entry_matches() {
        assert!(!rewrite_needed(
            false,
            Some(r#""C:\Redline.exe" --startup"#),
            r#""C:\Redline.exe" --startup"#
        ));
    }

    #[test]
    fn rewrite_fires_on_a_stale_command() {
        assert!(rewrite_needed(
            false,
            Some(r#""E:\dev\Redline.exe" --startup"#),
            r#""C:\Redline.exe" --startup"#
        ));
    }

    #[test]
    fn rewrite_fires_on_legacy_migration() {
        assert!(rewrite_needed(true, None, r#""C:\Redline.exe" --startup"#));
        assert!(rewrite_needed(
            true,
            Some(r#""C:\Redline.exe" --startup"#),
            r#""C:\Redline.exe" --startup"#
        ));
    }
}
