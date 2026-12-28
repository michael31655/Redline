use super::{appearance, control, set_text, text, wide, KEYBOARD, MACROS, MOUSE};
use crate::{
    devices::{self, KeyColors, KEY_COUNT},
    format_color, parse_color, Color, Result,
};
use std::{
    cell::{Cell, RefCell},
    io,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::DRAWITEMSTRUCT,
        Input::KeyboardAndMouse::{GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_CONTROL},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

pub(crate) mod macros;
pub(super) use macros::validate_macros;
pub(super) mod mouse_art;
mod resize_preview;
pub(super) mod scale;
pub(crate) mod naga;
pub use macros::{game_changed, install_saved_macros, play_pending, queue_macro, stop_watching_games, GAME_CHANGED, MACRO_TIMER};
pub use macros::{stop_playback, RECORDING_DONE, RECORDING_TIMER, STOP_SHORTCUT};

pub fn finish_recording() {
    let Some((window, steps)) = macros::recording_done() else { return };
    PANELS.with(|panels| {
        if let Some(Panel { page: Page::Macros(page), .. }) =
            panels.borrow().iter().find(|panel| panel.window == window)
        {
            page.append_recording(steps);
        }
    });
}
pub(super) use naga::active_tab as active_mouse_tab;

const KEY_BASE: usize = 1000;
const FILL: usize = 401;
const LOCAL_LOAD: usize = 402;
const LOCAL_SAVE: usize = 403;
const RESTORE_HARDWARE: usize = 410;
const PAINT_SELECTION: usize = 411;
const PICK_KEY_COLOR: usize = 412;
pub(crate) const SAVE_KEY_SETTINGS: usize = 413;
const PAINT_VALUE: i32 = 415;
const KEYBOARD_DOWN: u32 = WM_APP + 1;
const KEY_GRID_ID: i32 = 414;
const KEY_GRID: RECT = RECT {
    left: 18,
    top: 187,
    right: 1146,
    bottom: 460,
};
const KEYBOARD_DESIGN_WIDTH: i32 = 1164;
const KEYBOARD_CARD_MARGIN: i32 = 8;
const KEYBOARD_FOOTER_HEIGHT: i32 = 164;

// NXP LED addresses for the K70 RGB MK.2 ANSI layout.
const ROWS: &[&[(&str, usize)]] = &[
    &[
        ("Profile", 0x7d),
        ("Light", 0x89),
        ("Lock", 8),
        ("Mute", 0x14),
        ("Stop", 0x20),
        ("Prev", 0x2c),
        ("Play", 0x38),
        ("Next", 0x44),
    ],
    &[
        ("Esc", 0),
        ("F1", 0xc),
        ("F2", 0x18),
        ("F3", 0x24),
        ("F4", 0x30),
        ("F5", 0x3c),
        ("F6", 0x48),
        ("F7", 0x54),
        ("F8", 0x60),
        ("F9", 0x6c),
        ("F10", 0x78),
        ("F11", 0x84),
        ("F12", 6),
        ("PrtSc", 0x12),
        ("ScrLk", 0x1e),
        ("Pause", 0x2a),
    ],
    &[
        ("`", 1),
        ("1", 0xd),
        ("2", 0x19),
        ("3", 0x25),
        ("4", 0x31),
        ("5", 0x3d),
        ("6", 0x49),
        ("7", 0x55),
        ("8", 0x61),
        ("9", 0x6d),
        ("0", 0x79),
        ("-", 0x85),
        ("=", 7),
        ("Bksp", 0x1f),
        ("Ins", 0x36),
        ("Home", 0x42),
        ("PgUp", 0x4e),
        ("Num", 0x50),
        ("N/", 0x5c),
        ("N*", 0x68),
        ("N-", 0x74),
    ],
    &[
        ("Tab", 2),
        ("Q", 0xe),
        ("W", 0x1a),
        ("E", 0x26),
        ("R", 0x32),
        ("T", 0x3e),
        ("Y", 0x4a),
        ("U", 0x56),
        ("I", 0x62),
        ("O", 0x6e),
        ("P", 0x7a),
        ("[", 0x86),
        ("]", 0x5a),
        ("\\", 0x66),
        ("Del", 0x2b),
        ("End", 0x37),
        ("PgDn", 0x43),
        ("N7", 9),
        ("N8", 0x15),
        ("N9", 0x21),
        ("N+", 0x80),
    ],
    &[
        ("Caps", 3),
        ("A", 0xf),
        ("S", 0x1b),
        ("D", 0x27),
        ("F", 0x33),
        ("G", 0x3f),
        ("H", 0x4b),
        ("J", 0x57),
        ("K", 0x63),
        ("L", 0x6f),
        (";", 0x7b),
        ("'", 0x87),
        ("Enter", 0x7e),
        ("N4", 0x39),
        ("N5", 0x45),
        ("N6", 0x51),
    ],
    &[
        ("LShift", 4),
        ("Z", 0x1c),
        ("X", 0x28),
        ("C", 0x34),
        ("V", 0x40),
        ("B", 0x4c),
        ("N", 0x58),
        ("M", 0x64),
        (",", 0x70),
        (".", 0x7c),
        ("/", 0x88),
        ("RShift", 0x4f),
        ("Up", 0x67),
        ("N1", 0x5d),
        ("N2", 0x69),
        ("N3", 0x75),
        ("NEnt", 0x8c),
    ],
    &[
        ("LCtrl", 5),
        ("LWin", 0x11),
        ("LAlt", 0x1d),
        ("Space", 0x35),
        ("RAlt", 0x59),
        ("RWin", 0x65),
        ("Menu", 0x71),
        ("RCtrl", 0x5b),
        ("Left", 0x73),
        ("Down", 0x7f),
        ("Right", 0x8b),
        ("N0", 0x81),
        ("N.", 0x8d),
    ],
];

struct KeyButton {
    window: HWND,
    name: &'static str,
    slot: usize,
    original: RECT,
    bounds: RECT,
}

struct DragSelection {
    origin: POINT,
    original: [bool; KEY_COUNT],
    additive: bool,
    moved: bool,
}

struct Keyboard {
    window: HWND,
    grid: HWND,
    colors: KeyColors,
    edited: bool,
    keys: Vec<KeyButton>,
    selected: [bool; KEY_COUNT],
    drag: Option<DragSelection>,
    paint: HWND,
    local: HWND,
    layout: KeyboardLayout,
    header_scale: i32,
    header_fonts: [usize; 3],
    help: HWND,
    selection_label: HWND,
    title: HWND,
    subtitle: HWND,
    local_label: HWND,
    local_hint: HWND,
    onboard_label: HWND,
    onboard_hint: HWND,
    status: HWND,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct KeyboardLayout {
    width: i32,
    grid_height: i32,
}

impl KeyboardLayout {
    fn new(width: i32, height: i32) -> Self {
        let ideal = (width * 273 / KEYBOARD_DESIGN_WIDTH).clamp(220, 310) + 16;
        Self { width, grid_height: ideal.min((height - KEY_GRID.top - KEYBOARD_FOOTER_HEIGHT).max(0)) }
    }

    fn grid(self) -> RECT {
        RECT {
            left: KEYBOARD_CARD_MARGIN,
            right: self.width - KEYBOARD_CARD_MARGIN,
            bottom: KEY_GRID.top + self.grid_height,
            ..KEY_GRID
        }
    }

    fn height(self) -> i32 {
        self.grid().bottom + KEYBOARD_FOOTER_HEIGHT
    }

    // Reserve the shell's Save and apply row even at minimum height. The
    // same geometry drives the card backgrounds and their child controls.
    fn profile_cards(self) -> [[i32; 4]; 2] {
        let top = self.grid().bottom + 8;
        let margin = 18;
        let gap = 12;
        let available = self.width - margin * 2 - gap;
        let left = available / 2;
        [[margin, top, left, 86], [margin + left + gap, top, available - left, 86]]
    }

    fn key(self, source: RECT) -> RECT {
        let grid = self.grid();
        // Leave a clickable gutter inside the grid at every window size.
        let horizontal = 28;
        let vertical = 18;
        let width = (grid.right - grid.left - 2 * horizontal).max(0);
        let height = (self.grid_height - 2 * vertical).max(0);
        let x = |x| grid.left + horizontal + (x - KEY_GRID.left) * width / (KEY_GRID.right - KEY_GRID.left);
        let y = |y| grid.top + vertical + (y - KEY_GRID.top) * height / (KEY_GRID.bottom - KEY_GRID.top);
        RECT { left: x(source.left), right: x(source.right), top: y(source.top), bottom: y(source.bottom) }
    }
}

enum Page {
    Keyboard(Box<Keyboard>),
    Mouse(Box<naga::MousePage>),
    Macros(macros::MacroPage),
}

struct Panel {
    window: HWND,

    status: HWND,
    page: Page,
}

thread_local! {
    static PANELS: RefCell<Vec<Panel>> = const { RefCell::new(Vec::new()) };
    static VIEWPORT: Cell<HWND> = const { Cell::new(null_mut()) };
}

// A direct child of the shell. Never share an ID with a navigation button.
pub const VIEWPORT_ID: i32 = 1451;

#[test]
fn viewport_is_distinct_from_every_shell_action() {
    for &(_, id, _) in &crate::modules::NAV {
        assert_ne!(id, VIEWPORT_ID as usize);
    }
    for id in [super::SAVE_APPLY, super::background::SETTINGS_ID, appearance::LABEL_SIDEBAR] {
        assert_ne!(id, VIEWPORT_ID as usize);
    }
}
const DASHBOARD_ID: i32 = 109;
pub const SIDEBAR_WIDTH: i32 = 217;
const CONTENT_WIDTHS: [i32; 2] = [710, 710];
const CONTENT_HEIGHTS: [i32; 2] = [725, 655];
const DASHBOARD_WIDTH: i32 = 760;
const DASHBOARD_HEIGHT: i32 = 725;
const WORKSPACE_WIDTH: i32 = 1368;
pub(super) const HEADER_X: i32 = 30;
pub(super) const HEADER_Y: i32 = 13;
pub(super) const CAPTION_Y: i32 = 64;

pub fn sidebar_width(client_width: i32) -> i32 {
    (72 + (client_width - 790).max(0) / 2).min(SIDEBAR_WIDTH)
}

pub fn release_view() {
    finish_recording();
    naga::clear_view();
    let viewport = VIEWPORT.replace(null_mut());
    if !viewport.is_null() {
        unsafe {
            let footer = GetDlgItem(GetParent(viewport), super::SAVE_APPLY as i32);
            if !footer.is_null() {
                DestroyWindow(footer);
            }
            DestroyWindow(viewport);
        }
    }
    PANELS.with(|panels| panels.borrow_mut().shrink_to_fit());
}

fn viewport(owner: HWND) -> Result<HWND> {
    let viewport = VIEWPORT.get();
    if viewport.is_null() {
        let window = child(
            owner,
            "RgbToolViewport",
            "",
            VIEWPORT_ID,
            WS_CLIPCHILDREN,
            Some(viewport_proc),
        )?;
        VIEWPORT.set(window);
        Ok(window)
    } else {
        Ok(viewport)
    }
}

pub fn create_dashboard(owner: HWND) -> Result<HWND> {
    let viewport = viewport(owner)?;
    child(viewport, "RedlineDashboard", "", DASHBOARD_ID, WS_CLIPCHILDREN, Some(super::dashboard_proc))
}

pub fn select_mouse_tab(owner: HWND, tab: usize) {
    if let Ok(viewport) = viewport(owner) {
        unsafe { SendMessageW(GetDlgItem(viewport, MOUSE as i32), WM_COMMAND, tab, 0) };
    }
}

pub fn save_editor(page: usize, command: usize) -> bool {
    let panel = unsafe { GetDlgItem(VIEWPORT.get(), page as i32) };
    !panel.is_null() && unsafe { SendMessageW(panel, WM_COMMAND, command, 0) == 1 }
}

pub fn show(owner: HWND, kind: usize, base: Color) -> Result<()> {
    let viewport = viewport(owner)?;
    if !super::is_editor_page(kind) {
        unsafe { select_panel(viewport, DASHBOARD_ID) };
        return Ok(());
    }
    let titles = ["K70 keyboard profiles", "Naga Trinity DPI", "Macros"];
    let index = kind - KEYBOARD;
    let existing = unsafe { GetDlgItem(viewport, kind as i32) };
    let active = if existing.is_null() {
        let window = child(
            viewport,
            "RgbToolPanel",
            titles[index],
            kind as i32,
            WS_CLIPCHILDREN,
            Some(panel_proc),
        )?;
        let panel = match kind {
            KEYBOARD => match keyboard_page(window, base, devices::load_keys(0).unwrap_or([base; KEY_COUNT])) {
                Ok(panel) => panel,
                Err(error) => {
                    unsafe { DestroyWindow(window) };
                    return Err(error);
                }
            },
            MOUSE => mouse_page(window),
            MACROS => macro_page(window),
            _ => unreachable!(),
        };
        if kind != KEYBOARD {
            scale::capture_children(window);
        }
        PANELS.with(|panels| panels.borrow_mut().push(panel));
        window
    } else {
        existing
    };
    unsafe { select_panel(viewport, GetDlgCtrlID(active)) };
    Ok(())
}

unsafe fn select_panel(viewport: HWND, active: i32) {
    for id in [KEYBOARD as i32, MOUSE as i32, MACROS as i32, DASHBOARD_ID] {
        let window = unsafe { GetDlgItem(viewport, id) };
        if !window.is_null() && shown_in_parent(window) != (id == active) {
            unsafe { ShowWindow(window, if id == active { SW_SHOWNA } else { SW_HIDE }) };
        }
    }
    if !shown_in_parent(viewport) {
        unsafe { ShowWindow(viewport, SW_SHOW) };
    }
}

// IsWindowVisible also considers hidden ancestors, including during startup.
fn shown_in_parent(window: HWND) -> bool {
    unsafe { GetWindowLongW(window, GWL_STYLE) as u32 & WS_VISIBLE != 0 }
}

fn child(parent: HWND, class: &str, title: &str, id: i32, style: u32, procedure: WNDPROC) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = wide(class);
        let registration = WNDCLASSW {
            lpfnWndProc: procedure,
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: appearance::background(),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&registration);
        let window = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class.as_ptr(),
            wide(title).as_ptr(),
            WS_CHILD | WS_CLIPSIBLINGS | style,
            0,
            0,
            0,
            0,
            parent,
            id as isize as _,
            instance,
            null(),
        );
        if window.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        Ok(window)
    }
}

pub fn layout(owner: HWND, kind: usize) {
    let viewport = VIEWPORT.get();
    if viewport.is_null() {
        return;
    }
    let mut bounds = RECT::default();
    unsafe {
        if GetClientRect(owner, &mut bounds) == 0 {
            return;
        }
        let sidebar = sidebar_width(bounds.right);
        let available = (bounds.right - sidebar, bounds.bottom);
        if available.0 <= 0 || available.1 <= 0 {
            return;
        }
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW;
        SetWindowPos(
            viewport,
            null_mut(),
            sidebar,
            0,
            available.0,
            available.1,
            flags,
        );

        let editor = super::is_editor_page(kind);
        let active = GetDlgItem(viewport, if editor { kind as i32 } else { DASHBOARD_ID });
        if active.is_null() {
            return;
        }
        save_apply(owner, kind, [bounds.right, bounds.bottom]);
        let gutter = if editor { 0 } else { SIDEBAR_WIDTH };
        let (page_x, width, height, percent) = page_extent(kind, available);
        let cooling = kind == super::COOLING;
        if cooling && super::LIVE_RESIZE.get()
            && resize_preview::arrange(viewport, active, page_x, width, height)
        {
            return;
        }
        SetWindowPos(
            active,
            null_mut(),
            page_x - gutter,
            0,
            width + gutter,
            height,
            flags,
        );

        if kind == KEYBOARD {
            with_keyboard(active, |keyboard| {
                keyboard.resize(KeyboardLayout::new(width, height), percent)
            });
        } else {
            let positions = if kind == MOUSE {
                PANELS.with(|panels| {
                    panels
                        .borrow()
                        .iter()
                        .find_map(|panel| match &panel.page {
                            Page::Mouse(mouse) if panel.window == active => {
                                Some(mouse.layout_positions())
                            }
                            _ => None,
                        })
                        .unwrap_or_default()
                })
            } else {
                Vec::new()
            };
            scale::layout(active, percent, gutter, &positions);
        }
        resize_preview::finish(active, cooling);
    }
}

pub fn showing_resize_preview() -> bool {
    resize_preview::active()
}

/// Anchor the action to the shell so its paint and click messages reach the
/// same window procedure regardless of which editor is in the viewport.
fn save_apply(owner: HWND, page: usize, client: [i32; 2]) {
    let button = unsafe { GetDlgItem(owner, super::SAVE_APPLY as i32) };
    if super::save_apply_command(page).is_some() {
        let rect = appearance::save_apply_rect(client);
        let button = if button.is_null() {
            control(owner, "BUTTON", super::save_label(page), WS_TABSTOP, rect, super::SAVE_APPLY)
        } else {
            button
        };
        let [x, y, width, height] = rect;
        let enabled = super::footer_available(page);
        unsafe {
            if (GetWindowLongW(button, GWL_STYLE) as u32 & WS_DISABLED == 0) != enabled {
                windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button, i32::from(enabled));
            }
            SetWindowPos(button, HWND_TOP, x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    } else if !button.is_null() && shown_in_parent(button) {
        unsafe { ShowWindow(button, SW_HIDE) };
    }
}

fn page_extent(kind: usize, (width, height): (i32, i32)) -> (i32, i32, i32, i32) {
    let workspace = width.min(WORKSPACE_WIDTH);
    let left = (width - workspace) / 2;
    let percent = (workspace * 100 / super::cooling::DESIGN_WIDTH)
        .min(height * 100 / DASHBOARD_HEIGHT.max(super::cooling::DESIGN_HEIGHT))
        .clamp(1, 100);
    let (base_width, base_height) = match kind {
        KEYBOARD => {
            let layout = KeyboardLayout::new(workspace, height);
            return (left, layout.width, layout.height(), percent);
        }
        super::COOLING => (super::cooling::DESIGN_WIDTH, super::cooling::DESIGN_HEIGHT),
        super::background::SETTINGS_ID => (DASHBOARD_WIDTH, 656),
        super::game_profiles::PAGE => (DASHBOARD_WIDTH, 529),
        page if super::headset::is_page(page) => (DASHBOARD_WIDTH, 635),
        MOUSE | MACROS => (CONTENT_WIDTHS[kind - MOUSE], CONTENT_HEIGHTS[kind - MOUSE]),
        _ => (DASHBOARD_WIDTH, DASHBOARD_HEIGHT),
    };
    (left, (base_width * percent + 99) / 100, (base_height * percent + 99) / 100, percent)
}

unsafe extern "system" fn viewport_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_NCDESTROY {
        VIEWPORT.set(null_mut());
    }
    unsafe { DefWindowProcW(window, message, w, l) }
}

// Focus and double-click notifications must not reload the current draft.
fn is_panel_action(id: usize, notification: usize) -> bool {
    match id {
        macros::PICK | macros::PICK_STEP | naga::BUTTON_PICK => notification == LBN_SELCHANGE as usize,
        macros::STEP_KIND | naga::MAP_VIEW | naga::DPI_COUNT | naga::DPI_ACTIVE => notification == CBN_SELCHANGE as usize,
        _ => notification == BN_CLICKED as usize && (
            matches!(id, FILL..SAVE_KEY_SETTINGS | KEY_BASE..=1143 | naga::SAVE_HOTKEY_SETTINGS
                | naga::REPLACE_INPUT | naga::OPEN_ASSIGNMENT | naga::CLOSE_ASSIGNMENT)
            || naga::MOUSE_COMMANDS.contains(&id)
            || naga::MAP_BUTTONS.contains(&id)
            || macros::COMMANDS.contains(&id)
        ),
    }
}

#[test]
fn focus_changes_cannot_reload_a_panel_draft() {
    for id in [macros::PICK, macros::PICK_STEP, naga::BUTTON_PICK] {
        assert!(is_panel_action(id, LBN_SELCHANGE as usize));
        for notification in [LBN_SETFOCUS, LBN_KILLFOCUS, LBN_DBLCLK] {
            assert!(!is_panel_action(id, notification as usize));
        }
    }
    for id in [macros::STEP_KIND, naga::MAP_VIEW, naga::DPI_COUNT, naga::DPI_ACTIVE] {
        assert!(is_panel_action(id, CBN_SELCHANGE as usize));
        assert!(!is_panel_action(id, CBN_KILLFOCUS as usize));
        assert!(!is_panel_action(id, CBN_DROPDOWN as usize));
    }
    for id in [macros::SAVE, macros::DELETE, naga::REPLACE_INPUT, PICK_KEY_COLOR, KEY_BASE] {
        assert!(is_panel_action(id, BN_CLICKED as usize));
        assert!(!is_panel_action(id, BN_SETFOCUS as usize));
    }
}

unsafe extern "system" fn panel_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN | WM_CTLCOLORLISTBOX => {
            appearance::paint(message, w, l as HWND)
        }
        WM_ERASEBKGND => 1,
        WM_PAINT | WM_PRINTCLIENT => {
            appearance::paint_client(window, message, w, |dc| {
                if unsafe { GetDlgCtrlID(window) } == MOUSE as i32 {
                    appearance::paint_buffered(window, dc, |dc| paint_panel(window, dc));
                } else {
                    paint_panel(window, dc);
                }
            })
        }
        WM_DRAWITEM if l != 0 => {
            let item = unsafe { &*(l as *const DRAWITEMSTRUCT) };
            if naga::DPI_NAMES.contains(&(item.CtlID as usize)) && unsafe { GetDlgCtrlID(window) } == MOUSE as i32 {
                naga::draw_profile_name(item);
            } else if item.CtlID as usize == PICK_KEY_COLOR {
                appearance::color_button(item, parse_color(&text(unsafe { GetDlgItem(window, PAINT_VALUE) })).ok());
            } else if !super::fields::draw_combo_item(item) {
                appearance::draw_button(item);
            }
            1
        }
        WM_LBUTTONDOWN | KEYBOARD_DOWN => {
            let origin = mouse_point(l);
            if message == WM_LBUTTONDOWN && unsafe { GetDlgCtrlID(window) } == MOUSE as i32
                && naga::focus_dpi_border(window, origin)
            {
                return 0;
            }
            if message == WM_LBUTTONDOWN && PANELS.with(|stored| {
                stored.try_borrow_mut().ok().and_then(|mut panels| {
                    panels.iter_mut().find(|panel| panel.window == window).map(|panel| {
                        if let Page::Mouse(page) = &mut panel.page {
                            page.pick_picture(scale::logical_point(window, origin))
                        } else {
                            false
                        }
                    })
                }).unwrap_or(false)
            }) {
                return 0;
            }
            let mut started = false;
            with_keyboard(window, |keyboard| {
                if contains(keyboard.layout.grid(), origin) {
                    keyboard.drag = Some(DragSelection {
                        origin,
                        original: keyboard.selected,
                        additive: w & 8 != 0,
                        moved: false,
                    });
                    started = true;
                }
            });
            if started {
                unsafe { SetCapture(window) };
            }
            unsafe { DefWindowProcW(window, message, w, l) }
        }
        WM_MOUSEMOVE => {
            with_keyboard(window, |keyboard| {
                keyboard.update_drag(mouse_point(l), false)
            });
            0
        }
        WM_LBUTTONUP => {
            let mut had_drag = false;
            with_keyboard(window, |keyboard| {
                had_drag = keyboard.drag.is_some();
                keyboard.update_drag(mouse_point(l), true);
                keyboard.drag = None;
            });
            if had_drag {
                unsafe { ReleaseCapture() };
            }
            0
        }
        WM_CAPTURECHANGED => {
            with_keyboard(window, |keyboard| keyboard.drag = None);
            0
        }
        WM_HSCROLL if l != 0 => {
            naga::slide_dpi(window, l as HWND);
            0
        }
        WM_COMMAND if w == SAVE_KEY_SETTINGS => {
            save_keyboard(window);
            // The footer confirms only on completion.
            0
        }
        WM_COMMAND if (naga::DPI_FIELDS.contains(&(w & 0xffff)) && w >> 16 == EN_CHANGE as usize)
            || (w == naga::DPI_STARTUP && unsafe { GetDlgCtrlID(window) } == MOUSE as i32) => {
            if super::active_page() == MOUSE {
                super::clear_saved(unsafe { GetAncestor(window, GA_ROOT) });
            }
            if w != naga::DPI_STARTUP { naga::sync_dpi_editor(window, w & 0xffff); }
            0
        }
        WM_COMMAND if matches!(w, super::MOUSE_LIGHTING | super::MOUSEPAD) => {
            unsafe { PostMessageW(GetAncestor(window, GA_ROOT), WM_COMMAND, w & 0xffff, 0) };
            0
        }
        WM_COMMAND if is_panel_action(w & 0xffff, w >> 16) =>
        {
            PANELS.with(|stored| {
                let mut panels = stored.borrow_mut();
                let Some(panel) = panels.iter_mut().find(|panel| panel.window == window) else { return 0 };
                if matches!(w & 0xffff, naga::DPI_COUNT | naga::DPI_ACTIVE) && super::active_page() == MOUSE {
                    super::clear_saved(unsafe { GetAncestor(window, GA_ROOT) });
                }
                let result = panel.handle(w & 0xffff);
                // The DPI worker owns success feedback after readback.
                let saved = result.is_ok() && w & 0xffff != naga::SAVE_DPI_SETTINGS;
                let detail = result.unwrap_or_else(|error| error.to_string());
                if !detail.is_empty() && !panel.status.is_null() {
                    set_text(panel.status, &detail);
                }
                isize::from(saved)
            })
        }
        WM_DESTROY => {
            PANELS.with(|stored| stored.borrow_mut().retain(|panel| panel.window != window));
            0
        }
        WM_NCDESTROY => {
            scale::forget(window);
            unsafe { DefWindowProcW(window, message, w, l) }
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

fn label(window: HWND, value: &str, bounds: [i32; 4]) -> HWND {
    control(window, "STATIC", value, 0, bounds, 0)
}

fn caption(window: HWND, value: &str, bounds: [i32; 4], kind: usize) -> HWND {
    control(window, "STATIC", value, 0, bounds, kind)
}

fn edit(window: HWND, value: &str, bounds: [i32; 4]) -> HWND {
    control(
        window,
        "EDIT",
        value,
        WS_TABSTOP | ES_AUTOHSCROLL as u32,
        bounds,
        0,
    )
}

fn button(window: HWND, value: &str, bounds: [i32; 4], id: usize) {
    control(window, "BUTTON", value, WS_TABSTOP, bounds, id);
}

fn selector(window: HWND, bounds: [i32; 4]) -> HWND {
    let field = control(
        window,
        "COMBOBOX",
        "",
        WS_TABSTOP | CBS_DROPDOWNLIST as u32,
        bounds,
        0,
    );
    for name in ["Slot 1", "Slot 2", "Slot 3"] {
        unsafe { SendMessageW(field, CB_ADDSTRING, 0, wide(name).as_ptr() as isize) };
    }
    unsafe { SendMessageW(field, CB_SETCURSEL, 0, 0) };
    field
}

fn keyboard_page(window: HWND, base: Color, colors: KeyColors) -> Result<Panel> {
    let title = label(window, "KEYBOARD", [HEADER_X, HEADER_Y, 280, 48]);
    appearance::title(title);
    let subtitle = caption(
        window,
        "Corsair K70 RGB MK.2",
        [HEADER_X, CAPTION_Y, 280, 21],
        appearance::LABEL_MUTED,
    );
    let help = caption(
        window,
        "Drag to select keys. Ctrl adds to the selection.",
        [27, 83, 315, 22],
        appearance::LABEL_MUTED,
    );
    let selection_label = caption(
        window, "0 selected", [469, 127, 133, 26], appearance::LABEL_SECTION,
    );
    let paint = control(window, "EDIT", &format_color(Some(base)), 0, [0; 4], PAINT_VALUE as usize);
    unsafe { ShowWindow(paint, SW_HIDE) };
    button(window, "Choose color", appearance::color_rect(27, appearance::TAB_ROW_Y), PICK_KEY_COLOR);
    button(window, "Paint selection", [179, 123, 142, 34], PAINT_SELECTION);
    button(window, "Fill keyboard", [333, 123, 120, 34], FILL);
    // The grid paints through its transparent native buttons. They retain
    // tab order, accessible labels, and normal keyboard activation.
    let grid = child(
        window,
        "RedlineKeyGrid",
        "",
        KEY_GRID_ID,
        WS_VISIBLE,
        Some(key_grid_proc),
    )?;
    let mut keys = Vec::new();
    for (row, layout) in ROWS.iter().enumerate() {
        let mut x = 24;
        for (column, &(name, led)) in layout.iter().enumerate() {
            let (next, width, height) = key_bounds(row, column, name, x);
            let y = 193 + row as i32 * 37;
            let height = height - if height == 73 { 4 } else { 2 };
            let key = unsafe {
                CreateWindowExW(
                    WS_EX_TRANSPARENT,
                    windows_sys::core::w!("BUTTON"),
                    wide(name).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                    next - KEY_GRID.left,
                    y - KEY_GRID.top,
                    width,
                    height,
                    grid,
                    (KEY_BASE + led) as _,
                    GetModuleHandleW(null()),
                    null(),
                )
            };
            if key.is_null() {
                return Err(io::Error::last_os_error().into());
            }
            if unsafe { SetWindowSubclass(key, Some(key_mouse), 1, window as usize) } == 0 {
                return Err(io::Error::other("Could not attach keyboard input").into());
            }
            let bounds = RECT {
                left: next,
                top: y,
                right: next + width,
                bottom: y + height,
            };
            keys.push(KeyButton {
                window: key,
                name,
                slot: led,
                original: bounds,
                bounds,
            });
            x = next + width + 4;
        }
    }
    // The initial layout pass positions both cards against the actual grid.
    let heading = |title| caption(window, title, [0, 0, 260, 20], appearance::LABEL_CARD_HEADING);
    let hint = |text| caption(window, text, [0, 0, 260, 19], appearance::LABEL_CARD_MUTED);
    let local_label = heading("Local profiles");
    let local_hint = hint("Save and load colors on this PC.");
    let local = selector(window, [0, 0, 108, 140]);
    button(window, "Load", [0, 0, 72, 32], LOCAL_LOAD);
    button(window, "Save", [0, 0, 72, 32], LOCAL_SAVE);
    let onboard_label = heading("Onboard presets");
    let onboard_hint = hint("Switch slots with the Profile key.");
    button(window, "Use onboard lighting", [0, 0, 235, 32], RESTORE_HARDWARE);
    let status = caption(window, "", [0, 0, 400, 40], appearance::LABEL_STATUS);
    Ok(Panel {
        window,
        status,
        page: Page::Keyboard(Box::new(Keyboard {
            window,
            grid,
            colors,
            edited: false,
            keys,
            selected: [false; KEY_COUNT],
            drag: None,
            paint,
            local,
            layout: KeyboardLayout::new(0, 0),
            header_scale: 100,
            header_fonts: [title, subtitle, unsafe { GetDlgItem(window, PICK_KEY_COLOR as i32) }].map(|hwnd| unsafe { SendMessageW(hwnd, WM_GETFONT, 0, 0) as usize }),
            help,
            selection_label,
            title,
            subtitle,
            local_label,
            local_hint,
            onboard_label,
            onboard_hint,
            status,
        })),
    })
}

fn key_bounds(row: usize, column: usize, name: &str, x: i32) -> (i32, i32, i32) {
    let nav_start = [usize::MAX, 13, 14, 14, usize::MAX, 12, 8][row];
    let pad_start = [usize::MAX, usize::MAX, 17, 17, 13, 13, 11][row];
    let start = if column >= pad_start {
        940 + (column - pad_start) as i32 * 49
    } else if row == 5 && column == nav_start {
        824
    } else if column >= nav_start {
        775 + (column - nav_start) as i32 * 49
    } else {
        match (row, column) {
            (0, 3) => 776,
            (1, 1) => 111,
            (1, 5) | (1, 9) => x + 14,
            _ => x,
        }
    };
    let width = match (row, name) {
        (0, "Profile") => 108,
        (0, "Light" | "Lock") => 68,
        (0, _) => 67,
        (2, "Bksp") => 94,
        (3, "Tab" | "\\") => 69,
        (4, "Caps") => 81,
        (4, "Enter") => 106,
        (5, "LShift") => 97,
        (5, "RShift") => 136,
        (6, "Space") => 305,
        (6, "N0") => 94,
        (6, "N.") => return (1038, 45, 34),
        (6, "LCtrl" | "LWin" | "LAlt" | "RAlt" | "RWin" | "Menu" | "RCtrl") => 55,
        _ => 45,
    };
    let height = if matches!(name, "N+" | "NEnt") {
        73
    } else {
        34
    };
    (start, width, height)
}

fn mouse_page(window: HWND) -> Panel {
    Panel {
        window,
        status: null_mut(),
        page: Page::Mouse(Box::new(naga::MousePage::new(window))),
    }
}

fn macro_page(window: HWND) -> Panel {
    Panel {
        window,
        status: null_mut(),
        page: Page::Macros(macros::MacroPage::new(window)),
    }
}

fn selected(field: HWND) -> u8 {
    let index = unsafe { SendMessageW(field, CB_GETCURSEL, 0, 0) };
    if (0..3).contains(&index) {
        index as u8 + 1
    } else {
        1
    }
}

pub fn save_open_editors() -> Result<()> {
    PANELS.with(|panels| {
        let mut panels = panels.borrow_mut();
        for panel in panels.iter() {
            if let Page::Macros(page) = &panel.page {
                page.save_draft()?;
            }
        }
        for panel in panels.iter_mut() {
            match &mut panel.page {
                Page::Keyboard(page) if page.edited => page.save_colors()?,
                Page::Mouse(page) => page.save_draft()?,
                _ => {}
            }
        }
        Ok(())
    })
}

impl Panel {
    fn handle(&mut self, command: usize) -> Result<String> {
        match &mut self.page {
            Page::Keyboard(page) => page.handle(command),
            Page::Mouse(page) => page.handle(command)
                .inspect_err(|error| page.report(&error.to_string()))
                .map(|()| String::new()),
            Page::Macros(page) => page.handle(command).map(|()| String::new()),
        }
    }
}

fn save_keyboard(window: HWND) {
    let Some((colors, status)) = PANELS.with_borrow(|panels| {
        let panel = panels.iter().find(|panel| panel.window == window)?;
        let Page::Keyboard(page) = &panel.page else { return None };
        Some((page.colors, panel.status))
    }) else { return };
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    let revision = super::save_revision();
    let task = super::work::editor(root, move || {
        super::color_picker::settle();
        devices::save_keys(0, &colors)?;
        devices::put_file("keyboard-mode.txt", "keys")?;
        super::profile_backup::save_section(super::profile_backup::Section::Keyboard)?;
        Ok(match write_key_colors(&colors) {
            Ok(()) => "Keyboard profile saved and applied.".into(),
            Err(error) => format!("Keyboard profile saved. Apply failed: {error}"),
        })
    }, move |root, result| {
        if let Err(error) = &result {
            crate::settings::log("keyboard-save", &error.to_string());
        }
        if super::save_revision() != revision || super::active_page() != KEYBOARD { return; }
        PANELS.with_borrow_mut(|panels| {
            for panel in panels {
                if let Page::Keyboard(page) = &mut panel.page {
                    if result.is_ok() && page.colors == colors {
                        page.edited = false;
                        super::confirm_saved(root, KEYBOARD);
                    }
                    set_text(panel.status, &result.unwrap_or_else(|error| error.to_string()));
                    break;
                }
            }
        });
    });
    set_text(status, &task.map_or_else(|error| error.to_string(), |_| "Saving keyboard lighting…".into()));
}

fn write_key_colors(colors: &KeyColors) -> Result<()> {
    devices::write_keys(colors)
}

fn preview_keys(colors: KeyColors) {
    super::color_picker::preview(move || { let _ = write_key_colors(&colors); });
}

impl Keyboard {
    fn save_colors(&mut self) -> Result<()> {
        devices::save_keys(0, &self.colors)?;
        devices::put_file("keyboard-mode.txt", "keys")?;
        self.edited = false;
        Ok(())
    }

    fn handle(&mut self, command: usize) -> Result<String> {
        let message = match command {
            KEY_BASE..=1143 => {
                let slot = command - KEY_BASE;
                let additive = unsafe { GetKeyState(i32::from(VK_CONTROL)) } < 0;
                let mut selected = if additive {
                    self.selected
                } else {
                    [false; KEY_COUNT]
                };
                selected[slot] = !additive || !self.selected[slot];
                self.select(selected);
                return Ok(String::new());
            }
            PAINT_SELECTION => {
                if !self.selected.iter().any(|&key| key) {
                    return Err("Select one or more keys first.".into());
                }
                let color = parse_color(&text(self.paint))?;
                self.edited = true;
                for (entry, selected) in self.colors.iter_mut().zip(self.selected) {
                    if selected {
                        *entry = color;
                    }
                }
                format!("Painted {} selected keys.", self.selection_count())
            }
            PICK_KEY_COLOR => {
                let owner = unsafe { GetAncestor(self.paint, GA_ROOT) };
                let colors = self.colors;
                let selected = self.selected;
                let panel = self.window as usize;
                super::color_picker::open(owner, self.paint, "Keyboard color", super::color_picker::Callbacks {
                    preview: Box::new(move |color| {
                        if selected.contains(&true) {
                            preview_keys(std::array::from_fn(|key| if selected[key] { color } else { colors[key] }));
                        }
                    }),
                    finish: Box::new(move |choice| {
                        let panel = panel as HWND;
                        if choice.is_some() {
                            super::invalidate_control(panel, PICK_KEY_COLOR, 0);
                            if selected.contains(&true) {
                                unsafe { PostMessageW(panel, WM_COMMAND, PAINT_SELECTION, 0) };
                            }
                        } else if selected.contains(&true) {
                            preview_keys(colors);
                        }
                    }),
                });
                return Ok(String::new());
            }
            FILL => {
                self.colors.fill(parse_color(&text(self.paint))?);
                self.edited = true;
                "All keys updated.".into()
            }
            LOCAL_LOAD => {
                self.colors = devices::load_keys(selected(self.local))?;
                self.edited = true;
                "Loaded local profile.".into()
            }
            LOCAL_SAVE => {
                devices::save_keys(selected(self.local), &self.colors)?;
                return Ok("Local profile saved.".into());
            }
            RESTORE_HARDWARE => {
                devices::hardware_playback()?;
                self.edited = false;
                return Ok(
                    "Hardware playback restored. Use the keyboard's profile key to switch slots."
                        .into(),
                );
            }
            _ => return Ok(String::new()),
        };
        unsafe { InvalidateRect(self.grid, null(), 0) };
        Ok(message)
    }
}

fn draw_key(dc: HDC, bounds: RECT, name: &str, color: Color, selected: bool, focused: bool) {
    let [r, g, b] = color;
    let (x, y) = (bounds.left, bounds.top);
    let width = bounds.right - x;
    let height = bounds.bottom - y;
    let tint = if selected { 5 } else { 12 };
    let fill = appearance::rgb(17 + r / tint, 17 + g / tint, 19 + b / tint);
    let accent = appearance::rgb(r, g, b);
    let edge = if selected { appearance::ACCENT } else { appearance::CHIP_EDGE };
    appearance::beveled(dc, [x, y, width, height], fill, edge, 4);
    if selected {
        appearance::block(dc, [x + 4, y, (width - 8).min(11), 2], appearance::NAV_SELECTED_FILL);
    }
    if color != [0; 3] && width > 10 {
        appearance::block(dc, [x + 5, y + height - 5, width - 10, 2], accent);
    }
    let label = if name == "Menu" && width < 42 {
        "≡"
    } else if width < 34 {
        match name {
            "Light" => "Lt",
            "Lock" => "Lk",
            "PrtSc" => "PS",
            "ScrLk" => "SL",
            "Pause" => "P",
            "PgUp" => "PU",
            "PgDn" => "PD",
            "Home" => "Hm",
            "Left" => "←",
            "Right" => "→",
            "Up" => "↑",
            "Down" => "↓",
            "Num" => "NL",
            "NEnt" => "↵",
            "LCtrl" | "RCtrl" => "Ctl",
            "LWin" | "RWin" => "Win",
            "LAlt" | "RAlt" => "Alt",
            _ => name,
        }
    } else {
        name
    };
    appearance::draw_text(
        dc,
        [x + 1, y, width - 2, height - 3],
        label,
        appearance::rgb(243, 243, 243),
        appearance::key_font(dc, label, width - 4, height - 4),
        DT_CENTER | DT_SINGLELINE | DT_VCENTER,
    );
    if focused {
        let bounds = appearance::rect([x + 4, y + 4, width - 8, height - 8]);
        unsafe { DrawFocusRect(dc, &bounds) };
    }
}

unsafe extern "system" fn key_grid_proc(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    let panel = unsafe { GetParent(window) };
    match message {
        WM_ERASEBKGND | WM_DRAWITEM => 1,
        WM_PAINT | WM_PRINTCLIENT => appearance::paint_client(window, message, w, |dc| {
            PANELS.with(|stored| {
                if let Ok(panels) = stored.try_borrow() {
                    if let Some(Panel {
                        page: Page::Keyboard(keyboard),
                        ..
                    }) = panels.iter().find(|page| page.window == panel)
                    {
                        keyboard.paint_grid(dc);
                    }
                }
            });
        }),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => send_key_mouse(window, panel, w, l),
        WM_COMMAND => unsafe { SendMessageW(panel, message, w, l) },
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

fn send_key_mouse(window: HWND, panel: HWND, w: WPARAM, l: LPARAM) -> LRESULT {
    let mut point = mouse_point(l);
    unsafe {
        MapWindowPoints(window, panel, &mut point, 1);
        let coordinates = ((point.y as u16 as u32) << 16) | u32::from(point.x as u16);
        SendMessageW(panel, KEYBOARD_DOWN, w, coordinates as LPARAM)
    }
}

unsafe extern "system" fn key_mouse(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    parent: usize,
) -> LRESULT {
    unsafe {
        match message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetFocus(window);
                send_key_mouse(window, parent as HWND, w, l)
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                ValidateRect(window, null());
                0
            }
            WM_PRINT | WM_PRINTCLIENT => 0,
            WM_SETFOCUS | WM_KILLFOCUS => {
                let result = DefSubclassProc(window, message, w, l);
                InvalidateRect(GetParent(window), null(), 0);
                result
            }
            _ => DefSubclassProc(window, message, w, l),
        }
    }
}

fn with_keyboard(window: HWND, operation: impl FnOnce(&mut Keyboard)) -> bool {
    PANELS.with(|stored| {
        let Ok(mut stored) = stored.try_borrow_mut() else {
            return false;
        };
        if let Some(Panel {
            page: Page::Keyboard(keyboard),
            ..
        }) = stored.iter_mut().find(|panel| panel.window == window)
        {
            operation(keyboard);
            return true;
        }
        false
    })
}

fn mouse_point(value: LPARAM) -> POINT {
    POINT {
        x: i32::from(value as i16),
        y: i32::from((value >> 16) as i16),
    }
}

fn contains(rect: RECT, point: POINT) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}

fn grid_key(mut bounds: RECT, grid: RECT) -> RECT {
    unsafe { OffsetRect(&mut bounds, -grid.left, -grid.top) };
    bounds
}

impl Keyboard {
    fn paint_grid(&self, dc: HDC) {
        let mut client = RECT::default();
        unsafe { GetClientRect(self.grid, &mut client) };
        let focused = unsafe { GetFocus() };
        let grid = self.layout.grid();
        appearance::paint_buffered(self.grid, dc, |target| {
            appearance::block(
                target,
                [0, 0, client.right, client.bottom],
                appearance::BACKGROUND,
            );
            appearance::beveled(
                target, [0, 0, client.right, client.bottom],
                appearance::rgb(7, 7, 8), appearance::OUTLINE, appearance::CUT_CARD,
            );
            appearance::slashes(target, client.right - 32, 9, 3, appearance::ACTION_SELECTED_EDGE, appearance::rgb(7, 7, 8));
            for key in &self.keys {
                let bounds = grid_key(key.bounds, grid);
                if unsafe { RectVisible(target, &bounds) } != 0 {
                    draw_key(
                        target,
                        bounds,
                        key.name,
                        self.colors[key.slot],
                        self.selected[key.slot],
                        focused == key.window,
                    );
                }
            }
        });
    }

    fn resize(&mut self, layout: KeyboardLayout, header_scale: i32) {
        if self.layout == layout && self.header_scale == header_scale {
            return;
        }
        self.layout = layout;
        let grid = layout.grid();
        let grid_bottom = grid.bottom;
        let mut moves = Vec::with_capacity(20);
        let mut place = |hwnd, bounds| moves.push((hwnd, bounds));
        let button = |id| unsafe { GetDlgItem(self.window, id as i32) };
        let s = |value| (value * header_scale + 50) / 100;
        place(self.title, [s(HEADER_X), s(HEADER_Y), s(280), s(HEADER_Y + 48) - s(HEADER_Y)]);
        place(self.subtitle, [s(HEADER_X), s(CAPTION_Y), layout.width - 60, s(CAPTION_Y + 21) - s(CAPTION_Y)]);
        if self.header_scale != header_scale {
            for (control, font) in [self.title, self.subtitle, button(PICK_KEY_COLOR)].into_iter().zip(self.header_fonts) {
                unsafe { SendMessageW(control, WM_SETFONT, scale::font_at(font, header_scale), 0) };
            }
            self.header_scale = header_scale;
        }
        place(self.help, [27, 86, layout.width - 54, 22]);
        place(self.selection_label, [layout.width - 155, 127, 128, 26]);
        for (hwnd, x, width, height) in [
            (button(PICK_KEY_COLOR), 27, s(appearance::COLOR_WIDTH), s(appearance::COLOR_HEIGHT)),
            (button(PAINT_SELECTION), 179, 142, 34),
            (button(FILL), 333, 120, 34),
        ] {
            place(hwnd, [x, 117 + (46 - height) / 2, width, height]);
        }
        place(
            self.grid,
            [
                grid.left,
                grid.top,
                grid.right - grid.left,
                grid.bottom - grid.top,
            ],
        );
        let [local, onboard] = layout.profile_cards();
        for ([x, y, width, _], heading, hint) in [
            (local, self.local_label, self.local_hint),
            (onboard, self.onboard_label, self.onboard_hint),
        ] {
            place(heading, [x + 12, y + 5, width - 24, 20]);
            place(hint, [x + 12, y + 25, width - 24, 19]);
        }
        let row = local[1] + 46;
        let gap = 8;
        let action_width = (local[2] - 24 - gap * 2) * 3 / 10;
        let save_x = local[0] + local[2] - 12 - action_width;
        let load_x = save_x - gap - action_width;
        let slot_x = local[0] + 12;
        place(self.local, [slot_x, row + 1, load_x - gap - slot_x, 140]);
        place(button(LOCAL_LOAD), [load_x, row, action_width, 32]);
        place(button(LOCAL_SAVE), [save_x, row, action_width, 32]);
        place(button(RESTORE_HARDWARE), [onboard[0] + 12, row, onboard[2] - 24, 32]);
        place(self.status, [27, grid_bottom + 106, layout.width - 218, 45]);
        let mut key_moves = Vec::with_capacity(self.keys.len());
        for key in &mut self.keys {
            let bounds = layout.key(key.original);
            if (
                key.bounds.left,
                key.bounds.top,
                key.bounds.right,
                key.bounds.bottom,
            ) != (bounds.left, bounds.top, bounds.right, bounds.bottom)
            {
                key.bounds = bounds;
                let b = grid_key(bounds, grid);
                key_moves.push((
                    key.window,
                    [b.left, b.top, b.right - b.left, b.bottom - b.top],
                ));
            }
        }
        scale::place_children(&moves);
        scale::place_children(&key_moves);
    }

    fn select(&mut self, selected: [bool; KEY_COUNT]) {
        if self.selected == selected {
            return;
        }
        for key in &self.keys {
            if self.selected[key.slot] != selected[key.slot] {
                let bounds = grid_key(key.bounds, self.layout.grid());
                unsafe { InvalidateRect(self.grid, &bounds, 0) };
            }
        }
        let prior_count = self.selection_count();
        self.selected = selected;
        let count = self.selection_count();
        if prior_count != count {
            set_text(self.selection_label, &format!("{count} selected"));
        }
    }

    fn selection_count(&self) -> usize {
        self.selected.iter().filter(|&&selected| selected).count()
    }

    fn update_drag(&mut self, point: POINT, finished: bool) {
        let Some(drag) = &mut self.drag else { return };
        drag.moved |= (point.x - drag.origin.x).abs() >= 4 || (point.y - drag.origin.y).abs() >= 4;
        if !drag.moved && !finished {
            return;
        }
        let mut selected = if drag.additive {
            drag.original
        } else {
            [false; KEY_COUNT]
        };
        if drag.moved {
            let region = RECT {
                left: point.x.min(drag.origin.x),
                right: point.x.max(drag.origin.x) + 1,
                top: point.y.min(drag.origin.y),
                bottom: point.y.max(drag.origin.y) + 1,
            };
            for key in &self.keys {
                let bounds = key.bounds;
                if bounds.left < region.right
                    && bounds.right > region.left
                    && bounds.top < region.bottom
                    && bounds.bottom > region.top
                {
                    selected[key.slot] = true;
                }
            }
        } else if let Some(key) = self
            .keys
            .iter()
            .find(|key| contains(key.bounds, drag.origin))
        {
            selected[key.slot] = !drag.additive || !drag.original[key.slot];
        }
        self.select(selected);
    }
}

fn paint_panel(window: HWND, dc: HDC) {
    let mut client = Default::default();
    unsafe { GetClientRect(window, &mut client) };
    appearance::block(
        dc,
        [0, 0, client.right, client.bottom],
        appearance::BACKGROUND,
    );
    let page = unsafe { GetDlgCtrlID(window) } as usize;
    appearance::header_line(dc, 0, client.right);
    match page {
        KEYBOARD => {
            let layout = KeyboardLayout::new(client.right, client.bottom);
            for bounds in layout.profile_cards() {
                appearance::card(dc, bounds);
            }
        }
        MOUSE => {
            PANELS.with(|stored| {
                if let Ok(stored) = stored.try_borrow() {
                    if let Some(Panel {
                        page: Page::Mouse(page),
                        ..
                    }) = stored.iter().find(|panel| panel.window == window)
                    {
                        scale::paint(window, dc, 0, || page.paint(dc));
                    }
                }
            });
        }
        MACROS => scale::paint(window, dc, 0, || macros::paint(dc)),
        _ => {}
    }
}

#[cfg(test)]
mod resize_tests {
    use super::*;

    #[test]
    fn every_page_fits_in_tall_wide_and_compact_windows() {
        for (client_width, client_height) in [(704, 510), (1008, 550), (1204, 772), (1904, 510), (704, 900)] {
            let viewport = client_width - sidebar_width(client_width);
            for page in [KEYBOARD, MOUSE, MACROS, super::super::LIGHTING, super::super::MOUSEPAD,
                super::super::MOUSE_LIGHTING, super::super::COOLING,
                super::super::led_pages::RAM, super::super::led_pages::PUMP, super::super::game_profiles::PAGE,
                super::super::background::SETTINGS_ID, super::super::headset::DEVICE,
                super::super::headset::AUDIO, super::super::headset::LIGHTING, super::super::headset::EQ] {
                let (left, width, height, percent) = page_extent(page, (viewport, client_height));
                assert!(left + width <= viewport, "page {page} needs {width}px of {viewport}px");
                assert!(height <= client_height, "page {page} needs {height}px of {client_height}px");
                let (keyboard_left, _, _, keyboard_percent) = page_extent(KEYBOARD, (viewport, client_height));
                assert_eq!((left, percent), (keyboard_left, keyboard_percent), "page {page}");
            }
        }
    }

    #[test]
    fn keyboard_scaling_keeps_the_number_pad_inside_the_grid() {
        for (width, height) in [(632, 552), (814, 760), (1250, 800)] {
            let layout = KeyboardLayout::new(width, height);
            let grid = layout.grid();
            let last_key = layout.key(RECT { left: 1087, right: 1132, top: 193, bottom: 225 });
            assert!(last_key.right <= grid.right - 28);
            assert!(last_key.right - last_key.left >= 22);
            assert!(last_key.bottom <= grid.bottom - 18);
            assert!(last_key.bottom - last_key.top >= 17);
        }
    }

    #[test]
    fn compact_keyboard_leaves_room_for_the_profile_legend() {
        let layout = KeyboardLayout::new(632, 552);
        let (left, width, height) = key_bounds(0, 0, "Profile", 24);
        let key = layout.key(RECT { left, top: 193, right: left + width, bottom: 193 + height });
        assert!(key.right - key.left >= 50);
    }

    #[test]
    fn keyboard_grid_paints_and_selects_native_keys_at_both_sizes() {
        let encode_point = |x: i32, y: i32| ((y << 16) | (x & 0xffff)) as LPARAM;
        let base = [225, 36, 49];
        unsafe {
            let class = windows_sys::core::w!("RedlineGridTest");
            let instance = GetModuleHandleW(null());
            assert_ne!(
                RegisterClassW(&WNDCLASSW {
                    lpszClassName: class,
                    hInstance: instance,
                    lpfnWndProc: Some(DefWindowProcW),
                    ..Default::default()
                }),
                0
            );
            let root = CreateWindowExW(
                WS_EX_COMPOSITED,
                class,
                null(),
                WS_POPUP,
                0,
                0,
                1280,
                800,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!root.is_null());
            let panel = child(
                root,
                "RgbToolPanel",
                "K70 keyboard profiles",
                KEYBOARD as i32,
                WS_CLIPCHILDREN,
                Some(panel_proc),
            )
            .unwrap();
            let page = keyboard_page(panel, base, [base; KEY_COUNT]).unwrap();
            PANELS.with(|panels| panels.borrow_mut().push(page));
            let grid = GetDlgItem(panel, KEY_GRID_ID);
            let profile = GetDlgItem(grid, (KEY_BASE + 0x7d) as i32);
            let screen = GetDC(grid);
            let memory = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, 1280, 320);
            let original = SelectObject(memory, bitmap);
            for (width, height) in [(632, 510), (1240, 800)] {
                let layout = KeyboardLayout::new(width, height);
                SetWindowPos(
                    panel,
                    null_mut(),
                    0,
                    0,
                    width,
                    height,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                let mut key = RECT::default();
                let mut third = RECT::default();
                let mut tint = 12;
                with_keyboard(panel, |keyboard| {
                    keyboard.resize(layout, 100);
                    let [local, onboard] = layout.profile_cards().map(appearance::rect);
                    let bounds = |handle| {
                        let mut rect = RECT::default();
                        GetWindowRect(handle, &mut rect);
                        MapWindowPoints(null_mut(), panel, (&mut rect as *mut RECT).cast(), 2);
                        rect
                    };
                    let status = bounds(keyboard.status);
                    let save = appearance::rect(appearance::save_apply_rect([width, height]));
                    assert!(local.right < onboard.left && local.top > layout.grid().bottom);
                    assert!(local.bottom < status.top && onboard.bottom < save.top);
                    assert!(status.right < save.left && status.bottom <= height);
                    for (card, handles) in [
                        (local, vec![keyboard.local_label, keyboard.local_hint, keyboard.local,
                            GetDlgItem(panel, LOCAL_LOAD as i32), GetDlgItem(panel, LOCAL_SAVE as i32)]),
                        (onboard, vec![keyboard.onboard_label, keyboard.onboard_hint,
                            GetDlgItem(panel, RESTORE_HARDWARE as i32)]),
                    ] {
                        let mut placed: Vec<RECT> = Vec::new();
                        for handle in handles {
                            let rect = bounds(handle);
                            assert!(rect.left > card.left && rect.right < card.right);
                            assert!(rect.top > card.top && rect.bottom < card.bottom);
                            assert!(placed.iter().all(|other| rect.left >= other.right || rect.right <= other.left
                                || rect.top >= other.bottom || rect.bottom <= other.top));
                            placed.push(rect);
                        }
                    }
                    key = keyboard.keys[0].bounds;
                    third = keyboard.keys[2].bounds;
                    if keyboard.selected[0x7d] {
                        tint = 5;
                    }
                });
                let local = grid_key(key, layout.grid());
                let mut actual = RECT::default();
                GetWindowRect(profile, &mut actual);
                MapWindowPoints(null_mut(), grid, (&mut actual as *mut RECT).cast(), 2);
                assert_eq!(
                    (actual.left, actual.top, actual.right, actual.bottom),
                    (local.left, local.top, local.right, local.bottom)
                );
                PatBlt(memory, 0, 0, 1280, 320, WHITENESS);
                let dirty = CreateRectRgn(local.left, local.top, local.right, local.bottom);
                SelectClipRgn(memory, dirty);
                SendMessageW(
                    grid,
                    WM_PRINT,
                    memory as usize,
                    (PRF_CLIENT | PRF_CHILDREN) as isize,
                );
                SelectClipRgn(memory, null_mut());
                DeleteObject(dirty);
                let fill = appearance::rgb(
                    17 + base[0] / tint,
                    17 + base[1] / tint,
                    19 + base[2] / tint,
                );
                assert_eq!(
                    GetPixel(memory, local.left + 6, (local.top + local.bottom) / 2),
                    fill
                );
                assert_eq!(GetPixel(memory, 0, 0), 0x00ff_ffff);
                SendMessageW(profile, WM_LBUTTONDOWN, 1, encode_point(6, 6));
                SendMessageW(
                    panel,
                    WM_LBUTTONUP,
                    0,
                    encode_point(key.left + 6, key.top + 6),
                );
                with_keyboard(panel, |keyboard| {
                    assert_eq!(keyboard.selection_count(), 1);
                    assert!(keyboard.selected[0x7d]);
                });
                let start = 16;
                assert!(local.left >= 28 && local.top >= 18);
                let end = encode_point((third.left + third.right) / 2, (third.top + third.bottom) / 2);
                SendMessageW(grid, WM_LBUTTONDOWN, 1, encode_point(start, start));
                SendMessageW(panel, WM_MOUSEMOVE, 1, end);
                SendMessageW(panel, WM_LBUTTONUP, 0, end);
                with_keyboard(panel, |keyboard| {
                    assert_eq!(keyboard.selection_count(), 3);
                    assert_eq!(text(keyboard.selection_label), "3 selected");
                });
            }
            SelectObject(memory, original);
            DeleteObject(bitmap);
            DeleteDC(memory);
            ReleaseDC(grid, screen);
            DestroyWindow(root);
            appearance::release_editor_resources();
        }
    }
}
