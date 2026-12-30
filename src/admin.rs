use crate::Result;
use std::{
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree, HANDLE},
    Security::{
        Authorization::ConvertSidToStringSidW, GetTokenInformation, TokenElevation, TokenUser,
        TOKEN_QUERY, TOKEN_USER,
    },
    System::{
        LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32},
        Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
};

mod setup;
pub use setup::{available, request, run_setup};

static PROFILE: OnceLock<PathBuf> = OnceLock::new();

pub fn active() -> bool {
    PROFILE.get().is_some()
}

pub fn profile() -> Option<&'static Path> {
    PROFILE.get().map(PathBuf::as_path)
}

struct Token(HANDLE);

impl Drop for Token {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

impl Token {
    fn open(process: HANDLE) -> io::Result<Self> {
        let mut token = null_mut();
        if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(token))
    }

    fn elevated(&self) -> io::Result<bool> {
        let mut flag = 0u32;
        let mut len = 0;
        if unsafe {
            GetTokenInformation(
                self.0,
                TokenElevation,
                (&mut flag as *mut u32).cast(),
                4,
                &mut len,
            )
        } == 0
            || len != 4
        {
            return Err(io::Error::last_os_error());
        }
        Ok(flag != 0)
    }

    fn sid(&self) -> Result<String> {
        let mut buf = [0usize; 128];
        let mut len = 0;
        let mut text = null_mut();
        unsafe {
            if GetTokenInformation(
                self.0,
                TokenUser,
                buf.as_mut_ptr().cast(),
                size_of_val(&buf) as u32,
                &mut len,
            ) == 0
                || len < size_of::<TOKEN_USER>() as u32
                || ConvertSidToStringSidW((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text)
                    == 0
            {
                return Err(io::Error::last_os_error().into());
            }
            let mut len = 0;
            while *text.add(len) != 0 {
                len += 1;
            }
            let sid = String::from_utf16(std::slice::from_raw_parts(text, len));
            LocalFree(text.cast());
            Ok(sid?)
        }
    }
}

pub fn allow_input() -> bool {
    if !active() {
        return true;
    }
    unsafe {
        let target = GetForegroundWindow();
        let mut id = 0;
        if target.is_null() || GetWindowThreadProcessId(target, &mut id) == 0 {
            return false;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return false;
        }
        let result = Token::open(process).and_then(|token| token.elevated());
        CloseHandle(process);
        matches!(result, Ok(false)) && target == GetForegroundWindow()
    }
}

fn scheduled(args: &[String], elevated: bool) -> Result<bool> {
    match args {
        [flag] if flag == "--admin-startup" && elevated => Ok(true),
        [flag, ..] if flag == "--admin-startup" => {
            Err("Expected an approved Redline sign-in task.".into())
        }
        [] if elevated => Err("Use the installed sign-in task for administrator mode.".into()),
        [flag, ..] if elevated && flag == "--startup" => {
            Err("Use the installed sign-in task for administrator mode.".into())
        }
        _ => Ok(false),
    }
}

fn require_plain(path: &Path, directory: bool) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_attributes() & 0x400 != 0 || meta.is_dir() != directory {
        return Err("Redline sign-in paths must not be redirected.".into());
    }
    Ok(())
}

pub fn configure(args: &[String]) -> Result<bool> {
    let token = Token::open(unsafe { GetCurrentProcess() })?;
    if !scheduled(args, token.elevated()?)? {
        return Ok(false);
    }
    if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let programs = crate::installation::program_files()?;
    let app = programs.join("Redline");
    let exe = app.join("Redline.exe");
    if std::env::current_exe()? != exe {
        return Err("Only the installed Redline can use administrator startup.".into());
    }
    let data = app.join("AdminProfiles");
    let user = data.join(token.sid()?);
    let folder = user.join("Redline");
    let modules = app.join("Hardware");
    for path in [&programs, &app, &modules, &data, &user, &folder] {
        require_plain(path, true)?;
    }
    for path in [&exe, &modules.join("catalog-v1"), &user.join("enabled-v1")] {
        require_plain(path, false)?;
    }
    std::env::set_current_dir(&app)?;
    std::env::set_var("LOCALAPPDATA", user);
    PROFILE.set(folder).map_err(|_| "Already initialized.")?;
    crate::settings::directory()?;
    Ok(true)
}

#[test]
fn administrator_desktop_requires_exact_task_arguments() {
    for (args, high, ok) in [
        (vec!["--admin-startup"], true, Some(true)),
        (vec!["--admin-startup"], false, None),
        (vec!["--admin-startup", "apply"], true, None),
        (vec!["--startup"], true, None),
        (vec![], true, None),
        (vec!["--startup"], false, Some(false)),
        (vec![], false, Some(false)),
        (vec!["--prepare-installed-audio"], true, Some(false)),
    ] {
        assert_eq!(
            scheduled(
                &args.into_iter().map(String::from).collect::<Vec<_>>(),
                high
            )
            .ok(),
            ok
        );
    }
}
