use crate::Result;
use std::{
    env, fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        OnceLock,
    },
    time::{SystemTime, UNIX_EPOCH},
};

pub const AURA_FIRMWARE_COLOR: &str = "aura-logo-firmware.txt";
pub const PROFILE_FILES: &[&str] = &[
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
    AURA_FIRMWARE_COLOR,
];
pub const PRESET_FOLDER: &str = "Presets";
pub const PRESET_FILES: [&str; 17] = [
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
];

static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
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

pub fn directory() -> Result<&'static Path> {
    if let Some(path) = DIRECTORY.get() {
        return Ok(path);
    }
    let preferred = documents().map(|path| path.join("Redline"));
    let path = choose_location(preferred)?;
    let skipped = import_legacy(&path)?;
    let path = DIRECTORY.get_or_init(|| path);
    if skipped {
        log_at(path, "migration", "Some earlier settings were inaccessible. Redline left them in place and can retry on the next launch.");
    }
    Ok(path)
}

fn choose_location(preferred: Result<PathBuf>) -> Result<PathBuf> {
    let fallback = env::var_os("LOCALAPPDATA").map(|root| PathBuf::from(root).join("Redline"));
    // Keep a single authoritative location across launches, including when
    // Documents becomes available again after a redirected folder outage.
    if let Some(local) = &fallback {
        if local.join(".local-storage").try_exists()? {
            return Ok(local.clone());
        }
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
                copy_settings(&path, &local, false)?;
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

fn import_legacy(path: &Path) -> Result<bool> {
    let mark = path.join(".settings-migrated");
    if mark.exists() {
        return Ok(false);
    }
    let Some(root) = env::var_os("LOCALAPPDATA") else {
        return Ok(false);
    };
    copy_settings(&PathBuf::from(root).join("RGB Tool"), path, true)
}

fn copy_settings(old: &Path, path: &Path, legacy: bool) -> Result<bool> {
    let mut skipped = false;
    let mut copied = false;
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
            Err(error) if !legacy => return Err(error.into()),
            Err(_) => {
                skipped = true;
                continue;
            }
        };
        atomic_write(&destination, &bytes)?;
        copied = true;
    }
    if legacy && !skipped && copied {
        atomic_write(&path.join(".settings-migrated"), b"1")?;
    }
    Ok(skipped)
}

fn path_error(task: &str, path: &Path, source: io::Error) -> io::Error {
    io::Error::new(
        source.kind(),
        format!("Could not {task} at {}. {source}", path.display()),
    )
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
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
        let mut attempt = 0;
        loop {
            match fs::rename(&temporary, path) {
                Ok(()) => return Ok(()),
                Err(error) if attempt < 3 && matches!(error.raw_os_error(), Some(5 | 32 | 33)) => {
                    attempt += 1;
                    std::thread::sleep(std::time::Duration::from_millis(35 * attempt));
                }
                Err(error) => return Err(path_error("replace settings", path, error).into()),
            }
        }
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(temporary);
        return Err(error);
    }
    Ok(())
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
    use std::{env, io, os::windows::ffi::OsStrExt, ptr::null_mut};
    use windows_sys::{
        core::w,
        Win32::{
            Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
            System::Registry::*,
        },
    };

    const KEY: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const NAME: *const u16 = w!("RgbTool");

    pub fn enabled() -> bool {
        let mut size = 0;
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                KEY,
                NAME,
                RRF_RT_REG_SZ,
                null_mut(),
                null_mut(),
                &mut size,
            ) == ERROR_SUCCESS
        }
    }

    pub fn update(enabled: bool) -> io::Result<()> {
        let value = if enabled {
            let exe = env::current_exe()?;
            let mut command = vec![b'"' as u16];
            command.extend(exe.as_os_str().encode_wide());
            command.extend("\" --startup".encode_utf16());
            command.push(0);
            Some(command)
        } else {
            None
        };
        let mut key = null_mut();
        let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, KEY, 0, KEY_SET_VALUE, &mut key) };
        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let status = unsafe {
            let result = match value {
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
            RegCloseKey(key);
            result
        };
        if status == ERROR_SUCCESS || (!enabled && status == ERROR_FILE_NOT_FOUND) {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(status as i32))
        }
    }
}

#[cfg(windows)]
pub use startup::{enabled as startup_enabled, update as set_startup};
