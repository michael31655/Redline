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
        RestoreDC, RoundRect, SaveDC, SelectObject, SetBkMode, SetGraphicsMode, SetTextColor, InvalidateRect,
        XFORM, GM_ADVANCED, HDC, HFONT, MWT_IDENTITY, MWT_LEFTMULTIPLY, NULL_PEN,
        PS_SOLID, TRANSPARENT, WINDING, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    },
    UI::Input::KeyboardAndMouse::GetFocus,
    UI::WindowsAndMessaging::{
        GetParent, GetWindowLongW, GetWindowTextW,
        CreateWindowExW, DestroyWindow, SendMessageW, SetWindowLongW, SetWindowPos,
        SetWindowTextW, ShowWindow, SW_HIDE, SWP_NOACTIVATE, SWP_NOZORDER,
        SW_SHOWNA, WS_CHILD, WS_EX_RIGHT, GWL_ID, GWL_STYLE, ES_NUMBER, WM_SETFONT, WS_TABSTOP, WS_VISIBLE,
    },
};

const BS_PUSHBUTTON: u32 = 0;
const BS_OWNERDRAW: u32 = 0x0B;

pub const PAGE_ID: u32 = 173;
pub const DEVICE_BIT: u8 = 3;
pub const BUTTON_ID: u32 = 0x1000;
pub const TIMER_ID: u32 = 0x4900;

const LABEL_TEXT: &str = "Redline module page";
const BUTTON_TEXT: &str = "Module UI check";
pub const MARKER_FILE: &str = "commander-poc.txt";

pub const FAN_CARDS: u32 = 0x1010;
pub const OPTIONS: u32 = 0x1020;
const VIEW_COMMAND: u32 = 0x1028;

pub const POINT_FIELDS: u32 = 0x1029;
pub const FIXED_FIELDS: u32 = 0x102F;
pub const RUN_BUTTON: u32 = 0x1031;
pub const CHART_TITLE: u32 = 0x1032;
pub const EDIT_TITLE: u32 = 0x1033;
pub const UNITS: u32 = 0x1034;
pub const DETAIL: u32 = 0x1035;
pub const MESSAGE: u32 = 0x1036;
const READ_SENSORS: u32 = 0x1037;
const VIEW_INDEX: usize = 30;
const READ_INDEX: usize = 31;
const RUN_TEXT: &str = "Use firmware";
const NO_PAGE: &str = "The module UI page was already closed.";
const BUSY: &str = "The module UI registry is busy.";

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

const OXANIUM_BOLD: &[u8] = include_bytes!("../../../assets/Oxanium-Bold.ttf");
const SPACE_GROTESK_REGULAR: &[u8] = include_bytes!("../../../assets/SpaceGrotesk-Regular.ttf");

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

#[derive(Clone)]
struct PageState {
    has_hub: bool,
    pump: bool,
    present: u8,
    selected: usize,
    preview: bool,
    history: VecDeque<(Instant, Sample)>,
    plan: Plan,
    seeded: bool,
    active: bool,
    can_snapshot: bool,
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
            seeded: false,
            active: false,
            can_snapshot: false,
        }
    }
}

struct Page {
    handle: u64,
    dir: Option<std::path::PathBuf>,
    label: Hwnd,
    button: Hwnd,
    controls: Vec<Hwnd>,
    points: [Hwnd; 6],
    fixed: [Hwnd; 2],
    run: Hwnd,
    chart_title: Hwnd,
    edit_title: Hwnd,
    units: Hwnd,
    detail: Hwnd,
    message: Hwnd,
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
    PAGES.try_lock().ok()?.iter().position(|page| page.handle == handle)
}

fn button_text(ticks: u32) -> String {
    format!("{BUTTON_TEXT} ({ticks})")
}

pub unsafe fn create(
    hwnd: u64,
    profile_dir: Option<&str>,
    page_handle: *mut u64,
) -> i32 {
    if hwnd == 0 || page_handle.is_null() {
        return 2;
    }
    let dir = profile_dir.map(std::path::PathBuf::from);
    let id = match next() {
        Some(id) => id,
        None => return 4,
    };
    let (font, brand, fonts) = theme_fonts();
    if font.0.is_null() || brand.0.is_null() {
        for registration in fonts {
            if !registration.0.is_null() {
                unsafe { RemoveFontMemResourceEx(registration.0) };
            }
        }
        return 5;
    }
    let label = unsafe {
        CreateWindowExW(
            0, wide("STATIC").as_ptr(), wide(LABEL_TEXT).as_ptr(),
            WS_CHILD, 20, 40, 300, 30, hwnd as HWND, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(),
        )
    };
    let button = unsafe {
        CreateWindowExW(
            0, wide("BUTTON").as_ptr(), wide(BUTTON_TEXT).as_ptr(),
            WS_CHILD | BS_PUSHBUTTON, 20, 90, 200, 34,
            hwnd as HWND, BUTTON_ID as _, std::ptr::null_mut(), std::ptr::null(),
        )
    };
    let created: Vec<Hwnd> = {
        let mut created = Vec::with_capacity(32);
        for index in 0..8 {
            let bounds = fan_bounds(index);
            created.push(Hwnd(create_control(
                hwnd, wide("BUTTON").as_ptr(), FAN_CARDS + index as u32, WS_TABSTOP | WS_CHILD | BS_OWNERDRAW, bounds, 0,
            )));
        }
        for index in 0..8 {
            let bounds = option_bounds(index);
            created.push(Hwnd(create_control(
                hwnd, wide("BUTTON").as_ptr(), OPTIONS + index as u32, WS_TABSTOP | WS_CHILD | BS_OWNERDRAW, bounds, WS_EX_RIGHT,
            )));
        }
        for index in 0..6 {
            let bounds = input_bounds(index);
            created.push(Hwnd(create_control(
                hwnd, wide("EDIT").as_ptr(), POINT_FIELDS + index as u32, WS_TABSTOP | WS_CHILD | ES_NUMBER as u32, bounds, 0,
            )));
        }
        for index in 0..2 {
            let bounds = input_bounds(6 + index);
            created.push(Hwnd(create_control(
                hwnd, wide("EDIT").as_ptr(), FIXED_FIELDS + index as u32, WS_TABSTOP | WS_CHILD | ES_NUMBER as u32, bounds, 0,
            )));
        }
        let bounds = [RIGHT - 298, CHART_TOP + 266, 136, 36];
        created.push(Hwnd(create_control(
            hwnd, wide("BUTTON").as_ptr(), RUN_BUTTON, WS_TABSTOP | WS_CHILD | BS_OWNERDRAW, bounds, 0,
        )));
        for (id, bounds) in [
            (CHART_TITLE, [FIELD_X, CHART_TOP + 10, RIGHT - 575, 26]),
            (EDIT_TITLE, [FIELD_X, CHART_TOP + 55, 166, 22]),
            (UNITS, [FIELD_X, CHART_TOP + 78, 176, 22]),
            (DETAIL, [247, 201, RIGHT - 425, 30]),
            (MESSAGE, [247, CHART_TOP + 264, RIGHT - 558, 42]),
        ] {
            created.push(Hwnd(create_control(
                hwnd, wide("STATIC").as_ptr(), id, WS_CHILD, bounds, 0,
            )));
        }
        created.push(Hwnd(create_control(
            hwnd, wide("BUTTON").as_ptr(), VIEW_COMMAND, WS_TABSTOP | WS_CHILD | BS_OWNERDRAW,
            [RIGHT - 139, CHART_TOP + 7, 125, 32], 0,
        )));
        set_control_text(created[VIEW_INDEX], "Preview");
        created.push(Hwnd(create_control(
            hwnd, wide("BUTTON").as_ptr(), READ_SENSORS, WS_TABSTOP | WS_CHILD | BS_OWNERDRAW,
            [RIGHT - 158, 194, 144, 34], 0,
        )));
        set_control_text(created[READ_INDEX], "Read sensors");
        created
    };
    unsafe {
        SetWindowTextW(created[24].0, wide(RUN_TEXT).as_ptr());
        for control in &created[16..] {
            SendMessageW(control.0, WM_SETFONT, font.0 as usize, 1);
        }
    }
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
    match PAGES.try_lock() {
        Ok(mut pages) => pages.push(Page {
            handle: id,
            dir,
            label: Hwnd(label),
            button: Hwnd(button),
            points: created[16..22].try_into().unwrap(),
            fixed: created[22..24].try_into().unwrap(),
            run: created[24],
            chart_title: created[25],
            edit_title: created[26],
            units: created[27],
            detail: created[28],
            message: created[29],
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
    [x, y, width, height]: [i32; 4],
    ex: u32,
) -> HWND {
    unsafe {
        let handle = CreateWindowExW(
            ex, class, std::ptr::null(), style, x, y, width, height, parent as HWND,
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(),
        );
        if !handle.is_null() {
            SetWindowLongW(handle, GWL_ID, id as i32);
            if let Some(name) = button_name(id) {
                set_control_text(Hwnd(handle), &name);
            }
        }
        handle
    }
}
pub unsafe extern "system" fn show(handle: u64, page: u32, flag: u8) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.try_lock() else { return 2 };
    let Some(page_ref) = pages.get_mut(index) else { return 2 };
    if page == PAGE_ID {
        if flag != 0 {
            page_ref.state.has_hub = flag == 2;
        }
        unsafe {
            for control in &page_ref.controls {
                ShowWindow(control.0, if flag != 0 { SW_SHOWNA } else { SW_HIDE });
            }
        }
        unsafe {
            ShowWindow(page_ref.label.0, SW_HIDE);
            ShowWindow(page_ref.button.0, SW_HIDE);
        }
        if flag != 0 {
            if page_ref.state.has_hub {
                if !page_ref.state.seeded {
                    seed_fields(page_ref);
                    set_control_text(page_ref.chart_title, &channel_name(page_ref.state.selected));
                    page_ref.state.seeded = true;
                }
                apply_presence(page_ref);
                show_editor(page_ref);
                let active = page_ref.state.active || crate::session::active();
                unsafe {
                    ShowWindow(page_ref.run.0, if active { SW_SHOWNA } else { SW_HIDE });
                    ShowWindow(page_ref.controls[READ_INDEX].0,
                        if page_ref.state.can_snapshot && !active { SW_SHOWNA } else { SW_HIDE });
                    set_control_text(
                        page_ref.detail,
                        if active { "Redline fan control" } else { "Reading sensors…" },
                    );
                }
            } else {
                unsafe {
                    for control in &page_ref.controls[..24] {
                        ShowWindow(control.0, SW_HIDE);
                    }
                    for control in [
                        &page_ref.chart_title,
                        &page_ref.edit_title,
                        &page_ref.units,
                        &page_ref.run,
                        &page_ref.message,
                        &page_ref.controls[VIEW_INDEX],
                        &page_ref.controls[READ_INDEX],
                    ] {
                        ShowWindow(control.0, SW_HIDE);
                    }
                    set_control_text(page_ref.detail, "No supported USB fan controller detected.");
                }
            }
        }
    }
    let parent = unsafe { GetParent(page_ref.run.0) };
    drop(pages);
    if flag != 0 {
        unsafe { InvalidateRect(parent, std::ptr::null(), 0) };
    }
    0
}

pub unsafe extern "system" fn timer(handle: u64) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.try_lock() else { return 2 };
    let Some(page) = pages.get_mut(index) else { return 2 };
    unsafe { SetWindowTextW(page.button.0, wide(&button_text(page.ticks)).as_ptr()) };
    page.ticks = page.ticks.saturating_add(1);
    if let Some(reading) = crate::session::latest() {
        observe(page, &reading, crate::session::pump(), Instant::now());
    }
    0
}

pub unsafe fn host_tick(handle: u64, pump: bool, active: bool, can_snapshot: bool, sample: Option<Sample>) -> i32 {
    let Ok(mut pages) = PAGES.try_lock() else { return 2 };
    let Some(page) = pages.iter_mut().find(|page| page.handle == handle) else { return 1 };
    if !page.state.has_hub {
        return 0;
    }
    let activity_changed = page.state.active != active;
    let snapshot_changed = page.state.can_snapshot != can_snapshot || activity_changed;
    let changed = snapshot_changed || page.state.pump != pump || sample.is_some();
    page.state.can_snapshot = can_snapshot;
    page.state.active = active;
    page.state.pump = pump;
    if let Some(sample) = sample {
        observe(page, &Ok(sample), pump, Instant::now());
    } else if changed {
        apply_presence(page);
        if activity_changed {
            set_control_text(
                page.detail,
                if active { "Redline is controlling the fans" } else { "Reading sensors…" },
            );
        }
    }
    if activity_changed {
        unsafe { ShowWindow(page.run.0, if active { SW_SHOWNA } else { SW_HIDE }) };
    }
    if snapshot_changed {
        unsafe { ShowWindow(page.controls[READ_INDEX].0, if can_snapshot && !active { SW_SHOWNA } else { SW_HIDE }) };
    }
    if changed {
        unsafe {
            InvalidateRect(GetParent(page.run.0), std::ptr::null(), 0);
            for control in &page.controls[..8] {
                InvalidateRect(control.0, std::ptr::null(), 0);
            }
        }
    }
    0
}

pub unsafe extern "system" fn command(handle: u64, command_id: u32) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.try_lock() else { return 2 };
    let Some(page) = pages.get_mut(index) else { return 2 };
    if (FAN_CARDS..FAN_CARDS + 8).contains(&command_id) {
        page.state.selected = (command_id - FAN_CARDS) as usize;
        page.state.preview = matches!(selected_preset(page), CUSTOM | FIXED_PERCENT | FIXED_RPM);
    } else if (OPTIONS..OPTIONS + 8).contains(&command_id) {
        select_preset(page, (command_id - OPTIONS) as usize);
    } else if command_id == VIEW_COMMAND {
        page.state.preview = page.state.selected < 6 && !page.state.preview;
    }
    if (FAN_CARDS..FAN_CARDS + 8).contains(&command_id)
        || (OPTIONS..OPTIONS + 8).contains(&command_id)
        || command_id == VIEW_COMMAND
    {
        set_control_text(page.chart_title, &channel_name(page.state.selected));
        show_editor(page);
        unsafe { InvalidateRect(GetParent(page.run.0), std::ptr::null(), 0) };
    }
    if command_id == BUTTON_ID {
        if let Some(dir) = &page.dir {
            let _ = std::fs::write(dir.join(MARKER_FILE), b"clicked\n");
        }
    }
    0
}

pub unsafe extern "system" fn resize(handle: u64, width: i32, height: i32) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.try_lock() else { return 2 };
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

pub unsafe extern "system" fn destroy(handle: u64) -> i32 {
    let page = {
        let Ok(mut pages) = PAGES.try_lock() else { return 2 };
        let Some(index) = pages.iter().position(|page| page.handle == handle) else {
            return 1;
        };
        pages.remove(index)
    };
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
    0
}


const FIELD: u32 = 0x0018_1818;
const SURFACE: u32 = 0x000D_0D0D;
const OUTLINE: u32 = 0x0028_2828;
const TEXT: u32 = 0x00F5_F5F5;
const ACCENT: u32 = 0x005C_53FF;
const MUTED: u32 = 0x00A9_A9A9;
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
    if bounds[2] >= 180 {
        block(dc, [bounds[0] + CUT_CARD, bounds[1], 28, 2], 0x002E_2A5D);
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
        if let Some(pen) = pen {
            DeleteObject(pen);
        }
        SelectObject(dc, old_pen);
        DeleteObject(brush);
    }
}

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

fn button_name(id: u32) -> Option<String> {
    if (FAN_CARDS..FAN_CARDS + 8).contains(&id) {
        Some(channel_name((id - FAN_CARDS) as usize))
    } else {
        PRESET_NAMES.get(id.checked_sub(OPTIONS)? as usize).map(|name| name.to_string())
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

fn observe(page: &mut Page, reading: &Reading, pump: bool, now: Instant) {
    page.state.has_hub = true;
    page.state.pump = pump;
    if let Ok(sample) = reading {
        page.state.present = presence(sample);
        apply_presence(page);
    }
    let mut history = std::mem::take(&mut page.state.history);
    history.retain(|(time, _)| now.duration_since(*time).as_secs() < 60);
    history.push_back((now, reading.as_ref().ok().copied().unwrap_or([None; 8])));
    page.state.history = history;
    let detail = match reading {
        Err(error) => *error,
        Ok(_) => {
            if page.state.active || crate::session::active() {
                "Redline is controlling the fans"
            } else {
                "Live readings every 2 s  ·  Preview"
            }
        }
    };
    set_control_text(page.detail, detail);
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

fn option_bounds(index: usize) -> [i32; 4] {
    [257, CHART_TOP + 40 + index as i32 * 25, 136, 24]
}

fn selected_preset(page: &Page) -> u8 {
    if page.state.selected < 6 {
        page.state.plan.presets[page.state.selected]
    } else {
        u8::MAX
    }
}

fn select_preset(page: &mut Page, index: usize) {
    if page.state.selected < 6 {
        page.state.plan.presets[page.state.selected] = index as u8;
        page.state.preview = true;
    }
}


fn set_control_text(control: Hwnd, text: &str) {
    unsafe { SetWindowTextW(control.0, wide(text).as_ptr()) };
}

fn control_text(control: Hwnd) -> String {
    let mut buffer = [0u16; 32];
    let length = unsafe { GetWindowTextW(control.0, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..length.max(0) as usize])
}

fn apply_presence(page: &Page) {
    unsafe {
        for index in 0..8 {
            let visible = if index < 6 {
                page.state.present & (1 << index) != 0
            } else {
                page.state.pump
            };
            ShowWindow(page.controls[index].0, if visible { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

fn show_editor(page: &Page) {
    set_control_text(page.controls[VIEW_INDEX], if page.state.preview { "Live history" } else { "Preview" });
    let kind = if page.state.preview && page.state.selected < 6 {
        selected_preset(page)
    } else {
        u8::MAX
    };
    let shows = matches!(kind, CUSTOM | FIXED_PERCENT | FIXED_RPM);
    let (heading, label) = match kind {
        FIXED_PERCENT => ("Fixed %", "Fan duty (30–100%)"),
        FIXED_RPM => ("Fixed RPM", "Target RPM (1–6,000)"),
        _ => ("Custom Curve", "Coolant °C / fan %"),
    };
    unsafe {
        for index in 0..8 {
            ShowWindow(
                page.controls[8 + index].0,
                if page.state.selected < 6 { SW_SHOWNA } else { SW_HIDE },
            );
        }
        ShowWindow(
            page.controls[VIEW_INDEX].0,
            if page.state.selected < 6 { SW_SHOWNA } else { SW_HIDE },
        );
        set_control_text(page.edit_title, heading);
        set_control_text(page.units, label);
        for point in &page.points {
            ShowWindow(
                point.0,
                if kind == CUSTOM { SW_SHOWNA } else { SW_HIDE },
            );
        }
        for (index, field) in page.fixed.iter().enumerate() {
            ShowWindow(
                field.0,
                if kind == FIXED_PERCENT + index as u8 { SW_SHOWNA } else { SW_HIDE },
            );
        }
        for control in [&page.edit_title, &page.units] {
            ShowWindow(control.0, if shows { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

fn seed_fields(page: &Page) {
    for (index, &(temperature, speed)) in page.state.plan.custom.iter().enumerate() {
        set_control_text(page.points[2 * index], &temperature.to_string());
        set_control_text(page.points[2 * index + 1], &speed.to_string());
    }
    set_control_text(page.fixed[0], &page.state.plan.fixed_percent.to_string());
    set_control_text(page.fixed[1], &page.state.plan.fixed_rpm.to_string());
}

fn read_plan(page: &Page, fields: [&str; 8]) -> Result<Plan, &'static str> {
    let mut plan = page.state.plan;
    for (index, (temperature, speed)) in plan.custom.iter_mut().enumerate() {
        *temperature = fields[2 * index]
            .parse()
            .map_err(|_| "Enter a whole-number temperature")?;
        *speed = fields[2 * index + 1]
            .parse()
            .map_err(|_| "Enter a whole-number fan percentage")?;
    }
    if !valid_curve(plan.custom) {
        return Err("Use temperatures from 15 to 65 °C, increasing from top to bottom, and fan speeds from 30 to 100% that do not decrease.");
    }
    let fixed_selected = plan.presets.contains(&FIXED_PERCENT);
    plan.fixed_percent = fields[6]
        .parse::<u8>()
        .ok()
        .filter(|&value| value <= 100 && (!fixed_selected || value >= 30))
        .ok_or(if fixed_selected {
            "Fixed percent must be a whole number from 30 to 100."
        } else {
            "Fixed percent must be a whole number from 0 to 100."
        })?;
    plan.fixed_rpm = fields[7]
        .parse::<u16>()
        .ok()
        .filter(|&value| (1..=6000).contains(&value))
        .ok_or("Fixed RPM must be a whole number from 1 to 6,000.")?;
    Ok(plan)
}

fn graph_bounds(page: &Page) -> [i32; 4] {
    let inputs = page.state.preview
        && matches!(selected_preset(page), CUSTOM | FIXED_PERCENT | FIXED_RPM);
    let x = if inputs { 615 } else { FIELD_X };
    [x, CHART_TOP + 48, RIGHT - x - 17, 186]
}

fn draft_plan(page: &Page) -> Result<Plan, &'static str> {
    let fields: [String; 8] = std::array::from_fn(|index| {
        control_text(if index < 6 { page.points[index] } else { page.fixed[index - 6] })
    });
    read_plan(page, fields.each_ref().map(String::as_str))
}

fn preview_plan(page: &Page) -> Result<Plan, ()> {
    if !page.fixed[0].0.is_null() {
        return draft_plan(page).map_err(|_| ());
    }
    let plan = page.state.plan;
    if !plan.presets.iter().all(|&preset| usize::from(preset) < PRESET_NAMES.len())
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
    if channel >= 6 || !state.preview {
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
            let control = if index < 6 { page.points[index] } else { page.fixed[index - 6] };
            let focused = !control.0.is_null() && unsafe { GetFocus() == control.0 };
            rounded(dc, outline, FIELD, Some(if focused { ACCENT } else { OUTLINE }), 6);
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

fn paint_item_page(
    page: &Page,
    ctl_id: u32,
    item_state: u32,
    item_rect: [i32; 4],
    dc: HDC,
    hwnd_item: u64,
) -> bool {
    let owned = ctl_id == BUTTON_ID
        || ctl_id == RUN_BUTTON
        || ctl_id == VIEW_COMMAND
        || ctl_id == READ_SENSORS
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
    let hot = item_state & windows_sys::Win32::UI::Controls::ODS_HOTLIGHT != 0;
    let hover = rgb(37, 29, 32);
    match ctl_id {
        BUTTON_ID | RUN_BUTTON | VIEW_COMMAND | READ_SENSORS => {
            let mut title = [0u16; 64];
            let length = unsafe {
                GetWindowTextW(hwnd_item as HWND, title.as_mut_ptr(), title.len() as i32)
            };
            let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
            let fallback = match ctl_id {
                BUTTON_ID => BUTTON_TEXT,
                RUN_BUTTON => RUN_TEXT,
                READ_SENSORS => "Read sensors",
                _ => "Preview",
            };
            let title = if title.is_empty() { fallback.to_string() } else { title };
            let focused = item_state & 0x10 != 0;
            let fill = if item_state & 1 != 0 || focused { rgb(39, 15, 17) } else if hot { hover } else { SURFACE };
            let edge = if focused { ACCENT } else if hot { rgb(139, 63, 72) } else { OUTLINE };
            beveled(dc, bounds, fill, edge, CUT_BUTTON);
            draw_text(dc, [6, 0, width - 12, height], &title, page.font.0, TEXT,
                DT_SINGLELINE | DT_VCENTER | windows_sys::Win32::Graphics::Gdi::DT_CENTER);
        }
        id if (FAN_CARDS..FAN_CARDS + 8).contains(&id) => {
            let channel = (id - FAN_CARDS) as usize;
            let ink = sensor_color(channel);
            let current = page.state.history.back().and_then(|(_, sample)| sample[channel]);
            let focused = item_state & 0x11 != 0;
            let fill = if focused || channel == page.state.selected { rgb(39, 15, 17) } else if hot { hover } else { FIELD };
            block(dc, [0, 0, width, height], fill);
            if item_state & 0x10 != 0 {
                block(dc, [0, 3, 3, height - 6], ACCENT);
            }
            label(page, dc, [9, 1, width - 16, 20], &channel_name(channel), TEXT, false);
            label(page, dc, [9, 19, width - 16, 24], &measurement(channel, current), ink, true);
            if channel >= 6 {
                draw_history(dc, [9, 48, width - 18, height - 54], &page.state.history, channel, false);
            }
        }
        id => {
            let index = (id - OPTIONS) as usize;
            let selected = page.state.selected < 6 && selected_preset(page) as usize == index;
            let fill = if item_state & 0x10 != 0 { rgb(85, 24, 31) } else if selected { rgb(61, 18, 23) } else if hot { hover } else { SURFACE };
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
    if paint_item_page(page, ctl_id, item_state, item_rect, hdc as HDC, hwnd_item) {
        0
    } else {
        1
    }
}

pub unsafe fn export_plan(handle: u64) -> Result<Vec<u8>, &'static str> {
    let Some(index) = find(handle) else { return Err(NO_PAGE) };
    let Ok(pages) = PAGES.try_lock() else { return Err(BUSY) };
    let Some(page) = pages.get(index) else { return Err(NO_PAGE) };
    Ok(draft_plan(page)?.to_bytes())
}

pub unsafe fn import_plan(handle: u64, bytes: &[u8]) -> Result<(), &'static str> {
    let plan = Plan::from_bytes(bytes)?;
    let Some(index) = find(handle) else { return Err(NO_PAGE) };
    let Ok(mut pages) = PAGES.try_lock() else { return Err(BUSY) };
    let Some(page) = pages.get_mut(index) else { return Err(NO_PAGE) };
    page.state.plan = plan;
    page.state.selected = 0;
    page.state.preview = false;
    seed_fields(page);
    set_control_text(page.chart_title, &channel_name(0));
    set_control_text(page.message, "");
    page.state.seeded = true;
    unsafe {
        if GetWindowLongW(page.chart_title.0, GWL_STYLE) as u32 & WS_VISIBLE != 0 {
            show_editor(page);
            InvalidateRect(GetParent(page.run.0), std::ptr::null(), 0);
        }
    }
    Ok(())
}

pub unsafe fn set_text(handle: u64, slot: u8, text: &str) -> Result<(), &'static str> {
    let Some(index) = find(handle) else { return Err(NO_PAGE) };
    let Ok(pages) = PAGES.try_lock() else { return Err(BUSY) };
    let Some(page) = pages.get(index) else { return Err(NO_PAGE) };
    let control = match slot {
        0 => page.detail,
        1 => page.message,
        _ => return Err("Invalid module UI text slot."),
    };
    set_control_text(control, text);
    Ok(())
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
            points: [Hwnd(std::ptr::null_mut()); 6],
            fixed: [Hwnd(std::ptr::null_mut()); 2],
            run: Hwnd(std::ptr::null_mut()),
            chart_title: Hwnd(std::ptr::null_mut()),
            edit_title: Hwnd(std::ptr::null_mut()),
            units: Hwnd(std::ptr::null_mut()),
            detail: Hwnd(std::ptr::null_mut()),
            message: Hwnd(std::ptr::null_mut()),
            controls: vec![Hwnd(std::ptr::null_mut()); 30],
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
    fn paint_callback_yields_while_a_window_update_holds_page_state() {
        let _page_update = PAGES.lock().unwrap();
        assert_eq!(
            unsafe { paint_item(1, FAN_CARDS, 0, 0, [0, 0, 0, 0], 0, 0) },
            1
        );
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
        const { assert!(BUTTON_ID >= 0x1000) };
        const { assert!(FAN_CARDS >= 0x1000 && FAN_CARDS + 8 <= 0x1040) };
        const { assert!(OPTIONS >= 0x1000 && OPTIONS + 8 <= 0x1040) };
        const { assert!(FAN_CARDS > BUTTON_ID) };
        assert_eq!(POINT_FIELDS, 0x1029);
        const { assert!(POINT_FIELDS > OPTIONS + 8) };
        assert_eq!(FIXED_FIELDS, POINT_FIELDS + 6);
        assert_eq!(RUN_BUTTON, FIXED_FIELDS + 2);
        assert_eq!(MESSAGE, RUN_BUTTON + 5);
        const { assert!(MESSAGE <= 0x103F) };
    }

    #[test]
    fn lifecycle_is_rejected_when_not_found() {
        let handle = u64::MAX;
        assert_eq!(unsafe { show(handle, PAGE_ID, 1) }, 1);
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
            points: [Hwnd(std::ptr::null_mut()); 6],
            fixed: [Hwnd(std::ptr::null_mut()); 2],
            run: Hwnd(std::ptr::null_mut()),
            chart_title: Hwnd(std::ptr::null_mut()),
            edit_title: Hwnd(std::ptr::null_mut()),
            units: Hwnd(std::ptr::null_mut()),
            detail: Hwnd(std::ptr::null_mut()),
            message: Hwnd(std::ptr::null_mut()),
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
                seeded: false,
            active: false,
            can_snapshot: false,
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
    fn option_buttons_form_the_preset_list() {
        for index in 0..8 {
            let [x, y, width, height] = option_bounds(index);
            assert_eq!([x, y, width, height], [257, CHART_TOP + 40 + index as i32 * 25, 136, 24]);
        }
    }

    #[test]
    fn option_click_writes_the_channel_preset() {
        let mut page = fixture(false);
        page.state.selected = 2;
        select_preset(&mut page, 5);
        assert_eq!(page.state.plan.presets[2], 5);
        assert!(page.state.preview);
        page.state.selected = 6;
        page.state.preview = false;
        select_preset(&mut page, 3);
        assert_eq!(page.state.plan.presets[2], 5);
        assert!(!page.state.preview);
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
    fn accessible_names_match_card_and_preset_order() {
        for i in 0..8 {
            assert_eq!(button_name(FAN_CARDS + i), Some(channel_name(i as usize)));
            assert_eq!(button_name(OPTIONS + i).as_deref(), Some(PRESET_NAMES[i as usize]));
        }
        for id in [0, FAN_CARDS + 8, OPTIONS + 8, u32::MAX] {
            assert_eq!(button_name(id), None);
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
    fn pump_and_coolant_paint_live_history_even_with_stale_preview_state() {
        let mut page = fixture(true);
        let (dc, screen, bitmap) = memory_dc(RIGHT + 8, 740);
        assert!(!dc.is_null());
        for channel in [6, 7] {
            page.state.selected = channel;
            paint_page(&page, dc);
        }
        unsafe {
            DeleteDC(dc);
            DeleteObject(bitmap);
            ReleaseDC(std::ptr::null_mut(), screen);
        }
    }

    #[test]
    fn cooling_preview_paints_the_planned_curve() {
        let mut page = fixture(true);
        page.state.plan.presets[0] = 3;
        let (dc, screen, bitmap) = memory_dc(RIGHT + 8, 740);
        paint_page(&page, dc);
        let [x, y, w, h] = graph_bounds(&page);
        let [left, top, span, high] = [x + 4, y + 23, w - 8, h - 47];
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
    fn read_plan_mirrors_host_current_plan() {
        let mut page = empty_page();
        page.state.plan.presets = [0, 5, 3, 4, 6, 7];
        let mut fields = ["25", "40", "35", "65", "45", "100", "40", "1000"];
        let plan = read_plan(&page, fields).unwrap();
        assert_eq!(plan.presets, [0, 5, 3, 4, 6, 7]);
        assert_eq!(plan.custom, [(25, 40), (35, 65), (45, 100)]);
        assert_eq!((plan.fixed_percent, plan.fixed_rpm), (40, 1000));
        let bad = |index: usize, value: &str| {
            let mut fields = ["25", "40", "35", "65", "45", "100", "40", "1000"];
            fields[index] = value;
            match read_plan(&page, fields) {
                Err(message) => message,
                Ok(_) => panic!("read_plan accepted an invalid field"),
            }
        };
        assert_eq!(bad(0, "x"), "Enter a whole-number temperature");
        assert_eq!(bad(1, "x"), "Enter a whole-number fan percentage");
        assert_eq!(bad(6, "101"), "Fixed percent must be a whole number from 30 to 100.");
        assert_eq!(bad(6, "29"), "Fixed percent must be a whole number from 30 to 100.");
        assert_eq!(bad(7, "0"), "Fixed RPM must be a whole number from 1 to 6,000.");
        fields = ["45", "100", "35", "65", "25", "40", "40", "1000"];
        assert!(read_plan(&page, fields).is_err());
    }

    #[test]
    fn cooling_item_paint_dispatches_module_ids_only() {
        let page = fixture(false);
        let (dc, screen, bitmap) = memory_dc(200, 100);
        assert!(paint_item_page(&page, BUTTON_ID, 0x10, [0, 0, 200, 34], dc, 0));
        assert!(paint_item_page(&page, RUN_BUTTON, 0x10, [0, 0, 136, 36], dc, 0));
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
