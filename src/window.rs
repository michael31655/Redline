use super::{
    format_color, hardware, load_profile, modules, parse_color, save_profile,
    startup, Profile, Result,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    io,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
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
    UI::{Input::KeyboardAndMouse::{IsWindowEnabled, ReleaseCapture, SetCapture}, WindowsAndMessaging::*},
};

mod background;
mod battery_art;
mod work;
mod color_picker;
mod commander_bridge;
mod ram_bridge;
#[cfg(test)]
pub(crate) use ram_bridge::check_ram_only;
#[cfg(test)]
pub(crate) use panels::check_cooling_resize;
mod cooling;
mod dpi_toast;
mod fields;
mod game_profiles;
mod headset;
pub(crate) mod led_pages;
mod lighting_stage;
mod lighting_layout;
use lighting_layout::{LightingLayout, Scope};
pub(crate) mod appearance;
pub(crate) use headset::{
    apply_private_audio, attach_installed_audio, prepare_installed_audio, check_headset_audio, check_headset_eq, check_receiver, detach_installed_audio, detach_private_audio,
    export_audio_component, install_headset_boost, install_headset_eq,
};
pub(crate) use led_pages::check_ram_driver;
pub(crate) use cooling::check_firmware as check_cooling_firmware;
mod panels;
mod profile_backup;
pub(crate) use profile_backup::{ensure_presets, recover_profiles, transfer, RecoveryBusy};

#[cfg(test)]
#[test]
fn large_app_icon_load_does_not_change_small_frames() {
    use windows_sys::Win32::Graphics::Gdi::{DeleteObject, GetObjectW, BITMAP};
    unsafe {
        let module = GetModuleHandleW(null());
        for &size in ICON_SIZES.iter().rev() {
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
pub(super) const MOUSE_LIGHTING: usize = 175;
const SCAN_DONE: u32 = WM_APP + 10;

static SCAN_BUSY: AtomicBool = AtomicBool::new(false);
static SCAN_RESULT: Mutex<Option<ScanOutcome>> = Mutex::new(None);

struct ScanOutcome {
    initial_dpi: Option<u16>,
    statuses: [Option<String>; 4],
    board: Option<[hardware::aura::Status; 4]>,
    owners: String,
}
impl ScanOutcome {
    fn status(&self, slot: usize) -> Option<&str> {
        match slot {
            0 => self.board.map(|states| states[0].label()).or(self.statuses[0].as_deref()),
            4..=6 => Some(self.board.map_or("Unavailable", |states| states[slot - 3].label())),
            _ => self.statuses.get(slot)?.as_deref(),
        }
    }
}

const SYSTEM_LIGHTING_TAB: usize = 176;
const HEX_CONTROL: usize = 150;
const PICK_COLOR: usize = 180;
const STATIC_OWNER_DRAW: u32 = 0x0d;
const APPLY: usize = 101;
const RESIZE_TIMER: usize = 945;
pub(crate) const SAVE_APPLY: usize = 1450;
const SAVE_APPLY_LABEL: &str = "Save and apply";
const SAVED_LABEL: &str = "Saved!";
const SAVE_FEEDBACK_TIMER: usize = 951;
const SAVE_FEEDBACK_MS: u32 = 2_000;

thread_local! {
    static SAVE_REVISION: Cell<u64> = const { Cell::new(0) };
    static SAVED_UNTIL: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn save_revision() -> u64 {
    SAVE_REVISION.get()
}

fn save_label(page: usize) -> &'static str {
    if page == led_pages::RAM && !crate::admin::active() { "Save preset" } else { SAVE_APPLY_LABEL }
}

#[test]
fn only_ram_saves_without_applying_lighting() {
    assert_eq!(save_label(led_pages::RAM), "Save preset");
    for page in [LIGHTING, led_pages::PUMP, COOLING, KEYBOARD, MOUSE_LIGHTING] {
        assert_eq!(save_label(page), SAVE_APPLY_LABEL);
    }
}

#[test]
fn each_editable_page_has_a_scoped_save_action() {
    for (page, command) in [
        (KEYBOARD, panels::SAVE_KEY_SETTINGS),
        (MACROS, panels::macros::SAVE),
        (COOLING, cooling::SAVE),
        (led_pages::PUMP, led_pages::SAVE),
        (led_pages::RAM, led_pages::SAVE),
        (LIGHTING, APPLY),
        (MOUSE_LIGHTING, APPLY),
        (MOUSEPAD, APPLY),
    ] {
        assert_eq!(save_apply_command(page), Some(command));
    }
    let mut headset_commands = std::collections::BTreeSet::new();
    for page in [headset::DEVICE, headset::LIGHTING, headset::AUDIO, headset::EQ] {
        let command = save_apply_command(page).unwrap();
        assert!(headset::owns_command(command));
        assert!(headset_commands.insert(command));
    }
    assert!(save_apply_command(MOUSE).is_some());
    for page in [background::SETTINGS_ID, game_profiles::PAGE] {
        assert!(save_apply_command(page).is_none());
    }
}

fn clear_saved(window: HWND) {
    SAVE_REVISION.set(save_revision().wrapping_add(1));
    SAVED_UNTIL.set(None);
    unsafe { KillTimer(window, SAVE_FEEDBACK_TIMER) };
    let button = unsafe { GetDlgItem(window, SAVE_APPLY as i32) };
    if !button.is_null() && text(button) != save_label(active_page()) {
        set_text(button, save_label(active_page()));
        unsafe { InvalidateRect(button, null(), 0) };
    }
}

fn edited(window: HWND) {
    if SAVED_UNTIL.get().is_some() {
        clear_saved(window);
    } else {
        SAVE_REVISION.set(save_revision().wrapping_add(1));
    }
}

fn confirm_saved(window: HWND, page: usize) {
    if active_page() != page {
        return;
    }
    let button = unsafe { GetDlgItem(window, SAVE_APPLY as i32) };
    let deadline = Instant::now() + Duration::from_millis(u64::from(SAVE_FEEDBACK_MS));
    if !button.is_null()
        && unsafe { GetWindowLongW(button, GWL_STYLE) as u32 & WS_VISIBLE != 0 }
        && unsafe { SetTimer(window, SAVE_FEEDBACK_TIMER, SAVE_FEEDBACK_MS, None) } != 0
    {
        SAVED_UNTIL.set(Some(deadline));
        set_text(button, SAVED_LABEL);
        unsafe { InvalidateRect(button, null(), 0) };
    }
}

fn save_apply_command(page: usize) -> Option<usize> {
    Some(match page {
        COOLING => cooling::SAVE,
        led_pages::RAM | led_pages::PUMP => led_pages::SAVE,
        page if headset::is_page(page) => headset::save_command(page)?,
        KEYBOARD => panels::SAVE_KEY_SETTINGS,
        MACROS => panels::macros::SAVE,
        MOUSE => panels::naga::save_command()?,
        LIGHTING | MOUSE_LIGHTING | MOUSEPAD => APPLY,
        _ => return None,
    })
}

struct Controls {
    lighting: LightingLayout,
    colors: [HWND; 7],
    availability: [HWND; 7],
    startup: HWND,
    close_to_tray: HWND,
    settings_feedback: HWND,
    review: background::ProfileReview,
    summary: HWND,
    feedback: HWND,
    counts: Cell<[u8; 3]>,
    opened_colors: Cell<Option<Profile>>,
    stage: lighting_stage::Stage,
    displayed_page: Cell<Option<usize>>,
    last_scan: RefCell<Option<(Instant, ScanOutcome)>>,
    groups: Vec<(HWND, Group)>,
    title: HWND,
    caption: HWND,
    cooling: cooling::Controls,
    commander: OnceCell<Option<commander_bridge::Bridge>>,
    ram: OnceCell<Option<ram_bridge::Bridge>>,
    headset: headset::Controls,
    leds: led_pages::Controls,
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
    MouseLighting,
    Tile(usize),
}

impl Group {
    fn visible(self, page: usize) -> bool {
        match self {
            Self::RootTitle => !is_editor_page(page),
            Self::Lighting => matches!(page, LIGHTING | MOUSE_LIGHTING | MOUSEPAD),
            Self::Settings => page == background::SETTINGS_ID,
            Self::GameProfiles => page == game_profiles::PAGE,
            Self::System => matches!(page, LIGHTING | COOLING | led_pages::RAM | led_pages::PUMP),
            Self::SystemLighting => page == LIGHTING,
            Self::MouseLighting => matches!(page, MOUSE_LIGHTING | MOUSEPAD),
            Self::Tile(index) => tile_visible(page, index),
        }
    }
}

fn tile_visible(page: usize, index: usize) -> bool {
    matches!((page, index), (LIGHTING, 0 | 4..=6) | (MOUSE_LIGHTING, 2) | (MOUSEPAD, 3))
}

fn merge_lighting_page(
    saved: Result<(Profile, [u8; 3])>, opened: Option<Profile>, scope: Scope, draft: Profile,
) -> Result<(Profile, [u8; 3])> {
    if !scope.contains(&true) { return Err("No lighting zones are available on this page.".into()); }
    let opened = opened.ok_or("Lighting was unreadable when the editor opened. Reload it before saving.")?;
    let (mut profile, counts) = match saved {
        Ok(pair) => pair,
        Err(error) if opened == [None; 7] && error.downcast_ref::<io::Error>()
            .is_some_and(|error| error.kind() == io::ErrorKind::NotFound) =>
            ([None; 7], crate::settings::DEFAULT_HEADER_COUNTS),
        Err(error) => return Err(format!("Could not read the existing lighting profile. It was kept. {error}").into()),
    };
    for (index, color) in profile.iter_mut().enumerate() {
        if scope[index] {
            if *color != opened[index] && *color != draft[index] {
                return Err("These lighting settings changed outside the editor. Reopen it before saving.".into());
            }
            *color = draft[index];
        }
    }
    Ok((profile, counts))
}

#[cfg(test)]
#[test]
fn lighting_page_save_preserves_existing_profile_on_read_errors() {
    let scope = LightingLayout::fixture(None).scope(MOUSEPAD);
    let mut draft = [None; 7];
    draft[3] = Some([20, 30, 40]);
    let missing = io::Error::from(io::ErrorKind::NotFound);
    let first = merge_lighting_page(Err(missing.into()), Some([None; 7]), scope, draft).unwrap();
    assert_eq!(first, (draft, crate::settings::DEFAULT_HEADER_COUNTS));

    let mut existing = [Some([1, 2, 3]); 7];
    let mut opened = existing;
    opened[0] = None;
    let updated = merge_lighting_page(Ok((existing, [12, 34, 56])), Some(opened), scope, draft).unwrap();
    existing[3] = draft[3];
    assert_eq!(updated, (existing, [12, 34, 56]));
    assert_eq!(merge_lighting_page(Ok(updated), Some(opened), scope, draft).unwrap(), updated);

    let invalid = super::decode_lighting("#FF0000\nbad color");
    assert!(merge_lighting_page(invalid, Some(opened), scope, draft).is_err());
    let denied = io::Error::from(io::ErrorKind::PermissionDenied);
    assert!(merge_lighting_page(Err(denied.into()), Some(opened), scope, draft).is_err());
}

#[test]
fn board_draft_only_merges_advertised_slots() {
    let layout = LightingLayout::fixture(Some(hardware::aura::fixture(&[6, 0])));
    let scope = layout.scope(LIGHTING);
    let saved = std::array::from_fn(|slot| Some([slot as u8; 3]));
    let counts = [4, 8, 16];
    let mut opened = saved;
    opened[4] = None;
    let draft = [Some([77; 3]); 7];
    let mut expected = saved;
    expected[0] = draft[0];
    expected[6] = draft[6];
    let merge = |scope, prior| merge_lighting_page(Ok((saved, counts)), Some(prior), scope, draft);
    assert_eq!(merge(scope, opened).unwrap(), (expected, counts));
    assert!(merge(LightingLayout::fixture(None).scope(LIGHTING), opened).is_err());
    opened[6] = None;
    assert!(merge(scope, opened).is_err());
}

#[test]
fn board_status_follows_profile_slots_independently_of_controller_presence() {
    use hardware::aura::Status::*;
    let mut scan = ScanOutcome {
        initial_dpi: None,
        statuses: [Some("Ready".into()), None, Some("Mouse".into()), None],
        board: Some([Unavailable, Unknown, Unavailable, Connected]),
        owners: String::new(),
    };
    assert_eq!(scan.status(0), Some("Unavailable"));
    assert_eq!(scan.status(2), Some("Mouse"));
    assert_eq!(scan.status(4), Some("Unknown"));
    assert_eq!(scan.status(5), Some("Unavailable"));
    assert_eq!(scan.status(6), Some("Connected"));
    scan.board = None;
    scan.statuses[0] = Some("Disconnected".into());
    assert_eq!(scan.status(0), Some("Disconnected"));
    assert_eq!(scan.status(6), Some("Unavailable"));
}

#[test]
fn stale_lighting_drafts_cannot_replace_repaired_deleted_or_changed_files() {
    let scope = LightingLayout::fixture(None).scope(MOUSEPAD);
    let opened = Some([Some([10; 3]); 7]);
    let changed = ([Some([20; 3]); 7], [12, 34, 56]);
    let draft = [Some([30; 3]); 7];
    let missing = io::Error::from(io::ErrorKind::NotFound);
    assert!(merge_lighting_page(Err(missing.into()), opened, scope, draft).is_err());
    assert!(merge_lighting_page(Ok(changed), opened, scope, draft).is_err());
    assert!(merge_lighting_page(Ok(changed), None, scope, draft).is_err());
}

fn is_editor_page(page: usize) -> bool {
    matches!(page, KEYBOARD | MOUSE | MACROS)
}

fn selected_navigation() -> usize {
    match active_page() {
        game_profiles::PAGE => background::SETTINGS_ID,
        COOLING | led_pages::RAM | led_pages::PUMP => LIGHTING,
        MOUSE_LIGHTING | MOUSEPAD => MOUSE,
        headset::AUDIO | headset::LIGHTING | headset::EQ => headset::DEVICE,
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

fn system_pages() -> [(usize, hardware::Device); 4] {
    modules::SYSTEM_PAGES
}

fn initial_page(enabled: impl Fn(hardware::Device) -> bool) -> usize {
    system_pages().into_iter().find_map(|(page, device)| enabled(device).then_some(page))
        .unwrap_or(background::SETTINGS_ID)
}

#[test]
fn initial_page_honors_every_module_selection_on_open_and_reopen() {
    for mask in 0u16..=255 {
        let enabled = |device: hardware::Device| mask & (1 << device as u8) != 0;
        let expected = if enabled(hardware::Device::Aura) { LIGHTING }
            else if enabled(hardware::Device::Pump) { led_pages::PUMP }
            else if enabled(hardware::Device::Ram) { led_pages::RAM }
            else if enabled(hardware::Device::Cooling) { COOLING }
            else { background::SETTINGS_ID };
        assert_eq!(initial_page(enabled), expected);
    }
}

fn mouse_landing(available: bool, pad_installed: bool) -> usize {
    match (available, pad_installed) {
        (true, _) => MOUSE,
        (false, true) => MOUSEPAD,
        (false, false) => MOUSE_LIGHTING,
    }
}

#[test]
fn unavailable_mouse_does_not_block_mousepad() {
    assert_eq!(mouse_landing(true, true), MOUSE);
    assert_eq!(mouse_landing(false, true), MOUSEPAD);
    assert_eq!(mouse_landing(false, false), MOUSE_LIGHTING);
    assert!(!LightingLayout::default().scope(MOUSE_LIGHTING).contains(&true));
}

fn page_installed(page: usize) -> bool {
    use hardware::Device;
    if let Some((_, device)) = system_pages().into_iter().find(|&(candidate, _)| candidate == page) {
        return device.enabled();
    }
    match page {
        KEYBOARD => Device::Keyboard.enabled(),
        MOUSE | MOUSE_LIGHTING => Device::Mouse.enabled(),
        MOUSEPAD => Device::Firefly.enabled(),
        page if headset::is_page(page) => Device::Headset.enabled(),
        _ => true,
    }
}

fn navigation() -> impl Iterator<Item = (&'static str, usize)> {
    modules::NAV
        .into_iter()
        .filter(|&(_, _, gate)| gate.visible())
        .map(|(label, page, _)| (label, page))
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
    ACTIVE_PAGE.set(initial_page(hardware::Device::enabled));
    unsafe {
        use windows_sys::Win32::UI::HiDpi::{
            SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED,
        };
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE_GDISCALED);
        let instance = GetModuleHandleW(null());
        let app_icon = load_app_icon(instance, system_icon_size(SM_CXICON));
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
        if !STARTUP_RETRY.get() {
            let _ = crate::settings::startup_sync();
        }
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
                        || fields::activate_button(if picker.is_null() { window } else { picker }, &message)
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
        let Ok(controls) = Controls::new(window) else { return };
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
                    if controls.commander().is_some() { controls.cooling.tick(); }
                }
            });
            0
        }
        WM_TIMER if w == led_pages::TIMER => {
            CONTROLS.with_borrow(|stored| {
                if let Some(controls) = stored.as_ref() {
                    controls.leds.tick();
                }
            });
            0
        }
        WM_TIMER if CONTROLS.with_borrow(|stored| stored.as_ref().is_some_and(|controls| controls.commander().is_some_and(|bridge| bridge.timer_id() == w))) => {
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow().as_ref() {
                    if let Some(bridge) = controls.commander() {
                        if active_page() == COOLING && controls.cooling.apply_scan() {
                            bridge.show(true, &controls.cooling);
                        } else if active_page() == COOLING {
                            bridge.timer(&controls.cooling);
                        }
                    }
                }
            });
            0
        }
        WM_LBUTTONDOWN | led_pages::POINTER_DOWN | ram_bridge::POINTER_DOWN
            if led_pages::is_page(active_page()) =>
        {
            let page = active_page();
            let started = if page == led_pages::RAM {
                CONTROLS.with_borrow(|stored| {
                    stored.as_ref().is_some_and(|view| {
                        view.ram().is_some_and(|bridge| bridge.pointer_down(w, l))
                    })
                })
            } else {
                CONTROLS.with_borrow(|stored| {
                    stored.as_ref().is_some_and(|view| view.leds.begin_drag(page, w, l))
                })
            };
            if started {
                unsafe { SetCapture(window) };
            }
            0
        }
        WM_MOUSEMOVE | WM_LBUTTONUP if led_pages::is_page(active_page()) => {
            let finished = message == WM_LBUTTONUP;
            let handled = if active_page() == led_pages::RAM {
                CONTROLS.with_borrow(|stored| {
                    stored.as_ref().is_some_and(|view| {
                        view.ram().is_some_and(|bridge| bridge.pointer_move(l, finished))
                    })
                })
            } else {
                CONTROLS.with_borrow(|stored| {
                    stored.as_ref().is_some_and(|view| view.leds.update_drag(active_page(), l, finished))
                })
            };
            if finished && handled {
                unsafe { ReleaseCapture() };
            }
            0
        }
        WM_CAPTURECHANGED => {
            CONTROLS.with(|stored| {
                if let Ok(view) = stored.try_borrow() {
                    if let Some(view) = view.as_ref() {
                        if active_page() == led_pages::RAM {
                            if let Some(bridge) = view.ram() {
                                bridge.cancel_drag();
                            }
                        } else {
                            view.leds.cancel_drag();
                        }
                    }
                }
            });
            0
        }
        WM_COMMAND if active_page() == COOLING
            && (0x1029..=0x1030).contains(&(w & 0xffff))
            && matches!((w >> 16) as u32, EN_CHANGE | EN_SETFOCUS | EN_KILLFOCUS) =>
        {
            if w >> 16 == EN_CHANGE as usize {
                edited(unsafe { GetAncestor(window, GA_ROOT) });
            }
            unsafe { InvalidateRect(window, null(), 0) };
            0
        }
        WM_COMMAND | WM_HSCROLL | WM_VSCROLL | WM_DRAWITEM | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN | WM_CTLCOLORLISTBOX => {
            unsafe { SendMessageW(GetAncestor(window, GA_ROOT), message, w, l) }
        }
        WM_ERASEBKGND => 1,
        WM_PAINT | WM_PRINTCLIENT => appearance::paint_client(window, message, w, |dc| {
            let draw = |dc| {
                let mut bounds = Default::default();
                unsafe { GetClientRect(window, &mut bounds) };
                appearance::block(dc, [0, 0, bounds.right, bounds.bottom], appearance::BACKGROUND);
                appearance::header_line(dc, panels::SIDEBAR_WIDTH, bounds.right - panels::SIDEBAR_WIDTH);
                panels::scale::paint(window, dc, panels::SIDEBAR_WIDTH, || paint_dashboard(dc));
                if led_pages::is_page(active_page()) {
                    CONTROLS.with_borrow(|stored| {
                        if let Some(view) = stored.as_ref() {
                            if active_page() == led_pages::RAM {
                                if let Some(bridge) = view.ram() {
                                    bridge.paint_marquee(dc as u64);
                                }
                            } else {
                                view.leds.paint_drag(dc);
                            }
                        }
                    });
                }
            };
            if matches!(active_page(), COOLING | MOUSE_LIGHTING | MOUSEPAD) || led_pages::is_page(active_page()) {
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
    let w = if message == WM_COMMAND && w & 0xffff == SAVE_APPLY && w >> 16 == BN_CLICKED as usize {
        let page = active_page();
        if !footer_available(page) { return 0; }
        if page == MOUSE && panels::naga::dpi_saving() && panels::naga::active_tab() == panels::naga::DPI_TAB {
            return 0;
        }
        let Some(command) = save_apply_command(page) else { return 0 };
        clear_saved(window);
        if is_editor_page(page) {
            if panels::save_editor(page, command) {
                confirm_saved(window, page);
            }
            return 0;
        }
        command
    } else {
        w
    };
    if headset::is_page(active_page()) && headset::edit_notification(message, w, l) {
        edited(window);
    }
    match message {
        WM_GETICON if (48..=960).contains(&l) && matches!(w as u32, ICON_BIG | ICON_SMALL | ICON_SMALL2) => unsafe {
            let metric = if w == ICON_BIG as usize { SM_CXICON } else { SM_CXSMICON };
            let size = windows_sys::Win32::UI::HiDpi::GetSystemMetricsForDpi(metric, l as u32);
            load_app_icon(GetModuleHandleW(null()), size) as isize
        },
        WM_CREATE => {
            if !HIDDEN_START.get() {
                ensure_controls(window);
            }
            game_profiles::reload();
            panels::install_saved_macros(window);
            if page_installed(MOUSE) {
                panels::naga::initialize(window);
            }
            background::watch_devices(window);
            ram_bridge::restore(window);
            cooling::request_startup(window);
            if page_installed(headset::DEVICE) {
                headset::initialize(window);
            }
            if STARTUP_RETRY.get() {
                background::schedule_refresh(window);
            } else if page_installed(MOUSE) {
                dpi_toast::start_monitor(window);
            }
            0
        }
        WM_COMMAND if w >> 16 == BN_CLICKED as usize && matches!(w & 0xffff, KEYBOARD | MOUSE | MACROS | LIGHTING | MOUSEPAD | COOLING | MOUSE_LIGHTING
            | SYSTEM_LIGHTING_TAB | panels::naga::DPI_TAB | panels::naga::BUTTONS_TAB | background::SETTINGS_ID | game_profiles::PAGE | game_profiles::BACK
            | headset::DEVICE | headset::DEVICE_TAB | headset::AUDIO | headset::LIGHTING | headset::EQ | led_pages::RAM | led_pages::PUMP) => {
            let page = match w & 0xffff {
                LIGHTING => initial_page(hardware::Device::enabled),
                MOUSE => CONTROLS.with_borrow(|view| view.as_ref().map_or(MOUSE, |controls| {
                    mouse_landing(controls.lighting.mouse.is_some(), page_installed(MOUSEPAD))
                })),
                SYSTEM_LIGHTING_TAB => LIGHTING,
                game_profiles::BACK => background::SETTINGS_ID,
                headset::DEVICE_TAB => headset::DEVICE,
                panels::naga::DPI_TAB | panels::naga::BUTTONS_TAB => MOUSE,
                page => page,
            };
            if page == active_page() || !page_installed(page) {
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
        WM_COMMAND if active_page() == COOLING && w >> 16 == BN_CLICKED as usize && CONTROLS.with_borrow(|stored| stored.as_ref().is_some_and(|controls| controls.commander().is_some_and(|bridge| {
            let id = w & 0xffff;
            id == cooling::SAVE || bridge.owns_command(id as u16)
        }))) => {
            let id = (w & 0xffff) as u16;
            if (0x1020..=0x1027).contains(&id) { edited(window); }
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow().as_ref() {
                    if let Some(bridge) = controls.commander() {
                        if id as usize == cooling::SAVE {
                            match bridge.save_and_apply(&controls.cooling) {
                                Ok(()) => confirm_saved(window, COOLING),
                                Err(error) => bridge.set_status(&error.to_string()),
                            }
                        } else if id == bridge.run_control_id() {
                            match controls.cooling.stop_module_plan() {
                                Ok(message) => bridge.set_status(message),
                                Err(error) => bridge.set_status(&error.to_string()),
                            }
                            bridge.timer(&controls.cooling);
                        } else if let Err(error) = bridge.command(id) {
                            crate::settings::log("commander", &error.to_string());
                        }
                    }
                }
            });
            0
        }
        WM_COMMAND if active_page() == led_pages::RAM && w >> 16 == BN_CLICKED as usize
            && CONTROLS.with_borrow(|stored| stored.as_ref().is_some_and(|controls| {
                let id = w & 0xffff;
                id == led_pages::SAVE || controls.ram().is_some_and(|bridge| bridge.owns_command(id as u16))
            })) =>
        {
            let id = (w & 0xffff) as u16;
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow().as_ref() {
                    if let Some(bridge) = controls.ram() {
                        if id as usize == led_pages::SAVE {
                            bridge.save(window);
                        } else if let Err(error) = bridge.command(window, id) {
                            crate::settings::log("ram", &error.to_string());
                        }
                    }
                }
            });
            0
        }
        WM_COMMAND if active_page() == led_pages::PUMP && w >> 16 == BN_CLICKED as usize && led_pages::handles(w & 0xffff) => {
            CONTROLS.with_borrow(|stored| {
                if let Some(controls) = stored.as_ref() { controls.leds.command(window, active_page(), w & 0xffff); }
            });
            0
        }
        WM_COMMAND if active_page() == game_profiles::PAGE
            && w & 0xffff == game_profiles::PROGRAM && w >> 16 == CBN_DROPDOWN as usize => {
            game_profiles::refresh_programs(unsafe { GetParent(l as HWND) });
            0
        }
        WM_COMMAND if active_page() == game_profiles::PAGE
            && (matches!(w, game_profiles::SAVE | game_profiles::REMOVE | game_profiles::NEW)
            || (w & 0xffff == game_profiles::LIST && w >> 16 == LBN_SELCHANGE as usize)) => {
            game_profiles::handle(unsafe { GetParent(l as HWND) }, w & 0xffff);
            0
        }
        background::REOPEN => {
            background::show(window);
            0
        }
        SCAN_DONE => {
            SCAN_BUSY.store(false, Ordering::Release);
            let outcome = SCAN_RESULT.lock().ok().and_then(|mut slot| slot.take());
            if let Some(outcome) = outcome {
                CONTROLS.with(|stored| {
                    if let Some(controls) = stored.borrow().as_ref() {
                        controls.apply_scan(outcome);
                    }
                });
            }
            0
        }
        cooling::STARTUP_READY => {
            cooling::complete_startup(window);
            0
        }
        message if background::taskbar_created(message) => {
            background::recover_icon(window, true);
            if page_installed(headset::DEVICE) {
                headset::restore_gauge(window);
            }
            0
        }
        WM_TIMER if w == background::RECOVER_TIMER => {
            background::recover_icon(window, false);
            0
        }
        background::TRAY_CALLBACK => {
            background::handle_icon(window, l as u32);
            0
        }
        headset::TRAY => {
            if headset::tray_activated(l) {
                background::show(window);
                let _ = show_page(window, headset::DEVICE, [225, 36, 49]);
            }
            0
        }
        headset::mic_light::UPDATE => {
            CONTROLS.with_borrow(|stored| headset::mic_update(window, stored.as_ref().map(|view| &view.headset)));
            0
        }
        headset::READY => {
            CONTROLS.with(|stored| headset::complete(window, stored.borrow().as_ref().map(|view| &view.headset)));
            0
        }
        WM_TIMER if w == headset::TIMER => {
            CONTROLS.with_borrow(|stored| {
                headset::complete(window, stored.as_ref().map(|view| &view.headset));
                headset::mic_tick(window, stored.as_ref().map(|view| &view.headset));
            });
            headset::poll(window);
            0
        }
        WM_HSCROLL | WM_VSCROLL if l != 0 && headset::is_page(active_page()) => {
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow().as_ref() { controls.headset.slide(l as HWND); }
            });
            0
        }
        WM_COMMAND if active_page() == headset::EQ && w & 0xffff == headset::EQ_PREAMP
            && w >> 16 == EN_CHANGE as usize => {
            CONTROLS.with(|stored| {
                if let Ok(value) = stored.try_borrow() {
                    if let Some(controls) = value.as_ref() { controls.headset.update_eq_selection(); }
                }
            });
            0
        }
        WM_COMMAND if active_page() == headset::EQ && w & 0xffff == headset::EQ_IMPORT
            && w >> 16 == BN_CLICKED as usize => {
            let profile = headset::eq::import_config(window);
            CONTROLS.with_borrow(|stored| {
                if let Some(view) = stored.as_ref() { view.headset.eq_imported(profile); }
            });
            0
        }
        WM_COMMAND if active_page() == headset::EQ && w & 0xffff == headset::EQ_AUTOEQ
            && w >> 16 == CBN_SELCHANGE as usize => {
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow().as_ref() {
                    controls.headset.autoeq_selected(l as HWND);
                }
            });
            0
        }
        WM_COMMAND if headset::is_page(active_page()) && w >> 16 == BN_CLICKED as usize
            && headset::owns_command(w & 0xffff) => {
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow().as_ref() {
                    controls.headset.command(window, w & 0xffff);
                }
            });
            0
        }
        WM_CLOSE if background::enabled() => {
            if background::hide(window) {
                release_controls(window);
                unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
            } else {
                report_job_error(window, "Windows could not add the Redline tray icon. Redline is still running. Try closing again, or turn off Close to Tray to exit.");
            }
            0
        }
        WM_POWERBROADCAST if w == PBT_APMSUSPEND as usize => {
            dpi_toast::stop_monitor();
            dpi_toast::dismiss();
            stop_hardware_sessions();
            1
        }
        WM_POWERBROADCAST if w == 0x12 => {
            if page_installed(headset::DEVICE) { headset::resume(window); }
            cooling::request_startup(window);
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
            headset::refresh_if_active(window);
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
            headset::refresh_if_active(window);
            CONTROLS.with(|stored| {
                if let Some(controls) = stored.borrow_mut().as_mut() { controls.refresh(); }
            });
            0
        }
        WM_COMMAND if active_page() == background::SETTINGS_ID && w >> 16 == BN_CLICKED as usize
            && matches!(w & 0xffff, background::CLOSE_TO_TRAY | background::LAUNCH_AT_STARTUP | background::RAM_STARTUP | background::SAVE_PROFILE | background::LOAD_PROFILE | background::IMPORT_PRESET | background::EXPORT_REPORT | background::APPLY_REVIEW | background::CANCEL_REVIEW) => {
            if let Some(message) = background::settings_command(window, w & 0xffff) {
                CONTROLS.with(|stored| {
                    if let Some(controls) = stored.borrow().as_ref() {
                        set_text(controls.settings_feedback, &message);
                        unsafe {
                            SendMessageW(controls.startup, BM_SETCHECK, usize::from(startup_enabled()), 0);
                            SendMessageW(controls.close_to_tray, BM_SETCHECK, usize::from(background::enabled()), 0);
                        }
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
        WM_ACTIVATEAPP if w != 0 => {
            panels::macros::retry_shortcuts(window);
            unsafe { DefWindowProcW(window, message, w, l) }
        }
        WM_HOTKEY => {
            if w == panels::STOP_SHORTCUT {
                panels::finish_recording();
                panels::stop_playback(window);
            } else if !background::paused() && !panels::naga::is_reserved_hotkey(w) {
                panels::queue_macro(window, w, l);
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
        WM_TIMER if w == ram_bridge::TIMER => {
            ram_bridge::poll(window, false);
            0
        }
        WM_TIMER if w == work::TIMER => {
            work::poll(window, false);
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
            if active_page() == COOLING && CONTROLS.with(|stored| {
                stored.try_borrow().ok().is_some_and(|stored|
                    stored.as_ref().and_then(|controls| controls.commander())
                        .is_some_and(|bridge| bridge.paint_item(item)))
            }) {
                return 1;
            }
            if active_page() == led_pages::RAM
                && CONTROLS.with_borrow(|stored| {
                    stored.as_ref().is_some_and(|controls| {
                        controls.ram().is_some_and(|bridge| bridge.paint_item(item))
                    })
                })
            {
            } else if led_pages::is_page(active_page()) && led_pages::draws(item.CtlID as usize) {
                CONTROLS.with_borrow(|stored| {
                    if let Some(controls) = stored.as_ref() { controls.leds.draw(active_page(), item); }
                });
            } else if item.CtlID as usize == appearance::LABEL_STATUS {
                appearance::status(item);
            } else if matches!(item.CtlID as usize, headset::LOGO | headset::LIGHTING_LOGO) {
                let field = unsafe { GetDlgItem(GetParent(item.hwndItem), headset::LOGO_FIELD as i32) };
                appearance::color_button(item, parse_color(&text(field)).ok());
            } else if (PICK_COLOR..PICK_COLOR + 7).contains(&(item.CtlID as usize)) {
                let index = item.CtlID as usize - PICK_COLOR;
                let field = unsafe { GetDlgItem(GetParent(item.hwndItem), (HEX_CONTROL + index) as i32) };
                let color = parse_color(&text(field)).ok();
                appearance::color_button(item, color);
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
                if matches!(row, 2 | 3) && tile_visible(active_page(), row) {
                    let parent = unsafe { GetParent(swatch) };
                    if !parent.is_null() {
                        unsafe { InvalidateRect(parent, null(), 0) };
                    }
                }
            }
            0
        }
        WM_COMMAND if w >> 16 == BN_CLICKED as usize
            && (PICK_COLOR..PICK_COLOR + 7).contains(&(w & 0xffff))
            && tile_visible(active_page(), (w & 0xffff) - PICK_COLOR) => {
            let index = (w & 0xffff) - PICK_COLOR;
            let swatch = l as HWND;
            if swatch.is_null() || unsafe { IsWindowEnabled(swatch) } == 0 {
                return 0;
            }
            let field = unsafe { GetDlgItem(GetParent(swatch), (HEX_CONTROL + index) as i32) };
            let target = CONTROLS.with_borrow(|stored| {
                let view = stored.as_ref()?;
                let (_, name) = view.lighting.labels(index)?;
                (view.colors[index] == field && !field.is_null()).then(|| (view.counts.get(), name.to_owned()))
            });
            if let Some((counts, name)) = target {
                let original = parse_color(&text(field)).ok();
                color_picker::open(window, field, &name, color_picker::Callbacks {
                    preview: Box::new(move |color| preview_tile(index, color, counts)),
                    finish: Box::new(move |choice| {
                        unsafe { InvalidateRect(swatch, null(), 0) };
                        if choice.is_some() && choice != original {
                            edited(window);
                        }
                        if let Some(color) = choice.or(original) {
                            preview_tile(index, color, counts);
                        }
                    }),
                });
            }
            0
        }
        WM_COMMAND if w == APPLY && matches!(active_page(), LIGHTING | MOUSE_LIGHTING | MOUSEPAD) => {
            CONTROLS.with_borrow(|stored| {
                if let Some(controls) = stored.as_ref() {
                    if let Err(error) = controls.save_lighting(window) {
                        set_text(controls.feedback, &error.to_string());
                    }
                }
            });
            0
        }
        WM_SIZE if w == SIZE_MINIMIZED as usize => {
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
        WM_TIMER if w == SAVE_FEEDBACK_TIMER => {
            if let Some(deadline) = SAVED_UNTIL.get() {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    clear_saved(window);
                } else {
                    let wait = (remaining.as_millis() + 1) as u32;
                    unsafe { SetTimer(window, SAVE_FEEDBACK_TIMER, wait, None) };
                }
            }
            0
        }
        WM_TIMER if w == cooling::SESSION_TIMER => {
            if let Some(message) = cooling::poll_session(window) {
                CONTROLS.with_borrow(|stored| {
                    if let Some(view) = stored {
                        view.cooling.transition();
                        if let Some(bridge) = view.commander() {
                            bridge.set_status(&message);
                            bridge.timer(&view.cooling);
                        }
                    }
                });
            }
            if active_page() != COOLING { cooling::reap_snapshot(false); }
            if !cooling::controls_fans() && !cooling::snapshot_pending() {
                unsafe { KillTimer(window, cooling::SESSION_TIMER) };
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
            stop_hardware_sessions();
            hardware::aura::boot::end_session(l);
            0
        }
        WM_DESTROY => {
            dpi_toast::stop_monitor();
            dpi_toast::dismiss();
            headset::stop(window);
            cooling::stop_control();
            work::poll(window, true);
            ram_bridge::poll(window, true);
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

fn footer_available(page: usize) -> bool {
    if page == COOLING {
        return CONTROLS.with_borrow(|view| view.as_ref().is_some_and(|view| view.commander().is_some()));
    }
    if matches!(page, LIGHTING | MOUSEPAD | MOUSE_LIGHTING) {
        return CONTROLS.with(|slot| slot.try_borrow().is_ok_and(|view| {
            view.as_ref().is_some_and(|controls| controls.lighting.scope(page).contains(&true))
        }));
    }
    if !led_pages::is_page(page) { return true; }
    CONTROLS.with(|stored| stored.try_borrow().is_ok_and(|view| view.as_ref().is_some_and(|view| {
        if page == led_pages::RAM { view.ram().is_some() } else { view.leds.pump_available() }
    })))
}

fn report_job_error(window: HWND, error: &str) {
    unsafe { MessageBoxW(window, wide(error).as_ptr(), wide("Redline").as_ptr(), MB_OK | MB_ICONERROR) };
}

fn save_editor_profile() -> Result<()> {
    if panels::naga::dpi_saving() {
        return Err("Wait for the DPI save to finish before saving all profiles.".into());
    }
    CONTROLS.with(|stored| {
        let stored = stored.borrow();
        if let Some(controls) = stored.as_ref() {
            let counts = profile_backup::check_editor_inputs(
                crate::settings::directory()?, controls.opened_colors.get(),
            )?;
            let colors = controls.editor_colors(None)?;
            if let Some(bridge) = controls.commander() {
                bridge.save(&controls.cooling)?;
            }
            panels::save_open_editors()?;
            if let Some(bridge) = controls.ram() { bridge.save_draft()?; }
            controls.leds.save_draft()?;
            save_profile(colors, counts)?;
            controls.opened_colors.set(Some(colors));
            controls.counts.set(counts);
        }
        Ok(())
    })
}

fn stop_hardware_sessions() {
    headset::suspend();
    CONTROLS.with_borrow(|stored| {
        if let Some(view) = stored.as_ref() { view.headset.update_mic(); }
    });
    cooling::stop_control();
}

fn reload_editor(window: HWND) {
    ram_bridge::restore(window);
    let page = active_page();
    if page_installed(headset::DEVICE) {
        headset::initialize(window);
    }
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
    clear_saved(window);
    panels::release_view();
    CONTROLS.with(|stored| stored.replace(None));
    ACTIVE_PAGE.set(initial_page(hardware::Device::enabled));
    headset::close_editor(window);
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

fn scan_devices() -> ScanOutcome {
    let mut statuses: [Option<String>; 4] = [const { None }; 4];
    let mut board = None;
    hardware::ram::scan();
    let mut initial_dpi = None;
    use hardware::Device;
    for (index, device) in Device::LIGHTING.into_iter().enumerate() {
        if !device.enabled() {
            continue;
        }
        let result = match device {
            Device::Aura => hardware::aura::open().and_then(|module| module.status()).map(|states| {
                board = Some(states);
            }),
            Device::Mouse => crate::devices::detect_naga().map(|dpi| initial_dpi = dpi),
            Device::Firefly => hardware::firefly::dispatch(None),
            Device::Keyboard => hardware::keyboard::dispatch(0, &[]),
            _ => continue,
        };
        statuses[index] = Some(match result {
            Ok(()) => "Ready",
            Err(error) if error.to_string().contains("disconnected") => "Disconnected",
            Err(_) => "Unavailable",
        }.into());
    }
    ScanOutcome {
        initial_dpi,
        statuses,
        board,
        owners: background::competing_apps(),
    }
}

impl Controls {
    fn new(owner: HWND) -> Result<Self> {
        let board = if hardware::Device::Aura.enabled() {
            hardware::aura::layout().map_err(|error| crate::settings::log("board-layout", &error.to_string())).ok()
        } else {
            None
        };
        let pad = if hardware::Device::Firefly.enabled() {
            hardware::firefly::layout().map_err(|error| crate::settings::log("mousepad-layout", &error.to_string())).ok()
        } else {
            None
        };
        let mouse = if hardware::Device::Mouse.enabled() {
            crate::devices::mouse_model().map_err(|error| crate::settings::log("mouse-layout", &error.to_string())).ok()
        } else {
            None
        };
        Self::with_lighting(owner, LightingLayout { board, pad, mouse })
    }

    fn with_lighting(owner: HWND, lighting: LightingLayout) -> Result<Self> {
        let window = panels::create_dashboard(owner)?;
        let saved = load_profile();
        let (profile, counts) = saved.as_ref().copied().unwrap_or(([None; 7], crate::settings::DEFAULT_HEADER_COUNTS));
        let mut colors = [null_mut(); 7];
        let mut availability = [null_mut(); 7];
        let mut groups = Vec::new();
        let title = control(
            window,
            "STATIC",
            "SYSTEM",
            0,
            [panels::SIDEBAR_WIDTH + panels::HEADER_X, panels::HEADER_Y, 430, 48],
            0,
        );
        appearance::title(title);
        groups.push((title, Group::RootTitle));
        let caption = control(
            window,
            "STATIC",
            "Choose a color to preview it on the device.",
            0,
            [panels::SIDEBAR_WIDTH + panels::HEADER_X, panels::CAPTION_Y, 638, 21],
            appearance::LABEL_MUTED,
        );
        groups.push((caption, Group::RootTitle));
        control(
            owner,
            "STATIC",
            "REDLINE",
            0,
            [66, 31, 95, 26],
            appearance::LABEL_SIDEBAR,
        );
        for (index, (title, id)) in navigation().enumerate()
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
        let ram_startup = crate::admin::available();
        let background_width = if ram_startup { 330 } else { 666 };
        let close_to_tray = control(window, "BUTTON", "Close to Tray",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32, [269, 174, background_width, 26], background::CLOSE_TO_TRAY);
        groups.push((close_to_tray, Group::Settings));
        let startup = control(window, "BUTTON", if crate::admin::active() {
            "Administrator startup"
        } else { "Launch at startup" },
            WS_TABSTOP | BS_AUTOCHECKBOX as u32, [269, 223, background_width, 26], background::LAUNCH_AT_STARTUP);
        if crate::admin::active() {
            unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(startup, 0) };
        }
        groups.push((startup, Group::Settings));
        let mut tooltips = vec![
            (close_to_tray, windows_sys::core::w!("Keep Redline running by the clock after you close its window.")),
            (startup, windows_sys::core::w!("Start Redline when you sign into Windows.")),
        ];
        if ram_startup {
            let (label, detail) = if crate::admin::active() {
                ("Disable RAM startup", "Keep the protected profile for later.")
            } else {
                ("Enable RAM startup", "Copies saved settings, macros and mic control on first setup.")
            };
            let setup = control(window, "BUTTON", label, WS_TABSTOP, [624, 162, 309, 38], background::RAM_STARTUP);
            groups.push((setup, Group::Settings));
            groups.push((control(window, "STATIC", detail, 0, [624, 206, 309, 53], appearance::LABEL_CARD_MUTED), Group::Settings));
            tooltips.push((setup, windows_sys::core::w!("Run the installed Redline as administrator at sign-in for RAM lighting. Enable only with trusted settings.")));
        }
        for (label, id, x, tip) in [
            ("Save Profile", background::SAVE_PROFILE, 269, windows_sys::core::w!("Save your settings as separate preset files in Redline’s Presets folder.")),
            ("Load Profile", background::LOAD_PROFILE, 439, windows_sys::core::w!("Restore the saved settings in your Presets folder across the whole app.")),
            ("Import Preset", background::IMPORT_PRESET, 609, windows_sys::core::w!("Choose one preset file. Redline replaces only the settings for that category.")),
            ("Game Profiles", game_profiles::PAGE, 779, windows_sys::core::w!("Link a game to a lighting color, DPI, or mouse button profile.")),
        ] {
            let button = control(window, "BUTTON", label, WS_TABSTOP, [x, 343, 156, 38], id);
            groups.push((button, Group::Settings));
            tooltips.push((button, tip));
        }
        let report = control(window, "BUTTON", "Export report", WS_TABSTOP, [779, 397, 156, 38], background::EXPORT_REPORT);
        groups.push((report, Group::Settings));
        tooltips.push((report, windows_sys::core::w!("Save a local report of enabled modules and preset health. No settings, paths or logs are included.")));
        let settings_feedback = control(window, "STATIC", "", 0,
            [269, 397, 496, 54], appearance::LABEL_CARD_MUTED);
        groups.push((settings_feedback, Group::Settings));
        groups.push((control(window, "BUTTON", "Settings", WS_TABSTOP,
            [247, 112, 114, 32], game_profiles::BACK), Group::GameProfiles));
        groups.extend(game_profiles::controls(window).into_iter().map(|widget| (widget, Group::GameProfiles)));
        let mut system_x = 247;
        for (label, id, target) in modules::SYSTEM_TABS {
            if !page_installed(target) {
                continue;
            }
            let width = modules::SYSTEM_TAB_WIDTH;
            let x = system_x;
            system_x += width + modules::SYSTEM_TAB_GAP;
            groups.push((control(window, "BUTTON", label, WS_TABSTOP,
                [x, modules::SYSTEM_TAB_Y, width, 46], id), Group::System));
        }

        for (label, id, [x, y, width, height]) in panels::naga::MOUSE_TABS {
            let target = if matches!(id, panels::naga::DPI_TAB | panels::naga::BUTTONS_TAB) { MOUSE } else { id };
            if !page_installed(target) || (target == MOUSE && lighting.mouse.is_none()) {
                continue;
            }
            let x = if lighting.mouse.is_none() {
                let position = usize::from(target == MOUSEPAD && page_installed(MOUSE_LIGHTING));
                panels::naga::MOUSE_TABS[position].2[0]
            } else { x };
            groups.push((control(window, "BUTTON", label, WS_TABSTOP, [x + panels::SIDEBAR_WIDTH, y, width, height], id), Group::MouseLighting));
        }
        if let Some((heading, y)) = lighting.heading() {
            groups.push((control(window, "STATIC", heading, 0,
                [247, y, 460, 30], appearance::LABEL_SECTION), Group::SystemLighting));
        }
        SETTINGS_TIPS.set(appearance::hover_tips(window, &tooltips));
        for index in 0..profile.len() {
            let field = control(window, "EDIT", &format_color(profile[index]), 0,
                [0, 0, 0, 0], HEX_CONTROL + index);
            colors[index] = field;
            unsafe { ShowWindow(field, SW_HIDE) };
            let Some((caption, name)) = lighting.labels(index) else { continue };
            let Some(tile) = lighting.tile(index) else { continue };
            let group = Group::Tile(index);
            groups.push((control(
                window,
                "STATIC",
                caption,
                SS_ENDELLIPSIS | SS_NOPREFIX | SS_CENTERIMAGE,
                tile.name,
                appearance::LABEL_CARD_HEADING,
            ), group));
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
        }

        let summary = control(
            window,
            "STATIC",
            "",
            0,
            [247, 589, 706, 25],
            appearance::LABEL_MUTED,
        );
        groups.push((summary, Group::Lighting));
        if startup_enabled() {
            unsafe { SendMessageW(startup, BM_SETCHECK, 1, 0) };
        }
        let feedback = control(
            window,
            "STATIC",
            "",
            0,
            [251, 635, 524, 42],
            appearance::LABEL_MUTED,
        );
        groups.push((feedback, Group::Lighting));
        let mut opened_colors = Some(profile);
        if let Err(error) = saved {
            if error.downcast_ref::<io::Error>().map(io::Error::kind)
                != Some(io::ErrorKind::NotFound)
            {
                opened_colors = None;
                crate::settings::log("lighting-load", &error.to_string());
                set_text(feedback, "Could not open saved lighting. See Logs for details.");
            }
        }
        let review = background::ProfileReview::new(window);
        let cooling = cooling::Controls::new(window);
        let commander = OnceCell::new();
        let ram = OnceCell::new();
        let headset = headset::Controls::new(window);
        let leds = led_pages::Controls::new(window);
        panels::scale::capture_children(window);
        Ok(Self {
            lighting,
            colors,
            availability,
            startup,
            close_to_tray,
            settings_feedback,
            review,
            summary,
            feedback,
            counts: Cell::new(counts),
            opened_colors: Cell::new(opened_colors),
            stage: Default::default(),
            displayed_page: Cell::new(None),
            last_scan: RefCell::new(None),
            groups,
            title,
            caption,
            cooling,
            commander,
            ram,
            headset,
            leds,
            dashboard: window,
        })
    }

    fn commander(&self) -> Option<&commander_bridge::Bridge> {
        self.commander.get().and_then(Option::as_ref)
    }

    fn ram(&self) -> Option<&ram_bridge::Bridge> {
        self.ram.get().and_then(Option::as_ref)
    }

    fn set_page(&self, page: usize) {
        let previous = self.displayed_page.replace(Some(page));
        if previous == Some(background::SETTINGS_ID) && page != background::SETTINGS_ID && self.review.pending() {
            self.review.clear();
            set_text(self.settings_feedback, "");
        }
        let touches = |target| previous.is_none() || previous == Some(target) || page == target;
        for &(control, group) in &self.groups {
            let visible = group.visible(page);
            if previous.is_some_and(|from| group.visible(from) == visible) {
                continue;
            }
            let shown = unsafe { GetWindowLongW(control, GWL_STYLE) as u32 } & WS_VISIBLE != 0;
            if shown != visible {
                unsafe { ShowWindow(control, if visible { SW_SHOWNA } else { SW_HIDE }) };
            }
        }
        let (title, detail) = match page {
            background::SETTINGS_ID => ("SETTINGS", "Manage Redline’s background behavior and saved configuration."),
            game_profiles::PAGE => ("GAME PROFILES", "Open a game or app, then select it from the list."),
            COOLING => ("COOLING", "Monitor live sensors and apply fan presets."),
            led_pages::RAM => ("RAM LIGHTING", "Select LEDs on any of the four DIMM slots."),
            led_pages::PUMP => ("PUMP LIGHTING", "Set a color for individual LEDs or select a group."),
            MOUSE_LIGHTING => ("MOUSE", if self.lighting.mouse.is_some() {
                "Set the mouse lighting color."
            } else {
                "Mouse module unavailable. Check the matching module and reopen Redline."
            }),
            MOUSEPAD => ("MOUSE", self.lighting.pad.as_ref().map_or(
                "Mousepad module unavailable. Check the matching module and reopen Redline.",
                |pad| pad.detail.as_str(),
            )),
            page if headset::is_page(page) => ("HEADSET", hardware::headset::model()
                .map_or("Headset module unavailable. Check the matching module.", |model| model.name.as_str())),
            _ => ("MOBO LIGHTING", self.lighting.board.as_ref().map_or(
                "Motherboard module unavailable. Check the matching module and reopen Redline.",
                |board| board.detail.as_str(),
            )),
        };
        if !is_editor_page(page) && !(headset::is_page(page) && previous.is_some_and(headset::is_page)) {
            set_text(self.title, title);
            set_text(self.caption, detail);
        }
        if page == background::SETTINGS_ID {
            unsafe { SendMessageW(self.close_to_tray, BM_SETCHECK, usize::from(background::enabled()), 0) };
            unsafe { SendMessageW(self.startup, BM_SETCHECK, usize::from(startup_enabled()), 0) };
        }
        if page == game_profiles::PAGE {
            game_profiles::refresh(self.dashboard, None);
        }
        if page == COOLING {
            self.commander.get_or_init(|| {
                let bridge = commander_bridge::Bridge::new(self.dashboard)?;
                panels::scale::capture_new_children(self.dashboard);
                Some(bridge)
            });
        }
        if page == led_pages::RAM {
            self.ram.get_or_init(|| {
                let bridge = ram_bridge::Bridge::new(self.dashboard)?;
                panels::scale::capture_new_children(self.dashboard);
                Some(bridge)
            });
        }
        if page == led_pages::RAM && self.ram().is_none() {
            set_text(self.caption, "RAM module unavailable. Check Setup and the matching RAM DLL.");
        }
        if touches(COOLING) {
            if page != COOLING {
                self.cooling.hide();
            }
            if let Some(bridge) = self.commander() {
                if page == COOLING {
                    self.cooling.load_saved_plans();
                    let has_hub = self.cooling.hub_present();
                    if !has_hub {
                        self.cooling.detect_async();
                    }
                    let interval = if has_hub { 400 } else { 2_000 };
                    unsafe { SetTimer(self.dashboard, cooling::TIMER, interval, None) };
                }
                bridge.show(page == COOLING, &self.cooling);
            } else if page == COOLING {
                set_text(self.caption, "Cooling module unavailable. Check Setup and the matching DLL.");
            }
        }
        if previous.is_none() || previous.is_some_and(headset::is_page) || headset::is_page(page) {
            self.headset.show(unsafe { GetAncestor(self.dashboard, GA_ROOT) }, page);
        }
        if touches(led_pages::PUMP) {
            self.leds.show(page);
        }
        if touches(led_pages::RAM) {
            if let Some(bridge) = self.ram() {
                bridge.show(page == led_pages::RAM);
            }
        }
    }

    fn show_cached_status(&self) {
        let recent = self.last_scan.borrow();
        if let Some((when, outcome)) = recent.as_ref() {
            self.update_summary(outcome);
            if when.elapsed() < Duration::from_secs(3) {
                return;
            }
        }
        self.refresh();
    }

    fn refresh(&self) {
        if SCAN_BUSY.swap(true, Ordering::AcqRel) {
            return;
        }
        let window = unsafe { GetAncestor(self.dashboard, GA_ROOT) } as isize;
        if std::thread::Builder::new().spawn(move || {
            let outcome = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(scan_devices)) {
                Ok(outcome) => outcome,
                Err(_) => {
                    SCAN_BUSY.store(false, Ordering::Release);
                    return;
                }
            };
            if let Ok(mut slot) = SCAN_RESULT.lock() {
                *slot = Some(outcome);
            }
            let window = window as HWND;
            if unsafe { PostMessageW(window, SCAN_DONE, 0, 0) } == 0 {
                SCAN_BUSY.store(false, Ordering::Release);
            }
        }).is_err() {
            SCAN_BUSY.store(false, Ordering::Release);
        }
    }

    fn apply_scan(&self, outcome: ScanOutcome) {
        panels::naga::seed_dpi(outcome.initial_dpi);
        if active_page() == led_pages::RAM {
            if let Some(bridge) = self.ram() {
                bridge.update_inventory();
            }
        }
        for (slot, &field) in self.availability.iter().enumerate() {
            if field.is_null() { continue; }
            if let Some(status) = outcome.status(slot) {
                set_text(field, status);
                unsafe { InvalidateRect(field, null(), 1) };
            }
        }
        self.update_summary(&outcome);
        self.last_scan.replace(Some((Instant::now(), outcome)));
    }

    fn update_summary(&self, outcome: &ScanOutcome) {
        let page = active_page();
        let board = self.lighting.board.as_ref().filter(|_| page == LIGHTING);
        let owner = match page {
            MOUSE_LIGHTING => self.lighting.mouse.map(|model| model.owner.as_str()),
            MOUSEPAD => self.lighting.pad.as_ref().map(|pad| pad.owner.as_str()),
            _ => board.map(|layout| layout.owner.as_str()),
        };
        let summary = if let Some(name) = owner.filter(|name| outcome.owners.split(", ").any(|owner| owner == *name)) {
            format!("{name} is running and may overwrite this lighting.")
        } else if let Some(layout) = board {
            if outcome.board.is_some() { layout.hint.clone() } else { layout.unavailable.clone() }
        } else {
            String::new()
        };
        set_text(self.summary, &summary);
        unsafe { InvalidateRect(self.summary, null(), 1) };
    }
    fn editor_colors(&self, page: Option<usize>) -> Result<Profile> {
        let mut profile = [None; 7];
        for (index, field) in self.colors.into_iter().enumerate() {
            if page.is_some_and(|page| !tile_visible(page, index) || self.lighting.labels(index).is_none()) {
                continue;
            }
            let input = text(field);
            if !input.is_empty() {
                let name = self.lighting.labels(index).map_or("Saved lighting", |(_, name)| name);
                profile[index] = Some(parse_color(&input).map_err(|error| format!("{name}: {error}"))?);
            }
        }
        Ok(profile)
    }

    fn save_lighting(&self, window: HWND) -> Result<()> {
        let page = active_page();
        let scope = self.lighting.scope(page);
        if !scope.contains(&true) { return Err("This lighting module is unavailable.".into()); }
        let draft = self.editor_colors(Some(page))?;
        let opened = self.opened_colors.get();
        let revision = save_revision();
        work::editor(window, move || {
            use profile_backup::Section;
            color_picker::settle();
            let (profile, counts) = merge_lighting_page(load_profile(), opened, scope, draft)?;
            save_profile(profile, counts)?;
            profile_backup::save_section(match page {
                MOUSE_LIGHTING => Section::MouseLight,
                MOUSEPAD => Section::Mousepad,
                _ => Section::System,
            })?;
            let selected = std::array::from_fn(|index| if scope[index] { profile[index] } else { None });
            let note = match super::apply(selected, counts) {
                Ok(_) if selected.iter().any(Option::is_some) => "Lighting saved and applied.",
                Ok(_) => "Lighting saved.",
                Err(report) => {
                    crate::settings::log("lighting-apply", &report);
                    "Lighting saved. Some devices could not apply it. See Logs."
                }
            };
            Ok((note, counts))
        }, move |window, result| {
            let result = result.map(|(note, counts)| {
                CONTROLS.with_borrow(|stored| {
                    if let Some(view) = stored {
                        view.counts.set(counts);
                        if let Some(mut opened) = view.opened_colors.get() {
                            for (i, value) in opened.iter_mut().enumerate() {
                                if scope[i] { *value = draft[i]; }
                            }
                            view.opened_colors.set(Some(opened));
                        }
                    }
                });
                note
            });
            if let Err(error) = &result {
                crate::settings::log("lighting-save", &error.to_string());
            }
            if active_page() != page || save_revision() != revision { return; }
            if result.is_ok() { confirm_saved(window, page); }
            CONTROLS.with_borrow(|stored| {
                if let Some(view) = stored {
                    set_text(view.feedback, &result.map_or_else(|error| error.to_string(), str::to_owned));
                }
            });
        })?;
        set_text(self.feedback, "Saving lighting…");
        Ok(())
    }
}

fn preview_tile(index: usize, color: crate::Color, counts: [u8; 3]) {
    color_picker::preview(move || {
        let mut selected = [None; 7];
        selected[index] = Some(color);
        let _ = super::apply(selected, counts);
    });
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

const SIDEBAR_WITH_TEXT: i32 = 196;

fn paint_shell(window: HWND, dc: HDC) {
    let mut client = Default::default();
    unsafe { GetClientRect(window, &mut client) };
    appearance::block(
        dc,
        [0, 0, client.right, client.bottom],
        appearance::BACKGROUND,
    );
    let sidebar = panels::sidebar_width(client.right);
    let logo_x = if sidebar < SIDEBAR_WITH_TEXT { (sidebar - 35) / 2 } else { 22 };
    appearance::block(dc, [0, 0, sidebar - 1, client.bottom], appearance::SIDEBAR);
    appearance::block(dc, [sidebar - 1, 0, 1, client.bottom], appearance::OUTLINE);
    if sidebar >= SIDEBAR_WITH_TEXT {
        appearance::slashes(dc, sidebar - 34, 39, 3, appearance::NAV_SELECTED_FILL, appearance::SIDEBAR);
    }
    unsafe {
        let mark = load_app_icon(GetModuleHandleW(null()), 36);
        DrawIconEx(dc, logo_x, 26, mark, 36, 36, 0, null_mut(), DI_NORMAL);
    }
    appearance::block(dc, [16, 80, sidebar - 32, 1], appearance::OUTLINE);
    appearance::block(dc, [16, (client.bottom - 72).max(0), sidebar - 32, 1], appearance::OUTLINE);
}

fn paint_dashboard(dc: HDC) {
    let page = active_page();
    if led_pages::is_page(page) {
        if page == led_pages::RAM {
            use windows_sys::Win32::Graphics::Gdi::{DT_LEFT, DT_VCENTER, DT_SINGLELINE};
            CONTROLS.with_borrow(|stored| {
                if let Some(controls) = stored.as_ref() {
                    if let Some(bridge) = controls.ram() {
                        let mut client = Default::default();
                        unsafe { GetClientRect(controls.dashboard, &mut client) };
                        bridge.paint(dc as u64, [0, 0, client.right, client.bottom]);
                    } else {
                        appearance::card(dc, [247, 174, 711, 140]);
                        appearance::draw_text(dc, [270, 202, 663, 32], "RAM lighting is unavailable",
                            appearance::TEXT, appearance::font(), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        appearance::draw_text(dc, [270, 249, 663, 27], "Check the RAM selection in Setup and reopen the editor.",
                            appearance::MUTED, appearance::font(), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                    }
                }
            });
        } else {
            led_pages::paint(dc, page);
        }
        return;
    }
    if headset::is_page(page) {
        headset::paint(dc, page);
        return;
    }
    if page == background::SETTINGS_ID {
        appearance::card(dc, [247, 127, 713, 145]);
        appearance::block(dc, [269, 211, 668, 1], appearance::OUTLINE);
        appearance::card(dc, [247, 287, 713, 181]);
        if CONTROLS.with_borrow(|state| state.as_ref().is_some_and(|ui| ui.review.pending())) {
            appearance::card(dc, [247, 482, 713, 165]);
        }
        return;
    }
    if page == game_profiles::PAGE {
        appearance::card(dc, [247, 157, 713, 360]);
        appearance::block(dc, [521, 174, 1, 282], appearance::OUTLINE);
        for field in [[265, 205, 249, 227], [530, 275, 120, 33], [665, 275, 264, 33]] {
            appearance::beveled(dc, field, appearance::FIELD, appearance::OUTLINE, 5);
        }
        return;
    }
    if page == COOLING {
        CONTROLS.with(|stored| {
            if let Ok(stored) = stored.try_borrow() {
                if let Some(controls) = stored.as_ref() {
                    let painted = controls.commander().is_some_and(|bridge| {
                        let mut client = Default::default();
                        unsafe { GetClientRect(controls.dashboard, &mut client) };
                        bridge.paint(dc as u64, [0, 0, client.right, client.bottom])
                    });
                    if !painted {
                        use windows_sys::Win32::Graphics::Gdi::{DT_LEFT, DT_VCENTER, DT_SINGLELINE};
                        appearance::card(dc, [247, 174, 711, 140]);
                        appearance::draw_text(dc, [270, 202, 663, 32], "Cooling is unavailable",
                            appearance::TEXT, appearance::font(), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        appearance::draw_text(dc, [270, 249, 663, 27], "Check the Cooling selection in Setup and reopen the editor.",
                            appearance::MUTED, appearance::font(), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                    }
                }
            }
        });
        return;
    }
    if is_editor_page(page) {
        return;
    }
    if matches!(page, MOUSE_LIGHTING | MOUSEPAD) {
        CONTROLS.with(|stored| {
            if let Ok(controls) = stored.try_borrow() {
                if let Some(view) = controls.as_ref() {
                    if page == MOUSE_LIGHTING && view.lighting.mouse.is_none() { return; }
                    let index = if page == MOUSEPAD { 3 } else { 2 };
                    let color = parse_color(&text(view.colors[index])).ok();
                    let pad = if page == MOUSEPAD {
                        let Some(pad) = view.lighting.pad.as_ref() else { return };
                        Some(pad)
                    } else {
                        None
                    };
                    view.stage.draw(dc, pad, color);
                }
            }
        });
    }
    appearance::block(dc, [247, 625, 713, 1], appearance::OUTLINE);
    CONTROLS.with(|stored| {
        let Ok(controls) = stored.try_borrow() else { return };
        let Some(view) = controls.as_ref() else { return };
        for index in 0..view.colors.len() {
            if !tile_visible(page, index) { continue; }
            let Some(tile) = view.lighting.tile(index) else { continue };
            let [x, y, _, _] = tile.card;
            appearance::card(dc, tile.card);
            if index < 4 {
                appearance::device_icon(dc, x + 23, y + 32, index);
            }
        }
    });
}

fn relayout(window: HWND) {
    let mut client = Default::default();
    unsafe { GetClientRect(window, &mut client) };
    unsafe {
        let sidebar = panels::sidebar_width(client.right);
        let compact = sidebar < SIDEBAR_WITH_TEXT;
        let brand = GetDlgItem(window, appearance::LABEL_SIDEBAR as i32);
        let brand_visible = GetWindowLongW(brand, GWL_STYLE) as u32 & WS_VISIBLE != 0;
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW;
        if brand_visible == compact {
            let visibility = if compact { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW };
            SetWindowPos(brand, null_mut(), 0, 0, 0, 0, flags | SWP_NOMOVE | SWP_NOSIZE | visibility);
        }
        let nav_x = if compact { (sidebar - 48) / 2 } else { 17 };
        let nav_width = if compact { 48 } else { sidebar - 36 };
        for (index, (_, id)) in navigation().enumerate() {
            let nav = GetDlgItem(window, id as i32);
            SetWindowPos(nav, null_mut(), nav_x, 105 + 50 * index as i32, nav_width, 41, flags);
        }
        let settings = GetDlgItem(window, background::SETTINGS_ID as i32);
        SetWindowPos(settings, null_mut(), nav_x, client.bottom - 59, nav_width, 41, flags);
    }
    layout_workspace(window);
    panels::scale::invalidate_children(window);
}

fn layout_workspace(window: HWND) {
    panels::layout(window, active_page());
    CONTROLS.with(|stored| {
        if let Ok(stored) = stored.try_borrow() {
            if let Some(controls) = stored.as_ref() {
                let mut client = Default::default();
                unsafe { GetClientRect(controls.dashboard, &mut client) };
                match active_page() {
                    COOLING => {
                        if let Some(bridge) = controls.commander() {
                            bridge.resize(client.right, client.bottom);
                        }
                    }
                    led_pages::RAM => {
                        if let Some(bridge) = controls.ram() {
                            bridge.resize(client.right, client.bottom);
                        }
                    }
                    _ => {}
                }
            }
        }
    });
}

fn invalidate_control(parent: HWND, id: usize, erase: i32) {
    if parent.is_null() { return; }
    let control = unsafe { GetDlgItem(parent, id as i32) };
    if !control.is_null() {
        unsafe { InvalidateRect(control, null(), erase) };
    }
}

fn show_page(window: HWND, page: usize, base: super::Color) -> Result<()> {
    let old_navigation = selected_navigation();
    panels::show(window, page, base)?;
    if page != active_page() {
        ACTIVE_PAGE.set(page);
        clear_saved(window);
    }
    CONTROLS.with(|stored| {
        if let Some(controls) = stored.borrow().as_ref() {
            controls.set_page(page);
            if matches!(page, LIGHTING | MOUSE_LIGHTING | MOUSEPAD) {
                controls.show_cached_status();
            }
        }
    });
    if old_navigation != selected_navigation() {
        invalidate_control(window, old_navigation, 0);
        invalidate_control(window, selected_navigation(), 0);
    }
    layout_workspace(window);
    let viewport = unsafe { GetDlgItem(window, panels::VIEWPORT_ID) };
    if !viewport.is_null() {
        panels::scale::invalidate_children(viewport);
    }
    invalidate_control(window, SAVE_APPLY, 0);
    Ok(())
}

const ICON_SIZES: &[i32] = &include!(concat!(env!("OUT_DIR"), "/icon_sizes.rs"));

fn system_icon_size(metric: SYSTEM_METRICS_INDEX) -> i32 {
    use windows_sys::Win32::UI::HiDpi::*;
    unsafe {
        let prior = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let size = GetSystemMetricsForDpi(metric, GetDpiForSystem());
        if !prior.is_null() { SetThreadDpiAwarenessContext(prior); }
        size
    }
}

unsafe fn load_app_icon(
    instance: windows_sys::Win32::Foundation::HINSTANCE,
    size: i32,
) -> HICON {
    let frame = ICON_SIZES.iter().copied()
        .min_by_key(|&frame| ((frame - size).abs(), -frame))
        .expect("icon frames");
    unsafe { LoadImageW(instance, (200 + frame) as usize as *const u16, IMAGE_ICON, frame, frame, LR_SHARED) as HICON }
}

#[cfg(test)]
pub(crate) fn check_mousepad_only() {
    assert!(page_installed(MOUSEPAD));
    assert!(!page_installed(MOUSE));
    assert!(navigation().any(|(_, page)| page == MOUSE));
    let lighting = LightingLayout { board: None, pad: Some(hardware::firefly::layout().unwrap()), mouse: None };
    assert_eq!(lighting.scope(MOUSEPAD), [false, false, false, true, false, false, false]);
}

#[test]
fn mousepad_editor_uses_only_its_own_slot_and_disables_missing_layout() {
    let mut replacement = hardware::firefly::fixture();
    replacement.name = "Test mat".into();
    replacement.detail = "Set the test mat color.".into();
    for pad in [None, Some(replacement)] {
        let available = pad.is_some();
        unsafe {
            let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null(), WS_POPUP,
                0, 0, 1204, 772, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            assert!(!root.is_null());
            let controls = Controls::with_lighting(root, LightingLayout { board: None, pad, mouse: None }).unwrap();
            ACTIVE_PAGE.set(MOUSEPAD);
            controls.set_page(MOUSEPAD);
            assert_eq!(text(controls.caption).contains("test mat"), available);
            let swatch = GetDlgItem(controls.dashboard, (PICK_COLOR + 3) as i32);
            assert_eq!(!swatch.is_null() && GetWindowLongW(swatch, GWL_STYLE) as u32 & WS_VISIBLE != 0, available);
            set_text(controls.colors[2], "invalid");
            set_text(controls.colors[3], "#124080");
            let draft = controls.editor_colors(Some(MOUSEPAD)).unwrap();
            let saved = [Some([4, 5, 6]); 7];
            let scope = controls.lighting.scope(MOUSEPAD);
            let result = merge_lighting_page(Ok((saved, [1, 2, 3])), Some(saved), scope, draft);
            if available {
                assert_eq!(controls.lighting.labels(3), Some(("Test mat", "Test mat")));
                let mut expected = saved;
                expected[3] = Some([18, 64, 128]);
                assert_eq!(result.unwrap(), (expected, [1, 2, 3]));
            } else {
                assert!(result.is_err());
                assert_eq!(draft, [None; 7]);
            }
            CONTROLS.with(|slot| slot.replace(Some(controls)));
            panels::show(root, MOUSEPAD, [0; 3]).unwrap();
            panels::layout(root, MOUSEPAD);
            let footer = GetDlgItem(root, SAVE_APPLY as i32);
            assert!(!footer.is_null());
            assert_eq!(IsWindowEnabled(footer) != 0, available);
            release_controls(root);
            DestroyWindow(root);
        }
    }
}

#[cfg(test)]
#[test]
fn missing_and_partial_boards_expose_only_supported_swatch_controls() {
    for board in [None, Some(hardware::aura::fixture(&[6, 4]))] {
        let available = board.is_some();
        unsafe {
            let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null(), WS_POPUP,
                0, 0, 1204, 772, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            assert!(!root.is_null());
            let controls = Controls::with_lighting(root, LightingLayout::fixture(board)).unwrap();
            ACTIVE_PAGE.set(LIGHTING);
            controls.set_page(LIGHTING);
            for slot in 0..7 {
                let swatch = GetDlgItem(controls.dashboard, (PICK_COLOR + slot) as i32);
                let active = available && matches!(slot, 4 | 6);
                assert_eq!(!swatch.is_null() && GetWindowLongW(swatch, GWL_STYLE) as u32 & WS_VISIBLE != 0, active);
                assert!(!controls.colors[slot].is_null());
            }
            CONTROLS.with(|slot| slot.replace(Some(controls)));
            panels::show(root, LIGHTING, [0; 3]).unwrap();
            panels::layout(root, LIGHTING);
            let footer = GetDlgItem(root, SAVE_APPLY as i32);
            assert!(!footer.is_null());
            assert_eq!(IsWindowEnabled(footer) != 0, available);
            assert!(footer_available(MOUSE_LIGHTING) && footer_available(MOUSEPAD));
            release_controls(root);
            DestroyWindow(root);
        }
    }
}

#[test]
#[ignore = "Process-wide Windows counters require a dedicated test invocation"]
fn editor_resource_plateau() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS, GR_USEROBJECTS,
    };
    let count = || unsafe {
        windows_sys::Win32::Graphics::Gdi::GdiFlush();
        [GR_GDIOBJECTS, GR_USEROBJECTS].map(|kind| GetGuiResources(GetCurrentProcess(), kind))
    };
    let cycle = || {
        warm_navigation_preserves_drafts_and_releases_stage();
        panels::scale::assert_released();
    };
    for _ in 0..3 {
        cycle();
    }
    let baseline = count();
    let mut peak = baseline;
    for _ in 0..64 {
        cycle();
        let current = count();
        for i in 0..2 {
            peak[i] = peak[i].max(current[i]);
            assert!(current[i] <= baseline[i] + 2, "resource growth {baseline:?} -> {current:?}");
        }
    }
    eprintln!("GDI and USER after close, baseline {baseline:?}, peak {peak:?}, end {:?}", count());
}

#[test]
fn warm_navigation_preserves_drafts_and_releases_stage() {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null(), WS_POPUP | WS_CLIPCHILDREN,
            0, 0, 1204, 772, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        assert!(!root.is_null());
        let controls = Controls::with_lighting(root, LightingLayout::fixture(Some(hardware::aura::fixture(&[0, 4, 5, 6])))).unwrap();
        let dashboard = controls.dashboard;
        let viewport = GetParent(dashboard);
        assert_eq!(GetDlgItem(root, panels::VIEWPORT_ID), viewport);
        assert_ne!(GetDlgItem(root, headset::DEVICE as i32), viewport);
        ACTIVE_PAGE.set(LIGHTING);
        controls.set_page(LIGHTING);
        set_text(controls.colors[2], "#7FA233");
        CONTROLS.with(|slot| slot.replace(Some(controls)));
        let screen = GetDC(root);
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 1240, 800);
        let prior = SelectObject(dc, bitmap);
        ReleaseDC(root, screen);
        let mut timings = Vec::new();
        for (w, h) in [(704, 510), (1204, 772), (1396, 850)] {
            SetWindowPos(root, null_mut(), 0, 0, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
            relayout(root);
            for page in [MOUSE_LIGHTING, MOUSEPAD, headset::EQ, LIGHTING, MOUSEPAD, MOUSE_LIGHTING, LIGHTING] {
                let start = Instant::now();
                panels::show(root, page, [0; 3]).unwrap();
                ACTIVE_PAGE.set(page);
                CONTROLS.with_borrow(|slot| {
                    let controls = slot.as_ref().unwrap();
                    controls.set_page(page);
                    assert_eq!(text(controls.colors[2]), "#7FA233");
                    for &(control, group) in &controls.groups {
                        assert_eq!(GetWindowLongW(control, GWL_STYLE) as u32 & WS_VISIBLE != 0, group.visible(page));
                    }
                });
                layout_workspace(root);
                SendMessageW(dashboard, WM_PRINTCLIENT, dc as usize, PRF_CLIENT as isize);
                GdiFlush();
                let percent = panels::scale::percent(dashboard);
                let px = |v| (v * percent + 50) / 100;
                let origin = panels::SIDEBAR_WIDTH;
                for index in 0..7 {
                    if !tile_visible(page, index) { continue; }
                    let [x, y, _, _] = CONTROLS.with_borrow(|slot| slot.as_ref().unwrap().lighting.tile(index).unwrap().preview);
                    let picker = GetDlgItem(dashboard, (PICK_COLOR + index) as i32);
                    let mut rect = windows_sys::Win32::Foundation::RECT::default();
                    assert_ne!(GetWindowRect(picker, &mut rect), 0);
                    MapWindowPoints(null_mut(), dashboard, (&mut rect as *mut windows_sys::Win32::Foundation::RECT).cast(), 2);
                    assert_eq!([rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top],
                        [origin + px(x - origin), px(y), px(140), px(46)]);
                }
                if page == LIGHTING {
                    let x = origin + px(247 + 23 + 16 - origin);
                    let y = px(187 + 32 + 16);
                    assert!((x-7..x+8).any(|i| (y-7..y+8).any(|j| GetPixel(dc, i, j) == appearance::ACCENT)));
                }
                timings.push(start.elapsed());
            }
        }
        timings.sort_unstable();
        eprintln!("Offscreen transition + body paint, {} samples, median {:?}, max {:?}",
            timings.len(), timings[timings.len()/2], timings.last().unwrap());
        SelectObject(dc, prior);
        DeleteObject(bitmap);
        DeleteDC(dc);
        release_controls(root);
        assert_eq!(IsWindow(viewport), 0);
        assert!(CONTROLS.with_borrow(Option::is_none));
        assert!(GetWindow(root, GW_CHILD).is_null());
        DestroyWindow(root);
    }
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
        panels::show(root, led_pages::RAM, [255, 0, 0]).unwrap();
        panels::layout(root, led_pages::RAM);
        let footer = GetDlgItem(root, SAVE_APPLY as i32);
        assert!(!footer.is_null());
        assert_eq!(IsWindowEnabled(footer), 0, "missing RAM bridge must disable Save");
        panels::show(root, COOLING, [255, 0, 0]).unwrap();
        panels::layout(root, COOLING);
        assert_eq!(IsWindowEnabled(footer), 0, "missing Cooling bridge must disable Save");
        panels::show(root, LIGHTING, [255, 0, 0]).unwrap();
        panels::layout(root, LIGHTING);
        assert_eq!(IsWindowEnabled(footer), 0, "missing board layout must disable Save");
        panels::show(root, MOUSEPAD, [255, 0, 0]).unwrap();
        panels::layout(root, MOUSEPAD);
        assert_eq!(IsWindowEnabled(footer), 0, "missing pad layout must disable Save");
        panels::show(root, MOUSE_LIGHTING, [255, 0, 0]).unwrap();
        panels::layout(root, MOUSE_LIGHTING);
        assert_eq!(IsWindowEnabled(footer), 0, "missing mouse layout must disable Save");
        panels::show(root, headset::EQ, [255, 0, 0]).unwrap();
        panels::layout(root, headset::EQ);
        assert_ne!(IsWindowEnabled(footer), 0, "another page must re-enable Save");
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

#[cfg(windows)]
unsafe extern "system" fn module_ui_check_proc(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    DefWindowProcW(window, message, w, l)
}

#[cfg(windows)]
pub fn check_module_ui() -> Result<()> {
    let module = hardware::Device::Cooling.module()?;
    let mut meta = [0u8; 20];
    module.call(14, &4u32.to_le_bytes(), &mut meta)?;
    let page_id = u32::from_le_bytes(meta[0..4].try_into().unwrap());
    let device_bit = meta[4];
    let button_id = u32::from_le_bytes(meta[5..9].try_into().unwrap());
    let timer_id = u32::from_le_bytes(meta[9..13].try_into().unwrap());
    let version = u32::from_le_bytes(meta[13..17].try_into().unwrap());
    if page_id != COOLING as u32 || device_bit != 3 || button_id != 0x1000 || timer_id != 0x4900 {
        return Err("module UI metadata does not match the Cooling page".into());
    }
    if version != 1 {
        return Err("module UI metadata version mismatch".into());
    }
    if (timer_id as usize) < *super::modules::MODULE_TIMERS.start() || (timer_id as usize) > *super::modules::MODULE_TIMERS.end() {
        return Err("module UI timer id is outside the reserved block".into());
    }
    let instance = unsafe { GetModuleHandleW(null()) };
    let class = wide("RedlineUiCheck");
    unsafe {
        let registration = WNDCLASSW {
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            lpfnWndProc: Some(module_ui_check_proc),
            ..Default::default()
        };
        if RegisterClassW(&registration) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let root = CreateWindowExW(
            0, class.as_ptr(), null(), WS_POPUP, 0, 0, 400, 200,
            null_mut(), null_mut(), instance, null(),
        );
        if root.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let result = check_module_ui_lifecycle(&module, root as usize, page_id);
        DestroyWindow(root);
        result?;
        check_commander_dashboard()
    }
}

#[cfg(windows)]
fn check_module_ui_lifecycle(module: &hardware::Module, hwnd: usize, page_id: u32) -> Result<()> {
    let mut input = (hwnd as u64).to_le_bytes().to_vec();
    input.extend_from_slice(&1u32.to_le_bytes());
    input.push(0);
    let mut output = [0u8; 8];
    module.call(15, &input, &mut output)?;
    let handle = u64::from_le_bytes(output);
    if handle == 0 {
        return Err("the module did not return a page handle".into());
    }
    let mut input = Vec::new();
    input.extend_from_slice(&handle.to_le_bytes());
    input.extend_from_slice(&page_id.to_le_bytes());
    input.push(1);
    module.call(16, &input, &mut [])?;
    unsafe {
        use windows_sys::Win32::Graphics::Gdi::{
            CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
            ReleaseDC, SelectObject,
        };
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 400, 200);
        let old = SelectObject(dc, bitmap);
        let flat = |values: &[i32]| values.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let mut input = Vec::new();
        input.extend_from_slice(&handle.to_le_bytes());
        input.extend_from_slice(&(dc as u64).to_le_bytes());
        input.extend_from_slice(&flat(&[0, 0, 400, 200]));
        input.extend_from_slice(&100u32.to_le_bytes());
        input.extend_from_slice(&0u32.to_le_bytes());
        let mut output = [0u8; 1];
        module.call(21, &input, &mut output)?;
        if output[0] != 1 {
            return Err("ui_paint did not report the page handled".into());
        }
        for (ctl, expect) in [(0x1010u32, 1u8), (0x9999, 0u8)] {
            let mut input = Vec::new();
            input.extend_from_slice(&handle.to_le_bytes());
            input.extend_from_slice(&ctl.to_le_bytes());
            input.extend_from_slice(&0u32.to_le_bytes());
            input.extend_from_slice(&0x10u32.to_le_bytes());
            input.extend_from_slice(&flat(&[0, 0, 200, 34]));
            input.extend_from_slice(&(dc as u64).to_le_bytes());
            input.extend_from_slice(&0u64.to_le_bytes());
            let mut output = [0u8; 1];
            module.call(22, &input, &mut output)?;
            if output[0] != expect {
                return Err("ui_paint_item handled flag does not match the control id".into());
            }
        }
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
    }
    let mut input = Vec::new();
    input.extend_from_slice(&handle.to_le_bytes());
    input.extend_from_slice(&360i32.to_le_bytes());
    input.extend_from_slice(&160i32.to_le_bytes());
    module.call(19, &input, &mut [])?;
    module.call(17, &input[..8], &mut [])?;
    module.call(16, &[&handle.to_le_bytes()[..], &page_id.to_le_bytes(), &[2]].concat(), &mut [])?;
    let read = unsafe { GetDlgItem(hwnd as HWND, 0x1037) };
    let firmware = unsafe { GetDlgItem(hwnd as HWND, 0x1031) };
    let visible = |control| unsafe { GetWindowLongW(control, GWL_STYLE) as u32 & WS_VISIBLE != 0 };
    if read.is_null() || firmware.is_null() {
        return Err("Missing Cooling ownership controls".into());
    }
    let mut state = handle.to_le_bytes().to_vec();
    state.push(0b1001);
    module.call(17, &state, &mut [])?;
    if !visible(read) || visible(firmware) {
        return Err("Firmware idle state did not expose Read sensors".into());
    }
    state[8] = 0b0111;
    for value in [850u16, 840, 830, 820, 810, 800, 2300, 305] {
        state.extend_from_slice(&value.to_le_bytes());
    }
    module.call(17, &state, &mut [])?;
    if visible(read) || !visible(firmware) {
        return Err("Running cooling state did not expose Use firmware".into());
    }
    let mut input = Vec::new();
    input.extend_from_slice(&handle.to_le_bytes());
    input.extend_from_slice(&0x1024u32.to_le_bytes());
    module.call(18, &input, &mut [])?;
    let input = handle.to_le_bytes();
    let mut exported = [0u8; 32];
    let count = module.call(23, &input, &mut exported)?;
    module.call(20, &input, &mut [])?;
    if count != 32 || exported[..6] != [28, 0, 0, 0, 4, 0] {
        return Err("Cooling did not export the selected fixed duty preset".into());
    }
    if module.call(17, &input, &mut []).is_ok() {
        return Err("a destroyed page handle was still accepted".into());
    }
    Ok(())
}

fn check_commander_dashboard() -> Result<()> {
    use windows_sys::Win32::{
        Foundation::RECT,
        Graphics::Gdi::*,
        System::Threading::GetCurrentThreadId,
        UI::{
            Controls::{DRAWITEMSTRUCT, ODA_DRAWENTIRE, ODT_BUTTON},
            Input::KeyboardAndMouse::{GetFocus, SetFocus},
        },
    };

    unsafe extern "system" fn check_shell(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if matches!(message, WM_DRAWITEM | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC)
            || (message == WM_TIMER && w == SAVE_FEEDBACK_TIMER)
            || (message == WM_COMMAND && ((0x1010..=0x1028).contains(&(w & 0xffff))
                || w & 0xffff == SAVE_APPLY))
        {
            window_proc(window, message, w, l)
        } else {
            DefWindowProcW(window, message, w, l)
        }
    }

    unsafe {
        let instance = GetModuleHandleW(null());
        let name = wide("RedlineCommanderDashboardCheck");
        let class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            lpfnWndProc: Some(check_shell),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let root = CreateWindowExW(
            0, name.as_ptr(), null(), WS_POPUP, 0, 0, 1044, 718,
            null_mut(), null_mut(), instance, null(),
        );
        if root.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let result = (|| {
            let controls = Controls::new(root)?;
            let dashboard = controls.dashboard;
            ACTIVE_PAGE.set(COOLING);
            CONTROLS.with(|slot| slot.replace(Some(controls)));
            CONTROLS.with_borrow(|slot| -> Result<()> {
                let controls = slot.as_ref().ok_or("No dashboard controls")?;
                ACTIVE_PAGE.set(LIGHTING);
                controls.set_page(LIGHTING);
                let is_shown = |control: HWND| GetWindowLongW(control, GWL_STYLE) as u32 & WS_VISIBLE != 0;
                let scope = controls.lighting.scope(LIGHTING);
                if !(0..7).all(|index| {
                    let swatch = GetDlgItem(dashboard, (PICK_COLOR + index) as i32);
                    if !scope[index] { return swatch.is_null() || !is_shown(swatch); }
                    !controls.colors[index].is_null() && !swatch.is_null()
                        && is_shown(swatch) && IsWindowEnabled(swatch) != 0
                }) || !GetDlgItem(dashboard, 187).is_null() || !GetDlgItem(dashboard, 195).is_null() {
                    return Err("Mobo Lighting did not show a single runtime editor".into());
                }
                ACTIVE_PAGE.set(COOLING);
                if controls.commander().is_some() {
                    return Err("Commander loaded before Cooling was opened".into());
                }
                let bridge = controls.commander
                    .get_or_init(|| commander_bridge::Bridge::new(dashboard))
                    .as_ref().ok_or("No Commander DLL or compatible UI")?;
                panels::scale::capture_new_children(dashboard);
                bridge.show_with_flag(2)?;
                let read = GetDlgItem(dashboard, 0x1037);
                if read.is_null() || GetWindowLongW(read, GWL_STYLE) as u32 & WS_VISIBLE != 0 {
                    return Err("Read sensors must be hidden until a compatible controller is found".into());
                }
                let card = GetDlgItem(dashboard, 0x1010);
                if card.is_null() {
                    return Err("No Commander fan card".into());
                }

                SendMessageW(dashboard, WM_COMMAND, 0x1024, 0);
                let input = GetDlgItem(dashboard, 0x102f);
                if input.is_null() || GetWindowLongW(input, GWL_STYLE) as u32 & WS_VISIBLE == 0 {
                    return Err("Fixed % did not show its numeric input".into());
                }
                SetFocus(input);
                let mut gui = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                if GetFocus() != input || GetGUIThreadInfo(GetCurrentThreadId(), &mut gui) == 0
                    || gui.hwndCaret != input || gui.rcCaret.right <= gui.rcCaret.left
                    || gui.rcCaret.bottom <= gui.rcCaret.top
                {
                    return Err("Focused Fixed % input does not own a native caret".into());
                }
                SendMessageW(input, WM_CHAR, 1, 0);
                SendMessageW(input, WM_CHAR, b'6' as usize, 0);
                SendMessageW(input, WM_CHAR, b'0' as usize, 0);
                let plan = bridge.plan()?;
                if plan[0] != 4 || plan[12] != 60 {
                    return Err("Editing Fixed % did not update the exported plan".into());
                }
                bridge.import_plan(plan)?;
                let view = GetDlgItem(dashboard, 0x1028);
                if GetWindowLongW(input, GWL_STYLE) as u32 & WS_VISIBLE != 0 || text(view) != "Preview" {
                    return Err("Import left the Fixed % editor on top of the live graph".into());
                }

                let screen = GetDC(root);
                let dc = CreateCompatibleDC(screen);
                let bitmap = CreateCompatibleBitmap(screen, 1044, 718);
                let previous = SelectObject(dc, bitmap);
                let drawing = (|| -> Result<()> {
                    let item = DRAWITEMSTRUCT {
                        CtlType: ODT_BUTTON,
                        CtlID: 0x1010,
                        itemID: 0,
                        itemAction: ODA_DRAWENTIRE,
                        hwndItem: card,
                        hDC: dc,
                        rcItem: RECT { left: 0, top: 0, right: 158, bottom: 82 },
                        ..Default::default()
                    };
                    if !bridge.paint_item(&item) {
                        return Err("The bridge did not paint the real fan control id".into());
                    }
                    for sensor in [0x1016, 0x1017] {
                        bridge.command(sensor)?;
                        bridge.command(0x1028)?;
                        if GetWindowLongW(view, GWL_STYLE) as u32 & WS_VISIBLE != 0 || text(view) != "Preview"
                            || !bridge.paint(dc as u64, [0, 0, 1044, 718])
                        {
                            return Err("Pump and Coolant must stay on live history when sent the Preview command".into());
                        }
                    }
                    bridge.command(0x1010)?;
                    for (width, height) in [(1044, 718), (780, 540), (1044, 718)] {
                        SetWindowPos(root, null_mut(), 0, 0, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
                        relayout(root);
                        let footer = GetDlgItem(root, SAVE_APPLY as i32);
                        if footer.is_null() || GetWindow(root, GW_CHILD) != footer
                            || GetWindowLongW(footer, GWL_STYLE) as u32 & WS_VISIBLE == 0
                        {
                            return Err("Cooling Save and apply is missing from the top of the shell".into());
                        }
                        SendMessageW(root, WM_COMMAND, SAVE_APPLY, footer as isize);
                        if text(GetDlgItem(dashboard, 0x1036)) != "No supported controller detected."
                            || text(footer) != SAVE_APPLY_LABEL
                        {
                            return Err("A rejected Cooling save did not preserve the default footer label".into());
                        }
                        confirm_saved(root, MOUSEPAD);
                        if text(footer) != SAVE_APPLY_LABEL {
                            return Err("A save from another page changed the Cooling footer".into());
                        }
                        confirm_saved(root, COOLING);
                        if text(footer) != SAVED_LABEL {
                            return Err("The shared footer did not confirm the save".into());
                        }
                        SendMessageW(root, WM_TIMER, SAVE_FEEDBACK_TIMER, 0);
                        if text(footer) != SAVED_LABEL {
                            return Err("A stale timer cleared save confirmation early".into());
                        }
                        SAVED_UNTIL.set(Some(Instant::now()));
                        SendMessageW(root, WM_TIMER, SAVE_FEEDBACK_TIMER, 0);
                        if text(footer) != SAVE_APPLY_LABEL {
                            return Err("The shared footer label did not reset".into());
                        }
                        SendMessageW(dashboard, WM_COMMAND, 0x1010, card as isize);
                        SendMessageW(dashboard, WM_TIMER, bridge.timer_id(), 0);
                        SendMessageW(dashboard, WM_PRINTCLIENT, dc as usize, PRF_CLIENT as isize);
                        SendMessageW(dashboard, WM_DRAWITEM, item.CtlID as usize, (&raw const item) as isize);
                    }
                    Ok(())
                })();
                SelectObject(dc, previous);
                DeleteObject(bitmap);
                DeleteDC(dc);
                ReleaseDC(root, screen);
                drawing?;
                let footer = GetDlgItem(root, SAVE_APPLY as i32);
                let started = Instant::now();
                let timeout = Duration::from_millis(u64::from(SAVE_FEEDBACK_MS) + 1_000);
                confirm_saved(root, COOLING);
                while text(footer) == SAVED_LABEL && started.elapsed() < timeout {
                    let mut message = MSG::default();
                    if PeekMessageW(&mut message, root, WM_TIMER, WM_TIMER, PM_REMOVE) != 0 {
                        DispatchMessageW(&message);
                    } else {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
                if text(footer) != SAVE_APPLY_LABEL
                    || started.elapsed() < Duration::from_millis(u64::from(SAVE_FEEDBACK_MS))
                    || started.elapsed() >= timeout
                {
                    return Err("The shared footer did not restore its label after the confirmation interval".into());
                }
                bridge.show_with_flag(0)?;
                bridge.show_with_flag(2)?;
                Ok(())
            })
        })();
        release_controls(root);
        DestroyWindow(root);
        result
    }
}
