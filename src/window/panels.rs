use super::{appearance, control, set_text, text, wide, KEYBOARD, MACROS, MOUSE};
use crate::{
    devices::{self, KeyColors, KEY_COUNT},
    format_color, parse_color, Color, Result,
};
use hidapi::HidApi;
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
        Controls::{SetScrollInfo, ShowScrollBar, DRAWITEMSTRUCT},
        Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_CONTROL},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

mod macros;
mod mouse_art;
pub(crate) mod naga;
pub use macros::{game_changed, install_saved_macros, play_pending, queue_macro, stop_watching_games, GAME_CHANGED, MACRO_TIMER};
pub(super) use naga::active_tab as active_mouse_tab;

const KEY_BASE: usize = 1000;
const FILL: usize = 401;
const LOCAL_LOAD: usize = 402;
const LOCAL_SAVE: usize = 403;
const PREVIEW: usize = 404;
const RESTORE_HARDWARE: usize = 410;
const PAINT_SELECTION: usize = 411;
const PICK_KEY_COLOR: usize = 412;
const KEYBOARD_DOWN: u32 = WM_APP + 1;
const KEY_GRID: RECT = RECT {
    left: 24,
    top: 151,
    right: 1140,
    bottom: 423,
};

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
    slot: usize,
    bounds: RECT,
}

struct DragSelection {
    origin: POINT,
    original: [bool; KEY_COUNT],
    additive: bool,
    moved: bool,
}

struct Keyboard {
    colors: KeyColors,
    edited: bool,
    keys: Vec<KeyButton>,
    selected: [bool; KEY_COUNT],
    counter: HWND,
    drag: Option<DragSelection>,
    paint: HWND,
    local: HWND,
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
    static PLACEMENT: Cell<(i32, i32, bool, bool)> = const { Cell::new((0, 0, false, false)) };
}

pub const VIEWPORT_ID: i32 = 107;
const DASHBOARD_ID: i32 = 109;
pub const SIDEBAR_WIDTH: i32 = 217;
const CONTENT_WIDTHS: [i32; 3] = [1164, 710, 710];
const CONTENT_HEIGHTS: [i32; 3] = [610, 725, 655];
const DASHBOARD_WIDTH: i32 = 760;
const DASHBOARD_HEIGHT: i32 = 725;

pub fn release_view() {
    naga::clear_view();
    let viewport = VIEWPORT.replace(null_mut());
    if !viewport.is_null() {
        unsafe { DestroyWindow(viewport) };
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
    child(viewport, "RedlineDashboard", "", DASHBOARD_ID, Some(super::dashboard_proc))
}

pub fn select_mouse_tab(owner: HWND, tab: usize) {
    if let Ok(viewport) = viewport(owner) {
        unsafe { SendMessageW(GetDlgItem(viewport, MOUSE as i32), WM_COMMAND, tab, 0) };
    }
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
            Some(panel_proc),
        )?;
        let panel = match kind {
            KEYBOARD => keyboard_page(window, base),
            MOUSE => mouse_page(window),
            MACROS => macro_page(window),
            _ => unreachable!(),
        };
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
        if !window.is_null() {
            unsafe { ShowWindow(window, if id == active { SW_SHOWNA } else { SW_HIDE }) };
        }
    }
    unsafe { ShowWindow(viewport, SW_SHOW) };
}

fn child(parent: HWND, class: &str, title: &str, id: i32, procedure: WNDPROC) -> Result<HWND> {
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
            WS_CHILD | WS_CLIPCHILDREN,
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

pub fn layout(owner: HWND, kind: usize, reset: bool) {
    let viewport = VIEWPORT.get();
    if viewport.is_null() {
        return;
    }
    let mut bounds = RECT::default();
    unsafe {
        if GetClientRect(owner, &mut bounds) == 0 {
            return;
        }
        let width = (bounds.right - SIDEBAR_WIDTH).max(0);
        let height = bounds.bottom.max(0);
        let scroll_width = GetSystemMetrics(SM_CXVSCROLL);
        let scroll_height = GetSystemMetrics(SM_CYHSCROLL);
        let (content_width, content_height) = content_extent(kind, width, height, scroll_width);
        if kind == super::COOLING {
            super::resize_cooling(content_width);
        }
        let (horizontal, vertical) = scrollbars(
            (width, height), (content_width, content_height), (scroll_width, scroll_height),
        );
        PLACEMENT.set((content_width, content_height, horizontal, vertical));
        SetWindowPos(viewport, null_mut(), SIDEBAR_WIDTH, 0, width, height, SWP_NOACTIVATE | SWP_NOZORDER);
        for (bar, show, content, page) in [
            (SB_HORZ, horizontal, content_width, width - if vertical { scroll_width } else { 0 }),
            (SB_VERT, vertical, content_height, height - if horizontal { scroll_height } else { 0 }),
        ] {
            let info = SCROLLINFO {
                cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                fMask: SIF_RANGE | SIF_PAGE | if reset || !show { SIF_POS } else { 0 },
                nMax: content - 1,
                nPage: page.max(0) as u32,
                ..Default::default()
            };
            SetScrollInfo(viewport, bar, &info, 1);
            ShowScrollBar(viewport, bar, i32::from(show));
        }
        position_page(viewport, kind);
    }
}

fn content_extent(kind: usize, width: i32, height: i32, scrollbar: i32) -> (i32, i32) {
    if kind == super::COOLING {
        let needs_vertical = super::cooling::height(width) > height;
        let width = (width - if needs_vertical { scrollbar } else { 0 }).clamp(490, 1140);
        (width, super::cooling::height(width))
    } else if super::is_editor_page(kind) {
        (CONTENT_WIDTHS[kind - KEYBOARD], CONTENT_HEIGHTS[kind - KEYBOARD])
    } else {
        (DASHBOARD_WIDTH, DASHBOARD_HEIGHT)
    }
}

fn scrollbars(window: (i32, i32), content: (i32, i32), bars: (i32, i32)) -> (bool, bool) {
    let x = content.0 > window.0;
    let y = content.1 > window.1 - if x { bars.1 } else { 0 };
    (x || (y && content.0 > window.0 - bars.0), y)
}

fn scroll_info(viewport: HWND, bar: i32, mask: u32) -> SCROLLINFO {
    let mut info = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: mask, ..Default::default() };
    unsafe { GetScrollInfo(viewport, bar, &mut info) };
    info
}

unsafe fn position_page(viewport: HWND, kind: usize) {
    let mut bounds = RECT::default();
    unsafe {
        GetClientRect(viewport, &mut bounds);
        let editor = super::is_editor_page(kind);
        let active = GetDlgItem(viewport, if editor { kind as i32 } else { DASHBOARD_ID });
        if !active.is_null() {
            let (width, height, scroll_x, scroll_y) = PLACEMENT.get();
            let horizontal = if scroll_x { scroll_info(viewport, SB_HORZ, SIF_POS).nPos } else { 0 };
            let vertical = if scroll_y { scroll_info(viewport, SB_VERT, SIF_POS).nPos } else { 0 };
            let gutter = if editor { 0 } else { SIDEBAR_WIDTH };
            let center = (bounds.right - width).max(0) / 2;
            SetWindowPos(
                active,
                null_mut(),
                center - horizontal - gutter,
                -vertical,
                width + gutter,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
}

pub fn reveal_focused_control() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus;
    let viewport = VIEWPORT.get();
    if viewport.is_null() { return; }
    let (_, _, scroll_x, scroll_y) = PLACEMENT.get();
    if !scroll_x && !scroll_y { return; }
    unsafe {
        let focus = GetFocus();
        if focus.is_null() || IsChild(viewport, focus) == 0 { return; }
        let mut bounds = RECT::default();
        let mut client = RECT::default();
        GetWindowRect(focus, &mut bounds);
        MapWindowPoints(null_mut(), viewport, (&mut bounds as *mut RECT).cast(), 2);
        GetClientRect(viewport, &mut client);
        for (show, bar, low, high, limit) in [
            (scroll_x, SB_HORZ, bounds.left, bounds.right, client.right),
            (scroll_y, SB_VERT, bounds.top, bounds.bottom, client.bottom),
        ] {
            if !show { continue; }
            let movement = if low < 0 { low } else if high > limit { high - limit } else { 0 };
            if movement != 0 {
                let mut info = scroll_info(viewport, bar, SIF_POS);
                info.nPos += movement;
                SetScrollInfo(viewport, bar, &info, 1);
            }
        }
        position_page(viewport, super::active_page());
    }
}

#[cfg(test)]
mod resize_tests {
    use super::scrollbars;

    #[test]
    fn each_scrollbar_leaves_room_for_the_other() {
        assert_eq!(scrollbars((760, 780), (740, 725), (17, 17)), (false, false));
        assert_eq!(scrollbars((750, 700), (740, 725), (17, 17)), (true, true));
        assert_eq!(scrollbars((750, 740), (1164, 725), (17, 17)), (true, true));
        assert_eq!(scrollbars((750, 740), (1164, 610), (17, 17)), (true, false));
    }
}

unsafe extern "system" fn viewport_proc(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    if (matches!(message, WM_HSCROLL | WM_VSCROLL) && l == 0) || message == WM_MOUSEWHEEL {
        let kind = super::active_page();
        let bar = if message == WM_HSCROLL { SB_HORZ } else { SB_VERT };
        let mut info = scroll_info(window, bar, SIF_ALL);
        let position = if message == WM_MOUSEWHEEL {
            info.nPos - i32::from((w >> 16) as i16) * 3 / 8
        } else { match (w & 0xffff) as i32 {
            SB_LINELEFT => info.nPos - 40,
            SB_LINERIGHT => info.nPos + 40,
            SB_PAGELEFT => info.nPos - info.nPage as i32,
            SB_PAGERIGHT => info.nPos + info.nPage as i32,
            SB_THUMBPOSITION | SB_THUMBTRACK => info.nTrackPos,
            SB_LEFT => info.nMin,
            SB_RIGHT => info.nMax,
            _ => return 0,
        } };
        info.fMask = SIF_POS;
        info.nPos = position;
        unsafe {
            SetScrollInfo(window, bar, &info, 1);
            position_page(window, kind);
        }
        return 0;
    }
    if message == WM_NCDESTROY {
        VIEWPORT.set(null_mut());
    }
    unsafe { DefWindowProcW(window, message, w, l) }
}
unsafe extern "system" fn panel_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN | WM_CTLCOLORLISTBOX => {
            appearance::paint(message, w, l as HWND)
        }
        WM_ERASEBKGND => {
            paint_panel(window, w as HDC);
            1
        }
        WM_DRAWITEM if (KEY_BASE..KEY_BASE + KEY_COUNT).contains(&w) && l != 0 => {
            PANELS.with(|stored| {
                if let Ok(state) = stored.try_borrow() {
                    if let Some(Panel {
                        page: Page::Keyboard(keyboard),
                        ..
                    }) = state.iter().find(|panel| panel.window == window)
                    {
                        draw_key(
                            unsafe { &*(l as *const DRAWITEMSTRUCT) },
                            keyboard.colors[w - KEY_BASE],
                            keyboard.selected[w - KEY_BASE],
                        );
                    }
                }
            });
            1
        }
        WM_DRAWITEM if l != 0 => {
            let item = unsafe { &*(l as *const DRAWITEMSTRUCT) };
            if !super::fields::draw_combo_item(item) {
                appearance::draw_button(item);
            }
            1
        }
        WM_LBUTTONDOWN | KEYBOARD_DOWN => {
            let origin = mouse_point(l);
            if message == WM_LBUTTONDOWN && PANELS.with(|stored| {
                stored.try_borrow_mut().ok().and_then(|mut panels| {
                    panels.iter_mut().find(|panel| panel.window == window).map(|panel| {
                        if let Page::Mouse(page) = &mut panel.page {
                            page.pick_picture(origin)
                        } else {
                            false
                        }
                    })
                }).unwrap_or(false)
            }) {
                return 0;
            }
            if contains(KEY_GRID, origin) {
                let started = with_keyboard(window, |keyboard| {
                    keyboard.drag = Some(DragSelection {
                        origin,
                        original: keyboard.selected,
                        additive: w & 8 != 0,
                        moved: false,
                    });
                });
                if started {
                    unsafe { SetCapture(window) };
                }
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
        WM_COMMAND if naga::DPI_FIELDS.contains(&(w & 0xffff)) && w >> 16 == EN_CHANGE as usize => {
            naga::sync_dpi_editor(window, w & 0xffff);
            0
        }
        WM_COMMAND if matches!(w & 0xffff, super::KEYBOARD_LIGHTING | super::MOUSE_LIGHTING | super::MOUSEPAD) => {
            unsafe { PostMessageW(GetAncestor(window, GA_ROOT), WM_COMMAND, w & 0xffff, 0) };
            0
        }
        WM_COMMAND
            if matches!(w & 0xffff, FILL..=PICK_KEY_COLOR | KEY_BASE..=1143)
                || naga::MOUSE_COMMANDS.contains(&(w & 0xffff))
                || naga::MAP_BUTTONS.contains(&(w & 0xffff))
                || matches!(w & 0xffff, naga::OPEN_ASSIGNMENT | naga::CLOSE_ASSIGNMENT)
                || (matches!(w & 0xffff, naga::MAP_VIEW | naga::APP_PROFILE)
                    && w >> 16 == CBN_SELCHANGE as usize)
                || macros::COMMANDS.contains(&(w & 0xffff)) =>
        {
            PANELS.with(|stored| {
                if let Some(panel) = stored
                    .borrow_mut()
                    .iter_mut()
                    .find(|panel| panel.window == window)
                {
                    let detail = panel
                        .handle(w & 0xffff)
                        .unwrap_or_else(|error| error.to_string());
                    if !detail.is_empty() {
                        set_text(panel.status, &detail);
                    }
                }
            });
            0
        }
        WM_DESTROY => {
            PANELS.with(|stored| stored.borrow_mut().retain(|panel| panel.window != window));
            0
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

fn keyboard_page(window: HWND, base: Color) -> Panel {
    appearance::title(label(window, "KEYBOARD", [30, 25, 700, 48]));
    caption(window, "Corsair K70 RGB MK.2", [28, 73, 620, 21], appearance::LABEL_MUTED);
    button(window, "Lighting", [470, 34, 110, 36], super::KEYBOARD_LIGHTING);
    caption(
        window,
        "Click or drag to select keys. Hold Ctrl to add to the selection.",
        [36, 113, 438, 24],
        appearance::LABEL_CARD_MUTED,
    );
    let paint = edit(window, &format_color(Some(base)), [488, 109, 96, 24]);
    unsafe { SendMessageW(paint, WM_SETFONT, appearance::data_font(), 1) };
    button(window, "Color wheel", [601, 104, 109, 35], PICK_KEY_COLOR);
    button(
        window,
        "Paint selection",
        [719, 104, 144, 35],
        PAINT_SELECTION,
    );
    button(window, "Fill keyboard", [873, 104, 123, 35], FILL);
    let counter = caption(
        window,
        "0 selected",
        [1012, 111, 132, 24],
        appearance::LABEL_CARD_HEADING,
    );
    let mut keys = Vec::new();
    for (row, layout) in ROWS.iter().enumerate() {
        let mut x = 24;
        for (column, &(name, led)) in layout.iter().enumerate() {
            let (next, width, height) = key_bounds(row, column, name, x);
            let y = 151 + row as i32 * 39;
            let key = control(
                window,
                "BUTTON",
                name,
                WS_TABSTOP | BS_OWNERDRAW as u32,
                [next, y, width, height],
                KEY_BASE + led,
            );
            unsafe { SetWindowSubclass(key, Some(key_mouse), 1, window as usize) };
            keys.push(KeyButton {
                window: key,
                slot: led,
                bounds: RECT {
                    left: next,
                    top: y,
                    right: next + width,
                    bottom: y + height,
                },
            });
            x = next + width + 4;
        }
    }
    caption(
        window,
        "Local profiles",
        [35, 462, 119, 24],
        appearance::LABEL_CARD_HEADING,
    );
    let local = selector(window, [165, 454, 103, 140]);
    button(window, "Load", [283, 453, 90, 35], LOCAL_LOAD);
    button(window, "Save", [385, 453, 90, 35], LOCAL_SAVE);
    button(window, "Use profile", [486, 453, 140, 35], PREVIEW);
    caption(
        window,
        "Onboard presets",
        [35, 520, 129, 24],
        appearance::LABEL_CARD,
    );
    button(
        window,
        "Return to hardware playback",
        [165, 512, 235, 35],
        RESTORE_HARDWARE,
    );
    caption(
        window,
        "Use iCUE Device Memory Mode to edit the keyboard's stored slots.",
        [420, 522, 649, 23],
        appearance::LABEL_CARD_MUTED,
    );
    let status = label(
        window,
        "Use profile applies these colors now and with the saved sign-in settings.",
        [27, 582, 1080, 30],
    );
    let colors = devices::load_keys(0).unwrap_or([base; KEY_COUNT]);
    Panel {
        window,
        status,
        page: Page::Keyboard(Box::new(Keyboard {
            colors,
            edited: false,
            keys,
            selected: [false; KEY_COUNT],
            counter,
            drag: None,
            paint,
            local,
        })),
    }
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
            (0, 3) => 862,
            (1, 1) => 111,
            (1, 5) | (1, 9) => x + 14,
            _ => x,
        }
    };
    let width = match (row, name) {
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
                Page::Keyboard(page) if page.edited => {
                    devices::save_keys(0, &page.colors)?;
                    devices::put_file("keyboard-mode.txt", "keys")?;
                    page.edited = false;
                }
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
            Page::Mouse(page) => {
                if let Err(error) = page.handle(command) {
                    page.report(&error.to_string());
                }
                Ok(String::new())
            }
            Page::Macros(page) => {
                page.handle(command);
                Ok(String::new())
            }
        }
    }
}

impl Keyboard {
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
                super::color_picker::open(owner, self.paint, "Keyboard color");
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
            PREVIEW => {
                let api = HidApi::new()?;
                devices::write_keys(&devices::device(&api, 0x1b1c, 0x1b49)?, &self.colors)?;
                devices::save_keys(0, &self.colors)?;
                devices::put_file("keyboard-mode.txt", "keys")?;
                self.edited = false;
                return Ok("Per-key profile applied and saved for sign-in.".into());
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
        for key in &self.keys {
            unsafe { InvalidateRect(key.window, null(), 0) };
        }
        Ok(message)
    }
}

fn draw_key(item: &DRAWITEMSTRUCT, color: Color, selected: bool) {
    let [r, g, b] = color;
    let width = item.rcItem.right;
    let height = item.rcItem.bottom;
    let tint = if selected { 5 } else { 10 };
    let fill = appearance::rgb(22 + r / tint, 22 + g / tint, 22 + b / tint);
    let accent = appearance::rgb(r, g, b);
    appearance::block(item.hDC, [0, 0, width, height], appearance::rgb(12, 12, 12));
    appearance::rounded(
        item.hDC,
        item.rcItem,
        fill,
        Some(if selected {
            appearance::ACCENT
        } else {
            appearance::OUTLINE
        }),
        10,
    );
    if color != [0; 3] {
        appearance::rounded(
            item.hDC,
            appearance::rect([7, height - 6, width - 14, 2]),
            accent,
            None,
            3,
        );
    }
    appearance::draw_text(
        item.hDC,
        [0, 0, width, height - 3],
        &text(item.hwndItem),
        appearance::rgb(243, 243, 243),
        appearance::font_for("STATIC", appearance::LABEL_MUTED),
        DT_CENTER | DT_SINGLELINE | DT_VCENTER,
    );
    if item.itemState & 0x10 != 0 {
        let bounds = appearance::rect([4, 4, width - 8, height - 8]);
        unsafe { DrawFocusRect(item.hDC, &bounds) };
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
    if message == WM_LBUTTONDOWN || message == WM_LBUTTONDBLCLK {
        let parent = parent as HWND;
        let mut point = mouse_point(l);
        unsafe {
            SetFocus(window);
            MapWindowPoints(window, parent, &mut point, 1);
            let coordinates = ((point.y as u16 as u32) << 16) | u32::from(point.x as u16);
            SendMessageW(parent, KEYBOARD_DOWN, w, coordinates as LPARAM);
        }
        return 0;
    }
    unsafe { DefSubclassProc(window, message, w, l) }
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

impl Keyboard {
    fn select(&mut self, selected: [bool; KEY_COUNT]) {
        for key in &self.keys {
            if self.selected[key.slot] != selected[key.slot] {
                unsafe { InvalidateRect(key.window, null(), 0) };
            }
        }
        self.selected = selected;
        set_text(
            self.counter,
            &format!("{} selected", self.selection_count()),
        );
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
    let field = |bounds| {
        appearance::rounded(
            dc,
            appearance::rect(bounds),
            appearance::FIELD,
            Some(appearance::OUTLINE),
            10,
        )
    };
    match text(window).as_str() {
        "K70 keyboard profiles" => {
            appearance::card(dc, [18, 101, 1128, 41]);
            appearance::rounded(
                dc,
                appearance::rect([18, 145, 1128, 284]),
                appearance::rgb(12, 12, 12),
                Some(appearance::OUTLINE),
                18,
            );
            appearance::card(dc, [18, 440, 1128, 120]);
            appearance::block(dc, [35, 501, 1090, 1], appearance::OUTLINE);
            field([483, 104, 106, 35]);
        }
        "Naga Trinity DPI" => {
            PANELS.with(|stored| {
                if let Ok(stored) = stored.try_borrow() {
                    if let Some(Panel {
                        page: Page::Mouse(page),
                        ..
                    }) = stored.iter().find(|panel| panel.window == window)
                    {
                        page.paint(dc);
                    }
                }
            });
        }
        "Macros" => macros::paint(dc),
        _ => {}
    }
}
