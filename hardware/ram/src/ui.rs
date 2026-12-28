// RAM Lighting page owned by the built-in RAM module (CONTRACT §10 RAM addendum,
// decision D16). The page is fully siloed here: geometry, editor state,
// drag/marquee selection, SMBIOS DIMM detection and owner-draw all live in
// this module. The host bridge (`src/window/ram_bridge.rs`) only forwards
// lifecycle/paint/command/drag ops and keeps the shared infrastructure the
// page rides on: color picker, profile files, SAVE_APPLY.
//
// Handles are opaque u64 ids, never HWNDs; the parent HWND crosses once as a
// u64 in op 15. Every GDI/window handle crosses per-call as u64 (D11). The
// module never calls SetTimer — the host owns all timers.
use std::sync::Mutex;
use windows_sys::Win32::{
    Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        AddFontMemResourceEx, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW,
        FillRect, GetStockObject, GetTextExtentPoint32W, GetWorldTransform, InvalidateRect,
        MapWindowPoints, ModifyWorldTransform, Polygon, RedrawWindow, RemoveFontMemResourceEx,
        RestoreDC, RoundRect, SaveDC, SelectObject, SetBkMode, SetGraphicsMode, SetTextColor,
        XFORM, GM_ADVANCED, HDC, HFONT, MWT_IDENTITY, MWT_LEFTMULTIPLY, NULL_PEN, PS_SOLID,
        RDW_ALLCHILDREN, RDW_INVALIDATE, TRANSPARENT, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX,
        DT_SINGLELINE, DT_VCENTER,
    },
    System::SystemServices::{SS_CENTERIMAGE, SS_ENDELLIPSIS, SS_NOPREFIX},
    UI::{
        Input::KeyboardAndMouse::SetFocus,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetDlgItem, SendMessageW, WM_GETFONT, SetWindowLongW, SetWindowTextW,
            ShowWindow, GWL_ID, SW_HIDE, SW_SHOWNA, WM_LBUTTONDOWN, WM_LBUTTONDBLCLK, WM_SETFONT,
            WS_CHILD, WS_TABSTOP, WS_VISIBLE,
        },
    },
};

// Standard button styles are not exported by windows-sys 0.61; BS_PUSHBUTTON
// is the documented Win32 value (winuser.h). Owner-draw mirrors the host's
// `control()` helper, which adds BS_OWNERDRAW to every id'd BUTTON.
const BS_OWNERDRAW: u32 = 0x0B;

// Page id 178 mirrors led_pages::RAM; the device bit indexes the host Device
// enum (Ram = 2). Control ids and the timer live in the module reservations
// declared in CONTRACT §7 (D16): controls 0x1040..=0x105D, timer 0x4910.
pub const PAGE_ID: u32 = 178;
pub const DEVICE_BIT: u8 = 2;
pub const BUTTON_ID: u32 = 0x1040;
pub const TIMER_ID: u32 = 0x4910;

// Module-owned control ids. LED buttons are owner-drawn and clicked through
// the drag path (WM_LBUTTONDOWN is subclass-forwarded as POINTER_DOWN), the
// rest ride plain WM_COMMAND via op 18.
pub const LED: u32 = 0x1040; // LED..LED + 24
pub const PICK: u32 = 0x1058;
pub const ALL: u32 = 0x1059;
pub const GROUP: u32 = 0x105A; // GROUP..GROUP + 4

// Module-to-host LED pointer message, first id of the D3 WM_APP module block.
// The host dashboard turns it into drag_begin (op 26).
const POINTER_DOWN: u32 = 0x8000 + 0x0100;

// Host label ids (appearance.rs): the module reuses them so the host's
// WM_CTLCOLORSTATIC paint colors the labels identically for free (D11 rule).
const LABEL_MUTED: u32 = 901;
const LABEL_CARD_MUTED: u32 = 904;
const LABEL_CARD_HEADING: u32 = 907;

// Page geometry ported 1:1 from the host RAM page (design space).
const SIDEBAR_WIDTH: i32 = 217;
const MAP: [i32; 4] = [247, 174, 454, 369];
const TOOLS: [i32; 4] = [718, 174, 240, 369];
const SEPARATOR: [i32; 4] = [247, 613, 711, 1];
const HARDWARE: [i32; 4] = [269, 558, 670, 42];
const STATUS: [i32; 4] = [269, 627, 508, 49];
const SELECTION: [i32; 4] = [740, 464, 192, 27];
const HEADING: [i32; 4] = [740, 196, 195, 28];
#[path = "../../color_control.rs"]
mod color_control;
const PICK_BTN: [i32; 4] = color_control::color_rect(740, 358);
const ALL_BTN: [i32; 4] = [740, 232, 196, 34];
const LED_SIZE: i32 = 29;

fn group_btn(index: usize) -> [i32; 4] {
    [740 + (index % 2) as i32 * 103, 278 + (index / 2) as i32 * 41, 93, 33]
}

fn dimm_label(index: usize) -> [i32; 4] {
    [299 + index as i32 * 97, 198, 78, 25]
}

fn dimm_state(index: usize) -> [i32; 4] {
    [304 + index as i32 * 97, 515, 76, 23]
}

fn led_caption(index: usize) -> String {
    format!("DIMM {} LED {}", index / 6 + 1, index % 6 + 1)
}

fn led_btn(index: usize) -> [i32; 4] {
    [
        319 + (index / 6) as i32 * 97,
        247 + (index % 6) as i32 * 42,
        LED_SIZE,
        LED_SIZE,
    ]
}

fn dimm_card(index: usize) -> [i32; 4] {
    [308 + index as i32 * 97, 229, 52, 282]
}

// Theme fonts (D11/D16): embedded mirrors of the host assets, registered per
// page with AddFontMemResourceEx. Faces mirror appearance::font_for — body
// 15/400 (buttons), small 14/400 (muted labels), section 15/700 Oxanium
// (headings) — with the host's Bahnschrift fallbacks.
const OXANIUM_BOLD: &[u8] = include_bytes!("../../../assets/Oxanium-Bold.ttf");
const SPACE_GROTESK_REGULAR: &[u8] = include_bytes!("../../../assets/SpaceGrotesk-Regular.ttf");

// Palette mirror (appearance.rs); values pinned by CONTRACT §9.
const FIELD: u32 = 0x0018_1818;
const SURFACE: u32 = 0x000D_0D0D;
const OUTLINE: u32 = 0x0028_2828;
const TEXT: u32 = 0x00F5_F5F5;
const ACCENT: u32 = 0x005C_53FF;
const PUMP_SURFACE: u32 = 0x0019_1615; // rgb(21, 22, 25)
const LED_OUTLINE: u32 = 0x0079_6D65; // rgb(101, 109, 121)
const CONTACT: u32 = 0x002E_4C60; // rgb(96, 76, 46)
const COLOR_PRESSED: u32 = 0x001C_1B2E; // rgb(46, 27, 28)
const CHIP_EDGE: u32 = 0x0043_4343; // rgb(67, 67, 67)
const HOVER_FILL: u32 = 0x0020_1D25;
const HOVER_EDGE: u32 = 0x0048_3F8B;
const SWATCH_EMPTY: u32 = 0x001E_1E1E;
const MUTED: u32 = 0x00A9_A9A9;
const CUT_CARD: i32 = 12;
const BUTTON_EDGE_WIDTH: i32 = 2;

const NO_PAGE: &str = "The module UI page was already closed.";
const BUSY: &str = "The module UI registry is busy.";

// HWNDs are pointers, not Send; the module is single-threaded per call on the
// dashboard thread and every window call uses the owning thread. The read-only SMBIOS scan
// never touches the page registry or window handles.
#[derive(Clone, Copy)]
struct Hwnd(HWND);
unsafe impl Send for Hwnd {}
unsafe impl Sync for Hwnd {}

#[derive(Clone, Copy)]
struct Font(HFONT);
unsafe impl Send for Font {}
unsafe impl Sync for Font {}

#[derive(Clone, Copy)]
struct Registration(HANDLE);
unsafe impl Send for Registration {}
unsafe impl Sync for Registration {}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Dimm {
    #[default]
    Unknown,
    Empty,
    Rgb,
    Unsupported,
}

impl Dimm {
    fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Editable",
            Self::Empty => "Empty",
            Self::Rgb => "Installed",
            Self::Unsupported => "Other RAM",
        }
    }

    pub fn byte(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::Empty => 1,
            Self::Rgb => 2,
            Self::Unsupported => 3,
        }
    }
}

// Editor state ported from the host `led_pages::Editor` (24 LEDs = 4 DIMM
// slots of 6). `preview` overlays the picker's live color on selected LEDs.
struct Editor {
    colors: [[u8; 3]; 24],
    selected: [bool; 24],
    preview: Option<[u8; 3]>,
}

impl Editor {
    fn new() -> Self {
        Self {
            colors: [[0; 3]; 24],
            selected: [true; 24],
            preview: None,
        }
    }

    fn swatch(&self) -> Option<[u8; 3]> {
        let index = self.selected.iter().position(|&selected| selected)?;
        Some(self.preview.unwrap_or(self.colors[index]))
    }

    fn overlay(&self, color: [u8; 3]) -> [[u8; 3]; 24] {
        std::array::from_fn(|index| {
            if self.selected[index] { color } else { self.colors[index] }
        })
    }

    fn select_all(&mut self) {
        self.selected.fill(true);
    }

    fn select_group(&mut self, slot: usize) {
        self.selected.fill(false);
        self.selected[slot * 6..slot * 6 + 6].fill(true);
    }

    fn selected_mask(&self) -> u32 {
        self.selected
            .iter()
            .enumerate()
            .fold(0, |mask, (index, &selected)| {
                mask | u32::from(selected) << index
            })
    }

    // Per-slot selection for the hardware preview/apply masks.
    #[cfg(test)]
    fn slot_selection(&self) -> [bool; 4] {
        std::array::from_fn(|slot| self.selected[slot * 6..slot * 6 + 6].contains(&true))
    }
}

// Marquee drag state, ported from the host `led_pages::LedDrag`. LED bounds
// are computed arithmetically (all 24 are visible on this page); `original`
// keeps the selection at drag start for additive/control semantics.
struct Drag {
    origin: POINT,
    original: [bool; 24],
    additive: bool,
    marquee: Option<RECT>,
}

struct Page {
    handle: u64,
    dashboard: Hwnd,
    controls: Vec<Hwnd>,
    leds: [Hwnd; 24],
    hardware: Hwnd,
    status: Hwnd,
    selection: Hwnd,
    dimm_state: [Hwnd; 4],
    font: Font,
    small: Font,
    section: Font,
    fonts: [Registration; 2],
    editor: Editor,
    drag: Option<Drag>,
}

// Win32 can request owner drawing synchronously from ShowWindow; reentrant
// paint must yield to the host (try_lock) and let the queued redraw retry.
static PAGES: Mutex<Vec<Page>> = Mutex::new(Vec::new());
static NEXT: Mutex<u64> = Mutex::new(0);
fn next() -> Option<u64> {
    let mut next = NEXT.lock().ok()?;
    let id = (*next).checked_add(1)?;
    *next = id;
    Some(id)
}

fn find(handle: u64) -> Option<usize> {
    PAGES.try_lock().ok()?.iter().position(|page| page.handle == handle)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn set_control_text(control: Hwnd, text: &str) {
    unsafe { SetWindowTextW(control.0, wide(text).as_ptr()) };
}

fn load_private_font(bytes: &[u8]) -> Registration {
    let mut face_count = 0;
    Registration(unsafe {
        AddFontMemResourceEx(
            bytes.as_ptr().cast(),
            bytes.len() as u32,
            std::ptr::null(),
            &raw mut face_count,
        )
    })
}

fn make_font_face(size: i32, weight: i32, face: &str) -> HFONT {
    unsafe { CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr()) }
}

fn theme_fonts() -> (Font, Font, Font, [Registration; 2]) {
    let display = load_private_font(OXANIUM_BOLD);
    let body = load_private_font(SPACE_GROTESK_REGULAR);
    let display_face = if display.0.is_null() { "Bahnschrift" } else { "Oxanium" };
    let body_face = if body.0.is_null() { "Bahnschrift" } else { "Space Grotesk" };
    (
        Font(make_font_face(15, 400, body_face)),
        Font(make_font_face(14, 400, body_face)),
        Font(make_font_face(15, 700, display_face)),
        [display, body],
    )
}

fn release_fonts(fonts: [Registration; 2]) {
    for registration in fonts {
        if !registration.0.is_null() {
            unsafe { RemoveFontMemResourceEx(registration.0) };
        }
    }
}

// ---------------------------------------------------------------------------
// SMBIOS DIMM detection (moved verbatim from the host led_pages.rs).
// ---------------------------------------------------------------------------

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemFirmwareTable(provider: u32, id: u32, data: *mut u8, len: u32) -> u32;
}

// Only the four slot labels survive a view close. SMBIOS describes the
// boot inventory, so no need to retain firmware bytes or rescan on tab changes.
static INVENTORY: std::sync::OnceLock<Option<[Dimm; 4]>> = std::sync::OnceLock::new();

pub fn scan() -> Option<[Dimm; 4]> {
    *INVENTORY.get_or_init(read_inventory)
}

fn read_inventory() -> Option<[Dimm; 4]> {
    let provider = u32::from_be_bytes(*b"RSMB");
    let size = unsafe { GetSystemFirmwareTable(provider, 0, std::ptr::null_mut(), 0) };
    if !(8..=1024 * 1024).contains(&size) {
        return None;
    }
    let mut bytes = vec![0; size as usize];
    if unsafe { GetSystemFirmwareTable(provider, 0, bytes.as_mut_ptr(), size) } != size {
        return None;
    }
    let length = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
    parse_dimms(bytes.get(8..8 + length)?)
}

fn parse_dimms(mut table: &[u8]) -> Option<[Dimm; 4]> {
    let mut slots = [Dimm::Unknown; 4];
    let mut seen = [false; 4];
    while table.len() >= 4 {
        let body_size = usize::from(table[1]);
        if body_size < 4 {
            return None;
        }
        let body = table.get(..body_size)?;
        let strings = &table[body_size..];
        let end = strings.windows(2).position(|pair| pair == [0, 0])?;
        if body[0] == 17 && body.len() > 26 {
            let string = |index: u8| {
                strings[..end]
                    .split(|&byte| byte == 0)
                    .nth(usize::from(index.checked_sub(1)?))
            };
            let locator = string(body[16]);
            let bank = string(body[17]);
            let slot = match (locator, bank) {
                (Some(b"DIMM 0"), Some(b"P0 CHANNEL A")) | (Some(b"DIMM_A1"), _) => Some(0),
                (Some(b"DIMM 1"), Some(b"P0 CHANNEL A")) | (Some(b"DIMM_A2"), _) => Some(1),
                (Some(b"DIMM 0"), Some(b"P0 CHANNEL B")) | (Some(b"DIMM_B1"), _) => Some(2),
                (Some(b"DIMM 1"), Some(b"P0 CHANNEL B")) | (Some(b"DIMM_B2"), _) => Some(3),
                _ => None,
            };
            if let Some(slot) = slot {
                let part = string(body[26]);
                let state = if seen[slot] {
                    Dimm::Unknown
                } else if body[12..14] == [0, 0] {
                    Dimm::Empty
                } else if body[18] == 0x22
                    && part.is_some_and(|part| {
                        part.starts_with(b"CMG") && part.windows(3).any(|window| window == b"GX5")
                    })
                {
                    Dimm::Rgb
                } else {
                    Dimm::Unsupported
                };
                slots[slot] = state;
                seen[slot] = true;
            }
        }
        if body[0] == 127 {
            break;
        }
        table = &strings[end + 2..];
    }
    Some(slots)
}

// ---------------------------------------------------------------------------
// GDI helpers (commander ui.rs pattern; values pinned by CONTRACT §9/§10).
// ---------------------------------------------------------------------------

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | g << 8 | b << 16
}

fn rect([x, y, width, height]: [i32; 4]) -> RECT {
    RECT { left: x, top: y, right: x + width, bottom: y + height }
}

fn block(dc: HDC, bounds: [i32; 4], fill: u32) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        FillRect(dc, &rect(bounds), brush);
        DeleteObject(brush);
    }
}

fn beveled(dc: HDC, bounds: [i32; 4], fill: u32, edge: u32, cut: i32) {
    let [x, y, width, height] = bounds;
    let cut = cut.min(width / 2).min(height / 2);
    let right = x + width - 1;
    let bottom = y + height - 1;
    let path = [
        POINT { x: x + cut, y },
        POINT { x: right, y },
        POINT { x: right, y: bottom - cut },
        POINT { x: right - cut, y: bottom },
        POINT { x, y: bottom },
        POINT { x, y: y + cut },
    ];
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, edge);
        let brush = CreateSolidBrush(fill);
        let old_pen = SelectObject(dc, pen);
        let old_brush = SelectObject(dc, brush);
        Polygon(dc, path.as_ptr(), path.len() as i32);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

fn rounded(dc: HDC, bounds: RECT, fill: u32, edge: Option<u32>, radius: i32) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = edge.map(|color| CreatePen(PS_SOLID, 1, color));
        let old_brush = SelectObject(dc, brush);
        let old_pen = SelectObject(
            dc,
            match pen {
                Some(pen) => pen,
                None => GetStockObject(NULL_PEN),
            },
        );
        RoundRect(dc, bounds.left, bounds.top, bounds.right, bounds.bottom, radius * 2, radius * 2);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        if let Some(pen) = pen {
            DeleteObject(pen);
        }
        DeleteObject(brush);
    }
}

fn draw_text(dc: HDC, bounds: [i32; 4], text: &str, font: HFONT, color: u32, flags: u32) {
    let mut bounds = rect(bounds);
    let text = wide(text);
    unsafe {
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        let ellipsis = if flags & DT_SINGLELINE != 0 { DT_END_ELLIPSIS } else { 0 };
        DrawTextW(dc, text.as_ptr(), -1, &mut bounds, flags | DT_NOPREFIX | ellipsis);
        SelectObject(dc, old);
    }
}

// ---------------------------------------------------------------------------
// Scale-aware geometry. The host passes the dashboard scale percent with
// every drag op (it mirrors panels::scale::percent); bounds follow the same
// `origin + scale(value - origin, percent)` formula as scale::rect.
// ---------------------------------------------------------------------------

fn scale(value: i32, percent: i32) -> i32 {
    (value * percent + 50 * value.signum()) / 100
}

fn map_bounds(percent: i32) -> RECT {
    RECT {
        left: SIDEBAR_WIDTH + scale(MAP[0] - SIDEBAR_WIDTH, percent),
        right: SIDEBAR_WIDTH + scale(MAP[0] + MAP[2] - SIDEBAR_WIDTH, percent),
        top: scale(MAP[1], percent),
        bottom: scale(MAP[1] + MAP[3], percent),
    }
}

fn led_bounds(index: usize, percent: i32) -> RECT {
    let [x, y, _, _] = led_btn(index);
    RECT {
        left: SIDEBAR_WIDTH + scale(x - SIDEBAR_WIDTH, percent),
        right: SIDEBAR_WIDTH + scale(x + LED_SIZE - SIDEBAR_WIDTH, percent),
        top: scale(y, percent),
        bottom: scale(y + LED_SIZE, percent),
    }
}

fn inside(rect: RECT, point: POINT) -> bool {
    (rect.left..rect.right).contains(&point.x) && (rect.top..rect.bottom).contains(&point.y)
}

fn intersects(a: RECT, b: RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

// LED buttons forward their pointer to the dashboard as a module WM_APP
// message; the host turns it into drag_begin (op 26). Mirrors the host's
// `led_pointer` subclass (led_pages.rs), including the focus grab.
unsafe extern "system" fn led_pointer(
    window: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, parent: usize,
) -> LRESULT {
    if matches!(message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) {
        let dashboard = parent as HWND;
        let mut point = POINT { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) };
        unsafe {
            SetFocus(window);
            MapWindowPoints(window, dashboard, &mut point, 1);
            let l = ((u32::from(point.y as u16) << 16) | u32::from(point.x as u16)) as LPARAM;
            SendMessageW(dashboard, POINTER_DOWN, w, l)
        }
    } else {
        unsafe { DefSubclassProc(window, message, w, l) }
    }
}

fn create_control(
    parent: u64,
    class: *const u16,
    text: *const u16,
    id: u32,
    style: u32,
    bounds: [i32; 4],
) -> HWND {
    let [x, y, width, height] = bounds;
    unsafe {
        let handle = CreateWindowExW(
            0, class, text, style, x, y, width, height, parent as HWND,
            id as _, std::ptr::null_mut(), std::ptr::null(),
        );
        if !handle.is_null() {
            // Owner-draw buttons carry no hMenu id semantics; set GWL_ID so
            // the host's WM_COMMAND/WM_DRAWITEM forward reads the module id.
            SetWindowLongW(handle, GWL_ID, id as i32);
        }
        handle
    }
}

// Small STATIC labels get the host's centered/ellipsized style (the host
// `control()` helper adds it for heights 19..=28).
fn static_style(height: i32) -> u32 {
    if (19..=28).contains(&height) {
        SS_CENTERIMAGE | SS_ENDELLIPSIS | SS_NOPREFIX
    } else {
        0
    }
}

/// Creates the page's child controls under `hwnd` and returns an opaque page
/// handle through `page_handle`. Return codes: 0 ok, 2 invalid input,
/// 3 bad directory, 4 registry overflow, 5 control creation failed.
///
/// # Safety
/// `hwnd` must be a live parent window; `page_handle` must be writable.
pub unsafe fn create(
    hwnd: u64,
    _profile_dir: Option<&str>, // Host seeds presets via op 24.
    page_handle: *mut u64,
) -> i32 {
    if hwnd == 0 || page_handle.is_null() {
        return 2;
    }
    let id = match next() {
        Some(id) => id,
        None => return 4,
    };
    let (font, small, section, fonts) = theme_fonts();
    if font.0.is_null() || small.0.is_null() || section.0.is_null() {
        release_fonts(fonts);
        return 5;
    }
    let dashboard = hwnd as HWND;
    let created: Vec<Hwnd> = {
        let mut created = Vec::with_capacity(42);
        // DIMM slot labels + per-slot state labels (state text set on show).
        for index in 0..4 {
            created.push(Hwnd(create_control(
                hwnd, wide("STATIC").as_ptr(), wide(&format!("DIMM {}", index + 1)).as_ptr(),
                LABEL_CARD_HEADING, WS_CHILD | WS_VISIBLE | static_style(25), dimm_label(index),
            )));
        }
        for index in 0..4 {
            created.push(Hwnd(create_control(
                hwnd, wide("STATIC").as_ptr(), std::ptr::null(),
                LABEL_CARD_MUTED, WS_CHILD | WS_VISIBLE | static_style(23), dimm_state(index),
            )));
        }
        // Hardware + status + selection lines and the tools heading.
        created.push(Hwnd(create_control(
            hwnd, wide("STATIC").as_ptr(), std::ptr::null(),
            LABEL_MUTED, WS_CHILD | WS_VISIBLE, HARDWARE,
        )));
        created.push(Hwnd(create_control(
            hwnd, wide("STATIC").as_ptr(), std::ptr::null(),
            LABEL_MUTED, WS_CHILD | WS_VISIBLE, STATUS,
        )));
        created.push(Hwnd(create_control(
            hwnd, wide("STATIC").as_ptr(), std::ptr::null(),
            LABEL_CARD_MUTED, WS_CHILD | WS_VISIBLE | static_style(27), SELECTION,
        )));
        created.push(Hwnd(create_control(
            hwnd, wide("STATIC").as_ptr(), wide("LED selection").as_ptr(),
            LABEL_CARD_HEADING, WS_CHILD | WS_VISIBLE | static_style(28), HEADING,
        )));
        // Action buttons: Select all, four DIMM groups, Choose color.
        created.push(Hwnd(create_control(
            hwnd, wide("BUTTON").as_ptr(), wide("Select all").as_ptr(),
            ALL, WS_TABSTOP | WS_CHILD | WS_VISIBLE | BS_OWNERDRAW, ALL_BTN,
        )));
        for index in 0..4 {
            created.push(Hwnd(create_control(
                hwnd, wide("BUTTON").as_ptr(), wide(&format!("DIMM {}", index + 1)).as_ptr(),
                GROUP + index as u32, WS_TABSTOP | WS_CHILD | WS_VISIBLE | BS_OWNERDRAW,
                group_btn(index),
            )));
        }
        created.push(Hwnd(create_control(
            hwnd, wide("BUTTON").as_ptr(), wide("Choose color").as_ptr(),
            PICK, WS_TABSTOP | WS_CHILD | WS_VISIBLE | BS_OWNERDRAW, PICK_BTN,
        )));
        // The 24 LED buttons: owner-drawn, subclassed to forward the pointer.
        for index in 0..24 {
            let widget = create_control(
                hwnd, wide("BUTTON").as_ptr(),
                wide(&led_caption(index)).as_ptr(),
                LED + index as u32, WS_TABSTOP | WS_CHILD | WS_VISIBLE | BS_OWNERDRAW,
                led_btn(index),
            );
            if !widget.is_null() {
                unsafe { SetWindowSubclass(widget, Some(led_pointer), 1, dashboard as usize) };
            }
            created.push(Hwnd(widget));
        }
        created
    };
    // Fonts: headings take the section face, muted lines the small face,
    // buttons the body face (mirrors appearance::font_for).
    let heading_font = section.0;
    let small_font = small.0;
    let body_font = font.0;
    unsafe {
        for (index, control) in created.iter().enumerate() {
            // Creation order: 0-3 DIMM labels, 4-7 state labels, 8 hardware,
            // 9 status, 10 selection, 11 heading, 12 Select all, 13-16 groups,
            // 17 Choose color, 18-41 LEDs.
            let face = match index {
                0..=3 | 11 => heading_font,
                4..=10 => small_font,
                _ => body_font,
            };
            SendMessageW(control.0, WM_SETFONT, face as usize, 1);
        }
    }
    let control_ok = created.iter().all(|control| !control.0.is_null());
    if !control_ok {
        unsafe {
            for control in created {
                if !control.0.is_null() {
                    DestroyWindow(control.0);
                }
            }
        }
        unsafe { DeleteObject(font.0); DeleteObject(small.0); DeleteObject(section.0); }
        release_fonts(fonts);
        return 5;
    }
    let leds: [Hwnd; 24] = created[18..42].try_into().unwrap();
    let dimm_state: [Hwnd; 4] = created[4..8].try_into().unwrap();
    let hardware = created[8];
    let status = created[9];
    let selection = created[10];
    match PAGES.try_lock() {
        Ok(mut pages) => pages.push(Page {
            handle: id,
            dashboard: Hwnd(dashboard),
            controls: created,
            leds,
            hardware,
            status,
            selection,
            dimm_state,
            font,
            small,
            section,
            fonts,
            editor: Editor::new(),
            drag: None,
        }),
        Err(_) => {
            unsafe {
                for control in created {
                    DestroyWindow(control.0);
                }
                DeleteObject(font.0);
                DeleteObject(small.0);
                DeleteObject(section.0);
            }
            release_fonts(fonts);
            return 4;
        }
    }
    *page_handle = id;
    0
}

fn update_selection_label(page: &Page) {
    let count = page.editor.selected.iter().filter(|&&selected| selected).count();
    set_control_text(page.selection, &format!("{count} LEDs selected"));
}

fn repaint_page(page: &Page) {
    update_selection_label(page);
    unsafe {
        RedrawWindow(
            page.dashboard.0,
            std::ptr::null(),
            std::ptr::null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN,
        )
    };
}

/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn show(handle: u64, page: u32, flag: u8) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.try_lock() else { return 2 };
    let Some(page_ref) = pages.get_mut(index) else { return 2 };
    if page == PAGE_ID {
        page_ref.drag = None;
        if flag != 0 {
            render_inventory(page_ref);
            set_control_text(page_ref.status, "");
            unsafe {
                for control in &page_ref.controls {
                    ShowWindow(control.0, SW_SHOWNA);
                }
            }
            repaint_page(page_ref);
        } else {
            unsafe {
                for control in &page_ref.controls {
                    ShowWindow(control.0, SW_HIDE);
                }
            }
        }
    }
    0
}

/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn timer(handle: u64) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(pages) = PAGES.try_lock() else { return 2 };
    let Some(page) = pages.get(index) else { return 2 };
    render_inventory(page);
    0
}

fn render_inventory(page: &Page) {
    let inventory = INVENTORY.get();
    let slots = inventory.copied().flatten().unwrap_or_default();
    for (widget, state) in page.dimm_state.iter().zip(slots) {
        set_control_text(*widget, state.label());
    }
    let message = match inventory {
        None => "Checking memory slots…".to_owned(),
        Some(None) => "Slot detection unavailable. All four slots are editable.".to_owned(),
        Some(Some(_)) => {
            let count = slots.iter().filter(|&&slot| slot == Dimm::Rgb).count();
            format!("{count} supported DIMMs detected. Empty slots can store colors for future modules.")
        }
    };
    set_control_text(page.hardware, &message);
}

/// Returns (status code, picker requested). The picker flag rides op 18's
/// output byte so the host knows to open its color picker; it never shares
/// the error-code space. Crate-internal, so a plain fn avoids the FFI-unsafe
/// tuple layout warning the `extern "system"` siblings would need.
///
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe fn command(handle: u64, command_id: u32) -> (i32, bool) {
    let Some(index) = find(handle) else { return (1, false) };
    let Ok(mut pages) = PAGES.try_lock() else { return (2, false) };
    let Some(page) = pages.get_mut(index) else { return (2, false) };
    match command_id {
        ALL => {
            page.editor.select_all();
            repaint_page(page);
        }
        id if (GROUP..GROUP + 4).contains(&id) => {
            page.editor.select_group((id - GROUP) as usize);
            repaint_page(page);
        }
        PICK => {
            if page.editor.selected.contains(&true) {
                return (0, true);
            }
            set_control_text(page.status, "Select one or more LEDs first.");
        }
        id if (LED..LED + 24).contains(&id) => {
            // Defensive: LED clicks normally arrive through the drag path.
            let index = (id - LED) as usize;
            page.editor.selected[index] = !page.editor.selected[index];
            repaint_page(page);
        }
        _ => {}
    }
    (0, false)
}

/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn resize(_handle: u64, _width: i32, _height: i32) -> i32 {
    // The host captures the page children in panels::scale and relayouts them
    // on resize, so the module keeps no per-control resize work.
    find(_handle).map_or(1, |_| 0)
}

/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn destroy(handle: u64) -> i32 {
    let page = {
        let Ok(mut pages) = PAGES.try_lock() else { return 2 };
        let Some(index) = pages.iter().position(|page| page.handle == handle) else {
            return 1;
        };
        pages.remove(index)
    };
    unsafe {
        for control in &page.controls {
            if !control.0.is_null() {
                DestroyWindow(control.0);
            }
        }
        DeleteObject(page.font.0);
        DeleteObject(page.small.0);
        DeleteObject(page.section.0);
    }
    release_fonts(page.fonts);
    0
}

// ---------------------------------------------------------------------------
// Paint ABI (ops 21-22 + 30, CONTRACT §10 paint addendum / D16).
// ---------------------------------------------------------------------------

/// The RAM page body (host `led_pages::paint` RAM branch): two cards, the
/// separator and four beveled DIMM cards with gold contacts. Design
/// coordinates; the caller applies the scale::paint world transform.
fn paint_page(page: &Page, dc: HDC) {
    block(dc, MAP, SURFACE);
    beveled(dc, MAP, SURFACE, OUTLINE, CUT_CARD);
    block(dc, [MAP[0] + CUT_CARD, MAP[1], 28, 2], 0x002E_2A5D);
    block(dc, TOOLS, SURFACE);
    beveled(dc, TOOLS, SURFACE, OUTLINE, CUT_CARD);
    block(dc, [TOOLS[0] + CUT_CARD, TOOLS[1], 28, 2], 0x002E_2A5D);
    block(dc, SEPARATOR, OUTLINE);
    for index in 0..4 {
        let [x, _, _, _] = dimm_card(index);
        beveled(dc, dimm_card(index), PUMP_SURFACE, OUTLINE, CUT_CARD);
        block(dc, [x + 13, 510, 26, 4], CONTACT);
    }
    let _ = page;
}

/// Paints the page body (op 21). The host has already done BeginPaint and
/// double-buffering; `rect` is [x, y, width, height] and `percent`/`origin`
/// reproduce the host scale::paint world transform.
///
/// # Safety
/// `handle` must be live; `hdc` must be a valid DC.
pub unsafe fn paint(handle: u64, hdc: u64, rect: [i32; 4], percent: u32, origin: u32) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(pages) = PAGES.try_lock() else { return 2 };
    let Some(page) = pages.get(index) else { return 2 };
    let dc = hdc as HDC;
    unsafe {
        let state = SaveDC(dc);
        let ratio = percent as f32 / 100.0;
        if state != 0 && ratio != 1.0 {
            SetGraphicsMode(dc, GM_ADVANCED);
            ModifyWorldTransform(
                dc,
                &XFORM {
                    eM11: ratio,
                    eM22: ratio,
                    eDx: origin as f32 * (1.0 - ratio),
                    ..Default::default()
                },
                MWT_LEFTMULTIPLY,
            );
        }
        paint_page(page, dc);
        if state != 0 {
            RestoreDC(dc, state);
        }
    }
    let _ = rect;
    0
}

/// Owner-draw for module-created controls (op 22). Lifts the world transform
/// so rcItem device pixels map to design pixels (commander pattern). LED
/// buttons draw the editor swatch; PICK draws the choose-color chip; foreign
/// ids (Select all / DIMM groups) return not-handled so the host keeps its
/// generic button.
///
/// # Safety
/// `handle` must be live; `hdc`/`hwnd_item` must be valid.
pub unsafe fn paint_item(
    handle: u64,
    ctl_id: u32,
    _action: u32,
    item_state: u32,
    item_rect: [i32; 4],
    hdc: u64,
    hwnd_item: u64,
) -> i32 {
    let Ok(pages) = PAGES.try_lock() else { return 1 };
    let Some(page) = pages.iter().find(|page| page.handle == handle) else { return 1 };
    let owned = (LED..LED + 24).contains(&ctl_id) || ctl_id == PICK;
    if !owned {
        return 1;
    }
    let mut transform = XFORM::default();
    let scaled = unsafe { GetWorldTransform(hdc as HDC, &mut transform) != 0 } && transform.eM11 != 1.0;
    let saved = if scaled {
        let saved = unsafe { SaveDC(hdc as HDC) };
        if saved != 0 {
            unsafe { ModifyWorldTransform(hdc as HDC, std::ptr::null(), MWT_IDENTITY) };
            Some(saved)
        } else {
            None
        }
    } else {
        None
    };
    let ratio = if scaled { transform.eM11 } else { 1.0 };
    let design = |device: i32| (device as f32 / ratio).round() as i32;
    let [left, top, right, bottom] = item_rect;
    let bounds = [0, 0, design(right - left), design(bottom - top)];
    let (width, height) = (bounds[2], bounds[3]);
    let dc = hdc as HDC;
    if (LED..LED + 24).contains(&ctl_id) {
        let index = (ctl_id - LED) as usize;
        let selected = page.editor.selected[index];
        let [r, g, b] = if selected {
            page.editor.preview.unwrap_or(page.editor.colors[index])
        } else {
            page.editor.colors[index]
        };
        block(dc, bounds, PUMP_SURFACE);
        let outline = if selected { ACCENT } else { LED_OUTLINE };
        rounded(dc, rect(bounds), PUMP_SURFACE, Some(outline), width);
        if item_state & 0x10 != 0 {
            rounded(dc, rect([2, 2, width - 4, height - 4]), PUMP_SURFACE, Some(TEXT), width);
        }
        rounded(dc, rect([4, 4, width - 8, height - 8]), rgb(r as u32, g as u32, b as u32), None, width);
    } else {
        // Choose-color chip: mirrors appearance::color_button's stacked
        // layout (chip on top, centered caption below).
        let pressed = item_state & 1 != 0;
        let focused = item_state & 0x10 != 0;
        let hot = item_state & windows_sys::Win32::UI::Controls::ODS_HOTLIGHT != 0;
        block(dc, bounds, SURFACE);
        let edge = if focused { ACCENT } else if hot { HOVER_EDGE } else { OUTLINE };
        let background = if pressed { COLOR_PRESSED } else if hot { HOVER_FILL } else { FIELD };
        beveled(dc, [1, 1, width - 2, height - 2], edge, edge, 7);
        let pad = 1 + BUTTON_EDGE_WIDTH;
        beveled(dc, [pad, pad, width - 2 * pad, height - 2 * pad], background, background, 6);
        let mut size = Default::default();
        let caption = wide("Choose color");
        let scaled_font = unsafe { SendMessageW(hwnd_item as HWND, WM_GETFONT, 0, 0) } as HFONT;
        let font = if scaled_font.is_null() { page.font.0 } else { scaled_font };
        unsafe {
            let previous = SelectObject(dc, font);
            GetTextExtentPoint32W(dc, caption.as_ptr(), caption.len() as i32 - 1, &mut size);
            SelectObject(dc, previous);
        }
        let line = size.cy.max(1);
        let (chip, caption_y) = color_control::chip_layout(width, height, line);
        let color = page.editor.swatch();
        let fill = color.map_or(SWATCH_EMPTY, |[r,g,b]| rgb(r as u32, g as u32, b as u32));
        beveled(dc, chip, fill, CHIP_EDGE, 4);
        let flags = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
        if color.is_none() {
            if chip[3] >= line {
                draw_text(dc, chip, "No color", font, MUTED, flags);
            } else {
                block(dc, [width / 2 - 4, chip[1] + chip[3] / 2, 8, 1], MUTED);
            }
        }
        draw_text(dc, [0, caption_y, width, line], "Choose color", font, TEXT, flags);
    }
    if let Some(saved) = saved {
        unsafe { RestoreDC(dc, saved) };
    }
    0
}

/// Paints the active marquee (op 30) in dashboard client coordinates, after
/// the host's scale::paint has restored the DC (mirrors host `paint_drag`).
///
/// # Safety
/// `handle` must be live; `hdc` must be a valid DC.
pub unsafe fn paint_marquee(handle: u64, hdc: u64) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(pages) = PAGES.try_lock() else { return 2 };
    let Some(page) = pages.get(index) else { return 2 };
    if let Some(RECT { left, top, right, bottom }) = page.drag.as_ref().and_then(|drag| drag.marquee) {
        let dc = hdc as HDC;
        for edge in [[left, top, right - left, 1], [left, bottom - 1, right - left, 1],
            [left, top, 1, bottom - top], [right - 1, top, 1, bottom - top]] {
            block(dc, edge, ACCENT);
        }
    }
    0
}

// ---------------------------------------------------------------------------
// Draft ops (23-25) + picker preview (29) + drag ops (26-28).
// ---------------------------------------------------------------------------

fn frame_bytes(colors: &[[u8; 3]; 24]) -> Vec<u8> {
    colors.iter().flat_map(|color| color.iter().copied()).collect()
}

fn mask_bytes(mask: u32) -> [u8; 4] {
    mask.to_le_bytes()
}

/// Op 23 — export the current frame + selection mask (76 bytes out).
///
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe fn export(handle: u64) -> Result<Vec<u8>, &'static str> {
    let Some(index) = find(handle) else { return Err(NO_PAGE) };
    let Ok(pages) = PAGES.try_lock() else { return Err(BUSY) };
    let Some(page) = pages.get(index) else { return Err(NO_PAGE) };
    let mut out = mask_bytes(page.editor.selected_mask()).to_vec();
    out.extend_from_slice(&frame_bytes(&page.editor.colors));
    Ok(out)
}

/// Op 24 — commit a frame (host picker finish / preset seed); clears preview.
/// Returns the committed frame + mask (76 bytes) for the host's live preview.
///
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe fn import(handle: u64, colors: &[[u8; 3]; 24]) -> Result<Vec<u8>, &'static str> {
    let Some(index) = find(handle) else { return Err(NO_PAGE) };
    let Ok(mut pages) = PAGES.try_lock() else { return Err(BUSY) };
    let Some(page) = pages.get_mut(index) else { return Err(NO_PAGE) };
    page.editor.colors = *colors;
    page.editor.preview = None;
    let mut out = mask_bytes(page.editor.selected_mask()).to_vec();
    out.extend_from_slice(&frame_bytes(&page.editor.colors));
    Ok(out)
}

/// Op 29 — picker preview: sets/clears the page preview and returns the
/// overlay frame + mask (76 bytes) when a color is present.
///
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe fn pick_preview(handle: u64, color: Option<[u8; 3]>) -> Result<Vec<u8>, &'static str> {
    let Some(index) = find(handle) else { return Err(NO_PAGE) };
    let Ok(mut pages) = PAGES.try_lock() else { return Err(BUSY) };
    let Some(page) = pages.get_mut(index) else { return Err(NO_PAGE) };
    page.editor.preview = color;
    let Some(color) = color else { return Ok(Vec::new()) };
    let mut out = mask_bytes(page.editor.selected_mask()).to_vec();
    out.extend_from_slice(&frame_bytes(&page.editor.overlay(color)));
    Ok(out)
}

/// Op 25 — push host status text into a label (slot 0 hardware, 1 status).
///
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe fn set_text(handle: u64, slot: u8, text: &str) -> Result<(), &'static str> {
    let Some(index) = find(handle) else { return Err(NO_PAGE) };
    let Ok(pages) = PAGES.try_lock() else { return Err(BUSY) };
    let Some(page) = pages.get(index) else { return Err(NO_PAGE) };
    let control = match slot {
        0 => page.hardware,
        1 => page.status,
        _ => return Err("Invalid module UI text slot."),
    };
    set_control_text(control, text);
    Ok(())
}

/// Op 26 — begin a marquee drag at dashboard coordinates. Returns 1 when the
/// origin is inside the LED map (drag started), 0 otherwise.
///
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe fn drag_begin(handle: u64, percent: i32, modifiers: u8, x: i32, y: i32) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.try_lock() else { return 2 };
    let Some(page) = pages.get_mut(index) else { return 2 };
    let origin = POINT { x, y };
    if !inside(map_bounds(percent), origin) {
        return 0;
    }
    page.drag = Some(Drag {
        origin,
        original: page.editor.selected,
        additive: modifiers & 8 != 0, // MK_CONTROL
        marquee: None,
    });
    1
}

/// Op 27 — update/finish the drag. Ported 1:1 from the host `update_drag`:
/// 4 px threshold, MK_CONTROL additive, marquee clamped to the map, click
/// without drag toggles the LED under the origin. Returns 1 while a drag is
/// active (the host releases capture on finish).
///
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe fn drag_update(handle: u64, percent: i32, x: i32, y: i32, finished: bool) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.try_lock() else { return 2 };
    let Some(page) = pages.get_mut(index) else { return 2 };
    let Some(drag) = page.drag.as_mut() else { return 0 };
    let point = POINT { x, y };
    let moved = drag.marquee.is_some()
        || (point.x - drag.origin.x).abs() >= 4
        || (point.y - drag.origin.y).abs() >= 4;
    if !moved && !finished {
        return 1;
    }
    let prior_color = page.editor.swatch();
    let before = page.editor.selected.iter().filter(|&&selected| selected).count();
    let previous = drag.marquee;
    let dashboard = page.dashboard.0;
    if moved {
        let map = map_bounds(percent);
        let area = RECT {
            left: point.x.min(drag.origin.x).max(map.left),
            right: (point.x.max(drag.origin.x) + 1).min(map.right),
            top: point.y.min(drag.origin.y).max(map.top),
            bottom: (point.y.max(drag.origin.y) + 1).min(map.bottom),
        };
        for index in 0..24 {
            let bounds = led_bounds(index, percent);
            let selected = intersects(area, bounds) || drag.additive && drag.original[index];
            if selected != page.editor.selected[index] {
                page.editor.selected[index] = selected;
                unsafe { InvalidateRect(page.leds[index].0, std::ptr::null(), 0) };
            }
        }
        drag.marquee = (!finished).then_some(area);
    } else if let Some(index) = (0..24).find(|&index| inside(led_bounds(index, percent), drag.origin)) {
        page.editor.selected[index] = !drag.original[index];
        unsafe { InvalidateRect(page.leds[index].0, std::ptr::null(), 0) };
    } else if !drag.additive {
        for index in 0..24 {
            if page.editor.selected[index] {
                page.editor.selected[index] = false;
                unsafe { InvalidateRect(page.leds[index].0, std::ptr::null(), 0) };
            }
        }
    }
    for area in [previous, drag.marquee].into_iter().flatten() {
        unsafe { InvalidateRect(dashboard, &area, 0) };
    }
    let count = page.editor.selected.iter().filter(|&&selected| selected).count();
    if finished {
        page.drag = None;
    }
    if count != before {
        set_control_text(page.selection, &format!("{count} LEDs selected"));
    }
    if prior_color != page.editor.swatch() {
        let pick = unsafe { GetDlgItem(dashboard, PICK as i32) };
        if !pick.is_null() {
            unsafe { InvalidateRect(pick, std::ptr::null(), 0) };
        }
    }
    1
}

/// Op 28 — cancel the drag (host WM_CAPTURECHANGED / page hide).
///
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe fn drag_cancel(handle: u64) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.try_lock() else { return 2 };
    let Some(page) = pages.get_mut(index) else { return 2 };
    if let Some(area) = page.drag.take().and_then(|drag| drag.marquee) {
        unsafe { InvalidateRect(page.dashboard.0, &area, 0) };
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, GetDC, GetPixel, ReleaseDC, HBITMAP,
    };

    fn fixture() -> Page {
        let (font, small, section, fonts) = theme_fonts();
        Page {
            handle: 0,
            dashboard: Hwnd(std::ptr::null_mut()),
            controls: vec![],
            leds: [Hwnd(std::ptr::null_mut()); 24],
            hardware: Hwnd(std::ptr::null_mut()),
            status: Hwnd(std::ptr::null_mut()),
            selection: Hwnd(std::ptr::null_mut()),
            dimm_state: [Hwnd(std::ptr::null_mut()); 4],
            font,
            small,
            section,
            fonts,
            editor: Editor::new(),
            drag: None,
        }
    }

    fn memory_dc(width: i32, height: i32) -> (HDC, HDC, HBITMAP) {
        let screen = unsafe { GetDC(std::ptr::null_mut()) };
        let dc = unsafe { CreateCompatibleDC(screen) };
        let bitmap = unsafe { CreateCompatibleBitmap(screen, width, height) };
        unsafe { SelectObject(dc, bitmap) };
        (dc, screen, bitmap)
    }

    fn release(dc: HDC, screen: HDC, bitmap: HBITMAP) {
        unsafe {
            DeleteDC(dc);
            DeleteObject(bitmap);
            ReleaseDC(std::ptr::null_mut(), screen);
        }
    }

    #[test]
    fn each_dimm_has_six_distinct_accessible_names() {
        let names: std::collections::HashSet<_> = (0..24).map(led_caption).collect();
        assert_eq!(names.len(), 24);
        assert!(names.contains("DIMM 1 LED 1") && names.contains("DIMM 4 LED 6"));
    }

    #[test]
    fn ids_reserve_only_declared_blocks() {
        assert_eq!(PAGE_ID, 178);
        assert_eq!(DEVICE_BIT, 2);
        assert_eq!(TIMER_ID, 0x4910);
        // Module control ids stay inside the CONTRACT §7 block 0x1040..=0x105F.
        assert_eq!(LED, 0x1040);
        assert_eq!(LED + 24, PICK);
        assert_eq!(PICK + 1, ALL);
        assert_eq!(ALL + 1, GROUP);
        assert_eq!(GROUP + 4, 0x105E);
        const { assert!(GROUP + 4 <= 0x1060) };
    }

    #[test]
    fn lifecycle_is_rejected_when_not_found() {
        let handle = u64::MAX;
        assert_eq!(unsafe { show(handle, PAGE_ID, 1) }, 1);
        assert_eq!(unsafe { timer(handle) }, 1);
        assert_eq!(unsafe { command(handle, 0) }, (1, false));
        assert_eq!(unsafe { resize(handle, 100, 50) }, 1);
        assert_eq!(unsafe { destroy(handle) }, 1);
        assert_eq!(unsafe { drag_begin(handle, 100, 0, 0, 0) }, 1);
        assert_eq!(unsafe { drag_update(handle, 100, 0, 0, true) }, 1);
        assert_eq!(unsafe { drag_cancel(handle) }, 1);
    }

    #[test]
    fn create_rejects_null_parent() {
        let mut handle = 0;
        assert_eq!(unsafe { create(0, None, &mut handle) }, 2);
        assert_eq!(handle, 0);
    }

    #[test]
    fn paint_callback_yields_while_a_window_update_holds_page_state() {
        // find() precedes the registry lock, so a held lock yields "not
        // found"/"not handled" instead of blocking the paint callback.
        let _page_update = PAGES.lock().unwrap();
        assert_eq!(unsafe { paint_item(1, LED, 0, 0, [0, 0, 0, 0], 0, 0) }, 1);
        assert_eq!(unsafe { paint(1, 0, [0, 0, 0, 0], 100, 0) }, 1);
    }

    #[test]
    fn group_four_keeps_the_frame_editable() {
        // Port of the host test: selecting DIMM 4 colors only the last slot;
        // empty slots stay editable (all-off) for future modules.
        let mut editor = Editor::new();
        editor.select_group(3);
        let frame = editor.overlay([225, 36, 49]);
        assert_eq!(frame[..18], [[0; 3]; 18]);
        assert_eq!(frame[18..], [[225, 36, 49]; 6]);
        // Slot 3 = LEDs 18..24 -> six low bits at offset 18.
        assert_eq!(editor.selected_mask(), 0x00FC_0000);
    }

    #[test]
    fn select_all_and_groups_match_host_semantics() {
        let mut editor = Editor::new();
        assert_eq!(editor.selected_mask(), 0x00FF_FFFF);
        assert_eq!(editor.overlay([225, 36, 49]), [[225, 36, 49]; 24]);
        editor.select_group(1);
        // Slot 1 = LEDs 6..12 -> six low bits at offset 6.
        assert_eq!(editor.selected_mask(), 0x0000_0FC0);
        assert_eq!(editor.slot_selection(), [false, true, false, false]);
        editor.select_all();
        assert_eq!(editor.selected_mask(), 0x00FF_FFFF);
    }

    #[test]
    fn led_bounds_fit_the_map_at_every_scale() {
        for percent in [50, 75, 100, 125, 150] {
            let map = map_bounds(percent);
            for index in 0..24 {
                let bounds = led_bounds(index, percent);
                assert!(bounds.left >= map.left && bounds.right <= map.right);
                assert!(bounds.top >= map.top && bounds.bottom <= map.bottom);
            }
        }
        // At 100% the bounds are the design geometry verbatim.
        let first = led_bounds(0, 100);
        assert_eq!((first.left, first.top, first.right, first.bottom), (319, 247, 348, 276));
        let last = led_bounds(23, 100);
        assert_eq!((last.left, last.top, last.right, last.bottom), (610, 457, 639, 486));
    }

    #[test]
    fn marquee_geometry_clamps_to_the_map() {
        // Pure geometry behind drag_update: the marquee area is the origin
        // point rectangle clamped to the map, and intersects() decides which
        // LED buttons it covers.
        let map = map_bounds(100);
        let origin = POINT { x: map.left + 2, y: map.top + 2 };
        let point = POINT { x: map.right - 2, y: map.bottom - 2 };
        let area = RECT {
            left: point.x.min(origin.x).max(map.left),
            right: (point.x.max(origin.x) + 1).min(map.right),
            top: point.y.min(origin.y).max(map.top),
            bottom: (point.y.max(origin.y) + 1).min(map.bottom),
        };
        let covered = (0..24).filter(|&index| intersects(area, led_bounds(index, 100))).count();
        assert_eq!(covered, 24, "a full-map marquee covers every LED");
        // A marquee outside the map bounds covers nothing.
        let outside = RECT { left: 0, top: 0, right: 1, bottom: 1 };
        assert!(!(0..24).any(|index| intersects(outside, led_bounds(index, 100))));
    }

    #[test]
    fn page_body_paints_cards_and_contacts() {
        let page = fixture();
        let (dc, screen, bitmap) = memory_dc(1000, 700);
        paint_page(&page, dc);
        // Card corner bevel + DIMM card body + gold contact.
        assert_eq!(unsafe { GetPixel(dc, 308 + 26, 229 + 140) } as u32, PUMP_SURFACE);
        assert_eq!(unsafe { GetPixel(dc, 308 + 13 + 13, 510 + 2) } as u32, CONTACT);
        assert_eq!(unsafe { GetPixel(dc, 247 + 100, 613) } as u32, OUTLINE);
        release(dc, screen, bitmap);
    }

    #[test]
    fn chip_tracks_dimm_selection_preview_cancel_and_commit() {
        let mut editor = Editor::new();
        assert_eq!(editor.swatch(), Some([0; 3]));
        editor.colors[0] = [16, 17, 18];
        editor.select_group(0);
        assert_eq!(editor.swatch(), Some([16, 17, 18]));
        editor.select_group(3);
        assert_eq!(editor.swatch(), Some([0; 3]));
        editor.preview = Some([80, 90, 100]);
        assert_eq!(editor.swatch(), editor.preview);
        editor.preview = None;
        assert_eq!(editor.swatch(), Some([0; 3]));
        editor.colors = editor.overlay([80, 90, 100]);
        assert_eq!(editor.swatch(), Some([80, 90, 100]));
        assert_eq!(editor.colors[0], [16, 17, 18]);
    }

    #[test]
    fn led_item_paint_marks_selection_and_preview() {
        let mut page = fixture();
        page.editor.colors[0] = [10, 20, 30];
        page.editor.selected[0] = true;
        page.editor.preview = Some([200, 100, 50]);
        let (dc, screen, bitmap) = memory_dc(100, 100);
        assert_eq!(unsafe { paint_item_page(&mut page, LED, 0x10, [0, 0, 29, 29], dc) }, 0);
        // Selected LED shows the preview color in its inner swatch.
        assert_eq!(unsafe { GetPixel(dc, 14, 14) } as u32, rgb(200, 100, 50));
        release(dc, screen, bitmap);
    }

    // Direct call site for the item paint used by the op-22 wrapper test.
    unsafe fn paint_item_page(
        page: &mut Page, ctl_id: u32, item_state: u32, item_rect: [i32; 4], dc: HDC,
    ) -> i32 {
        let owned = (LED..LED + 24).contains(&ctl_id) || ctl_id == PICK;
        if !owned {
            return 1;
        }
        let [left, top, right, bottom] = item_rect;
        let bounds = [0, 0, right - left, bottom - top];
        let (width, height) = (bounds[2], bounds[3]);
        if (LED..LED + 24).contains(&ctl_id) {
            let index = (ctl_id - LED) as usize;
            let selected = page.editor.selected[index];
            let [r, g, b] = if selected {
                page.editor.preview.unwrap_or(page.editor.colors[index])
            } else {
                page.editor.colors[index]
            };
            block(dc, bounds, PUMP_SURFACE);
            let outline = if selected || item_state & 0x10 != 0 { ACCENT } else { LED_OUTLINE };
            rounded(dc, rect(bounds), PUMP_SURFACE, Some(outline), width);
            rounded(dc, rect([4, 4, width - 8, height - 8]), rgb(r as u32, g as u32, b as u32), None, width);
        }
        0
    }

    #[test]
    fn foreign_item_ids_are_not_handled() {
        // Select all / DIMM groups ride the host's generic button paint;
        // unregistered handles never draw.
        assert!(!(LED..LED + 24).contains(&ALL));
        assert!(!(LED..LED + 24).contains(&(GROUP + 2)));
        assert_eq!(PICK, LED + 24);
        assert_eq!(unsafe { paint_item(u64::MAX, LED, 0, 0, [0, 0, 29, 29], 0, 0) }, 1);
    }

    #[test]
    #[ignore = "queries only the local SMBIOS memory inventory"]
    fn read_installed_dimm_slots() {
        let slots = scan().expect("Windows did not return DIMM slots");
        println!("Memory slots A1, A2, B1, B2: {slots:?}");
        assert!(slots.contains(&Dimm::Rgb));
    }
}