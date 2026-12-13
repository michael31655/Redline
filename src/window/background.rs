use super::{load_app_icon, wide};
use crate::{devices, profile_path, Result};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, POINT},
    System::{Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS}, LibraryLoader::GetModuleHandleW},
    UI::{
        Shell::{
            Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
        },
        WindowsAndMessaging::*,
    },
};

pub const TRAY_CALLBACK: u32 = WM_APP + 8;
pub const REOPEN: u32 = WM_APP + 9;
pub const REFRESH_TIMER: usize = 0x5247;
pub const SETTINGS_ID: usize = 170;
pub const CLOSE_TO_TRAY: usize = 188;
pub const SAVE_PROFILE: usize = 189;
pub const LOAD_PROFILE: usize = 190;
pub const IMPORT_PRESET: usize = 192;
pub const LAUNCH_AT_STARTUP: usize = 191;
const FILE: &str = "background-mode.txt";
const OPEN: usize = 1;
const PAUSE: usize = 2;
const QUIT: usize = 3;
const REAPPLY: usize = 4;
const FIRMWARE: usize = 5;

thread_local! {
    static IN_TRAY: Cell<bool> = const { Cell::new(false) };
    static PAUSED: Cell<bool> = const { Cell::new(false) };
    static SESSION_MODE: Cell<Option<bool>> = const { Cell::new(None) };
    static HID_NOTIFICATIONS: Cell<HDEVNOTIFY> = const { Cell::new(null_mut()) };
}

pub fn watch_devices(window: HWND) {
    let filter = DEV_BROADCAST_DEVICEINTERFACE_W {
        dbcc_size: std::mem::size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32,
        dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE,
        dbcc_classguid: windows_sys::core::GUID {
            data1: 0x4d1e55b2,
            data2: 0xf16f,
            data3: 0x11cf,
            data4: [0x88, 0xcb, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30],
        },
        ..Default::default()
    };
    HID_NOTIFICATIONS.set(unsafe {
        RegisterDeviceNotificationW(
            window,
            std::ptr::from_ref(&filter).cast(),
            DEVICE_NOTIFY_WINDOW_HANDLE,
        )
    });
}

pub fn paused() -> bool {
    PAUSED.get()
}

pub fn enabled() -> bool {
    if let Some(enabled) = SESSION_MODE.get() {
        return enabled;
    }
    profile_path()
        .ok()
        .and_then(|path| std::fs::read_to_string(path.with_file_name(FILE)).ok())
        .is_some_and(|value| value.trim() == "1")
}

fn save(enabled: bool) -> Result<()> {
    match devices::put_file(FILE, if enabled { "1" } else { "0" }) {
        Ok(()) => {
            SESSION_MODE.set(None);
            Ok(())
        }
        Err(error) => {
            SESSION_MODE.set(Some(enabled));
            Err(format!(
                "The tray preference changed for this session. Windows could not save it. {error}"
            )
            .into())
        }
    }
}

pub fn hide(window: HWND) -> bool {
    if !IN_TRAY.get() {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY_CALLBACK,
            ..Default::default()
        };
        unsafe {
            data.hIcon = load_app_icon(
                GetModuleHandleW(std::ptr::null()),
                GetSystemMetrics(SM_CXSMICON),
            );
        }
        let label = wide(crate::APP_NAME);
        data.szTip[..label.len()].copy_from_slice(&label);
        if unsafe { Shell_NotifyIconW(NIM_ADD, &data) } == 0 {
            return false;
        }
        IN_TRAY.set(true);
    }
    unsafe { ShowWindow(window, SW_HIDE) };
    true
}

pub fn show(window: HWND) {
    super::ensure_controls(window);
    remove_icon(window);
    unsafe {
        ShowWindow(window, SW_RESTORE);
        SetForegroundWindow(window);
    }
}

pub fn remove(window: HWND) {
    let notifications = HID_NOTIFICATIONS.replace(null_mut());
    if !notifications.is_null() {
        unsafe { UnregisterDeviceNotification(notifications) };
    }
    remove_icon(window);
}

fn remove_icon(window: HWND) {
    if IN_TRAY.replace(false) {
        let data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            ..Default::default()
        };
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &data);
        }
    }
}

pub fn handle_icon(window: HWND, message: u32) {
    if message == WM_LBUTTONDBLCLK || message == WM_LBUTTONUP {
        show(window);
    } else if message == WM_RBUTTONUP {
        unsafe {
            let menu = CreatePopupMenu();
            let pause = if paused() {
                "Resume hotkeys and macros"
            } else {
                "Pause hotkeys and macros"
            };
            for (id, text) in [
                (OPEN, "Open Redline"),
                (PAUSE, pause),
                (REAPPLY, "Reapply saved settings"),
                (FIRMWARE, "Return fans to firmware"),
                (QUIT, "Exit Redline"),
            ] {
                if id == FIRMWARE && !super::cooling::controls_fans() { continue; }
                AppendMenuW(menu, MF_STRING, id, wide(text).as_ptr());
            }
            let mut point = POINT::default();
            GetCursorPos(&mut point);
            SetForegroundWindow(window);
            let selection = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY,
                point.x,
                point.y,
                0,
                window,
                std::ptr::null(),
            );
            DestroyMenu(menu);
            PostMessageW(window, WM_NULL, 0, 0);
            match selection as usize {
                OPEN => show(window),
                PAUSE => PAUSED.set(!paused()),
                REAPPLY => schedule_refresh(window),
                FIRMWARE => super::cooling::stop_control(),
                QUIT => {
                    DestroyWindow(window);
                }
                _ => {}
            }
        }
    }
}

pub fn schedule_refresh(window: HWND) {
    unsafe {
        SetTimer(window, REFRESH_TIMER, 1400, None);
    }
}

pub(super) fn visit_processes(mut visit: impl FnMut(u32, &str)) -> std::io::Result<()> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error());
        }
        let mut process = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut process) == 0 {
            let error = std::io::Error::last_os_error();
            CloseHandle(snapshot);
            return Err(error);
        }
        loop {
            let end = process.szExeFile.iter().position(|&ch| ch == 0).unwrap_or(process.szExeFile.len());
            visit(process.th32ProcessID, &String::from_utf16_lossy(&process.szExeFile[..end]));
            if Process32NextW(snapshot, &mut process) == 0 {
                CloseHandle(snapshot);
                return Ok(());
            }
        }
    }
}

pub fn competing_apps() -> String {
    let mut found = [false; 3];
    let _ = visit_processes(|_, name| match name.to_ascii_lowercase().as_str() {
        "icue.exe" | "corsair.service.exe" | "corsairdevicecontrolservice.exe" => found[0] = true,
        "razer synapse 3.exe" | "razersynapse.exe" | "razer synapse service.exe" | "rzchromaappmanager.exe" | "razerappengine.exe" => found[1] = true,
        "armourycrate.exe" | "lightingservice.exe" => found[2] = true,
        _ => {}
    });
    ["iCUE", "Synapse", "Aura"].into_iter().zip(found)
        .filter_map(|(name, running)| running.then_some(name)).collect::<Vec<_>>().join(", ")
}

pub fn settings_command(window: HWND, selected: usize) -> Option<String> {
    let result = match selected {
        CLOSE_TO_TRAY => save(!enabled()).map(|()| String::new()),
        LAUNCH_AT_STARTUP => {
            let enabled = !super::startup_enabled();
            super::startup(enabled).map(|()| {
                if enabled { "Redline will launch when you sign into Windows." }
                else { "Redline startup disabled." }.into()
            })
        }
        SAVE_PROFILE => {
            let result = super::save_editor_profile()
                .and_then(|()| super::profile_backup::save())
                .map(|path| format!("Profile saved.\n\n{}", path.display()));
            let (title, icon) = if result.is_ok() {
                ("Profile saved", MB_ICONINFORMATION)
            } else {
                ("Could not save profile", MB_ICONERROR)
            };
            let detail = result.as_ref().map_or_else(|error| error.to_string(), Clone::clone);
            unsafe { MessageBoxW(window, wide(&detail).as_ptr(), wide(title).as_ptr(), MB_OK | icon); }
            result
        }
        LOAD_PROFILE => {
            let answer = unsafe {
                MessageBoxW(
                    window,
                    wide("Load the saved preset files and replace the matching settings?\n\nThis discards unsaved editor changes.")
                        .as_ptr(),
                    wide("Load Profile").as_ptr(),
                    MB_YESNO | MB_ICONQUESTION,
                )
            };
            if answer != IDYES {
                return None;
            }
            match super::profile_backup::load() {
                Ok(()) => {
                    SESSION_MODE.set(None);
                    super::reload_editor(window);
                    Ok("Profile loaded.".into())
                }
                Err(error) => Err(error),
            }
        }
        IMPORT_PRESET => match super::profile_backup::import(window) {
            Ok(Some(section)) => {
                SESSION_MODE.set(None);
                super::reload_editor(window);
                Ok(format!("Imported {}.", section.name()))
            }
            Ok(None) => return None,
            Err(error) => Err(error),
        },
        _ => return None,
    };
    Some(result.unwrap_or_else(|error| {
        let detail = error.to_string();
        crate::settings::log("profile", &detail);
        detail
    }))
}
