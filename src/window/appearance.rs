use super::{wide, HWND};
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::HANDLE,
    Graphics::Gdi::*,
    UI::{
        Controls::SetWindowTheme,
        WindowsAndMessaging::{SendMessageW, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_SETFONT},
    },
};

pub const BACKGROUND: u32 = rgb(0, 0, 0);
pub const FIELD: u32 = rgb(24, 24, 24);
pub const TEXT: u32 = rgb(245, 245, 245);

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

thread_local! {
    static EDITOR_RESOURCES: Cell<Option<EditorResources>> = const { Cell::new(None) };
}

#[derive(Clone, Copy)]
struct EditorResources {
    field: HBRUSH,
    card: HBRUSH,
    sidebar: HBRUSH,
    body: HFONT,
    title: HFONT,
    font_registrations: [HANDLE; 2],
    small: HFONT,
    section: HFONT,
    brand: HFONT,
    data: HFONT,
    fluent: HFONT,
    symbol: HFONT,
}

fn resources() -> EditorResources {
    if let Some(resources) = EDITOR_RESOURCES.get() {
        return resources;
    }
    let display = load_private_font(include_bytes!("../../assets/Oxanium-Bold.ttf"));
    let body = load_private_font(include_bytes!("../../assets/SpaceGrotesk-Regular.ttf"));
    let display_face = if display.is_null() { "Bahnschrift" } else { "Oxanium" };
    let body_face = if body.is_null() { "Bahnschrift" } else { "Space Grotesk" };
    let resources = EditorResources {
        field: unsafe { CreateSolidBrush(FIELD) },
        card: unsafe { CreateSolidBrush(SURFACE) },
        sidebar: unsafe { CreateSolidBrush(SIDEBAR) },
        body: make_font_face(15, 400, body_face),
        title: make_font_face(37, 700, display_face),
        font_registrations: [display, body],
        small: make_font_face(14, 400, body_face),
        section: make_font_face(15, 700, display_face),
        brand: make_font_face(18, 700, display_face),
        data: make_font_face(15, 500, "Consolas"),
        fluent: make_font_face(19, 400, "Segoe Fluent Icons"),
        symbol: make_font_face(16, 400, "Segoe MDL2 Assets"),
    };
    EDITOR_RESOURCES.set(Some(resources));
    resources
}

pub fn release_editor_resources() {
    let Some(resources) = EDITOR_RESOURCES.take() else {
        return;
    };
    for handle in [
        resources.field,
        resources.card,
        resources.sidebar,
        resources.body,
        resources.title,
        resources.small,
        resources.section,
        resources.brand,
        resources.data,
        resources.fluent,
        resources.symbol,
    ] {
        unsafe { DeleteObject(handle) };
    }
    for registration in resources.font_registrations {
        if !registration.is_null() {
            unsafe { RemoveFontMemResourceEx(registration) };
        }
    }
}

fn load_private_font(bytes: &[u8]) -> HANDLE {
    let mut face_count = 0;
    unsafe {
        AddFontMemResourceEx(
            bytes.as_ptr().cast(),
            bytes.len() as u32,
            std::ptr::null(),
            &mut face_count,
        )
    }
}

fn make_font_face(size: i32, weight: i32, face: &str) -> HFONT {
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide(face).as_ptr(),
        )
    }
}

pub fn background() -> HBRUSH {
    unsafe { GetStockObject(BLACK_BRUSH) }
}

pub fn font() -> usize {
    resources().body as usize
}

pub fn data_font() -> usize {
    resources().data as usize
}

pub fn title(control: HWND) {
    unsafe { SendMessageW(control, WM_SETFONT, resources().title as usize, 1) };
}

pub fn redline_mark(dc: HDC, x: i32, y: i32) {
    use windows_sys::Win32::Foundation::POINT;
    let ink = rgb(238, 44, 59);
    let shape = |path: [(i32, i32); 4]| path.map(|(px, py)| POINT { x: x + px, y: y + py });
    let dial = shape([(1, 14), (3, 4), (10, 0), (16, 3)]);
    let redline = shape([(20, 6), (22, 8), (23, 11), (23, 14)]);
    let needle = [POINT { x: x + 11, y: y + 14 }, POINT { x: x + 18, y: y + 7 }];
    let brush = LOGBRUSH { lbStyle: BS_SOLID, lbColor: ink, lbHatch: 0 };
    unsafe {
        let pen = ExtCreatePen((PS_GEOMETRIC | PS_SOLID | PS_ENDCAP_ROUND) as u32, 2, &brush, 0, std::ptr::null());
        let old = SelectObject(dc, pen);
        PolyBezier(dc, dial.as_ptr(), dial.len() as u32);
        PolyBezier(dc, redline.as_ptr(), redline.len() as u32);
        Polyline(dc, needle.as_ptr(), needle.len() as i32);
        SelectObject(dc, old);
        DeleteObject(pen);
    }
    rounded(dc, rect([x + 9, y + 12, 5, 5]), ink, None, 5);
}

pub fn style(control: HWND, class: &str) {
    if matches!(class, "BUTTON" | "COMBOBOX" | "EDIT") {
        unsafe {
            SetWindowTheme(
                control,
                wide("DarkMode_Explorer").as_ptr(),
                std::ptr::null(),
            )
        };
    }
}

pub fn paint(message: u32, dc: usize, control: HWND) -> isize {
    unsafe {
        let dc = dc as HDC;
        let id = windows_sys::Win32::UI::WindowsAndMessaging::GetDlgCtrlID(control) as usize;
        SetTextColor(
            dc,
            if matches!(id, LABEL_MUTED | LABEL_CARD_MUTED) {
                MUTED
            } else {
                TEXT
            },
        );
        if matches!(message, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX) {
            SetBkColor(dc, FIELD);
            resources().field as isize
        } else {
            let (color, brush) = match id {
                LABEL_CARD | LABEL_CARD_MUTED | LABEL_CARD_HEADING => (SURFACE, resources().card),
                LABEL_SIDEBAR => (SIDEBAR, resources().sidebar),
                _ => (BACKGROUND, background()),
            };
            SetBkColor(dc, color);
            brush as isize
        }
    }
}

pub fn title_bar(window: HWND) {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    let enabled = 1_i32;
    unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&enabled as *const i32).cast(),
            4,
        );
    }
}

pub fn draw_button(item: &windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT) {
    let id = item.CtlID;
    let bounds = item.rcItem;
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    let pressed = item.itemState & 1 != 0;
    let focus = item.itemState & 0x10 != 0;
    let label = super::text(item.hwndItem);
    if (103..=106).contains(&id) || id as usize == super::MOUSEPAD {
        block(item.hDC, [0, 0, width, height], SIDEBAR);
        let selected = id as usize == super::selected_navigation();
        if selected || pressed || focus {
            beveled(
                item.hDC,
                [0, 0, width, height],
                if selected { rgb(39, 15, 17) } else { SURFACE },
                if focus {
                    ACCENT
                } else if selected {
                    rgb(98, 33, 42)
                } else {
                    OUTLINE
                },
                10,
            );
        }
        if selected {
            rounded(item.hDC, rect([0, 12, 3, 17]), ACCENT, None, 3);
        }
        let ink = if selected { ACCENT } else { MUTED };
        nav_icon(item.hDC, id, ink);
        draw_text(
            item.hDC,
            [42, 0, width - 47, height],
            &label,
            if selected { TEXT } else { ink },
            resources().section as usize,
            DT_SINGLELINE | DT_VCENTER,
        );
        return;
    }
    let mouse_tab = (420..=421).contains(&id);
    let selected_tab = mouse_tab && super::panels::active_mouse_tab() == id as usize;
    let tray_toggle = id as usize == super::background::SETTINGS_ID;
    let primary = matches!(id, 1 | 101 | 404 | 411 | 422 | 426 | 432);
    let hotspot = super::panels::naga::MAP_BUTTONS.contains(&(id as usize));
    let active_hotspot = super::panels::naga::active_hotspot(id as usize);
    let fill = match (primary, pressed) {
        (true, false) => rgb(200, 30, 43),
        (true, true) => rgb(157, 17, 28),
        (false, false)
            if selected_tab || active_hotspot || (tray_toggle && label.ends_with("On")) =>
        {
            rgb(52, 19, 22)
        }
        (false, false) => rgb(23, 23, 23),
        (false, true) => rgb(45, 45, 45),
    };
    let behind = if (super::background::SETTINGS_ID..=super::background::RESTORE_ID)
        .contains(&(id as usize))
    {
        SIDEBAR
    } else if matches!(id as usize, super::panels::naga::OPEN_ASSIGNMENT | super::panels::naga::CLOSE_ASSIGNMENT)
        || mouse_tab
        || hotspot
        || (401..=412).contains(&id)
        || (160..=162).contains(&id)
        || id == 425
        || (434..=436).contains(&id)
    {
        SURFACE
    } else {
        BACKGROUND
    };
    block(item.hDC, [0, 0, width, height], behind);
    let edge = if focus || active_hotspot {
        ACCENT
    } else if selected_tab {
        rgb(93, 42, 46)
    } else if primary || mouse_tab {
        fill
    } else {
        OUTLINE
    };
    beveled(item.hDC, [0, 0, width, height], fill, edge, 7);
    draw_text(
        item.hDC,
        [4, 0, width - 8, height],
        &label,
        if selected_tab {
            rgb(255, 165, 172)
        } else {
            TEXT
        },
        font(),
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

fn nav_icon(dc: HDC, id: u32, ink: u32) {
    if id as usize == super::LIGHTING {
        motherboard_icon(dc, ink);
        return;
    }
    let glyph = match id as usize {
        super::KEYBOARD => "\u{e92e}",
        super::MOUSE => "\u{e962}",
        super::MACROS => "\u{e945}",
        super::MOUSEPAD => "\u{e7f4}",
        _ => return,
    };
    let resources = resources();
    let old = unsafe { SelectObject(dc, resources.fluent) };
    let mut glyph_index = 0u16;
    let code = wide(glyph);
    let result = unsafe {
        let result = GetGlyphIndicesW(
            dc,
            code.as_ptr(),
            1,
            &mut glyph_index,
            GGI_MARK_NONEXISTING_GLYPHS,
        );
        SelectObject(dc, old);
        result
    };
    let font = if result == GDI_ERROR as u32 || glyph_index == u16::MAX {
        resources.symbol
    } else {
        resources.fluent
    };
    draw_text(
        dc,
        [10, 0, 24, 41],
        glyph,
        ink,
        font as usize,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

fn motherboard_icon(dc: HDC, ink: u32) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, ink);
        let old_pen = SelectObject(dc, pen);
        let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        RoundRect(dc, 12, 11, 33, 31, 4, 4);
        Rectangle(dc, 16, 15, 24, 23);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        DeleteObject(pen);
    }
    block(dc, [26, 15, 1, 9], ink);
    block(dc, [29, 15, 1, 9], ink);
    block(dc, [16, 26, 13, 1], ink);
}
pub const SIDEBAR: u32 = rgb(8, 8, 8);
pub const SURFACE: u32 = rgb(13, 13, 13);
pub const OUTLINE: u32 = rgb(40, 40, 40);
pub const MUTED: u32 = rgb(169, 169, 169);
pub const ACCENT: u32 = rgb(255, 83, 92);
pub const LABEL_MUTED: usize = 901;
pub const LABEL_CARD: usize = 902;
pub const LABEL_SIDEBAR: usize = 903;
pub const LABEL_CARD_MUTED: usize = 904;
pub const LABEL_SECTION: usize = 905;
pub const LABEL_STATUS: usize = 906;
pub const LABEL_CARD_HEADING: usize = 907;

pub fn font_for(class: &str, id: usize) -> usize {
    if class == "EDIT" && ((super::HEX_CONTROL..super::HEX_CONTROL + 7).contains(&id)
        || super::color_picker::INPUT_VALUES.contains(&id)
        || super::panels::naga::DPI_FIELDS.contains(&id))
    {
        data_font()
    } else if id == LABEL_SIDEBAR {
        resources().brand as usize
    } else if matches!(id, LABEL_SECTION | LABEL_CARD_HEADING) {
        resources().section as usize
    } else if matches!(id, LABEL_MUTED | LABEL_CARD_MUTED | LABEL_STATUS) {
        resources().small as usize
    } else {
        font()
    }
}

pub fn rect([x, y, width, height]: [i32; 4]) -> windows_sys::Win32::Foundation::RECT {
    windows_sys::Win32::Foundation::RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    }
}

pub fn block(dc: HDC, bounds: [i32; 4], fill: u32) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        FillRect(dc, &rect(bounds), brush);
        DeleteObject(brush);
    }
}

pub fn card(dc: HDC, bounds: [i32; 4]) {
    beveled(dc, bounds, SURFACE, OUTLINE, 12);
}

pub fn beveled(dc: HDC, [x, y, width, height]: [i32; 4], fill: u32, edge: u32, cut: i32) {
    use windows_sys::Win32::Foundation::POINT;
    let cut = cut.min(width / 2).min(height / 2);
    let right = x + width - 1;
    let bottom = y + height - 1;
    let path = [
        (x + cut, y),
        (right, y),
        (right, bottom - cut),
        (right - cut, bottom),
        (x, bottom),
        (x, y + cut),
    ]
    .map(|(x, y)| POINT { x, y });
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

pub fn device_icon(dc: HDC, x: i32, y: i32, row: usize) {
    let glyph = ["\u{E950}", "\u{E765}", "\u{E962}", "\u{E7F4}", "\u{E943}"][row.min(4)];
    rounded(
        dc,
        rect([x, y, 32, 32]),
        rgb(30, 19, 20),
        Some(rgb(54, 35, 37)),
        10,
    );
    draw_text(
        dc,
        [x, y, 32, 32],
        glyph,
        rgb(245, 135, 145),
        resources().symbol as usize,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

pub fn rounded(
    dc: HDC,
    bounds: windows_sys::Win32::Foundation::RECT,
    fill: u32,
    edge: Option<u32>,
    radius: i32,
) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = edge
            .map(|color| CreatePen(PS_SOLID, 1, color))
            .unwrap_or(null_handle());
        let old_brush = SelectObject(dc, brush);
        let old_pen = SelectObject(
            dc,
            if pen.is_null() {
                GetStockObject(NULL_PEN)
            } else {
                pen
            },
        );
        RoundRect(
            dc,
            bounds.left,
            bounds.top,
            bounds.right,
            bounds.bottom,
            radius,
            radius,
        );
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        DeleteObject(brush);
        if !pen.is_null() {
            DeleteObject(pen);
        }
    }
}

fn null_handle() -> HPEN {
    std::ptr::null_mut()
}

pub fn draw_text(dc: HDC, bounds: [i32; 4], text: &str, color: u32, font: usize, flags: u32) {
    let mut bounds = rect(bounds);
    let text = wide(text);
    unsafe {
        let old = SelectObject(dc, font as HFONT);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        let ellipsis = if flags & DT_SINGLELINE != 0 {
            DT_END_ELLIPSIS
        } else {
            0
        };
        DrawTextW(
            dc,
            text.as_ptr(),
            -1,
            &mut bounds,
            flags | DT_NOPREFIX | ellipsis,
        );
        SelectObject(dc, old);
    }
}

pub fn swatch(dc: HDC, bounds: [i32; 4], color: Option<[u8; 3]>) {
    let fill = color
        .map(|[r, g, b]| rgb(r, g, b))
        .unwrap_or(rgb(30, 30, 30));
    rounded(dc, rect(bounds), fill, Some(OUTLINE), 8);
    if color.is_none() {
        let [x, y, width, height] = bounds;
        unsafe {
            let pen = CreatePen(PS_SOLID, 1, rgb(113, 113, 113));
            let old = SelectObject(dc, pen);
            MoveToEx(dc, x + 5, y + height - 5, std::ptr::null_mut());
            LineTo(dc, x + width - 5, y + 5);
            SelectObject(dc, old);
            DeleteObject(pen);
        }
    }
}

pub fn color_preview(dc: HDC, bounds: [i32; 4], color: Option<[u8; 3]>) {
    let [x, y, w, h] = bounds;
    if let Some([r, g, b]) = color {
        rounded(
            dc,
            rect(bounds),
            rgb(r / 4 + 12, g / 4 + 12, b / 4 + 12),
            Some(OUTLINE),
            17,
        );
        rounded(
            dc,
            rect([x + 6, y + 6, w - 12, h - 12]),
            rgb(r, g, b),
            None,
            12,
        );
    } else {
        swatch(dc, bounds, None);
    }
}

pub fn color_button(
    item: &windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT,
    color: Option<[u8; 3]>,
) {
    let dc = item.hDC;
    let bounds = item.rcItem;
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    let focused = item.itemState & 0x10 != 0;
    let pressed = item.itemState & 1 != 0;
    let font = font_for("STATIC", LABEL_CARD_MUTED);
    let caption = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    block(dc, [0, 0, width, height], SURFACE);
    rounded(
        dc,
        bounds,
        if pressed { rgb(46, 27, 28) } else { FIELD },
        Some(if focused { ACCENT } else { OUTLINE }),
        13,
    );
    let chip = [6, 6, width - 12, height - 34];
    if let Some([r, g, b]) = color {
        rounded(dc, rect(chip), rgb(r, g, b), Some(rgb(67, 67, 67)), 9);
    } else {
        rounded(dc, rect(chip), SURFACE, None, 9);
        draw_text(dc, chip, "No color", MUTED, font, caption);
    }
    draw_text(
        dc,
        [0, height - 27, width, 25],
        "Choose color",
        TEXT,
        font,
        caption,
    );
}

pub fn status(item: &windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT) {
    let text = super::text(item.hwndItem);
    let connected = matches!(text.as_str(), "Ready" | "Connected");
    let (fill, ink) = if connected {
        (rgb(54, 16, 20), rgb(255, 140, 148))
    } else {
        (rgb(38, 38, 38), rgb(214, 214, 214))
    };
    let bounds = item.rcItem;
    let width = match text.as_str() {
        "Ready" => 65,
        "Unknown" => 84,
        "Connected" | "Unavailable" => 96,
        _ => 129,
    };
    unsafe { FillRect(item.hDC, &bounds, resources().card) };
    rounded(item.hDC, rect([0, 3, width, 23]), fill, None, 12);
    rounded(item.hDC, rect([9, 12, 5, 5]), ink, None, 5);
    draw_text(
        item.hDC,
        [19, 3, width - 22, 23],
        &text,
        ink,
        font_for("STATIC", LABEL_STATUS),
        DT_SINGLELINE | DT_VCENTER,
    );
}
