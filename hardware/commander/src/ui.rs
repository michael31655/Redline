// Proof-of-concept page for the module UI lifecycle (CONTRACT §8, ops 14-20).
// Deliberately plain: standard controls only, no owner-draw or theme hooks.
// Its job is to pin the ui_* ABI end-to-end (host harness:
// `Redline.exe check-module-ui`) before the full Cooling page ports over.
// Handles are opaque u64 ids, never HWNDs; the parent HWND rides along as a
// numeric value in op 15 so nothing pointer-shaped crosses the boundary twice.
use crate::plan::{valid_curve, Plan, CUSTOM, FIXED_PERCENT, FIXED_RPM};
use crate::wire::{Reading, Sample};
use std::{collections::VecDeque, sync::Mutex, time::Instant};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::{
    Foundation::{POINT, RECT, HWND},
    Graphics::Gdi::{
        AddFontMemResourceEx, CreateFontIndirectW,
        CreateFontW, CreatePen, CreatePolygonRgn, CreateSolidBrush, DeleteObject,
        DrawTextW, FillRect, FillRgn, GetObjectW, GetStockObject, GetWorldTransform,
        LOGFONTW, ModifyWorldTransform, Polygon, Polyline, RemoveFontMemResourceEx,
        RestoreDC, RoundRect, SaveDC, SelectObject, SetBkMode, SetGraphicsMode, SetTextColor,
        XFORM, GM_ADVANCED, HDC, HFONT, MWT_IDENTITY, MWT_LEFTMULTIPLY, NULL_PEN,
        PS_SOLID, TRANSPARENT, WINDING, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    },
    UI::WindowsAndMessaging::{
        GetWindowTextW,
        CreateWindowExW, DestroyWindow, SetWindowLongW, SetWindowPos, SetWindowTextW,
        ShowWindow, SW_HIDE, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOWNA, WS_CHILD, WS_VISIBLE,
        WS_EX_RIGHT, GWL_ID,
    },
};

// Standard button styles are not exported by windows-sys 0.61; BS_PUSHBUTTON
// is the documented Win32 value (userenv.h / winuser.h).
const BS_PUSHBUTTON: u32 = 0;
// Owner-draw button style (winuser.h); the module draws fan cards and preset
// options itself via op 22, so it creates them BS_OWNERDRAW and sets GWL_ID.
const BS_OWNERDRAW: u32 = 0x0B;

// Page id 173 mirrors window::COOLING; the device bit indexes the host's
// Device enum (Cooling = 3). Control and timer ids live in the module
// reservations declared in CONTRACT §7.
pub const PAGE_ID: u32 = 173;
pub const DEVICE_BIT: u8 = 3;
pub const BUTTON_ID: u32 = 0x1000;
pub const TIMER_ID: u32 = 0x4900;

const LABEL_TEXT: &str = "Redline module page";
const BUTTON_TEXT: &str = "Module UI check";
pub const MARKER_FILE: &str = "commander-poc.txt";

// Module-reserved owner-draw control ids (CONTRACT §7, decision D3): the PoC
// button keeps 0x1000; fan cards and preset option buttons follow the host
// cooling layout (ids 530/550 there) inside the module block.
pub const FAN_CARDS: u32 = 0x1010;
pub const OPTIONS: u32 = 0x1020;
// Host cooling VIEW (preview) command id, mirrored so op 18 can toggle the
// preview from a button click. The host does not forward this to the module
// yet; the module handles it locally for drivable interaction.
const VIEW_COMMAND: u32 = 11;

const PRESET_NAMES: [&str; 8] = [
    "Quiet",
    "Balanced",
    "Extreme",
    "Custom Curve",
    "Fixed %",
    "Fixed RPM",
    "Zero RPM",
    "Variable Speed",
];

// Theme fonts (D11): embedded mirrors of the host's assets, registered per
// page with AddFontMemResourceEx and removed on destroy.
const OXANIUM_BOLD: &[u8] = include_bytes!("../../../assets/Oxanium-Bold.ttf");
const SPACE_GROTESK_REGULAR: &[u8] = include_bytes!("../../../assets/SpaceGrotesk-Regular.ttf");

// Page geometry ported 1:1 from the host cooling page (design space).
const SIDEBAR_WIDTH: i32 = 217;
const DESIGN_WIDTH: i32 = 800;
const CARD_TOP: i32 = 233;
const CARD_HEIGHT: i32 = 82;
const CARD_GAP: i32 = 10;
const CHART_TOP: i32 = CARD_TOP + 2 * CARD_HEIGHT + CARD_GAP + 14;
const CHART_HEIGHT: i32 = 252;
const FIELD_X: i32 = 425;
const RIGHT: i32 = SIDEBAR_WIDTH + DESIGN_WIDTH - 25;
const CUT_CARD: i32 = 12;

// HWNDs are pointers, not Send; the module is single-threaded per call and
// every window call happens under the PAGES lock, so the wrapper is sound.
#[derive(Clone, Copy)]
struct Hwnd(HWND);
unsafe impl Send for Hwnd {}
unsafe impl Sync for Hwnd {}

#[derive(Clone, Copy)]
struct Font(HFONT);
unsafe impl Send for Font {}
unsafe impl Sync for Font {}

/// AddFontMemResourceEx registrations. Same single-thread-under-lock soundness
/// argument as `Hwnd`.
#[derive(Clone, Copy)]
struct Registration(HANDLE);
unsafe impl Send for Registration {}
unsafe impl Sync for Registration {}

/// Page state owned by the module (the host's `cooling::Controls` fields that
/// painting reads). Fed by `observe` from the sensor session on each ui_timer
/// tick (5c); painting stays inert until `has_hub` flips, exactly like the host
/// page, and reaches the screen once the host forwards paint (ops 21-22).
#[derive(Clone)]
struct PageState {
    has_hub: bool,
    pump: bool,
    present: u8,
    selected: usize,
    preview: bool,
    history: VecDeque<(Instant, Sample)>,
    plan: Plan,
}

impl Default for PageState {
    fn default() -> Self {
        Self {
            has_hub: false,
            pump: false,
            present: 0xFF,
            selected: 0,
            preview: false,
            history: VecDeque::new(),
            plan: Plan::default(),
        }
    }
}

struct Page {
    handle: u64,
    dir: Option<std::path::PathBuf>,
    label: Hwnd,
    button: Hwnd,
    controls: Vec<Hwnd>,
    font: Font,
    brand: Font,
    fonts: [Registration; 2],
    state: PageState,
    ticks: u32,
    width: i32,
    height: i32,
}

static PAGES: Mutex<Vec<Page>> = Mutex::new(Vec::new());
static NEXT: Mutex<u64> = Mutex::new(0);
fn next() -> Option<u64> {
    let mut next = NEXT.lock().ok()?;
    let id = (*next).checked_add(1)?;
    *next = id;
    Some(id)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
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

// Mirrors the host editor resources for the faces the cooling page draws:
// body 15/400 (labels, buttons) and brand 18/700 (large measurements), with
// the host's Bahnschrift fallbacks when registration fails.
fn theme_fonts() -> (Font, Font, [Registration; 2]) {
    let display = load_private_font(OXANIUM_BOLD);
    let body = load_private_font(SPACE_GROTESK_REGULAR);
    let display_face = if display.0.is_null() { "Bahnschrift" } else { "Oxanium" };
    let body_face = if body.0.is_null() { "Bahnschrift" } else { "Space Grotesk" };
    (
        Font(make_font_face(15, 400, body_face)),
        Font(make_font_face(18, 700, display_face)),
        [display, body],
    )
}

fn find(handle: u64) -> Option<usize> {
    PAGES.lock().ok()?.iter().position(|page| page.handle == handle)
}

fn button_text(ticks: u32) -> String {
    format!("{BUTTON_TEXT} ({ticks})")
}

/// Creates the page's child controls under `hwnd` and returns an opaque page
/// handle through `page_handle`. Return codes: 0 ok, 2 invalid input,
/// 3 bad directory, 4 registry overflow, 5 control creation failed.
///
/// # Safety
/// `hwnd` must be a live parent window; `page_handle` must be writable.
pub unsafe fn create(
    hwnd: u64,
    profile_dir: Option<&str>,
    page_handle: *mut u64,
) -> i32 {
    if hwnd == 0 || page_handle == std::ptr::null_mut() {
        return 2;
    }
    let dir = match profile_dir {
        Some(dir) => match std::path::PathBuf::try_from(dir) {
            Ok(dir) => Some(dir),
            Err(_) => return 3,
        },
        None => None,
    };
    let id = match next() {
        Some(id) => id,
        None => return 4,
    };
    // Theme fonts (D11: the module owns its fonts): embedded TTFs registered
    // privately for this page, with the host's Bahnschrift fallbacks.
    let (font, brand, fonts) = theme_fonts();
    if font.0.is_null() || brand.0.is_null() {
        for registration in fonts {
            if !registration.0.is_null() {
                unsafe { RemoveFontMemResourceEx(registration.0) };
            }
        }
        return 5;
    }
    // D11: the page body is owner-drawn by the module (ops 21-22), so the
    // interactive fan cards and preset options are created here as invisible
    // BS_OWNERDRAW children the host's WM_DRAWITEM/WM_COMMAND forward. The PoC
    // label/button are hidden but kept for the marker harness (op 18).
    let label = unsafe {
        CreateWindowExW(
            0, wide("STATIC").as_ptr(), wide(LABEL_TEXT).as_ptr(),
            WS_CHILD | WS_VISIBLE, 20, 40, 300, 30, hwnd as HWND, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(),
        )
    };
    let button = unsafe {
        CreateWindowExW(
            0, wide("BUTTON").as_ptr(), wide(BUTTON_TEXT).as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON, 20, 90, 200, 34,
            hwnd as HWND, BUTTON_ID as _, std::ptr::null_mut(), std::ptr::null(),
        )
    };
    let created: Vec<Hwnd> = {
        let mut created = Vec::with_capacity(17);
        for index in 0..8 {
            let [x, y, width, height] = fan_bounds(index);
            created.push(Hwnd(create_control(
                hwnd, wide("BUTTON").as_ptr(), FAN_CARDS + index as u32, WS_VISIBLE | BS_OWNERDRAW, x, y, width, height, 0,
            )));
        }
        for index in 0..8 {
            let [x, y, width, height] = input_bounds(index);
            created.push(Hwnd(create_control(
                hwnd, wide("BUTTON").as_ptr(), OPTIONS + index as u32, WS_VISIBLE | BS_OWNERDRAW, x, y, width, height, WS_EX_RIGHT,
            )));
        }
        created
    };
    let label_ok = !label.is_null() && !button.is_null();
    let control_ok = created.iter().all(|control| !control.0.is_null());
    if !label_ok || !control_ok {
        unsafe {
            DestroyWindow(label);
            DestroyWindow(button);
            for control in created {
                if !control.0.is_null() {
                    DestroyWindow(control.0);
                }
            }
            DeleteObject(font.0);
            DeleteObject(brand.0);
            for registration in fonts {
                if !registration.0.is_null() {
                    RemoveFontMemResourceEx(registration.0);
                }
            }
        }
        return if label_ok { 5 } else { 2 };
    }
    match PAGES.lock() {
        Ok(mut pages) => pages.push(Page {
            handle: id,
            dir,
            label: Hwnd(label),
            button: Hwnd(button),
            controls: created,
            font,
            brand,
            fonts,
            state: PageState::default(),
            ticks: 0,
            width: 0,
            height: 0,
        }),
        Err(_) => {
            unsafe {
                DestroyWindow(label);
                DestroyWindow(button);
                for control in created {
                    if !control.0.is_null() {
                        DestroyWindow(control.0);
                    }
                }
                DeleteObject(font.0);
                DeleteObject(brand.0);
                for registration in fonts {
                    if !registration.0.is_null() {
                        RemoveFontMemResourceEx(registration.0);
                    }
                }
            }
            return 4;
        }
    }
    // Hide the PoC label/button; the page paints its own body (op 21).
    unsafe {
        ShowWindow(label, SW_HIDE);
        ShowWindow(button, SW_HIDE);
    }
    *page_handle = id;
    0
}

fn create_control(
    parent: u64,
    class: *const u16,
    id: u32,
    style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    ex: u32,
) -> HWND {
    unsafe {
        let handle = CreateWindowExW(
            ex, class, std::ptr::null(), style, x, y, width, height, parent as HWND,
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(),
        );
        if !handle.is_null() {
            // Owner-draw buttons carry no hMenu; set the control id the host's
            // WM_COMMAND/WM_DRAWITEM forward reads via GetWindowLong(GWL_ID).
            SetWindowLongW(handle, GWL_ID, id as i32);
        }
        handle
    }
}
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn show(handle: u64, page: u32, show: bool) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.lock() else { return 2 };
    let Some(page_ref) = pages.get_mut(index) else { return 2 };
    if page == PAGE_ID {
        unsafe {
            let mut controls = vec![page_ref.label.0, page_ref.button.0];
            controls.extend(page_ref.controls.iter().map(|control| control.0));
            for control in controls {
                ShowWindow(control, if show { SW_SHOWNA } else { SW_HIDE });
            }
        }
        // The PoC label/button stay hidden; the page paints its own body.
        unsafe {
            ShowWindow(page_ref.label.0, SW_HIDE);
            ShowWindow(page_ref.button.0, SW_HIDE);
        }
    }
    0
}

/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn timer(handle: u64) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.lock() else { return 2 };
    let Some(page) = pages.get_mut(index) else { return 2 };
    unsafe { SetWindowTextW(page.button.0, wide(&button_text(page.ticks)).as_ptr()) };
    page.ticks = page.ticks.saturating_add(1);
    // 5c feed: pull one reading from the module's own sensor session when one
    // is running. Dormant until the host forwards WM_TIMER/paint (task 6/7), so
    // there is zero behavior change today; the page paints from fed state via
    // op 21 once the host wires it.
    if let Some(reading) = crate::session::latest() {
        observe(page, &reading, crate::session::pump(), Instant::now());
    }
    0
}

/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn command(handle: u64, command_id: u32) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.lock() else { return 2 };
    let Some(page) = pages.get_mut(index) else { return 2 };
    // Fan cards select a channel (and leave preview); preset options and the
    // VIEW button toggle preview. Mirrors the host cooling `handle`.
    if (FAN_CARDS..FAN_CARDS + 8).contains(&command_id) {
        page.state.selected = (command_id - FAN_CARDS) as usize;
        page.state.preview = false;
    } else if (OPTIONS..OPTIONS + 8).contains(&command_id) && page.state.selected < 6 {
        page.state.preview = true;
    } else if command_id == VIEW_COMMAND {
        page.state.preview = !page.state.preview;
    }
    // PoC marker: the check-module-ui harness asserts this on the button id.
    if command_id == BUTTON_ID {
        if let Some(dir) = page.dir.clone() {
            let _ = std::fs::write(dir.join(MARKER_FILE), b"clicked\n");
        }
    }
    0
}

/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn resize(handle: u64, width: i32, height: i32) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.lock() else { return 2 };
    let Some(page) = pages.get_mut(index) else { return 2 };
    unsafe {
        SetWindowPos(
            page.label.0, std::ptr::null_mut(), 20, 40, width.saturating_sub(40).max(0), 30,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    page.width = width;
    page.height = height;
    0
}

/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn destroy(handle: u64) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.lock() else { return 2 };
    let Some(page) = pages.get(index) else { return 2 };
    unsafe {
        DestroyWindow(page.label.0);
        DestroyWindow(page.button.0);
        for control in &page.controls {
            if !control.0.is_null() {
                DestroyWindow(control.0);
            }
        }
        DeleteObject(page.font.0);
        DeleteObject(page.brand.0);
        for registration in page.fonts {
            if !registration.0.is_null() {
                RemoveFontMemResourceEx(registration.0);
            }
        }
    }
    pages.remove(index);
    0
}

// ---------------------------------------------------------------------------
// Paint ABI (ops 21-22, CONTRACT §10 paint addendum / decision D11).
//
// Handles cross as plain u64 values valid only for the call (D10/D11). The
// host keeps BeginPaint/EndPaint, double-buffering and WM_CTLCOLOR; the
// module owns page-body paint and owner-draw for controls it created.
//
// Return codes: paint -> 0 ok (always handled), 1/2 registry errors.
// paint_item -> 0 handled, 1 not handled (foreign control or dead page; the
// host draws its generic button), 2/4 registry errors.

// Minimal mirror of the host palette (appearance.rs); task 5b ports the full
// page theme + embedded TTFs.
const FIELD: u32 = 0x0018_1818; // rgb(24, 24, 24)
const SURFACE: u32 = 0x000D_0D0D; // rgb(13, 13, 13)
const OUTLINE: u32 = 0x0028_2828; // rgb(40, 40, 40)
const TEXT: u32 = 0x00F5_F5F5; // rgb(245, 245, 245)
const ACCENT: u32 = 0x005C_53FF; // rgb(255, 83, 92)
const MUTED: u32 = 0x00A9_A9A9; // rgb(169, 169, 169)
const CUT_BUTTON: i32 = 7;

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

fn card(dc: HDC, bounds: [i32; 4]) {
    beveled(dc, bounds, SURFACE, OUTLINE, CUT_CARD);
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
        if let Some(pen) = pen {
            DeleteObject(pen);
        }
        SelectObject(dc, old_pen);
        DeleteObject(brush);
    }
}

/// Mirrors the host's scale::paint_text: GDI's fractional world transform
/// bunches glyphs, so text is drawn at the final pixel size with the
/// transform lifted and the font scaled to the device ratio.
fn paint_text(dc: HDC, bounds: [i32; 4], font: HFONT, draw: impl FnOnce([i32; 4], HFONT)) {
    let mut transform = XFORM::default();
    unsafe {
        if GetWorldTransform(dc, &mut transform) == 0 || transform.eM11 == 1.0 {
            draw(bounds, font);
            return;
        }
        let [x, y, width, height] = bounds;
        let map_x = |x| (x as f32 * transform.eM11 + transform.eDx).round() as i32;
        let map_y = |y| (y as f32 * transform.eM22 + transform.eDy).round() as i32;
        let state = SaveDC(dc);
        if state == 0 {
            draw(bounds, font);
            return;
        }
        ModifyWorldTransform(dc, std::ptr::null(), MWT_IDENTITY);
        let scaled = scaled_font(font, (transform.eM22 * 100.0).round() as i32);
        draw(
            [
                map_x(x),
                map_y(y),
                map_x(x + width) - map_x(x),
                map_y(y + height) - map_y(y),
            ],
            scaled,
        );
        RestoreDC(dc, state);
        if scaled != font {
            DeleteObject(scaled);
        }
    }
}

fn scaled_font(font: HFONT, percent: i32) -> HFONT {
    let mut spec = LOGFONTW::default();
    unsafe {
        if GetObjectW(
            font,
            std::mem::size_of::<LOGFONTW>() as i32,
            (&mut spec as *mut LOGFONTW).cast(),
        ) == 0
            || percent == 100
        {
            return font;
        }
        let height = ((spec.lfHeight * percent + 50 * spec.lfHeight.signum()) / 100).min(-10);
        if height == spec.lfHeight {
            return font;
        }
        spec.lfHeight = height;
        let scaled = CreateFontIndirectW(&spec);
        if scaled.is_null() {
            font
        } else {
            scaled
        }
    }
}

fn label(page: &Page, dc: HDC, bounds: [i32; 4], text: &str, ink: u32, large: bool) {
    let font = if large { page.brand.0 } else { page.font.0 };
    paint_text(dc, bounds, font, |bounds, font| {
        draw_text(dc, bounds, text, font, ink, DT_SINGLELINE | DT_VCENTER);
    });
}

fn sensor_color(channel: usize) -> u32 {
    if channel == 7 {
        rgb(255, 181, 90)
    } else {
        rgb(103, 205, 255)
    }
}

fn channel_name(channel: usize) -> String {
    match channel {
        6 => "Pump".into(),
        7 => "Coolant".into(),
        _ => format!("Fan #{}", channel + 1),
    }
}

fn measurement(channel: usize, value: Option<u16>) -> String {
    match (channel, value) {
        (7, Some(t)) => format!("{:.1} °C", f32::from(t) / 10.0),
        (7, None) => "— °C".into(),
        (_, Some(rpm)) => format!("{rpm} RPM"),
        (_, None) => "— RPM".into(),
    }
}

fn presence(sample: &Sample) -> u8 {
    sample
        .iter()
        .enumerate()
        .fold(0, |mask, (index, value)| mask | ((value.is_some() as u8) << index))
}

/// Feeds one sensor reading into the page state, mirroring the host cooling
/// tick (`cooling.rs`): `has_hub`/`pump` come from the live session, `present`
/// is the sample's presence mask (left untouched on a failed read), and history
/// keeps a 60-second window. This is the 5c feed; the page still paints inert
/// until `has_hub` flips, and goes live on screen once the host forwards paint.
fn observe(page: &mut Page, reading: &Reading, pump: bool, now: Instant) {
    page.state.has_hub = true;
    page.state.pump = pump;
    if let Ok(sample) = reading {
        page.state.present = presence(sample);
    }
    let mut history = std::mem::take(&mut page.state.history);
    history.retain(|(time, _)| now.duration_since(*time).as_secs() < 60);
    history.push_back((now, reading.as_ref().ok().copied().unwrap_or([None; 8])));
    page.state.history = history;
}

fn history_seconds(history: &VecDeque<(Instant, Sample)>) -> i32 {
    match (history.front(), history.back()) {
        (Some((first, _)), Some((last, _))) => last
            .duration_since(*first)
            .as_millis()
            .div_ceil(1000)
            .clamp(2, 60) as i32,
        _ => 2,
    }
}

fn fan_bounds(index: usize) -> [i32; 4] {
    let width = (RIGHT - 247 - CARD_GAP * 3) / 4;
    [
        247 + index as i32 % 4 * (width + CARD_GAP),
        CARD_TOP + index as i32 / 4 * (CARD_HEIGHT + CARD_GAP),
        width,
        CARD_HEIGHT,
    ]
}

fn input_bounds(index: usize) -> [i32; 4] {
    if index < 6 {
        [
            FIELD_X + 75 * (index % 2) as i32,
            CHART_TOP + 105 + 32 * (index / 2) as i32,
            58,
            24,
        ]
    } else {
        [FIELD_X, CHART_TOP + 105, 94, 24]
    }
}

fn selected_preset(page: &Page) -> u8 {
    if page.state.selected < 6 {
        page.state.plan.presets[page.state.selected]
    } else {
        u8::MAX
    }
}

fn graph_bounds(page: &Page) -> [i32; 4] {
    let inputs = page.state.preview
        && matches!(selected_preset(page), CUSTOM | FIXED_PERCENT | FIXED_RPM);
    let x = if inputs { 615 } else { FIELD_X };
    [x, CHART_TOP + 48, RIGHT - x - 17, 186]
}

fn preview_plan(page: &Page) -> Result<Plan, ()> {
    let plan = page.state.plan;
    if !plan.presets.iter().all(|&preset| u8::from(preset) < PRESET_NAMES.len() as u8)
        || plan.fixed_percent > 100
        || !(1..=6000).contains(&plan.fixed_rpm)
        || !valid_curve(plan.custom)
    {
        return Err(());
    }
    Ok(plan)
}

fn trace(dc: HDC, points: &[POINT], color: u32) {
    if let [point] = points {
        block(dc, [point.x - 1, point.y - 1, 3, 3], color);
    } else if !points.is_empty() {
        unsafe {
            let pen = CreatePen(PS_SOLID, 2, color);
            let old = SelectObject(dc, pen);
            Polyline(dc, points.as_ptr(), points.len() as i32);
            SelectObject(dc, old);
            DeleteObject(pen);
        }
    }
}

fn shade(dc: HDC, points: &[POINT], bottom: i32, color: u32) {
    if points.len() < 2 {
        return;
    }
    let mut region = points.to_vec();
    region.push(POINT {
        x: points[points.len() - 1].x,
        y: bottom,
    });
    region.push(POINT {
        x: points[0].x,
        y: bottom,
    });
    unsafe {
        let area = CreatePolygonRgn(region.as_ptr(), region.len() as i32, WINDING);
        let brush = CreateSolidBrush(color);
        FillRgn(dc, area, brush);
        DeleteObject(brush);
        DeleteObject(area);
    }
}

fn draw_history(
    dc: HDC,
    [x, y, w, h]: [i32; 4],
    history: &VecDeque<(Instant, Sample)>,
    channel: usize,
    detailed: bool,
) {
    let Some((latest, _)) = history.back() else {
        return;
    };
    let values = history
        .iter()
        .filter_map(|(_, sample)| sample[channel])
        .map(i32::from);
    let (Some(min), Some(max)) = (values.clone().min(), values.max()) else {
        return;
    };
    let padding = if channel == 7 { 5 } else { (max / 20).max(10) };
    let low = (min - padding).max(0);
    let range = max + padding - low;
    let mut points = Vec::with_capacity(history.len());
    let ink = sensor_color(channel);
    let span = history_seconds(history) * 1000;
    let draw_segment = |points: &[POINT]| {
        if detailed {
            let fill = if channel == 7 {
                rgb(54, 36, 18)
            } else {
                rgb(16, 39, 52)
            };
            shade(dc, points, y + h, fill);
        }
        trace(dc, points, ink);
    };
    for (time, sample) in history {
        if let Some(value) = sample[channel] {
            points.push(POINT {
                x: x + w - (latest.duration_since(*time).as_millis() as i32 * w / span),
                y: y + h - h * (i32::from(value) - low) / range,
            });
        } else {
            draw_segment(&points);
            points.clear();
        }
    }
    draw_segment(&points);
    if detailed {
        if let Some(point) = points.last() {
            rounded(dc, rect([point.x - 3, point.y - 3, 7, 7]), ink, None, 7);
        }
    }
}

/// The full Cooling page body, ported 1:1 from the host `cooling::paint`
/// (design coordinates; the caller applies the scale::paint world transform).
fn paint_page(page: &Page, dc: HDC) {
    let state = &page.state;
    if !state.has_hub {
        return;
    }
    for index in 0..if state.pump { 8 } else { 6 } {
        if index < 6 && state.present & (1 << index) == 0 {
            continue;
        }
        let edge = if state.selected == index {
            ACCENT
        } else {
            OUTLINE
        };
        beveled(dc, fan_bounds(index), FIELD, edge, 5);
    }
    let chart = CHART_TOP;
    card(dc, [247, chart, 156, CHART_HEIGHT]);
    card(dc, [411, chart, RIGHT - 411, CHART_HEIGHT]);
    let channel = state.selected;
    if channel < 6 {
        label(page, dc, [263, chart + 10, 134, 25], "Cooling presets", TEXT, false);
    } else {
        label(page, dc, [263, chart + 10, 134, 25], "Live sensor", TEXT, false);
        let values = state.history.iter().filter_map(|(_, sample)| sample[channel]);
        for (row, (title, value)) in [
            (
                "Current",
                state.history.back().and_then(|(_, sample)| sample[channel]),
            ),
            ("Minimum", values.clone().min()),
            ("Maximum", values.max()),
        ]
        .into_iter()
        .enumerate()
        {
            let top = chart + 48 + row as i32 * 58;
            label(page, dc, [263, top, 130, 20], title, MUTED, false);
            label(
                page,
                dc,
                [263, top + 20, 130, 28],
                &measurement(channel, value),
                sensor_color(channel),
                true,
            );
        }
    }
    let [x, y, w, h] = graph_bounds(page);
    let bounds = [x + 4, y + 23, w - 8, h - 47];
    let [left, top, span, high] = bounds;
    for col in 0..=6 {
        block(dc, [left + span * col / 6, top, 1, high], OUTLINE);
    }
    for row in 0..=4 {
        block(dc, [left, top + high * row / 4, span, 1], OUTLINE);
    }
    if !state.preview {
        let values = state.history.iter().filter_map(|(_, sample)| sample[channel]);
        let summary = match (values.clone().min(), values.max()) {
            (Some(low), Some(high)) => format!(
                "{} – {}",
                measurement(channel, Some(low)),
                measurement(channel, Some(high))
            ),
            _ => "Waiting for sensor data".to_string(),
        };
        label(page, dc, [x, y, w, 21], &summary, sensor_color(channel), false);
        draw_history(dc, bounds, &state.history, channel, true);
        label(
            page,
            dc,
            [x, y + h - 21, w - 60, 21],
            &format!("{} seconds ago", history_seconds(&state.history)),
            MUTED,
            false,
        );
        label(page, dc, [x + w - 38, y + h - 21, 38, 21], "Now", MUTED, false);
        return;
    }
    let kind = if channel < 6 {
        selected_preset(page)
    } else {
        u8::MAX
    };
    for index in 0..8 {
        let visible = if index < 6 {
            kind == CUSTOM
        } else {
            kind == FIXED_PERCENT + (index - 6) as u8
        };
        if visible {
            let [x, y, w, h] = input_bounds(index);
            let outline = rect([x - 3, y - 2, w + 6, h + 4]);
            rounded(dc, outline, FIELD, Some(OUTLINE), 6);
        }
    }
    let Ok(plan) = preview_plan(page) else {
        label(page, dc, [x, y, w, 21], "Check plan values", ACCENT, false);
        return;
    };
    let (curve, max) = plan.preview(channel);
    let unit = if selected_preset(page) == FIXED_RPM {
        "RPM"
    } else {
        "%"
    };
    label(
        page,
        dc,
        [x, y, w, 21],
        &format!("Planned speed  ·  0–{max} {unit}"),
        MUTED,
        false,
    );
    label(page, dc, [x, y + h - 21, w - 60, 21], "15 °C", MUTED, false);
    label(page, dc, [x + w - 46, y + h - 21, 46, 21], "65 °C", MUTED, false);
    let points = curve.map(|(temp, speed)| POINT {
        x: left + span * i32::from(temp - 15) / 50,
        y: top + high - high * i32::from(speed) / i32::from(max),
    });
    shade(dc, &points, top + high, rgb(54, 23, 27));
    trace(dc, &points, ACCENT);
    for point in points {
        rounded(dc, rect([point.x - 4, point.y - 4, 8, 8]), ACCENT, None, 8);
    }
}

/// Owner-draw for module-created controls (op 22). Lifts the world transform
/// so rcItem device pixels map to design pixels, mirroring the host's
/// `scale::logical_point` around `draw_button`. Foreign control ids return
/// false so the host draws its generic button.
fn paint_item_page(
    page: &Page,
    ctl_id: u32,
    item_state: u32,
    item_rect: [i32; 4],
    dc: HDC,
    hwnd_item: u64,
) -> bool {
    let owned = ctl_id == BUTTON_ID
        || (FAN_CARDS..FAN_CARDS + 8).contains(&ctl_id)
        || (OPTIONS..OPTIONS + 8).contains(&ctl_id);
    if !owned {
        return false;
    }
    let mut transform = XFORM::default();
    let scaled = unsafe { GetWorldTransform(dc, &mut transform) != 0 } && transform.eM11 != 1.0;
    let saved = if scaled {
        let saved = unsafe { SaveDC(dc) };
        if saved != 0 {
            unsafe { ModifyWorldTransform(dc, std::ptr::null(), MWT_IDENTITY) };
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
    match ctl_id {
        BUTTON_ID => {
            let mut title = [0u16; 64];
            let length = unsafe {
                GetWindowTextW(hwnd_item as HWND, title.as_mut_ptr(), title.len() as i32)
            };
            let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
            let title = if title.is_empty() { BUTTON_TEXT.to_string() } else { title };
            let focused = item_state & 0x10 != 0;
            let fill = if item_state & 1 != 0 || focused { rgb(39, 15, 17) } else { SURFACE };
            beveled(dc, bounds, fill, if focused { ACCENT } else { OUTLINE }, CUT_BUTTON);
            draw_text(dc, [9, 0, width - 18, height], &title, page.font.0, TEXT, DT_SINGLELINE | DT_VCENTER);
        }
        id if (FAN_CARDS..FAN_CARDS + 8).contains(&id) => {
            let channel = (id - FAN_CARDS) as usize;
            let ink = sensor_color(channel);
            let current = page.state.history.back().and_then(|(_, sample)| sample[channel]);
            let focused = item_state & 0x11 != 0;
            let fill = if focused || channel == page.state.selected { rgb(39, 15, 17) } else { FIELD };
            block(dc, [0, 0, width, height], fill);
            label(page, dc, [9, 1, width - 16, 20], &channel_name(channel), TEXT, false);
            label(page, dc, [9, 19, width - 16, 24], &measurement(channel, current), ink, true);
            if channel >= 6 {
                draw_history(dc, [9, 48, width - 18, height - 54], &page.state.history, channel, false);
            }
        }
        id => {
            let index = (id - OPTIONS) as usize;
            let selected = page.state.selected < 6 && selected_preset(page) as usize == index;
            let fill = if selected { rgb(61, 18, 23) } else { SURFACE };
            block(dc, [0, 0, width, height], fill);
            if item_state & 0x11 != 0 || selected {
                block(dc, [0, 3, 3, height - 6], ACCENT);
            }
            label(page, dc, [11, 0, width - 15, height], PRESET_NAMES[index], TEXT, false);
        }
    }
    if let Some(saved) = saved {
        unsafe { RestoreDC(dc, saved) };
    }
    true
}

/// Paints the page body (op 21). The host has already done BeginPaint and
/// double-buffering; `rect` is [x, y, width, height] and `percent`/`origin`
/// reproduce the host scale::paint world transform.
///
/// # Safety
/// `handle` must be live; `hdc` must be a valid DC.
pub unsafe fn paint(handle: u64, hdc: u64, rect: [i32; 4], percent: u32, origin: u32) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(pages) = PAGES.lock() else { return 2 };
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
        if page.state.has_hub {
            paint_page(page, dc);
        } else {
            block(dc, rect, FIELD);
            draw_text(dc, [rect[0] + 12, rect[1] + 10, 320, 24], LABEL_TEXT, page.font.0, TEXT, DT_SINGLELINE);
        }
        if state != 0 {
            RestoreDC(dc, state);
        }
    }
    0
}

/// Owner-draws a module-created control (op 22). `item_rect` is the raw
/// WM_DRAWITEM rcItem (parent coordinates); the DC origin is the control's
/// top-left. Returns 0 handled, 1 not handled (host draws its generic button).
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
    let Some(index) = find(handle) else { return 1 };
    let Ok(pages) = PAGES.lock() else { return 2 };
    let Some(page) = pages.get(index) else { return 2 };
    if paint_item_page(page, ctl_id, item_state, item_rect, hdc as HDC, hwnd_item) {
        0
    } else {
        1
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, GetDC, GetPixel, ReleaseDC, HBITMAP,
    };

    fn empty_page() -> Page {
        Page {
            handle: 0,
            dir: None,
            label: Hwnd(std::ptr::null_mut()),
            button: Hwnd(std::ptr::null_mut()),
            controls: vec![],
            font: Font(std::ptr::null_mut()),
            brand: Font(std::ptr::null_mut()),
            fonts: [Registration(std::ptr::null_mut()); 2],
            state: PageState::default(),
            ticks: 0,
            width: 0,
            height: 0,
        }
    }

    #[test]
    fn observe_marks_hub_and_presence_and_records_history() {
        let mut page = empty_page();
        let reading: Reading = Ok([
            Some(800), Some(700), Some(600), Some(500), Some(400), Some(300), Some(2200), Some(300),
        ]);
        observe(&mut page, &reading, true, Instant::now());
        assert!(page.state.has_hub);
        assert!(page.state.pump);
        assert_eq!(page.state.present, 0xFF);
        assert_eq!(page.state.history.len(), 1);
    }

    #[test]
    fn observe_keeps_presence_on_a_failed_reading() {
        let mut page = empty_page();
        page.state.present = 0b1010_1010;
        let now = Instant::now();
        observe(&mut page, &Err("No sensor response."), true, now);
        assert!(page.state.has_hub);
        assert_eq!(page.state.present, 0b1010_1010);
        assert_eq!(page.state.history.len(), 1);
        assert_eq!(page.state.history.back().unwrap().1, [None; 8]);
    }

    #[test]
    fn observe_prunes_history_older_than_a_minute() {
        let mut page = empty_page();
        let now = Instant::now();
        page.state.history = VecDeque::from([
            (now - std::time::Duration::from_secs(70), [Some(1); 8]),
            (now - std::time::Duration::from_secs(5), [Some(2); 8]),
        ]);
        observe(&mut page, &Ok([Some(9); 8]), false, now);
        assert!(!page.state.pump);
        assert_eq!(page.state.history.len(), 2);
        assert_eq!(page.state.history.front().unwrap().1, [Some(2); 8]);
        assert_eq!(page.state.history.back().unwrap().1, [Some(9); 8]);
    }

    #[test]
    fn ids_reserve_only_declared_blocks() {
        assert_eq!(PAGE_ID, 173);
        assert_eq!(TIMER_ID, 0x4900);
        assert_eq!(DEVICE_BIT, 3);
        // Module control ids stay inside the CONTRACT §7 block 0x1000..=0x103F.
        assert!(BUTTON_ID >= 0x1000);
        assert!(FAN_CARDS >= 0x1000 && FAN_CARDS + 8 <= 0x1040);
        assert!(OPTIONS >= 0x1000 && OPTIONS + 8 <= 0x1040);
        assert!(FAN_CARDS > BUTTON_ID);
    }

    #[test]
    fn lifecycle_is_rejected_when_not_found() {
        let handle = u64::MAX;
        assert_eq!(unsafe { show(handle, PAGE_ID, true) }, 1);
        assert_eq!(unsafe { timer(handle) }, 1);
        assert_eq!(unsafe { command(handle, 0) }, 1);
        assert_eq!(unsafe { resize(handle, 100, 50) }, 1);
        assert_eq!(unsafe { destroy(handle) }, 1);
    }

    #[test]
    fn wide_text_is_nul_terminated() {
        assert_eq!(wide("abc"), vec![b'a' as u16, b'b' as u16, b'c' as u16, 0]);
    }

    #[test]
    fn create_rejects_null_parent() {
        let mut handle = 0;
        assert_eq!(unsafe { create(0, None, &mut handle) }, 2);
        assert_eq!(handle, 0);
    }

    fn fixture(preview: bool) -> Page {
        let (font, brand, fonts) = theme_fonts();
        Page {
            handle: 0,
            dir: None,
            label: Hwnd(std::ptr::null_mut()),
            button: Hwnd(std::ptr::null_mut()),
            controls: vec![],
            font,
            brand,
            fonts,
            state: PageState {
                has_hub: true,
                pump: true,
                present: 0xFF,
                selected: 0,
                preview,
                history: VecDeque::from([(
                    Instant::now(),
                    [
                        Some(875), Some(860), Some(865), Some(870), Some(880), Some(875),
                        Some(2240), Some(306),
                    ],
                )]),
                plan: Plan::default(),
            },
            ticks: 0,
            width: 0,
            height: 0,
        }
    }

    fn memory_dc(width: i32, height: i32) -> (HDC, HDC, HBITMAP) {
        let screen = unsafe { GetDC(std::ptr::null_mut()) };
        let dc = unsafe { CreateCompatibleDC(screen) };
        let bitmap = unsafe { CreateCompatibleBitmap(screen, width, height) };
        unsafe { SelectObject(dc, bitmap) };
        (dc, screen, bitmap)
    }

    #[test]
    fn fan_cards_fit_above_the_chart() {
        for index in 0..8 {
            let [x, y, width, height] = fan_bounds(index);
            assert!(x + width <= RIGHT);
            assert!(y + height <= CHART_TOP);
        }
    }

    #[test]
    fn measurements_match_the_host_formatting() {
        assert_eq!(measurement(7, Some(306)), "30.6 °C");
        assert_eq!(measurement(7, None), "— °C");
        assert_eq!(measurement(0, Some(875)), "875 RPM");
        assert_eq!(measurement(0, None), "— RPM");
        assert_eq!(channel_name(6), "Pump");
        assert_eq!(channel_name(7), "Coolant");
        assert_eq!(channel_name(0), "Fan #1");
    }

    #[test]
    fn presence_masks_the_sample_channels() {
        assert_eq!(presence(&[None; 8]), 0);
        assert_eq!(presence(&[Some(1), None, Some(3), None, None, None, None, None]), 0b101);
    }

    #[test]
    fn theme_fonts_load_at_host_sizes() {
        let (font, brand, fonts) = theme_fonts();
        assert!(!font.0.is_null());
        assert!(!brand.0.is_null());
        let mut spec = LOGFONTW::default();
        assert_ne!(
            unsafe {
                GetObjectW(font.0, std::mem::size_of::<LOGFONTW>() as i32, (&mut spec as *mut LOGFONTW).cast())
            },
            0
        );
        assert_eq!(spec.lfHeight, -15);
        for registration in fonts {
            assert!(!registration.0.is_null());
            unsafe { RemoveFontMemResourceEx(registration.0) };
        }
        unsafe {
            DeleteObject(font.0);
            DeleteObject(brand.0);
        }
    }

    #[test]
    fn cooling_paint_marks_selected_card_and_chart_grid() {
        let page = fixture(false);
        let (dc, screen, bitmap) = memory_dc(RIGHT + 8, 740);
        paint_page(&page, dc);
        let [x0, _, _, _] = fan_bounds(0);
        assert_eq!(unsafe { GetPixel(dc, x0 + 20, CARD_TOP) } as u32, ACCENT);
        let [x1, _, _, _] = fan_bounds(1);
        assert_eq!(unsafe { GetPixel(dc, x1 + 20, CARD_TOP) } as u32, OUTLINE);
        let [gx, gy, gw, gh] = graph_bounds(&page);
        let [left, top, span, _] = [gx + 4, gy + 23, gw - 8, gh - 47];
        assert_eq!(unsafe { GetPixel(dc, left + span, top) } as u32, OUTLINE);
        unsafe {
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
        }
    }

    #[test]
    fn cooling_preview_paints_the_planned_curve() {
        let mut page = fixture(true);
        page.state.plan.presets[0] = 3; // Custom Curve -> input frames + curve
        let (dc, screen, bitmap) = memory_dc(RIGHT + 8, 740);
        paint_page(&page, dc);
        let [x, y, w, h] = graph_bounds(&page);
        let [left, top, span, high] = [x + 4, y + 23, w - 8, h - 47];
        // First control point (25 °C, 40 %) of the default custom curve.
        let px = left + span * 10 / 50;
        let py = top + high - high * 40 / 100;
        assert_eq!(unsafe { GetPixel(dc, px, py) } as u32, ACCENT);
        unsafe {
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
        }
    }

    #[test]
    fn cooling_item_paint_dispatches_module_ids_only() {
        let page = fixture(false);
        let (dc, screen, bitmap) = memory_dc(200, 100);
        assert!(paint_item_page(&page, BUTTON_ID, 0x10, [0, 0, 200, 34], dc, 0));
        assert!(paint_item_page(&page, FAN_CARDS, 0x11, [0, 0, 178, 82], dc, 0));
        assert!(paint_item_page(&page, OPTIONS + 1, 0, [0, 0, 136, 24], dc, 0));
        assert!(!paint_item_page(&page, 0x9999, 0, [0, 0, 10, 10], dc, 0));
        unsafe {
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
        }
    }
}
