use super::{load_app_icon, wide};
use crate::{devices, profile_path, Result};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    System::LibraryLoader::GetModuleHandleW,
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
pub const BACKUP_ID: usize = 171;
pub const RESTORE_ID: usize = 172;
const FILE: &str = "background-mode.txt";
const OPEN: usize = 1;
const PAUSE: usize = 2;
const QUIT: usize = 3;

thread_local! {
    static IN_TRAY: Cell<bool> = const { Cell::new(false) };
    static PAUSED: Cell<bool> = const { Cell::new(false) };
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
    profile_path()
        .ok()
        .and_then(|path| std::fs::read_to_string(path.with_file_name(FILE)).ok())
        .is_some_and(|value| value.trim() == "1")
}

pub fn save(enabled: bool) -> Result<()> {
    devices::put_file(FILE, if enabled { "1" } else { "0" })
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
            data.hIcon = load_app_icon(GetModuleHandleW(std::ptr::null()), GetSystemMetrics(SM_CXSMICON));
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
                (QUIT, "Exit Redline"),
            ] {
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
                QUIT => {
                    DestroyWindow(window);
                }
                _ => {}
            }
        }
    }
}

pub fn schedule_refresh(window: HWND) {
    if enabled() {
        unsafe {
            SetTimer(window, REFRESH_TIMER, 1400, None);
        }
    }
}

pub fn mode_label() -> &'static str {
    if enabled() {
        "Run in tray: On"
    } else {
        "Run in tray: Off"
    }
}

pub fn command(window: HWND, id: usize, button: HWND) {
    let result = match id {
        SETTINGS_ID => save(!enabled()).map(|()| {
            unsafe { SetWindowTextW(button, wide(mode_label()).as_ptr()) };
            String::new()
        }),
        BACKUP_ID => super::profile_backup::backup()
            .map(|path| format!("Profile saved to {}.", path.display())),
        RESTORE_ID => {
            let answer = unsafe {
                MessageBoxW(window, wide("Restore your last backup and close Redline? Reopen Redline to see the restored settings.").as_ptr(), wide("Restore profile").as_ptr(), MB_YESNO | MB_ICONQUESTION)
            };
            if answer != IDYES {
                return;
            }
            match super::profile_backup::restore() {
                Ok(()) => {
                    unsafe {
                        DestroyWindow(window);
                    }
                    return;
                }
                Err(error) => Err(error),
            }
        }
        _ => return,
    };
    let (message, icon) = match result {
        Ok(message) if message.is_empty() => return,
        Ok(message) => (message, MB_ICONINFORMATION),
        Err(error) => (error.to_string(), MB_ICONERROR),
    };
    unsafe {
        MessageBoxW(
            window,
            wide(&message).as_ptr(),
            wide(crate::APP_NAME).as_ptr(),
            MB_OK | icon,
        );
    }
}
