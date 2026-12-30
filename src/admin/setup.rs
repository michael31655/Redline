use super::{active, require_plain, Token};
use crate::{window::transfer, Result};
use std::{
    io,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::PathBuf,
    ptr::null,
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, INVALID_HANDLE_VALUE,
        WAIT_OBJECT_0,
    },
    Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE},
    System::{
        Memory::{
            CreateFileMappingW, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ,
            FILE_MAP_WRITE, PAGE_READWRITE,
        },
        SystemInformation::GetSystemDirectoryW,
        Threading::{
            GetCurrentProcess, GetExitCodeProcess, WaitForSingleObject, CREATE_NO_WINDOW, INFINITE,
        },
    },
    UI::{
        Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
        WindowsAndMessaging::SW_HIDE,
    },
};

mod installer;

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn digest(bytes: &[u8]) -> Result<String> {
    let mut hash = [0u8; 32];
    if unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            bytes.as_ptr(),
            bytes.len().try_into()?,
            hash.as_mut_ptr(),
            32,
        )
    } != 0
    {
        return Err("Could not verify Redline settings.".into());
    }
    Ok(hash.iter().map(|b| format!("{b:02x}")).collect())
}

fn name(pid: u32, key: &str) -> Result<Vec<u16>> {
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid settings transfer.".into());
    }
    Ok(format!("Local\\RedlineTransfer-{pid}-{key}\0")
        .encode_utf16()
        .collect())
}

fn publish(data: &[u8]) -> Result<(Owned, String)> {
    if data.is_empty() || data.len() > transfer::LIMIT {
        return Err("Invalid settings length.".into());
    }
    let key = digest(data)?;
    let name = name(std::process::id(), &key)?;
    unsafe {
        let raw = CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            null(),
            PAGE_READWRITE,
            0,
            data.len() as u32,
            name.as_ptr(),
        );
        if raw.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let mapping = Owned(raw);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Err("Settings transfer busy.".into());
        }
        let view = MapViewOfFile(raw, FILE_MAP_WRITE, 0, 0, data.len());
        if view.Value.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), view.Value.cast(), data.len());
        UnmapViewOfFile(view);
        Ok((
            mapping,
            format!("{}-{}-{key}", std::process::id(), data.len()),
        ))
    }
}

fn receive(ticket: &str) -> Result<Vec<u8>> {
    let mut fields = ticket.split('-');
    let pid: u32 = fields.next().unwrap_or_default().parse()?;
    let len: usize = fields.next().unwrap_or_default().parse()?;
    let key = fields.next().unwrap_or_default();
    if len == 0 || len > transfer::LIMIT || fields.next().is_some() {
        return Err("Invalid settings transfer size.".into());
    }
    let name = name(pid, key)?;
    let mut data = vec![0u8; len];
    unsafe {
        let raw = OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr());
        if raw.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let _mapping = Owned(raw);
        let view = MapViewOfFile(raw, FILE_MAP_READ, 0, 0, len);
        if view.Value.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        std::ptr::copy_nonoverlapping(view.Value.cast(), data.as_mut_ptr(), len);
        UnmapViewOfFile(view);
    }
    if digest(&data)? != key {
        return Err("Settings changed during transfer.".into());
    }
    Ok(data)
}

fn installed_root() -> Result<PathBuf> {
    let programs = crate::installation::program_files()?;
    let root = programs.join("Redline");
    let exe = root.join("Redline.exe");
    for path in [&programs, &root, &root.join("Hardware")] {
        require_plain(path, true)?;
    }
    for path in [
        &exe,
        &root.join("admin-startup.ps1"),
        &root.join("Hardware/ram.module"),
    ] {
        require_plain(path, false)?;
    }
    Ok(root)
}

fn installation() -> Result<PathBuf> {
    let root = installed_root()?;
    let exe = root.join("Redline.exe");
    if std::env::current_exe()? != exe {
        return Err("Use installed Redline for RAM startup.".into());
    }
    Ok(root)
}

pub fn available() -> bool {
    crate::hardware::Device::Ram.enabled() && installation().is_ok()
}

pub fn request() -> Result<String> {
    let root = installation()?;
    let sid = Token::open(unsafe { GetCurrentProcess() })?.sid()?;
    let transfer = if active() {
        None
    } else {
        Some(publish(&transfer::collect(crate::settings::directory()?)?)?)
    };
    let ticket = transfer.as_ref().map_or("disable", |(_, key)| key.as_str());
    let args: Vec<_> = format!("--configure-ram-startup {sid} {ticket}\0")
        .encode_utf16()
        .collect();
    let file: Vec<_> = root
        .join("Redline.exe")
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let cwd: Vec<_> = root.as_os_str().encode_wide().chain([0]).collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | windows_sys::Win32::UI::Shell::SEE_MASK_NOASYNC,
        lpVerb: windows_sys::core::w!("runas"),
        lpFile: file.as_ptr(),
        lpParameters: args.as_ptr(),
        lpDirectory: cwd.as_ptr(),
        nShow: SW_HIDE,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe { ShellExecuteExW(&mut info) } == 0 || info.hProcess.is_null() {
        return Err("Windows did not approve RAM startup setup.".into());
    }
    let process = Owned(info.hProcess);
    let mut code = 1;
    if unsafe { WaitForSingleObject(process.0, INFINITE) } != WAIT_OBJECT_0
        || unsafe { GetExitCodeProcess(process.0, &mut code) } == 0
        || code != 0
    {
        return Err(
            "RAM startup setup failed. Check PawnIO, Windows policy and existing startup entries."
                .into(),
        );
    }
    Ok(if active() {
        "RAM startup disabled. Exit to return to standard mode."
    } else {
        "RAM startup enabled. Sign out and back in to use your protected settings."
    }
    .into())
}

pub fn run_setup(args: &[String]) -> Result<bool> {
    if let [flag] = args {
        if installer::handles(flag) {
            installer::run(flag)?;
            return Ok(true);
        }
    }
    let [action, sid, ticket] = args else {
        return Ok(false);
    };
    if !matches!(
        action.as_str(),
        "--configure-ram-startup" | "--seed-admin-profile"
    ) {
        return Ok(false);
    }
    let token = Token::open(unsafe { GetCurrentProcess() })?;
    if !token.elevated()? || token.sid()? != *sid {
        return Err("Approve with your own administrator account.".into());
    }
    let root = installation()?;
    std::env::set_current_dir(&root)?;
    if action == "--seed-admin-profile" {
        let profiles = root.join("AdminProfiles");
        let user = profiles.join(sid);
        require_plain(&profiles, true)?;
        require_plain(&user, true)?;
        if user.join("enabled-v1").try_exists()? {
            return Err("Already configured.".into());
        }
        transfer::install(&user, &receive(ticket)?)?;
        return Ok(true);
    }
    configure_startup(&root, Some(ticket))?;
    Ok(true)
}

fn configure_startup(root: &std::path::Path, ticket: Option<&str>) -> Result<()> {
    let script = root.join("admin-startup.ps1");
    if std::fs::read(&script)? != include_bytes!("../../admin-startup.ps1").as_slice() {
        return Err("Repair the installed RAM component.".into());
    }
    let mut path = [0u16; 512];
    let len = unsafe { GetSystemDirectoryW(path.as_mut_ptr(), 512) } as usize;
    if len == 0 || len >= path.len() {
        return Err("System folder unavailable.".into());
    }
    let shell = PathBuf::from(String::from_utf16(&path[..len])?)
        .join(r"WindowsPowerShell\v1.0\powershell.exe");
    let mut setup = std::process::Command::new(shell);
    setup
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-File"])
        .arg(script)
        .arg("-Action");
    match ticket {
        Some("disable") => {
            setup.arg("Disable");
        }
        Some(ticket) => {
            receive(ticket)?;
            setup.args(["Enable", "-Transfer", ticket]);
        }
        None => {
            setup.arg("Enable");
        }
    }
    if !setup.status()?.success() {
        return Err("Unable to change Redline startup.".into());
    }
    Ok(())
}

#[test]
fn transfer_is_ephemeral_and_bound_to_exact_bytes() {
    let (handle, ticket) = publish(b"synthetic settings").unwrap();
    assert_eq!(receive(&ticket).unwrap(), b"synthetic settings");
    assert!(receive(&ticket.replace("-18-", "-17-")).is_err());
    assert!(receive("1-99999999-bad").is_err());
    assert!(receive("12-1-not-a-hash").is_err());
    drop(handle);
    assert!(receive(&ticket).is_err());
}
