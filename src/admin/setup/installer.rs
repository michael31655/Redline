use super::{
    configure_startup, installation, installed_root, publish, transfer, Owned, Result, Token,
};
use std::{
    fs::{self, File},
    io::{self, Read},
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    process::Command,
};
use windows_sys::Win32::{
    Security::{
        GetTokenInformation, ImpersonateLoggedOnUser, RevertToSelf, TokenLinkedToken,
        TOKEN_LINKED_TOKEN,
    },
    Storage::FileSystem::FILE_SHARE_READ,
    System::{
        LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32},
        Threading::{
            GetCurrentProcess, OpenProcess, CREATE_NO_WINDOW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
    UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId},
};

const BUNDLE: &str = "--installer-ram-startup";
const INSTALLED: &str = "--provision-ram-startup";

pub(super) fn handles(flag: &str) -> bool {
    matches!(flag, BUNDLE | INSTALLED)
}

fn desktop_sid() -> Result<String> {
    let mut pid = 0;
    let shell = unsafe { GetShellWindow() };
    if shell.is_null() || unsafe { GetWindowThreadProcessId(shell, &mut pid) } == 0 {
        return Err("Start Setup from your Windows desktop.".into());
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    let process = Owned(process);
    Token::open(process.0)?.sid()
}

fn limited_token(token: &Token) -> Result<Token> {
    let mut info = TOKEN_LINKED_TOKEN::default();
    let mut len = 0;
    if unsafe {
        GetTokenInformation(
            token.0,
            TokenLinkedToken,
            (&mut info as *mut TOKEN_LINKED_TOKEN).cast(),
            size_of::<TOKEN_LINKED_TOKEN>() as u32,
            &mut len,
        )
    } == 0
        || info.LinkedToken.is_null()
    {
        return Err(io::Error::last_os_error().into());
    }
    Ok(Token(info.LinkedToken))
}

fn check_account(admin: &str, desktop: &str, user: &str, elevated: bool) -> Result<()> {
    if elevated || admin != desktop || user != admin {
        return Err("Approve Setup with the signed-in administrator account.".into());
    }
    Ok(())
}

fn snapshot(user: &Token) -> Result<Vec<u8>> {
    struct Revert;
    impl Drop for Revert {
        fn drop(&mut self) {
            if unsafe { RevertToSelf() } == 0 {
                std::process::abort();
            }
        }
    }
    if unsafe { ImpersonateLoggedOnUser(user.0) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let _guard = Revert;
    transfer::collect(&crate::settings::existing_directory()?)
}

fn run_installed() -> Result<()> {
    let root = installed_root()?;
    let exe = root.join("Redline.exe");
    let mut installed = File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&exe)?;
    let setup = std::env::current_exe()?;
    let size = fs::metadata(&setup)?.len();
    if size != installed.metadata()?.len() || size > 32 * 1024 * 1024 {
        return Err("Redline installation does not match Setup.".into());
    }
    let mut bytes = Vec::with_capacity(size as usize);
    installed.read_to_end(&mut bytes)?;
    if bytes != fs::read(setup)? {
        return Err("Redline installation does not match Setup.".into());
    }
    drop(bytes);
    let status = Command::new(exe)
        .current_dir(root)
        .creation_flags(CREATE_NO_WINDOW)
        .arg(INSTALLED)
        .status()?;
    if !status.success() {
        return Err("RAM startup configuration failed.".into());
    }
    Ok(())
}

pub(super) fn run(flag: &str) -> Result<()> {
    let admin = Token::open(unsafe { GetCurrentProcess() })?;
    if !admin.elevated()? || !handles(flag) {
        return Err("RAM startup requires approved Setup.".into());
    }
    if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    if flag == BUNDLE {
        return run_installed();
    }
    let root = installation()?;
    std::env::set_current_dir(&root)?;
    let limited = limited_token(&admin)?;
    let sid = admin.sid()?;
    check_account(&sid, &desktop_sid()?, &limited.sid()?, limited.elevated()?)?;
    let mut path = root.clone();
    for component in ["AdminProfiles", &sid, "Redline"] {
        path.push(component);
        if !path.try_exists()? {
            let (_mapping, ticket) = publish(&snapshot(&limited)?)?;
            return configure_startup(&root, Some(&ticket));
        }
        super::require_plain(&path, true)?;
    }
    configure_startup(&root, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_exact_installer_modes_are_recognized() {
        assert!(handles("--installer-ram-startup"));
        assert!(handles("--provision-ram-startup"));
        for flag in [
            "--admin-startup",
            "--installer-ram-startup enable",
            "--startup",
            "",
        ] {
            assert!(!handles(flag));
        }
    }

    #[test]
    fn setup_requires_the_desktop_owners_ordinary_profile() {
        assert!(check_account("a", "a", "a", false).is_ok());
        assert!(check_account("a", "b", "a", false).is_err());
        assert!(check_account("a", "a", "b", false).is_err());
        assert!(check_account("a", "a", "a", true).is_err());
    }
}
