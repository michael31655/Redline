use super::{appearance, load_app_icon, wide};
use crate::{devices, profile_path, Result};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST, AddFontMemResourceEx, CreateFontW, DT_CENTER, DT_SINGLELINE, DT_VCENTER, InvalidateRect, UpdateWindow},
    System::{Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS}, LibraryLoader::GetModuleHandleW},
    UI::{
        Input::KeyboardAndMouse::{TrackMouseEvent, TRACKMOUSEEVENT, TME_LEAVE, VK_ESCAPE, VK_UP, VK_DOWN, VK_RETURN, VK_SPACE, SetFocus},
        Shell::{
            Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_MODIFY, NIM_DELETE, NOTIFYICONDATAW,
        },
        WindowsAndMessaging::*,
    },
};

pub const TRAY_CALLBACK: u32 = WM_APP + 8;
pub const REOPEN: u32 = WM_APP + 9;
const WM_MOUSELEAVE: u32 = 0x02A3;
pub const RECOVER_TIMER: usize = 0x5248;
pub const REFRESH_TIMER: usize = 0x5247;
pub const SETTINGS_ID: usize = 170;
pub const CLOSE_TO_TRAY: usize = 188;
pub const SAVE_PROFILE: usize = 189;
pub const LOAD_PROFILE: usize = 190;
pub const IMPORT_PRESET: usize = 192;
pub const LAUNCH_AT_STARTUP: usize = 191;
pub const RAM_STARTUP: usize = 193;
pub const EXPORT_REPORT: usize = 194;
const FILE: &str = "background-mode.txt";
const OPEN: usize = 1;
const QUIT: usize = 3;
const MENU_CLASS: *const u16 = windows_sys::core::w!("RedlineTrayMenu");
const MENU_WIDTH: i32 = 129;
const MENU_ITEM_HEIGHT: i32 = 22;
const MENU_PADDING: i32 = 4;
const MENU_ITEMS: [(&str, usize); 2] = [("Open Redline", OPEN), ("Exit Redline", QUIT)];
const MENU_FONT_BYTES: &[u8] = include_bytes!("../../assets/Oxanium-Bold.ttf");

thread_local! {
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static RETRIES: Cell<u8> = const { Cell::new(0) };
    static IN_TRAY: Cell<bool> = const { Cell::new(false) };
    static PAUSED: Cell<bool> = const { Cell::new(false) };
    static SESSION_MODE: Cell<Option<bool>> = const { Cell::new(None) };
    static HID_NOTIFICATIONS: Cell<HDEVNOTIFY> = const { Cell::new(null_mut()) };
    static MENU_WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static MENU_OWNER: Cell<HWND> = const { Cell::new(null_mut()) };
    static MENU_HOVER: Cell<i32> = const { Cell::new(-1) };
    static MENU_FONT: Cell<HWND> = const { Cell::new(null_mut()) };
    static MENU_FONT_REG: Cell<HANDLE> = const { Cell::new(null_mut()) };
}

pub fn watch_devices(window: HWND) {
    TASKBAR_CREATED.set(unsafe { RegisterWindowMessageW(windows_sys::core::w!("TaskbarCreated")) });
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

pub fn taskbar_created(message: u32) -> bool {
    message >= 0xc000 && message == TASKBAR_CREATED.get()
}

fn register_icon(window: HWND) -> bool {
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
            super::system_icon_size(SM_CXSMICON),
        );
    }
    let label = wide(crate::APP_NAME);
    data.szTip[..label.len()].copy_from_slice(&label);
    unsafe {
        (IN_TRAY.get() && Shell_NotifyIconW(NIM_MODIFY, &data) != 0)
            || Shell_NotifyIconW(NIM_ADD, &data) != 0
    }
}

pub fn recover_icon(window: HWND, restart: bool) {
    if !restart && RETRIES.get() == 0 { return; }
    unsafe { KillTimer(window, RECOVER_TIMER) };
    let remaining = if restart { 4 } else { RETRIES.get() - 1 };
    RETRIES.set(0);
    if !IN_TRAY.get() || register_icon(window) { return; }
    if remaining > 0 && unsafe { SetTimer(window, RECOVER_TIMER, 750, None) } != 0 {
        RETRIES.set(remaining);
    } else {
        show(window);
    }
}

pub fn hide(window: HWND) -> bool {
    if !IN_TRAY.get() {
        if !register_icon(window) { return false; }
        IN_TRAY.set(true);
    }
    unsafe { ShowWindow(window, SW_HIDE) };
    true
}

pub fn show(window: HWND) {
    hide_menu();
    super::ensure_controls(window);
    remove_icon(window);
    unsafe {
        ShowWindow(window, SW_SHOW);
        UpdateWindow(window);
        if SetForegroundWindow(window) == 0 {
            ShowWindow(window, SW_RESTORE);
            SetForegroundWindow(window);
        }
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
    if RETRIES.replace(0) != 0 {
        unsafe { KillTimer(window, RECOVER_TIMER) };
    }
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
        let mut point = POINT::default();
        unsafe { GetCursorPos(&mut point) };
        show_menu(window, point);
    }
}

fn menu_axis(cursor: i32, size: i32, start: i32, end: i32) -> i32 {
    let last = end.saturating_sub(size).max(start);
    let origin = if cursor > last { cursor.saturating_sub(size) } else { cursor };
    origin.clamp(start, last)
}

#[test]
fn menu_fits_the_clicked_monitor_including_negative_coordinates() {
    assert_eq!(menu_axis(-20, 129, -1920, 0), -149);
    assert_eq!(menu_axis(-1900, 129, -1920, 0), -1900);
    assert_eq!(menu_axis(1079, 52, 0, 1040), 988);
    assert_eq!(menu_axis(1900, 129, 1920, 3840), 1920);
    assert_eq!(menu_axis(8, 129, -20, 10), -20);
    assert!(!taskbar_created(0));
}

fn show_menu(owner: HWND, point: POINT) {
    let window = menu_window();
    if window.is_null() {
        return;
    }
    MENU_OWNER.set(owner);
    MENU_HOVER.set(-1);
    let height = MENU_PADDING * 2 + MENU_ITEMS.len() as i32 * MENU_ITEM_HEIGHT;
    let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (x, y) = if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 {
        let work = info.rcWork;
        (menu_axis(point.x, MENU_WIDTH, work.left, work.right),
         menu_axis(point.y, height, work.top, work.bottom))
    } else {
        (point.x, point.y)
    };
    unsafe {
        SetWindowPos(window, HWND_TOP, x, y, MENU_WIDTH, height, 0);
        ShowWindow(window, SW_SHOW);
        SetForegroundWindow(window);
        SetFocus(window);
    }
}

fn hide_menu() {
    let window = MENU_WINDOW.get();
    if !window.is_null() && unsafe { IsWindowVisible(window) } != 0 {
        unsafe { ShowWindow(window, SW_HIDE) };
    }
    MENU_HOVER.set(-1);
}

fn menu_window() -> HWND {
    let existing = MENU_WINDOW.get();
    if !existing.is_null() {
        if unsafe { IsWindow(existing) } != 0 {
            return existing;
        }
        MENU_WINDOW.set(null_mut());
    }
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(menu_procedure),
            hInstance: instance,
            lpszClassName: MENU_CLASS,
            ..Default::default()
        });
    }
    let window = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            MENU_CLASS,
            wide("Redline").as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    MENU_WINDOW.set(window);
    window
}

fn menu_font() -> HWND {
    let font = MENU_FONT.get();
    if !font.is_null() {
        return font;
    }
    let mut faces = 0;
    let registration = unsafe {
        AddFontMemResourceEx(
            MENU_FONT_BYTES.as_ptr().cast(),
            MENU_FONT_BYTES.len() as u32,
            std::ptr::null(),
            &raw mut faces,
        )
    };
    MENU_FONT_REG.set(registration);
    let face = if registration.is_null() { "Bahnschrift" } else { "Oxanium" };
    let font = unsafe {
        CreateFontW(
            -11, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr(),
        )
    };
    MENU_FONT.set(font);
    font
}

fn menu_item_at(y: i32) -> i32 {
    if y < MENU_PADDING {
        return -1;
    }
    let index = (y - MENU_PADDING) / MENU_ITEM_HEIGHT;
    if (0..MENU_ITEMS.len() as i32).contains(&index) {
        index
    } else {
        -1
    }
}

fn menu_step(current: i32, up: bool) -> i32 {
    let count = MENU_ITEMS.len() as i32;
    if current < 0 { return if up { count - 1 } else { 0 }; }
    (current + if up { -1 } else { 1 }).rem_euclid(count)
}

fn activate_menu(index: i32) {
    let Some(&(_, action)) = MENU_ITEMS.get(index as usize) else { return };
    let owner = MENU_OWNER.get();
    hide_menu();
    if !owner.is_null() {
        match action {
            OPEN => show(owner),
            QUIT => unsafe { DestroyWindow(owner); },
            _ => {}
        }
    }
}

unsafe extern "system" fn menu_procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_ERASEBKGND => 1,
        WM_PAINT | WM_PRINTCLIENT => appearance::paint_client(window, message, w, |dc| {
            let mut bounds = RECT::default();
            unsafe { GetClientRect(window, &mut bounds) };
            appearance::rounded(dc, bounds, appearance::BACKGROUND, Some(appearance::OUTLINE), 10);
            let font = menu_font();
            for (index, (text, _)) in MENU_ITEMS.iter().enumerate() {
                let top = MENU_PADDING + index as i32 * MENU_ITEM_HEIGHT;
                let item = [
                    MENU_PADDING,
                    top,
                    bounds.right - MENU_PADDING * 2,
                    MENU_ITEM_HEIGHT,
                ];
                if MENU_HOVER.get() == index as i32 {
                    appearance::rounded(
                        dc,
                        appearance::rect(item),
                        appearance::ACTION_SECONDARY,
                        None,
                        8,
                    );
                }
                appearance::draw_text(
                    dc,
                    item,
                    text,
                    appearance::TEXT,
                    font as usize,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }),
        WM_MOUSEMOVE => {
            let y = ((l as u32) >> 16) as i16 as i32;
            let hover = menu_item_at(y);
            if hover != MENU_HOVER.get() {
                MENU_HOVER.set(hover);
                unsafe { InvalidateRect(window, std::ptr::null(), 1) };
            }
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            unsafe { TrackMouseEvent(&mut track) };
            0
        }
        WM_MOUSELEAVE => {
            if MENU_HOVER.get() != -1 {
                MENU_HOVER.set(-1);
                unsafe { InvalidateRect(window, std::ptr::null(), 1) };
            }
            0
        }
        WM_LBUTTONUP => {
            let y = ((l as u32) >> 16) as i16 as i32;
            activate_menu(menu_item_at(y));
            0
        }
        WM_KEYDOWN if matches!(w as u16, VK_UP | VK_DOWN) => {
            MENU_HOVER.set(menu_step(MENU_HOVER.get(), w == VK_UP as usize));
            unsafe { InvalidateRect(window, std::ptr::null(), 0) };
            0
        }
        WM_KEYDOWN if matches!(w as u16, VK_RETURN | VK_SPACE) => {
            activate_menu(MENU_HOVER.get().max(0));
            0
        }
        WM_KILLFOCUS => {
            hide_menu();
            unsafe { DefWindowProcW(window, message, w, l) }
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize => {
            hide_menu();
            0
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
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
                let error = std::io::Error::last_os_error();
                CloseHandle(snapshot);
                return if error.raw_os_error() == Some(windows_sys::Win32::Foundation::ERROR_NO_MORE_FILES as i32) {
                    Ok(())
                } else {
                    Err(error)
                };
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

fn profile_status(message: &str) {
    super::CONTROLS.with_borrow(|stored| {
        if let Some(view) = stored { super::set_text(view.settings_feedback, message); }
    });
}

fn profile_error(error: &dyn std::fmt::Display) {
    let detail = error.to_string();
    crate::settings::log("profile", &detail);
    profile_status(&detail);
}

pub const APPLY_REVIEW: usize = 931;
pub const CANCEL_REVIEW: usize = 932;
pub const REVIEW_TEXT: usize = 933;

pub(super) struct ProfileReview {
    controls: [HWND; 3],
    proposal: std::cell::RefCell<Option<(super::profile_backup::Restore, String)>>,
}

impl ProfileReview {
    pub(super) fn new(parent: HWND) -> Self {
        let controls = [
            super::control(parent, "EDIT", "", WS_TABSTOP | WS_VSCROLL | (ES_READONLY | ES_MULTILINE | ES_AUTOVSCROLL) as u32, [269, 497, 666, 90], REVIEW_TEXT),
            super::control(parent, "BUTTON", "Cancel", WS_TABSTOP, [626, 597, 135, 34], CANCEL_REVIEW),
            super::control(parent, "BUTTON", "Load settings", WS_TABSTOP, [774, 597, 161, 34], APPLY_REVIEW),
        ];
        for control in controls { unsafe { ShowWindow(control, SW_HIDE) }; }
        Self { controls, proposal: Default::default() }
    }

    pub(super) fn pending(&self) -> bool { self.proposal.borrow().is_some() }

    fn show(&self, visible: bool) {
        unsafe {
            for item in self.controls { ShowWindow(item, if visible { SW_SHOWNA } else { SW_HIDE }); }
            InvalidateRect(GetParent(self.controls[0]), std::ptr::null(), 0);
        }
    }

    fn present(&self, plan: super::profile_backup::Restore, text: &str, message: String) {
        self.proposal.replace(Some((plan, message)));
        super::set_text(self.controls[0], text);
        self.show(true);
    }

    fn take(&self) -> Option<(super::profile_backup::Restore, String)> {
        let result = self.proposal.take();
        if result.is_some() {
            self.show(false);
            super::set_text(self.controls[0], "");
        }
        result
    }

    pub(super) fn clear(&self) {
        self.take();
    }
}

#[cfg(test)]
#[test]
fn inline_review_never_applies_a_canceled_or_repeated_proposal() {
    unsafe {
        let parent = CreateWindowExW(0, windows_sys::core::w!("STATIC"), std::ptr::null(), WS_POPUP,
            0, 0, 960, 660, null_mut(), null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null());
        assert!(!parent.is_null());
        let review = ProfileReview::new(parent);
        let visible = |control| GetWindowLongW(control, GWL_STYLE) as u32 & WS_VISIBLE != 0;
        assert!(!review.controls.into_iter().any(visible));
        for cancel in [true, false] {
            review.present(super::profile_backup::Restore::fixture(), "Review details", "Loaded".into());
            assert!(review.pending() && review.controls.into_iter().all(visible));
            assert_eq!(super::text(review.controls[0]), "Review details");
            if cancel { review.clear(); }
            assert_eq!(review.take().is_some(), !cancel);
            assert!(!review.pending() && review.take().is_none());
            assert!(!review.controls.into_iter().any(visible));
            assert!(super::text(review.controls[0]).is_empty());
        }
        DestroyWindow(parent);
    }
}

fn review_profile(window: HWND, path: Option<std::path::PathBuf>) -> crate::Result<String> {
    use super::{profile_backup, work};
    work::editor(window, move || {
        let (plan, prompt, message) = profile_backup::review(path)?;
        let text = plan.review_text(&prompt)?;
        Ok((plan, text, message))
    }, |_, result| match result {
        Ok((plan, text, message)) => super::CONTROLS.with_borrow(|state| {
            if let Some(view) = state.as_ref().filter(|_| super::active_page() == SETTINGS_ID) {
                view.review.present(plan, &text, message);
                profile_status("Review the changes below before loading.");
            }
        }),
        Err(error) => profile_error(&error),
    })?;
    Ok("Checking preset files…".into())
}

fn accept_profile(window: HWND) -> Result<String> {
    let Some((plan, message)) = super::CONTROLS.with_borrow(|state| state.as_ref().and_then(|ui| ui.review.take()))
        else { return Ok("No settings changed.".into()) };
    super::work::editor(window, move || super::profile_backup::commit(plan), move |owner, applied| {
        match applied {
            Ok(()) => {
                SESSION_MODE.set(None);
                super::reload_editor(owner);
                profile_status(&message);
            }
            Err(error) => profile_error(&error),
        }
    })?;
    Ok("Loading settings…".into())
}

pub fn settings_command(window: HWND, selected: usize) -> Option<String> {
    if selected != APPLY_REVIEW {
        super::CONTROLS.with_borrow(|state| {
            if let Some(view) = state.as_ref().filter(|ui| ui.review.pending()) { view.review.clear(); }
        });
    }
    let result = match selected {
        APPLY_REVIEW => accept_profile(window),
        CANCEL_REVIEW => Ok("No settings changed.".into()),
        CLOSE_TO_TRAY => save(!enabled()).map(|()| String::new()),
        RAM_STARTUP => super::work::editor(window, crate::admin::request, |owner, result| {
            match result {
                Ok(message) => {
                    unsafe {
                        use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
                        for id in [RAM_STARTUP, LAUNCH_AT_STARTUP] {
                            let button = GetDlgItem(owner, id as i32);
                            if !button.is_null() { EnableWindow(button, 0); }
                        }
                    }
                    profile_status(&message);
                }
                Err(error) => profile_error(&error),
            }
        }).map(|()| "Configuring RAM startup...".into()),
        LAUNCH_AT_STARTUP => {
            let enabled = !super::startup_enabled();
            super::startup(enabled).map(|()| {
                if enabled { "Redline will launch when you sign into Windows." }
                else { "Redline startup disabled." }.into()
            })
        }
        SAVE_PROFILE => super::save_editor_profile().and_then(|()| {
            super::work::editor(window, super::profile_backup::save, |_, result| {
                match result {
                    Ok(path) => profile_status(&format!("Profile saved.\n{}", path.display())),
                    Err(error) => profile_error(&error),
                }
            })?;
            Ok("Saving profile…".into())
        }),
        EXPORT_REPORT => super::work::editor(window, super::profile_backup::report::export, |_, result| {
            match result {
                Ok(path) => profile_status(&format!("Report saved.\n{}", path.display())),
                Err(error) => profile_error(&error),
            }
        }).map(|()| "Checking saved presets...".into()),
        LOAD_PROFILE => review_profile(window, None),
        IMPORT_PRESET => match super::profile_backup::choose_import(window) {
            Ok(Some(path)) => review_profile(window, Some(path)),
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
#[cfg(test)]
mod tests {
    use super::{menu_item_at, menu_step};

    #[test]
    fn tray_keyboard_wraps_and_starts_at_either_end() {
        assert_eq!(menu_step(-1, false), 0);
        assert_eq!(menu_step(-1, true), 1);
        assert_eq!(menu_step(0, true), 1);
        assert_eq!(menu_step(1, false), 0);
    }

    #[test]
    fn menu_item_bands() {
        assert_eq!(menu_item_at(-1), -1);
        assert_eq!(menu_item_at(0), -1);
        assert_eq!(menu_item_at(3), -1);
        assert_eq!(menu_item_at(4), 0);
        assert_eq!(menu_item_at(15), 0);
        assert_eq!(menu_item_at(25), 0);
        assert_eq!(menu_item_at(26), 1);
        assert_eq!(menu_item_at(37), 1);
        assert_eq!(menu_item_at(47), 1);
        assert_eq!(menu_item_at(48), -1);
        assert_eq!(menu_item_at(51), -1);
        assert_eq!(menu_item_at(52), -1);
    }
}
