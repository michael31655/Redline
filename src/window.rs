use super::{
    aura_topology, format_color, lighting_interface, load_profile, parse_color, save_profile,
    startup, Profile, Result, DEVICES,
};
use hidapi::HidApi;
use std::{
    cell::{Cell, RefCell},
    io,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{InvalidateRect, HDC},
    System::{
        Console::{FreeConsole, GetConsoleProcessList},
        LibraryLoader::GetModuleHandleW,
        SystemServices::{SS_CENTERIMAGE, SS_ENDELLIPSIS, SS_NOPREFIX},
        Threading::{GetCurrentProcess, SetProcessWorkingSetSize},
    },
    UI::WindowsAndMessaging::*,
};

mod appearance;
mod aura_firmware;
mod background;
mod color_picker;
mod cooling;
mod dpi_toast;
mod fields;
mod game_profiles;
mod panels;
mod profile_backup;

#[cfg(test)]
#[test]
fn large_app_icon_load_does_not_change_small_frames() {
    use windows_sys::Win32::Graphics::Gdi::{DeleteObject, GetObjectW, BITMAP};
    unsafe {
        let module = GetModuleHandleW(null());
        for size in [48, 16, 20, 24, 32, 40] {
            let mut info = ICONINFO::default();
            assert_ne!(GetIconInfo(load_app_icon(module, size), &mut info), 0);
            let mut bitmap = BITMAP::default();
            GetObjectW(info.hbmColor, std::mem::size_of::<BITMAP>() as i32, (&mut bitmap as *mut BITMAP).cast());
            DeleteObject(info.hbmMask);
            DeleteObject(info.hbmColor);
            assert_eq!((bitmap.bmWidth, bitmap.bmHeight), (size, size));
        }
    }
}

const KEYBOARD: usize = 103;
const MOUSE: usize = 104;
const MACROS: usize = 105;
const LIGHTING: usize = 106;
const MOUSEPAD: usize = 108;
const COOLING: usize = 173;
pub(super) const KEYBOARD_LIGHTING: usize = 174;
pub(super) const MOUSE_LIGHTING: usize = 175;
const SYSTEM_LIGHTING_TAB: usize = 176;
const KEYBOARD_EDITOR_TAB: usize = 177;
const HEX_CONTROL: usize = 150;
const CHECK_HEADER: usize = 160;
const PICK_COLOR: usize = 180;
const SAVE_LOGO_EFFECT: usize = 187;
const STATIC_OWNER_DRAW: u32 = 0x0d;
const APPLY: usize = 101;
const REFRESH: usize = 102;
const SAVE_LIGHTING_SETTINGS: usize = 193;
const SCENE_COLOR: usize = 194;
const SCENE_BRIGHTNESS: usize = 195;
const SCENE_APPLY: usize = 196;
const SCENE_DIM: usize = 197;
const SCENE_PICK: usize = 198;
const SYNC_COOLER: usize = 211;
const RESIZE_TIMER: usize = 945;
const TILE_ORIGINS: [(i32, i32); 7] = [
    (247, 173), (247, 173), (247, 173), (247, 173),
    (247, 389), (489, 389), (731, 389),
];
const NAMES: [&str; 7] = [
    "ASUS motherboard logo",
    "Corsair K70 RGB MK.2",
    "Razer Naga Trinity",
    "Razer Firefly V2",
    "ARGB header 1",
    "ARGB header 2",
    "ARGB header 3",
];

struct LightingTile {
    card: [i32; 4],
    name: [i32; 4],
    color: [i32; 4],
    preview: [i32; 4],
    status: [i32; 4],
    check: Option<[i32; 4]>,
}

impl LightingTile {
    fn at(index: usize) -> Self {
        let (x, y) = TILE_ORIGINS[index];
        if index < 4 {
            Self {
                card: [x, y, 349, 129],
                name: [x + 59, y + 13, 273, 27],
                color: [x + 20, y + 93, 118, 25],
                preview: [x + 224, y + 44, 109, 69],
                status: [x + 59, y + 40, 162, 26],
                check: None,
            }
        } else {
            Self {
                card: [x, y, 229, 139],
                name: [x + 15, y + 12, 130, 27],
                color: [x + 19, y + 99, 78, 25],
                preview: [x + 112, y + 68, 103, 60],
                status: [x + 15, y + 40, 199, 27],
                check: Some([x + 148, y + 12, 67, 29]),
            }
        }
    }

    fn color_frame(&self) -> [i32; 4] {
        let [x, y, width, height] = self.color;
        [x - 3, y - 4, width + 6, height + 8]
    }

    fn color_label(&self) -> [i32; 4] {
        let [x, y, width, _] = self.color;
        [x - 2, y - 25, width, 23]
    }
}

struct Controls {
    colors: [HWND; 7],
    availability: [HWND; 7],
    startup: HWND,
    close_to_tray: HWND,
    settings_feedback: HWND,
    summary: HWND,
    feedback: HWND,
    counts: [u8; 3],
    confirmed_headers: u8,
    groups: Vec<(HWND, Group)>,
    title: HWND,
    caption: HWND,
    cooling: cooling::Controls,
    dashboard: HWND,
}

#[derive(Clone, Copy)]
enum Group {
    RootTitle,
    Lighting,
    Settings,
    GameProfiles,
    System,
    SystemLighting,
    KeyboardLighting,
    MouseLighting,
    Tile(usize),
}

impl Group {
    fn visible(self, page: usize) -> bool {
        match self {
            Self::RootTitle => !is_editor_page(page),
            Self::Lighting => !is_editor_page(page) && !matches!(page, COOLING | background::SETTINGS_ID | game_profiles::PAGE),
            Self::Settings => page == background::SETTINGS_ID,
            Self::GameProfiles => page == game_profiles::PAGE,
            Self::System => matches!(page, LIGHTING | COOLING),
            Self::SystemLighting => page == LIGHTING,
            Self::KeyboardLighting => page == KEYBOARD_LIGHTING,
            Self::MouseLighting => matches!(page, MOUSE_LIGHTING | MOUSEPAD),
            Self::Tile(index) => tile_visible(page, index),
        }
    }
}

fn tile_visible(page: usize, index: usize) -> bool {
    matches!((page, index), (LIGHTING, 0 | 4..=6) | (KEYBOARD_LIGHTING, 1) | (MOUSE_LIGHTING, 2) | (MOUSEPAD, 3))
}

fn is_editor_page(page: usize) -> bool {
    matches!(page, KEYBOARD | MOUSE | MACROS)
}

fn selected_navigation() -> usize {
    match active_page() {
        game_profiles::PAGE => background::SETTINGS_ID,
        COOLING => LIGHTING,
        KEYBOARD_LIGHTING => KEYBOARD,
        MOUSE_LIGHTING | MOUSEPAD => MOUSE,
        page => page,
    }
}

thread_local! {
    static HIDDEN_START: Cell<bool> = const { Cell::new(false) };
    static STARTUP_RETRY: Cell<bool> = const { Cell::new(false) };
    static ACTIVE_PAGE: Cell<usize> = const { Cell::new(LIGHTING) };
    static LIVE_RESIZE: Cell<bool> = const { Cell::new(false) };
    static RESIZE_PENDING: Cell<bool> = const { Cell::new(false) };
    static CONTROLS: RefCell<Option<Controls>> = const { RefCell::new(None) };
    static SETTINGS_TIPS: Cell<HWND> = const { Cell::new(null_mut()) };
}

fn active_page() -> usize {
    ACTIVE_PAGE.get()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn detach_private_console() {
    let mut processes = [0; 2];
    unsafe {
        if GetConsoleProcessList(processes.as_mut_ptr(), 2) == 1 {
            FreeConsole();
        }
    }
}

pub fn background_enabled() -> bool {
    background::enabled()
}

pub fn start_at_sign_in() {
    STARTUP_RETRY.set(true);
}

pub fn run(hidden: bool) -> Result<()> {
    detach_private_console();
    // All windows, controls, and message dispatch live on this thread.
    unsafe {
        use windows_sys::Win32::UI::HiDpi::{
            SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED,
        };
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED);
        let instance = GetModuleHandleW(null());
        let app_icon = load_app_icon(instance, GetSystemMetrics(SM_CXICON));
        let class = wide("RgbToolSettings");
        let existing = FindWindowW(class.as_ptr(), null());
        if !existing.is_null() {
            if !hidden {
                PostMessageW(existing, background::REOPEN, 0, 0);
            }
            return Ok(());
        }
        HIDDEN_START.set(hidden);
        let registration = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: app_icon,
            hbrBackground: appearance::background(),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&registration) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let mut work = windows_sys::Win32::Foundation::RECT::default();
        let (width, height) = if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut windows_sys::Win32::Foundation::RECT).cast(), 0) != 0 {
            ((work.right - work.left - 24).clamp(720, 1220), (work.bottom - work.top - 24).clamp(552, 810))
        } else { (1120, 780) };
        let window = CreateWindowExW(
            WS_EX_DLGMODALFRAME | WS_EX_COMPOSITED,
            class.as_ptr(),
            wide(super::APP_NAME).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        SendMessageW(window, WM_SETICON, ICON_BIG as usize, app_icon as isize);
        let small_icon = load_app_icon(instance, GetSystemMetrics(SM_CXSMICON));
        SendMessageW(window, WM_SETICON, ICON_SMALL as usize, small_icon as isize);
        appearance::title_bar(window);
        if !hidden || !background::hide(window) {
            background::show(window);
        }
        let mut message = MSG::default();
        loop {
            match GetMessageW(&mut message, null_mut(), 0, 0) {
                -1 => return Err(io::Error::last_os_error().into()),
                0 => return Ok(()),
                _ if {
                    let picker = color_picker::dialog_window();
                    color_picker::handle_key(picker, &message)
                        || IsDialogMessageW(if picker.is_null() { window } else { picker }, &message) != 0
                } => {}
                _ => {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
    }
}

fn ensure_controls(window: HWND) {
    if CONTROLS.with(|stored| stored.borrow().is_none()) {
        let Ok(mut controls) = Controls::new(window) else { return };
        controls.refresh();
        controls.set_page(active_page());
        CONTROLS.with(|stored| stored.replace(Some(controls)));
        let _ = panels::show(window, active_page(), [225, 36, 49]);
        relayout(window);
    }
}

unsafe extern "system" fn dashboard_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_TIMER if w == cooling::TIMER => {
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow().as_ref() {
                    controls.cooling.tick();
                }
            });
            0
        }
        WM_COMMAND | WM_DRAWITEM | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN | WM_CTLCOLORLISTBOX => {
            unsafe { SendMessageW(GetAncestor(window, GA_ROOT), message, w, l) }
        }
        WM_ERASEBKGND => 1,
        WM_PAINT | WM_PRINTCLIENT => appearance::paint_client(window, message, w, |dc| {
            let draw = |dc| {
                let mut bounds = Default::default();
                unsafe { GetClientRect(window, &mut bounds) };
                appearance::block(dc, [0, 0, bounds.right, bounds.bottom], appearance::BACKGROUND);
                panels::scale::paint(window, dc, panels::SIDEBAR_WIDTH, || paint_dashboard(dc));
            };
            if active_page() == COOLING {
                appearance::paint_buffered(window, dc, draw);
            } else {
                draw(dc);
            }
        }),
        WM_NCDESTROY => {
            let popup = SETTINGS_TIPS.replace(null_mut());
            if !popup.is_null() { unsafe { DestroyWindow(popup) }; }
            panels::scale::forget(window);
            unsafe { DefWindowProcW(window, message, w, l) }
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_CREATE => {
            if !HIDDEN_START.get() {
                ensure_controls(window);
            }
            game_profiles::reload();
            panels::install_saved_macros(window);
            panels::naga::initialize(window);
            background::watch_devices(window);
            if STARTUP_RETRY.get() {
                background::schedule_refresh(window);
            } else {
                dpi_toast::start_monitor(window);
            }
            0
        }
        WM_COMMAND if matches!(w & 0xffff, KEYBOARD | MOUSE | MACROS | LIGHTING | MOUSEPAD | COOLING | KEYBOARD_LIGHTING | MOUSE_LIGHTING
            | SYSTEM_LIGHTING_TAB | KEYBOARD_EDITOR_TAB | panels::naga::DPI_TAB | panels::naga::BUTTONS_TAB | background::SETTINGS_ID | game_profiles::PAGE | game_profiles::BACK) => {
            let page = match w & 0xffff {
                SYSTEM_LIGHTING_TAB => LIGHTING,
                KEYBOARD_EDITOR_TAB => KEYBOARD,
                game_profiles::BACK => background::SETTINGS_ID,
                panels::naga::DPI_TAB | panels::naga::BUTTONS_TAB => MOUSE,
                page => page,
            };
            if page == active_page() {
                return 0;
            }
            let base = CONTROLS.with(|stored| {
                stored
                    .borrow()
                    .as_ref()
                    .and_then(|controls| parse_color(&text(controls.colors[1])).ok())
                    .unwrap_or([225, 36, 49])
            });
            if let Err(error) = show_page(window, page, base) {
                unsafe {
                    MessageBoxW(
                        window,
                        wide(&error.to_string()).as_ptr(),
                        wide(super::APP_NAME).as_ptr(),
                        MB_OK | MB_ICONERROR,
                    )
                };
            } else if matches!(w & 0xffff, panels::naga::DPI_TAB | panels::naga::BUTTONS_TAB) {
                panels::select_mouse_tab(window, w & 0xffff);
            }
            0
        }
        WM_COMMAND if cooling::handles(w) => {
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow().as_ref() {
                    controls.cooling.handle(w);
                }
            });
            0
        }
        WM_COMMAND if matches!(w & 0xffff, game_profiles::SAVE | game_profiles::REMOVE | game_profiles::NEW)
            || (w & 0xffff == game_profiles::LIST && w >> 16 == LBN_SELCHANGE as usize) => {
            game_profiles::handle(unsafe { GetParent(l as HWND) }, w & 0xffff);
            0
        }
        WM_COMMAND if w & 0xffff == SAVE_LOGO_EFFECT => {
            let field = unsafe { GetDlgItem(GetParent(l as HWND), HEX_CONTROL as i32) };
            let result = parse_color(&text(field)).and_then(|color| aura_firmware::save_logo(window, color));
            if let Err(error) = result {
                crate::settings::log("aura-firmware", &error.to_string());
                unsafe { MessageBoxW(window, wide(&error.to_string()).as_ptr(), wide("Firmware lighting").as_ptr(), MB_OK | MB_ICONERROR) };
            }
            0
        }
        WM_COMMAND if (CHECK_HEADER..CHECK_HEADER + 3).contains(&(w & 0xffff)) => {
            let index = (w & 0xffff) - CHECK_HEADER;
            let settings = CONTROLS.with(|stored| {
                stored
                    .borrow()
                    .as_ref()
                    .map(|controls| (controls.counts[index], controls.confirmed_headers))
            });
            if let Some((count, confirmed)) = settings {
                match check_header(window, index, count, confirmed) {
                    Ok(Some(value)) => CONTROLS.with(|stored| {
                        if let Some(controls) = stored.borrow_mut().as_mut() {
                            controls.confirmed_headers = value;
                            controls.refresh();
                        }
                    }),
                    Ok(None) => {}
                    Err(error) => unsafe {
                        MessageBoxW(
                            window,
                            wide(&error.to_string()).as_ptr(),
                            wide("Check ARGB header").as_ptr(),
                            MB_OK | MB_ICONERROR,
                        );
                    },
                }
            }
            0
        }
        background::REOPEN => {
            background::show(window);
            0
        }
        background::TRAY_CALLBACK => {
            background::handle_icon(window, l as u32);
            0
        }
        WM_CLOSE if background::enabled() => {
            if background::hide(window) {
                release_controls(window);
                unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
            } else {
                unsafe { DestroyWindow(window) };
            }
            0
        }
        WM_POWERBROADCAST if w == PBT_APMSUSPEND as usize => {
            dpi_toast::stop_monitor();
            dpi_toast::dismiss();
            cooling::stop_control();
            1
        }
        WM_POWERBROADCAST if w == 0x12 => {
            background::schedule_refresh(window);
            1
        }
        WM_DEVICECHANGE if w == DBT_DEVICEARRIVAL as usize => {
            background::schedule_refresh(window);
            1
        }
        WM_DEVICECHANGE if w == DBT_DEVICEREMOVECOMPLETE as usize => {
            dpi_toast::stop_monitor();
            dpi_toast::start_monitor(window);
            panels::naga::refresh_replacements(window);
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow_mut().as_mut() {
                    controls.refresh();
                }
            });
            1
        }
        WM_TIMER if w == background::REFRESH_TIMER => {
            unsafe { KillTimer(window, w) };
            let sign_in = STARTUP_RETRY.replace(false);
            panels::naga::refresh_replacements(window);
            game_profiles::recover(window, sign_in);
            dpi_toast::start_monitor(window);
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow_mut().as_mut() { controls.refresh(); }
            });
            0
        }
        WM_COMMAND if matches!(w & 0xffff, background::CLOSE_TO_TRAY | background::LAUNCH_AT_STARTUP | background::SAVE_PROFILE | background::LOAD_PROFILE | background::IMPORT_PRESET) => {
            if let Some(message) = background::settings_command(window, w & 0xffff) {
                CONTROLS.with(|stored| {
                    if let Some(controls) = stored.borrow().as_ref() {
                        set_text(controls.settings_feedback, &message);
                        unsafe { SendMessageW(controls.startup, BM_SETCHECK, usize::from(startup_enabled()), 0); }
                    }
                });
            }
            0
        }
        WM_INPUT => {
            panels::naga::raw_input(window, l as _);
            unsafe { DefWindowProcW(window, message, w, l) }
        }
        dpi_toast::DPI_READBACK => {
            dpi_toast::readback(w, l as u32);
            0
        }
        WM_INPUT_DEVICE_CHANGE => {
            panels::naga::refresh_devices();
            if w == 1 {
                background::schedule_refresh(window);
            }
            0
        }
        WM_HOTKEY => {
            if w == panels::STOP_SHORTCUT {
                panels::finish_recording();
                panels::stop_playback(window);
            } else if !background::paused() && !panels::naga::is_reserved_hotkey(w) {
                panels::queue_macro(window, w);
            }
            0
        }
        panels::GAME_CHANGED => {
            panels::game_changed(window);
            0
        }
        panels::RECORDING_DONE => {
            panels::finish_recording();
            0
        }
        WM_TIMER if w == panels::RECORDING_TIMER => {
            panels::finish_recording();
            0
        }
        WM_TIMER if w == game_profiles::TIMER => {
            game_profiles::apply_pending(window);
            0
        }
        WM_TIMER if w == panels::MACRO_TIMER => {
            panels::play_pending(window);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN | WM_CTLCOLORLISTBOX => {
            appearance::paint(message, w, l as HWND)
        }
        WM_ERASEBKGND => 1,
        WM_PAINT | WM_PRINTCLIENT => {
            appearance::paint_client(window, message, w, |dc| paint_shell(window, dc))
        }
        WM_DRAWITEM if l != 0 => {
            let item = unsafe { &*(l as *const windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT) };
            if fields::draw_combo_item(item) {
                return 1;
            }
            if cooling::owns_button(item.CtlID as usize) {
                CONTROLS.with(|stored| {
                    if let Some(controls) = stored.borrow().as_ref() {
                        controls.cooling.draw_button(item);
                    }
                });
            } else if item.CtlID as usize == appearance::LABEL_STATUS {
                appearance::status(item);
            } else if (PICK_COLOR..PICK_COLOR + 7).contains(&(item.CtlID as usize)) {
                let index = item.CtlID as usize - PICK_COLOR;
                let field = unsafe { GetDlgItem(GetParent(item.hwndItem), (HEX_CONTROL + index) as i32) };
                appearance::color_button(item, parse_color(&text(field)).ok());
            } else {
                appearance::draw_button(item);
            }
            1
        }
        WM_COMMAND
            if (HEX_CONTROL..HEX_CONTROL + 7).contains(&(w & 0xffff))
                && (w >> 16) == EN_CHANGE as usize =>
        {
            let row = (w & 0xffff) - HEX_CONTROL;
            let swatch = unsafe { GetDlgItem(GetParent(l as HWND), (PICK_COLOR + row) as i32) };
            if !swatch.is_null() {
                unsafe { InvalidateRect(swatch, null(), 0) };
            }
            0
        }
        WM_COMMAND if (PICK_COLOR..PICK_COLOR + 7).contains(&(w & 0xffff)) => {
            let index = (w & 0xffff) - PICK_COLOR;
            let field = unsafe { GetDlgItem(GetParent(l as HWND), (HEX_CONTROL + index) as i32) };
            color_picker::open(window, field, NAMES[index]);
            0
        }
        WM_COMMAND if w & 0xffff == SCENE_PICK => {
            let field = unsafe { GetDlgItem(GetParent(l as HWND), SCENE_COLOR as i32) };
            color_picker::open(window, field, "Shared lighting");
            0
        }
        WM_COMMAND if matches!(w & 0xffff, SCENE_APPLY | SCENE_DIM) => {
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow().as_ref() {
                    controls.save_scene(w & 0xffff == SCENE_APPLY);
                }
            });
            0
        }
        WM_COMMAND if matches!(w & 0xffff, APPLY | REFRESH | SAVE_LIGHTING_SETTINGS) => {
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow_mut().as_mut() {
                    match w & 0xffff {
                        APPLY => controls.save_lighting(true),
                        SAVE_LIGHTING_SETTINGS => controls.save_lighting(false),
                        _ => controls.refresh(),
                    }
                }
            });
            0
        }
        WM_SIZE if w == SIZE_MINIMIZED as usize => {
            // Ask Windows to release the process's resident pages while the editor is minimized.
            unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
            0
        }
        WM_ENTERSIZEMOVE => {
            LIVE_RESIZE.set(true);
            0
        }
        WM_SIZE if LIVE_RESIZE.get() => {
            if !RESIZE_PENDING.get() {
                if unsafe { SetTimer(window, RESIZE_TIMER, 16, None) } != 0 {
                    RESIZE_PENDING.set(true);
                } else {
                    relayout(window);
                }
            }
            0
        }
        WM_TIMER if w == RESIZE_TIMER => {
            unsafe { KillTimer(window, RESIZE_TIMER) };
            if RESIZE_PENDING.replace(false) { relayout(window); }
            0
        }
        WM_EXITSIZEMOVE => {
            LIVE_RESIZE.set(false);
            unsafe { KillTimer(window, RESIZE_TIMER) };
            if RESIZE_PENDING.replace(false) || panels::showing_resize_preview() {
                relayout(window);
            }
            0
        }
        WM_SIZE => {
            relayout(window);
            0
        }
        WM_GETMINMAXINFO if l != 0 => {
            let info = unsafe { &mut *(l as *mut MINMAXINFO) };
            info.ptMinTrackSize.x = 720;
            info.ptMinTrackSize.y = 552;
            0
        }
        WM_ENDSESSION if w != 0 => {
            cooling::stop_control();
            0
        }
        WM_DESTROY => {
            dpi_toast::stop_monitor();
            dpi_toast::dismiss();
            cooling::stop_control();
            game_profiles::restore_on_exit(window);
            panels::stop_watching_games(window);
            background::remove(window);
            CONTROLS.with(|stored| stored.replace(None));
            panels::naga::clear_view();
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

fn save_editor_profile() -> Result<()> {
    CONTROLS.with(|stored| {
        let stored = stored.borrow();
        if let Some(controls) = stored.as_ref() {
            let colors = controls.editor_colors(None)?;
            let brightness = unsafe { GetDlgItem(controls.dashboard, SCENE_BRIGHTNESS as i32) };
            let brightness = super::parse_brightness(&text(brightness))?;
            controls.cooling.save_plan()?;
            panels::save_open_editors()?;
            save_profile(colors, controls.counts)?;
            crate::devices::put_file(super::BRIGHTNESS_FILE, &brightness.to_string())?;
        }
        Ok(())
    })
}

fn reload_editor(window: HWND) {
    let page = active_page();
    release_controls(window);
    game_profiles::reload();
    panels::install_saved_macros(window);
    panels::naga::reload(window);
    ensure_controls(window);
    let base = load_profile().ok().and_then(|(colors, _)| colors[1]).unwrap_or([225, 36, 49]);
    if let Err(error) = show_page(window, page, base) {
        crate::settings::log("open-page", &error.to_string());
    }
}

fn release_controls(window: HWND) {
    panels::release_view();
    CONTROLS.with(|stored| stored.replace(None));
    ACTIVE_PAGE.set(LIGHTING);
    unsafe {
        loop {
            let child = GetWindow(window, GW_CHILD);
            if child.is_null() || DestroyWindow(child) == 0 {
                break;
            }
        }
    }
    appearance::release_editor_resources();
}

impl Controls {
    fn new(owner: HWND) -> Result<Self> {
        let window = panels::create_dashboard(owner)?;
        let saved = load_profile();
        let (profile, counts) = saved.as_ref().copied().unwrap_or(([None; 7], [120; 3]));
        let mut colors = [null_mut(); 7];
        let mut availability = [null_mut(); 7];
        let mut groups = Vec::new();
        let title = control(
            window,
            "STATIC",
            "SYSTEM",
            0,
            [247, 25, 430, 49],
            0,
        );
        appearance::title(title);
        groups.push((title, Group::RootTitle));
        let caption = control(
            window,
            "STATIC",
            "Enter a hex code or choose a color from the wheel.",
            0,
            [251, 81, 638, 23],
            appearance::LABEL_MUTED,
        );
        groups.push((caption, Group::RootTitle));
        control(
            owner,
            "STATIC",
            super::APP_NAME,
            0,
            [66, 34, 122, 26],
            appearance::LABEL_SIDEBAR,
        );
        for (index, (title, id)) in [
            ("System", LIGHTING),
            ("Keyboard", KEYBOARD),
            ("Mouse", MOUSE),
            ("Macros", MACROS),
        ]
        .into_iter()
        .enumerate()
        {
            control(
                owner,
                "BUTTON",
                title,
                WS_TABSTOP,
                [17, 105 + 50 * index as i32, 181, 41],
                id,
            );
        }
        control(owner, "BUTTON", "Settings", WS_TABSTOP, [17, 551, 44, 44], background::SETTINGS_ID);

        for (label, bounds, style) in [
            ("Background", [269, 144, 668, 25], appearance::LABEL_CARD_HEADING),
            ("Profiles", [269, 302, 668, 25], appearance::LABEL_CARD_HEADING),
        ] {
            groups.push((control(window, "STATIC", label, 0, bounds, style), Group::Settings));
        }
        let close_to_tray = control(window, "BUTTON", "Close to Tray",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32, [269, 174, 666, 26], background::CLOSE_TO_TRAY);
        groups.push((close_to_tray, Group::Settings));
        let startup = control(window, "BUTTON", "Launch at startup",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32, [269, 223, 666, 26], background::LAUNCH_AT_STARTUP);
        groups.push((startup, Group::Settings));
        let mut tooltips = vec![
            (close_to_tray, windows_sys::core::w!("Keep Redline running by the clock after you close its window.")),
            (startup, windows_sys::core::w!("Start Redline when you sign into Windows.")),
        ];
        for (label, id, x, tip) in [
            ("Save Profile", background::SAVE_PROFILE, 269, windows_sys::core::w!("Save your settings as separate preset files in Redline’s Presets folder.")),
            ("Load Profile", background::LOAD_PROFILE, 423, windows_sys::core::w!("Restore the saved settings in your Presets folder across the whole app.")),
            ("Import Preset", background::IMPORT_PRESET, 577, windows_sys::core::w!("Choose one preset file. Redline replaces only the settings for that category.")),
            ("Game Profiles", game_profiles::PAGE, 731, windows_sys::core::w!("Link a game to a lighting color, DPI, or mouse button profile.")),
        ] {
            let button = control(window, "BUTTON", label, WS_TABSTOP, [x, 343, 141, 36], id);
            groups.push((button, Group::Settings));
            tooltips.push((button, tip));
        }
        let settings_feedback = control(window, "STATIC", "", 0,
            [269, 397, 664, 54], appearance::LABEL_CARD_MUTED);
        groups.push((settings_feedback, Group::Settings));
        groups.push((control(window, "BUTTON", "Settings", WS_TABSTOP,
            [247, 112, 114, 32], game_profiles::BACK), Group::GameProfiles));
        groups.extend(game_profiles::controls(window).into_iter().map(|widget| (widget, Group::GameProfiles)));
        groups.push((control(
            window,
            "BUTTON",
            "Refresh devices",
            WS_TABSTOP,
            [816, 44, 142, 37],
            REFRESH,
        ), Group::Lighting));

        for (label, id, x, group) in [
            ("Lighting", SYSTEM_LIGHTING_TAB, 247, Group::System),
            ("Cooling", COOLING, 369, Group::System),
            ("Per-key editor", KEYBOARD_EDITOR_TAB, 247, Group::KeyboardLighting),
        ] {
            let width = if id == KEYBOARD_EDITOR_TAB { 146 } else { 114 };
            groups.push((control(window, "BUTTON", label, WS_TABSTOP, [x, 117, width, 36], id), group));
        }

        for (label, id, [x, y, width, height]) in panels::naga::MOUSE_TABS {
            groups.push((control(window, "BUTTON", label, WS_TABSTOP, [x + panels::SIDEBAR_WIDTH, y, width, height], id), Group::MouseLighting));
        }
        groups.push((control(
            window,
            "BUTTON",
            "Save logo to firmware",
            WS_TABSTOP,
            [247, 309, 187, 32],
            SAVE_LOGO_EFFECT,
        ), Group::SystemLighting));
        groups.push((control(
            window,
            "STATIC",
            "Motherboard headers",
            0,
            [247, 348, 350, 30],
            appearance::LABEL_SECTION,
        ), Group::SystemLighting));
        for (class, label, style, rect, id) in [
            ("STATIC", "Shared lighting", 0, [638, 186, 286, 25], appearance::LABEL_CARD_HEADING),
            ("STATIC", "Hex color", 0, [638, 221, 91, 23], appearance::LABEL_CARD_MUTED),
            ("EDIT", "#E12431", WS_TABSTOP | ES_AUTOHSCROLL as u32, [638, 246, 91, 27], SCENE_COLOR),
            ("BUTTON", "Color wheel", WS_TABSTOP, [740, 244, 98, 31], SCENE_PICK),
            ("STATIC", "Brightness %", 0, [850, 221, 95, 23], appearance::LABEL_CARD_MUTED),
            ("EDIT", &super::lighting_brightness().to_string(), WS_TABSTOP | ES_NUMBER as u32, [850, 246, 86, 27], SCENE_BRIGHTNESS),
            ("BUTTON", "Apply to all", WS_TABSTOP, [638, 292, 116, 32], SCENE_APPLY),
            ("BUTTON", "Set brightness", WS_TABSTOP, [766, 292, 170, 32], SCENE_DIM),
            ("BUTTON", "Sync cooler LEDs", WS_TABSTOP | BS_AUTOCHECKBOX as u32, [638, 327, 298, 31], SYNC_COOLER),
        ] {
            groups.push((control(window, class, label, style, rect, id), Group::SystemLighting));
        }
        unsafe { SendMessageW(GetDlgItem(window, SYNC_COOLER as i32), BM_SETCHECK, usize::from(cooling::saved_color().is_some()), 0); }
        tooltips.extend([
            (unsafe { GetDlgItem(window, SYNC_COOLER as i32) },
                windows_sys::core::w!("Sync compatible pump and fan LEDs while Redline controls the cooler. Save with Apply to all or Set brightness.")),
            (unsafe { GetDlgItem(window, SCENE_DIM as i32) },
                windows_sys::core::w!("Adjust brightness and keep the colors you saved for each device.")),
        ]);
        SETTINGS_TIPS.set(appearance::hover_tips(window, &tooltips));
        for (index, name) in NAMES.into_iter().enumerate() {
            let tile = LightingTile::at(index);
            let group = Group::Tile(index);
            groups.push((control(
                window,
                "STATIC",
                name,
                SS_ENDELLIPSIS | SS_NOPREFIX | SS_CENTERIMAGE,
                tile.name,
                appearance::LABEL_CARD_HEADING,
            ), group));
            groups.push((control(window, "STATIC", "Hex code", SS_CENTERIMAGE, tile.color_label(), appearance::LABEL_CARD_MUTED), group));
            colors[index] = control(
                window,
                "EDIT",
                &format_color(profile[index]),
                WS_TABSTOP | ES_AUTOHSCROLL as u32,
                tile.color,
                HEX_CONTROL + index,
            );
            unsafe {
                SendMessageW(colors[index], 0x00d3, 3, 4 | (4 << 16));
            }
            groups.push((colors[index], group));
            groups.push((control(window, "BUTTON", &format!("Choose color for {name}"), WS_TABSTOP, tile.preview, PICK_COLOR + index), group));
            availability[index] = control(
                window,
                "STATIC",
                "",
                STATIC_OWNER_DRAW,
                tile.status,
                appearance::LABEL_STATUS,
            );
            groups.push((availability[index], group));
            if let Some(bounds) = tile.check {
                groups.push((control(
                    window,
                    "BUTTON",
                    "Check",
                    WS_TABSTOP,
                    bounds,
                    CHECK_HEADER + index - 4,
                ), group));
            }
        }

        let summary = control(
            window,
            "STATIC",
            "",
            0,
            [247, 589, 706, 25],
            appearance::LABEL_MUTED,
        );
        groups.push((summary, Group::SystemLighting));
        if startup_enabled() {
            unsafe { SendMessageW(startup, BM_SETCHECK, 1, 0) };
        }
        groups.push((control(
            window,
            "BUTTON",
            "Save and apply",
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            [634, 635, 156, 42],
            APPLY,
        ), Group::Lighting));
        groups.push((control(window, "BUTTON", "Save Settings", WS_TABSTOP,
            [801, 635, 157, 42], SAVE_LIGHTING_SETTINGS), Group::Lighting));
        let feedback = control(
            window,
            "STATIC",
            "",
            0,
            [251, 682, 706, 35],
            appearance::LABEL_MUTED,
        );
        groups.push((feedback, Group::Lighting));
        if let Err(error) = saved {
            if error.downcast_ref::<io::Error>().map(io::Error::kind)
                != Some(io::ErrorKind::NotFound)
            {
                crate::settings::log("lighting-load", &error.to_string());
                set_text(feedback, "Could not open saved lighting. See Logs for details.");
            }
        }
        let cooling = cooling::Controls::new(window);
        panels::scale::capture_children(window);
        Ok(Self {
            colors,
            availability,
            startup,
            close_to_tray,
            settings_feedback,
            summary,
            feedback,
            counts,
            confirmed_headers: load_header_confirmations(),
            groups,
            title,
            caption,
            cooling,
            dashboard: window,
        })
    }

    fn set_page(&self, page: usize) {
        for &(control, group) in &self.groups {
            unsafe { ShowWindow(control, if group.visible(page) { SW_SHOWNA } else { SW_HIDE }) };
        }
        let (title, detail) = match page {
            background::SETTINGS_ID => ("SETTINGS", "Manage Redline’s background behavior and saved configuration."),
            game_profiles::PAGE => ("GAME PROFILES", "Use an executable name to link mouse settings and lighting."),
            COOLING => ("COOLING", "Select a sensor for live history or a fan preset to preview a plan."),
            KEYBOARD_LIGHTING => ("KEYBOARD LIGHTING", "Set a uniform color or use the per-key editor."),
            MOUSE_LIGHTING => ("MOUSE", "Set the mouse lighting color."),
            MOUSEPAD => ("MOUSE", "Set the mousepad lighting color."),
            _ => ("SYSTEM", "Set motherboard and addressable-header colors."),
        };
        set_text(self.title, title);
        set_text(self.caption, detail);
        if page == background::SETTINGS_ID {
            unsafe { SendMessageW(self.close_to_tray, BM_SETCHECK, usize::from(background::enabled()), 0) };
            unsafe { SendMessageW(self.startup, BM_SETCHECK, usize::from(startup_enabled()), 0) };
        }
        if page == game_profiles::PAGE {
            game_profiles::refresh(self.dashboard, None);
        }
        self.cooling.show(page == COOLING);
    }

    fn refresh(&mut self) {
        let api = match HidApi::new() {
            Ok(api) => api,
            Err(error) => {
                set_text(
                    self.summary,
                    &format!("Could not scan HID devices: {error}"),
                );
                return;
            }
        };
        let mut header_count = 0;
        let mut detected = [false; 3];
        for (index, &(vid, pid, _)) in DEVICES[..4].iter().enumerate() {
            let mut matches = api.device_list().filter(|device| {
                device.vendor_id() == vid
                    && device.product_id() == pid
                    && lighting_interface(pid, device)
            });
            let status = match (matches.next(), matches.next()) {
                (Some(info), None) => match info.open_device(&api) {
                    Ok(device) => {
                        if index == 0 {
                            let topology = aura_topology(&device).ok();
                            if let Some(topology) = topology {
                                header_count = topology.headers;
                                detected = topology.connected;
                            } else {
                                header_count = 3;
                            }
                        }
                        "Ready"
                    }
                    Err(_) => "Unavailable",
                },
                (Some(_), Some(_)) => "Multiple matches",
                _ => "Disconnected",
            };
            set_text(self.availability[index], status);
        }
        for (index, field) in self.availability[4..].iter().enumerate() {
            let status = if index >= usize::from(header_count) {
                "Unavailable"
            } else if detected[index] || self.confirmed_headers & (1 << index) != 0 {
                "Connected"
            } else {
                "Unknown"
            };
            set_text(*field, status);
            unsafe { InvalidateRect(*field, null(), 1) };
        }
        let owners = background::competing_apps();
        let summary = if !owners.is_empty() {
            format!("Also running: {owners}. Their settings may override Redline.")
        } else if header_count > 0 {
            "Connected means Aura detected a device or you confirmed it using Check.".into()
        } else {
            "ASUS Aura lighting interface is unavailable.".into()
        };
        set_text(self.summary, &summary);
    }
    fn editor_colors(&self, page: Option<usize>) -> Result<Profile> {
        let mut profile = [None; 7];
        for (index, field) in self.colors.into_iter().enumerate() {
            if page.is_some_and(|page| !tile_visible(page, index)) {
                continue;
            }
            let input = text(field);
            if !input.is_empty() {
                profile[index] = Some(parse_color(&input).map_err(|error| format!("{}: {error}", NAMES[index]))?);
            }
        }
        Ok(profile)
    }

    fn save_lighting(&self, apply: bool) {
        let result = (|| -> Result<String> {
            let page = active_page();
            let draft = self.editor_colors(Some(page))?;
            let mut profile = load_profile().map(|(profile, _)| profile).unwrap_or([None; 7]);
            for index in 0..profile.len() {
                if tile_visible(page, index) {
                    profile[index] = draft[index];
                }
            }
            save_profile(profile, self.counts)?;
            if page == KEYBOARD_LIGHTING && profile[1].is_some() {
                crate::devices::put_file("keyboard-mode.txt", "solid")?;
            }
            if !apply {
                use profile_backup::Section;
                profile_backup::save_section(match page {
                    KEYBOARD_LIGHTING => Section::Keyboard,
                    MOUSE_LIGHTING => Section::MouseLight,
                    MOUSEPAD => Section::Mousepad,
                    _ => Section::System,
                })?;
                return Ok("Lighting settings and preset saved.".into());
            }
            let selected = std::array::from_fn(|index| if tile_visible(page, index) { profile[index] } else { None });
            Ok(match super::apply(selected, self.counts) {
                Ok(report) => format!("Saved. {}", report.replace('\n', "  |  ")),
                Err(report) => format!("Saved. Check devices: {}", report.replace('\n', "  |  ")),
            })
        })();
        match result {
            Ok(message) => set_text(self.feedback, &message),
            Err(error) => {
                let detail = error.to_string();
                crate::settings::log("lighting-save", &detail);
                set_text(self.feedback, &detail);
            }
        }
    }

    fn save_scene(&self, set_color: bool) {
        let result = (|| -> Result<String> {
            let field = |id| unsafe { GetDlgItem(self.dashboard, id as i32) };
            let brightness = super::parse_brightness(&text(field(SCENE_BRIGHTNESS)))?;
            let scene = if set_color {
                Some(parse_color(&text(field(SCENE_COLOR)))?)
            } else { None };
            let (colors, counts) = match scene {
                Some(color) => {
                    let colors = [Some(color); 7];
                    save_profile(colors, self.counts)?;
                    crate::devices::put_file("keyboard-mode.txt", "solid")?;
                    for field in self.colors { set_text(field, &format_color(Some(color))); }
                    (colors, self.counts)
                }
                None => match load_profile() {
                    Ok((colors, counts)) => (colors, counts),
                    Err(error) if error.downcast_ref::<io::Error>().is_some_and(|error| error.kind() == io::ErrorKind::NotFound) => ([None; 7], self.counts),
                    Err(error) => return Err(error),
                },
            };
            crate::devices::put_file(super::BRIGHTNESS_FILE, &brightness.to_string())?;
            let cooler = if unsafe { SendMessageW(field(SYNC_COOLER), BM_GETCHECK, 0, 0) } == 1 {
                scene.or_else(|| cooling::saved_color()).or_else(|| colors.iter().copied().flatten().next())
            } else {
                None
            };
            crate::devices::put_file(cooling::LIGHTING_FILE, &format_color(cooler))?;
            cooling::refresh_color(None);
            Ok(match super::apply_saved_lighting(colors, counts) {
                Ok(_) => format!("Shared lighting saved. Brightness {brightness}%."),
                Err(report) => {
                    crate::settings::log("shared-lighting", &report);
                    "Shared lighting saved. Some devices could not apply it. See Logs.".into()
                }
            })
        })();
        set_text(self.feedback, &result.unwrap_or_else(|error| error.to_string()));
    }
}

fn control(parent: HWND, class: &str, text: &str, style: u32, rect: [i32; 4], id: usize) -> HWND {
    let [x, y, width, height] = rect;
    let style = if class == "STATIC" && style == 0 && (19..=28).contains(&height) {
        SS_CENTERIMAGE | SS_ENDELLIPSIS | SS_NOPREFIX
    } else if class == "BUTTON" && id != 0 && style & 0x0f != BS_AUTOCHECKBOX as u32 {
        (style & !0x0f) | BS_OWNERDRAW as u32
    } else if class == "COMBOBOX" {
        style | CBS_OWNERDRAWFIXED as u32 | CBS_HASSTRINGS as u32
    } else if class == "LISTBOX" {
        style | LBS_NOINTEGRALHEIGHT as u32
    } else {
        style
    };
    unsafe {
        let handle = CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(text).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            x,
            y,
            width,
            height,
            parent,
            id as _,
            GetModuleHandleW(null()),
            null(),
        );
        SendMessageW(handle, WM_SETFONT, appearance::font_for(class, id), 1);
        appearance::style(handle, class);
        fields::install(handle, class, style);
        handle
    }
}

fn text(control: HWND) -> String {
    unsafe {
        let mut buffer = vec![0; GetWindowTextLengthW(control) as usize + 1];
        let length = GetWindowTextW(control, buffer.as_mut_ptr(), buffer.len() as i32);
        String::from_utf16_lossy(&buffer[..length as usize])
    }
}

fn set_text(control: HWND, text: &str) {
    unsafe { SetWindowTextW(control, wide(text).as_ptr()) };
}

fn startup_enabled() -> bool {
    crate::settings::startup_enabled()
}

fn paint_shell(window: HWND, dc: HDC) {
    let mut client = Default::default();
    unsafe { GetClientRect(window, &mut client) };
    appearance::block(
        dc,
        [0, 0, client.right, client.bottom],
        appearance::BACKGROUND,
    );
    let sidebar = panels::sidebar_width(client.right);
    let logo_x = if sidebar < 150 { (sidebar - 35) / 2 } else { 22 };
    appearance::block(dc, [0, 0, sidebar - 1, client.bottom], appearance::SIDEBAR);
    appearance::block(dc, [sidebar - 1, 0, 1, client.bottom], appearance::OUTLINE);
    appearance::block(dc, [sidebar, 0, (client.right - sidebar).max(0), 2], appearance::rgb(99, 23, 32));
    appearance::rounded(
        dc,
        appearance::rect([logo_x, 26, 35, 35]),
        appearance::rgb(31, 13, 15),
        Some(appearance::rgb(72, 30, 35)),
        12,
    );
    unsafe {
        let mark = load_app_icon(GetModuleHandleW(null()), 32);
        DrawIconEx(dc, logo_x + 2, 28, mark, 32, 32, 0, null_mut(), DI_NORMAL);
    }
    appearance::block(dc, [16, 80, sidebar - 32, 1], appearance::OUTLINE);
    appearance::block(dc, [16, (client.bottom - 72).max(0), sidebar - 32, 1], appearance::OUTLINE);
}

fn paint_dashboard(dc: HDC) {
    let page = active_page();
    if page == background::SETTINGS_ID {
        appearance::card(dc, [247, 127, 713, 145]);
        appearance::block(dc, [269, 211, 668, 1], appearance::OUTLINE);
        appearance::card(dc, [247, 287, 713, 181]);
        return;
    }
    if page == game_profiles::PAGE {
        appearance::card(dc, [247, 157, 713, 360]);
        appearance::block(dc, [521, 174, 1, 282], appearance::OUTLINE);
        for field in [[265, 205, 249, 227], [530, 202, 399, 33], [530, 275, 120, 33], [665, 275, 264, 33]] {
            appearance::rounded(dc, appearance::rect(field), appearance::FIELD, Some(appearance::OUTLINE), 8);
        }
        return;
    }
    if page == COOLING {
        CONTROLS.with(|stored| {
            if let Ok(stored) = stored.try_borrow() {
                if let Some(controls) = stored.as_ref() { controls.cooling.paint(dc); }
            }
        });
        return;
    }
    if is_editor_page(page) {
        return;
    }
    if page == LIGHTING {
        appearance::card(dc, [618, 173, 342, 195]);
        for bounds in [[635, 243, 97, 33], [847, 243, 92, 33]] {
            appearance::rounded(dc, appearance::rect(bounds), appearance::FIELD, Some(appearance::OUTLINE), 7);
        }
    }
    appearance::block(dc, [247, 623, 713, 1], appearance::OUTLINE);
    for index in 0..TILE_ORIGINS.len() {
        if !tile_visible(page, index) { continue; }
        let tile = LightingTile::at(index);
        let [x, y, _, _] = tile.card;
        appearance::card(dc, tile.card);
        if index < 4 {
            appearance::device_icon(dc, x + 15, y + 17, index);
        }
        appearance::rounded(
            dc,
            appearance::rect(tile.color_frame()),
            appearance::FIELD,
            Some(appearance::OUTLINE),
            12,
        );
    }
}

fn relayout(window: HWND) {
    let mut client = Default::default();
    unsafe { GetClientRect(window, &mut client) };
    unsafe {
        let sidebar = panels::sidebar_width(client.right);
        let compact = sidebar < 150;
        let brand = GetDlgItem(window, appearance::LABEL_SIDEBAR as i32);
        let brand_visible = GetWindowLongW(brand, GWL_STYLE) as u32 & WS_VISIBLE != 0;
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW;
        if brand_visible == compact {
            let visibility = if compact { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW };
            SetWindowPos(brand, null_mut(), 0, 0, 0, 0, flags | SWP_NOMOVE | SWP_NOSIZE | visibility);
        }
        let nav_x = if compact { (sidebar - 48) / 2 } else { 17 };
        let nav_width = if compact { 48 } else { sidebar - 36 };
        for (index, id) in [LIGHTING, KEYBOARD, MOUSE, MACROS].into_iter().enumerate() {
            let nav = GetDlgItem(window, id as i32);
            SetWindowPos(nav, null_mut(), nav_x, 105 + 50 * index as i32, nav_width, 41, flags);
        }
        let settings = GetDlgItem(window, background::SETTINGS_ID as i32);
        let settings_x = if compact { (sidebar - 44) / 2 } else { 17 };
        SetWindowPos(settings, null_mut(), settings_x, client.bottom - 59, 44, 44, flags);
    }
    panels::layout(window, active_page());
    panels::scale::invalidate_children(window);
}

fn show_page(window: HWND, page: usize, base: super::Color) -> Result<()> {
    panels::show(window, page, base)?;
    ACTIVE_PAGE.set(page);
    CONTROLS.with(|stored| {
        if let Some(controls) = stored.borrow().as_ref() {
            controls.set_page(page);
            unsafe {
                for id in [SYSTEM_LIGHTING_TAB, COOLING, MOUSE_LIGHTING, MOUSEPAD] {
                    InvalidateRect(GetDlgItem(controls.dashboard, id as i32), null(), 1);
                }
                InvalidateRect(controls.dashboard, null(), 1);
            }
        }
    });
    unsafe {
        for id in [KEYBOARD, MOUSE, MACROS, LIGHTING, background::SETTINGS_ID] {
            InvalidateRect(GetDlgItem(window, id as i32), null(), 1);
        }
    }
    relayout(window);
    Ok(())
}

const HEADER_CONFIRMATIONS: &str = "argb-confirmed.txt";

fn load_header_confirmations() -> u8 {
    super::profile_path()
        .ok()
        .and_then(|path| std::fs::read_to_string(path.with_file_name(HEADER_CONFIRMATIONS)).ok())
        .and_then(|text| text.trim().parse::<u8>().ok())
        .unwrap_or_default()
        & 7
}

fn check_header(window: HWND, index: usize, count: u8, confirmed: u8) -> Result<Option<u8>> {
    let saved = load_profile()
        .ok()
        .and_then(|(profile, _)| profile[index + 4]);
    let label = wide(&format!("Check ARGB header {}", index + 1));
    let details = if saved.is_some() {
        "Send a test color to this header? The saved color will be reapplied afterward."
    } else {
        "Send a test color to this header? Without a saved color, the test color stays until you change it."
    };
    if unsafe {
        MessageBoxW(
            window,
            wide(details).as_ptr(),
            label.as_ptr(),
            MB_OKCANCEL | MB_ICONQUESTION,
        )
    } != IDOK
    {
        return Ok(None);
    }
    let api = HidApi::new()?;
    let aura = super::devices::device(&api, 0x0b05, 0x19af)?;
    if aura_topology(&aura).is_ok_and(|topology| index >= usize::from(topology.headers)) {
        return Err("This header is unavailable.".into());
    }
    let mut profile = [None; 7];
    let mut counts = [0; 3];
    counts[index] = if count == 0 { 120 } else { count };
    profile[index + 4] = Some(if saved == Some([0, 160, 255]) {
        [255, 80, 0]
    } else {
        [0, 160, 255]
    });
    super::apply_aura(&aura, profile, counts)?;
    let response = unsafe {
        MessageBoxW(
            window,
            wide("Did any lights connected to this header change color?").as_ptr(),
            label.as_ptr(),
            MB_YESNOCANCEL | MB_ICONQUESTION | MB_DEFBUTTON2,
        )
    };
    if let Some(color) = saved {
        profile[index + 4] = Some(color);
        super::apply_aura(&aura, profile, counts)?;
    }
    let value = match response {
        IDYES => confirmed | (1 << index),
        IDNO => confirmed & !(1 << index),
        _ => return Ok(None),
    };
    super::devices::put_file(HEADER_CONFIRMATIONS, &value.to_string())?;
    Ok(Some(value))
}

unsafe fn load_app_icon(
    instance: windows_sys::Win32::Foundation::HINSTANCE,
    size: i32,
) -> HICON {
    let frame = [16_i32, 20, 24, 32, 40, 48, 64, 128]
        .into_iter()
        .min_by_key(|&frame| ((frame - size).abs(), -frame))
        .expect("icon frames");
    unsafe { LoadImageW(instance, (200 + frame) as usize as *const u16, IMAGE_ICON, frame, frame, LR_SHARED) as HICON }
}

#[cfg(test)]
#[test]
fn resize_paint_smoke() {
    use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

    unsafe extern "system" fn test_window(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if matches!(
            message,
            WM_SIZE | WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE | WM_TIMER | WM_ERASEBKGND | WM_PAINT | WM_PRINTCLIENT
        ) {
            window_proc(window, message, w, l)
        } else {
            DefWindowProcW(window, message, w, l)
        }
    }

    unsafe {
        let module = GetModuleHandleW(null());
        let name = wide("RedlinePaintTest");
        let class = WNDCLASSW {
            hInstance: module,
            lpszClassName: name.as_ptr(),
            lpfnWndProc: Some(test_window),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&class), 0);
        let root = CreateWindowExW(
            WS_EX_COMPOSITED,
            name.as_ptr(),
            null(),
            WS_POPUP | WS_CLIPCHILDREN,
            0, 0, 704, 510, null_mut(), null_mut(), module, null(),
        );
        assert!(!root.is_null());
        let panel = panels::create_dashboard(root).unwrap();
        panels::scale::capture_children(panel);
        panels::show(root, LIGHTING, [255, 0, 0]).unwrap();
        relayout(root);

        let screen = GetDC(root);
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 240, 16);
        let previous = SelectObject(dc, bitmap);
        let repaint = |window, x, y, expected| {
            PatBlt(dc, 0, 0, 240, 16, WHITENESS);
            assert_eq!(SendMessageW(window, WM_ERASEBKGND, dc as usize, 0), 1);
            assert_eq!(GetPixel(dc, x, y), 0x00ff_ffff);
            SendMessageW(window, WM_PRINTCLIENT, dc as usize, PRF_CLIENT as isize);
            assert_eq!(GetPixel(dc, x, y), expected);
        };
        SendMessageW(root, WM_ENTERSIZEMOVE, 0, 0);
        for (width, height) in [(704, 510), (1204, 772), (1396, 850), (704, 800)] {
            SetWindowPos(root, null_mut(), 0, 0, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
            SendMessageW(root, WM_TIMER, RESIZE_TIMER, 0);
            let mut visible = RECT::default();
            GetClientRect(panel, &mut visible);
            assert!(visible.right > 300 && visible.bottom > 200);
            repaint(root, 3, 3, appearance::SIDEBAR);
            repaint(panel, 220, 3, appearance::BACKGROUND);
        }
        SetWindowPos(root, null_mut(), 0, 0, 1170, 807, SWP_NOZORDER | SWP_NOACTIVATE);
        SendMessageW(root, WM_EXITSIZEMOVE, 0, 0);
        assert!(!LIVE_RESIZE.get() && !RESIZE_PENDING.get());
        repaint(root, 3, 3, appearance::SIDEBAR);
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(root, screen);
        DestroyWindow(root);
        appearance::release_editor_resources();
    }
}
