use super::{wide, HWND};
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::{HANDLE, RECT},
    Graphics::Gdi::*,
    UI::{
        Controls::{InitCommonControlsEx, SetWindowTheme, INITCOMMONCONTROLSEX, ICC_WIN95_CLASSES,
            TOOLTIPS_CLASSW, TTTOOLINFOW, TTF_IDISHWND, TTF_SUBCLASS, TTS_ALWAYSTIP, TTS_NOPREFIX,
            TTM_ADDTOOLW, TTM_SETDELAYTIME, TTM_SETMAXTIPWIDTH, TTM_SETTIPBKCOLOR, TTM_SETTIPTEXTCOLOR,
            TTDT_INITIAL},
        WindowsAndMessaging::{
            GetClientRect, SendMessageW, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_PRINTCLIENT,
            WM_SETFONT,
        },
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
    key_small: HFONT,
    key_medium: HFONT,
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
        key_small: make_font_face(10, 500, "Bahnschrift SemiCondensed"),
        key_medium: make_font_face(12, 500, "Bahnschrift SemiCondensed"),
    };
    EDITOR_RESOURCES.set(Some(resources));
    resources
}

pub fn release_editor_resources() {
    let Some(resources) = EDITOR_RESOURCES.take() else {
        return;
    };
    super::panels::scale::release_fonts();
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
        resources.key_small,
        resources.key_medium,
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
            &raw mut face_count,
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

pub fn hover_tips(owner: HWND, items: &[(HWND, windows_sys::core::PCWSTR)]) -> HWND {
    use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};
    unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_WIN95_CLASSES,
        });
        let popup = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, std::ptr::null(),
            WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX, 0, 0, 0, 0, owner,
            std::ptr::null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null());
        if popup.is_null() { return popup; }
        let empty = windows_sys::core::w!("");
        SetWindowTheme(popup, empty, empty);
        SendMessageW(popup, TTM_SETDELAYTIME, TTDT_INITIAL as usize, 550);
        SendMessageW(popup, TTM_SETMAXTIPWIDTH, 0, 295);
        SendMessageW(popup, TTM_SETTIPBKCOLOR, FIELD as usize, 0);
        SendMessageW(popup, TTM_SETTIPTEXTCOLOR, TEXT as usize, 0);
        SendMessageW(popup, WM_SETFONT, font(), 0);
        for &(control, label) in items {
            let tool = TTTOOLINFOW {
                cbSize: std::mem::offset_of!(TTTOOLINFOW, lpReserved) as u32,
                uFlags: TTF_IDISHWND | TTF_SUBCLASS,
                hwnd: owner,
                uId: control as usize,
                lpszText: label.cast_mut(),
                ..Default::default()
            };
            SendMessageW(popup, TTM_ADDTOOLW, 0, &tool as *const TTTOOLINFOW as isize);
        }
        popup
    }
}

#[cfg(test)]
#[test]
fn settings_help_uses_delayed_theme_colors() {
    use windows_sys::Win32::UI::{
        Controls::{TTM_GETDELAYTIME, TTM_GETTIPBKCOLOR, TTM_GETTIPTEXTCOLOR, TTM_GETTOOLCOUNT},
        WindowsAndMessaging::*,
    };
    use windows_sys::core::w;
    let null = std::ptr::null_mut();
    unsafe {
        let owner = CreateWindowExW(0, w!("STATIC"), w!(""), WS_POPUP,
            0, 0, 200, 100, null, null, null, std::ptr::null());
        let button = CreateWindowExW(0, w!("BUTTON"), w!("Load Profile"), WS_CHILD | WS_VISIBLE,
            0, 0, 126, 26, owner, null, null, std::ptr::null());
        assert!(!owner.is_null() && !button.is_null());
        let tooltip = hover_tips(owner, &[(button, w!("Restores the saved profile."))]);
        assert!(!tooltip.is_null());
        assert_eq!(SendMessageW(tooltip, TTM_GETTOOLCOUNT, 0, 0), 1);
        assert_eq!(SendMessageW(tooltip, TTM_GETDELAYTIME, TTDT_INITIAL as usize, 0), 550);
        assert_eq!(SendMessageW(tooltip, TTM_GETTIPBKCOLOR, 0, 0), FIELD as isize);
        assert_eq!(SendMessageW(tooltip, TTM_GETTIPTEXTCOLOR, 0, 0), TEXT as isize);
        DestroyWindow(tooltip);
        DestroyWindow(owner);
        release_editor_resources();
    }
}

pub fn paint_client(window: HWND, message: u32, dc: usize, draw: impl FnOnce(HDC)) -> isize {
    if message == WM_PRINTCLIENT {
        draw(dc as HDC);
    } else {
        let mut paint = PAINTSTRUCT::default();
        unsafe {
            let dc = BeginPaint(window, &mut paint);
            draw(dc);
            EndPaint(window, &paint);
        }
    }
    0
}

pub fn paint_buffered(window: HWND, dc: HDC, draw: impl FnOnce(HDC)) {
    let mut client = RECT::default();
    let mut clip = RECT::default();
    let mut dirty = RECT::default();
    unsafe {
        GetClientRect(window, &mut client);
        if GetClipBox(dc, &mut clip) == 0 || IntersectRect(&mut dirty, &client, &clip) == 0 {
            return;
        }
        let width = dirty.right - dirty.left;
        let height = dirty.bottom - dirty.top;
        let memory = CreateCompatibleDC(dc);
        if memory.is_null() {
            draw(dc);
            return;
        }
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        if bitmap.is_null() {
            DeleteDC(memory);
            draw(dc);
            return;
        }
        let original = SelectObject(memory, bitmap);
        SetWindowOrgEx(memory, dirty.left, dirty.top, std::ptr::null_mut());
        draw(memory);
        BitBlt(dc, dirty.left, dirty.top, width, height, memory, dirty.left, dirty.top, SRCCOPY);
        SelectObject(memory, original);
        DeleteObject(bitmap);
        DeleteDC(memory);
    }
}

pub fn font() -> usize {
    resources().body as usize
}

pub fn data_font() -> usize {
    resources().data as usize
}

pub(super) fn title_font() -> usize {
    resources().title as usize
}

pub(super) fn toast_label_font() -> usize {
    resources().section as usize
}

fn text_size(dc: HDC, label: &str, font: usize) -> (i32, i32) {
    let label = wide(label);
    let mut size = Default::default();
    unsafe {
        let previous = SelectObject(dc, font as HFONT);
        GetTextExtentPoint32W(dc, label.as_ptr(), (label.len() - 1) as i32, &mut size);
        SelectObject(dc, previous);
    }
    (size.cx, size.cy)
}

pub fn key_font(dc: HDC, label: &str, width: i32, height: i32) -> usize {
    let faces = resources();
    for font in [faces.small, faces.key_medium] {
        let (w, h) = text_size(dc, label, font as usize);
        if w <= width && h <= height { return font as usize; }
    }
    faces.key_small as usize
}

pub fn title(control: HWND) {
    unsafe { SendMessageW(control, WM_SETFONT, resources().title as usize, 1) };
}

pub fn style(control: HWND, class: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongW, GWL_STYLE, BS_OWNERDRAW};
    if class == "BUTTON" && unsafe { GetWindowLongW(control, GWL_STYLE) } & 15 == BS_OWNERDRAW {
        return;
    }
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
            if matches!(id, LABEL_MUTED | LABEL_CARD_MUTED | super::game_profiles::STATUS) {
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
                LABEL_CARD | LABEL_CARD_MUTED | LABEL_CARD_HEADING | super::background::REVIEW_TEXT | super::game_profiles::STATUS => (SURFACE, resources().card),
                LABEL_SIDEBAR => (SIDEBAR, resources().sidebar),
                _ => (BACKGROUND, background()),
            };
            SetBkMode(dc, TRANSPARENT as i32);
            SetBkColor(dc, color);
            brush as isize
        }
    }
}

pub fn title_bar(window: HWND) {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};
    let enabled = 1_i32;
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let icon = super::load_app_icon(instance, super::system_icon_size(metric));
            SendMessageW(window, WM_SETICON, kind as usize, icon as isize);
        }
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
    let disabled = item.itemState & 0x6 != 0
        || unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(item.hwndItem) } == 0;
    let pressed = !disabled && item.itemState & 1 != 0;
    let focus = !disabled && item.itemState & 0x10 != 0;
    let hot = !disabled && super::fields::hovered(item.hwndItem);
    let destructive = matches!(
        id as usize,
        super::game_profiles::REMOVE
            | super::panels::macros::DELETE
            | super::panels::macros::REMOVE_STEP
    );
    let label = super::text(item.hwndItem);
    if (103..=106).contains(&id) || id as usize == super::headset::DEVICE {
        block(item.hDC, [0, 0, width, height], SIDEBAR);
        let selected = id as usize == super::selected_navigation();
        if selected || pressed || focus || hot {
            beveled(
                item.hDC,
                [0, 0, width, height],
                if pressed { ACTION_SELECTED_FILL } else if selected { NAV_SELECTED_FILL } else if hot { ACTION_HOVER_FILL } else { SURFACE },
                if focus {
                    ACCENT
                } else if selected {
                    NAV_SELECTED_EDGE
                } else if hot {
                    ACTION_HOVER_EDGE
                } else {
                    OUTLINE
                },
                CUT_NAV,
            );
        }
        let ink = if pressed { ACCENT } else if selected { NAV_INK } else if hot { TEXT } else { MUTED };
        if selected && width >= 150 {
            let ground = if pressed { ACTION_SELECTED_FILL } else { NAV_SELECTED_FILL };
            slashes(item.hDC, width - 24, (height - 10) / 2, 2, ink, ground);
        }
        if focus && selected {
            block(item.hDC, [12, height - 4, width - 24, 2], ink);
        }
        let compact = width < 64;
        nav_icon(item.hDC, id, ink, if compact { (width - 44) / 2 } else { 0 });
        if !compact { draw_text(
            item.hDC,
            [42, 0, width - 47, height],
            &label,
            ink,
            resources().section as usize,
            DT_SINGLELINE | DT_VCENTER,
        ); }
        return;
    }
    let mouse_tab = (420..=421).contains(&id);
    let selected_tab = match id as usize {
        super::SYSTEM_LIGHTING_TAB => super::active_page() == super::LIGHTING,
        super::COOLING => super::active_page() == super::COOLING,
        super::MOUSE_LIGHTING | super::MOUSEPAD | super::led_pages::RAM | super::led_pages::PUMP => super::active_page() == id as usize,
        super::headset::DEVICE_TAB => super::active_page() == super::headset::DEVICE,
        super::headset::AUDIO | super::headset::LIGHTING | super::headset::EQ => super::active_page() == id as usize,
        _ => mouse_tab && super::active_page() == super::MOUSE && super::panels::active_mouse_tab() == id as usize,
    };
    if id as usize == super::background::SETTINGS_ID {
        let selected = super::selected_navigation() == super::background::SETTINGS_ID;
        block(item.hDC, [0, 0, width, height], SIDEBAR);
        beveled(item.hDC, [0, 0, width, height], if pressed { ACTION_SELECTED_FILL } else if selected { NAV_SELECTED_FILL } else if hot { ACTION_HOVER_FILL } else { SURFACE },
            if focus || pressed || selected { ACCENT } else if hot { ACTION_HOVER_EDGE } else { OUTLINE }, CUT_NAV);
        let ink = if pressed { ACCENT } else if selected { NAV_INK } else if hot { ACCENT } else { TEXT };
        let expanded = width >= 140;
        draw_text(item.hDC, [0, 0, if expanded { 44 } else { width }, height], "\u{e713}", ink,
            resources().symbol as usize, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        if expanded {
            draw_text(item.hDC, [42, 0, width - 49, height], &label, ink, resources().section as usize,
                DT_VCENTER | DT_SINGLELINE);
        }
        return;
    }
    let primary = matches!(id, 1 | 101 | 206)
        || id as usize == super::SAVE_APPLY;
    let selected = selected_tab || super::headset::eq_preset_selected(id as usize);
    let hotspot = super::panels::naga::MAP_BUTTONS.contains(&(id as usize));
    let active_hotspot = super::panels::naga::active_hotspot(id as usize);
    let fill = if disabled {
        FIELD
    } else {
        match (primary, pressed) {
            (true, false) if hot => ACTION_PRIMARY_HOVER,
            (true, false) => ACTION_PRIMARY,
            (true, true) => ACTION_PRIMARY_PRESSED,
            (false, false)
                if selected || active_hotspot =>
            {
                ACTION_SELECTED_FILL
            }
            (false, false) if hot => ACTION_HOVER_FILL,
            (false, false) => ACTION_SECONDARY,
            (false, true) => ACTION_SECONDARY_PRESSED,
        }
    };
    let behind = if matches!(id as usize, super::panels::naga::OPEN_ASSIGNMENT | super::panels::naga::CLOSE_ASSIGNMENT)
        || hotspot
        || (401..=412).contains(&id)
        || matches!(id as usize, super::game_profiles::SAVE | super::game_profiles::NEW | super::game_profiles::REMOVE)
        || id == 425
        || (434..=436).contains(&id)
        || matches!(id as usize, super::background::SAVE_PROFILE | super::background::LOAD_PROFILE
            | super::background::IMPORT_PRESET | super::background::APPLY_REVIEW
            | super::background::CANCEL_REVIEW | super::game_profiles::PAGE)
        || super::headset::button_on_card(id as usize)
    {
        SURFACE
    } else {
        BACKGROUND
    };
    block(item.hDC, [0, 0, width, height], behind);
    let edge = if disabled {
        OUTLINE
    } else if focus || active_hotspot {
        ACCENT
    } else if destructive {
        DESTRUCTIVE
    } else if hot && !primary {
        ACTION_HOVER_EDGE
    } else if selected {
        ACTION_SELECTED_EDGE
    } else if primary || mouse_tab {
        fill
    } else {
        OUTLINE
    };
    beveled_width(item.hDC, [0, 0, width, height], fill, edge, CUT_BUTTON, BUTTON_EDGE_WIDTH);
    if selected_tab && !disabled && width > 24 {
        block(item.hDC, [2, height - 3, width - 12, 2], NAV_SELECTED_FILL);
    }
    draw_text(
        item.hDC,
        [4, 0, width - 8, height],
        &label,
        if disabled {
            MUTED
        } else if destructive {
            ACCENT
        } else if selected {
            ACTION_SELECTED_TEXT
        } else {
            TEXT
        },
        unsafe { SendMessageW(item.hwndItem, super::WM_GETFONT, 0, 0) as usize },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

fn nav_icon(dc: HDC, id: u32, ink: u32, offset: i32) {
    if id as usize == super::headset::DEVICE {
        super::headset::nav_icon(dc, ink, offset);
        return;
    }
    if id as usize == super::LIGHTING {
        motherboard_icon(dc, ink, offset, 0);
        return;
    }
    let Some((_, glyph)) = crate::modules::NAV_GLYPHS
        .iter()
        .find(|&&(page, _)| page == id as usize)
    else {
        return;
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
        [10 + offset, 0, 24, 41],
        glyph,
        ink,
        font as usize,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

fn motherboard_icon(dc: HDC, ink: u32, x: i32, y: i32) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, ink);
        let old_pen = SelectObject(dc, pen);
        let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        RoundRect(dc, x + 12, y + 11, x + 33, y + 31, 4, 4);
        Rectangle(dc, x + 16, y + 15, x + 24, y + 23);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        DeleteObject(pen);
    }
    block(dc, [x + 26, y + 15, 1, 9], ink);
    block(dc, [x + 29, y + 15, 1, 9], ink);
    block(dc, [x + 16, y + 26, 13, 1], ink);
}
pub const SIDEBAR: u32 = rgb(5, 5, 6);
/// Canonical y of the page-top button/tab row on every page that has one.
pub const TAB_ROW_Y: i32 = 117;
/// Canonical vertical gap between that row's bottom edge and the first
/// content element below it (UI-STD-004, 2026-12-14).
pub const TAB_CONTENT_GAP: i32 = 24;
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

// Design tokens (spec: docs/handoffs/01_UI_DESIGN_SYSTEM.md). Values are identical to
// the literals they replace. Do not change a token value without a decision-log entry.
pub const ACTION_PRIMARY: u32 = rgb(200, 30, 43);
pub const ACTION_PRIMARY_HOVER: u32 = rgb(219, 37, 51);
pub const ACTION_HOVER_FILL: u32 = rgb(37, 29, 32);
pub const ACTION_HOVER_EDGE: u32 = rgb(139, 63, 72);
pub const ACTION_PRIMARY_PRESSED: u32 = rgb(157, 17, 28);
pub const ACTION_SECONDARY: u32 = rgb(23, 23, 23);
pub const ACTION_SECONDARY_PRESSED: u32 = rgb(45, 45, 45);
pub const ACTION_SELECTED_FILL: u32 = rgb(52, 19, 22);
pub const ACTION_SELECTED_EDGE: u32 = rgb(93, 42, 46);
pub const ACTION_SELECTED_TEXT: u32 = rgb(255, 165, 172);
// Keep large areas black. Reserve the saturated signal color for the one
// current destination, with dark ink for readable small labels.
pub const NAV_SELECTED_FILL: u32 = rgb(255, 58, 74);
pub const NAV_SELECTED_EDGE: u32 = rgb(255, 92, 103);
pub(super) const NAV_INK: u32 = rgb(14, 2, 5);
pub const STATUS_CONNECTED_FILL: u32 = rgb(54, 16, 20);
pub const STATUS_CONNECTED_INK: u32 = rgb(255, 140, 148);
pub const STATUS_NEUTRAL_FILL: u32 = rgb(38, 38, 38);
pub const STATUS_NEUTRAL_INK: u32 = rgb(214, 214, 214);
pub const COLOR_PRESSED: u32 = rgb(46, 27, 28);
pub const SWATCH_EMPTY: u32 = rgb(30, 30, 30);
pub const SWATCH_SLASH: u32 = rgb(113, 113, 113);
pub const CHIP_EDGE: u32 = rgb(67, 67, 67);
/// Destructive-action ink/edge (DS-002): red-on-dark without colliding with the
/// primary red fill. Consumers: game-profile REMOVE, macro Delete, step Remove.
pub const DESTRUCTIVE: u32 = rgb(203, 34, 49);

// Cut-corner scale for `bevel_points` (the single geometry source of truth).
pub const CUT_BUTTON: i32 = 7;
pub const CUT_NAV: i32 = 10;
pub const CUT_CARD: i32 = 12;

/// Outline pen width for every control button (design spec 01 §4, 2026-12-14):
/// all owner-drawn buttons (draw_button + the Choose-color button) stroke their
/// edge with this width so the whole app matches — including the small
/// DESTRUCTIVE Remove/Delete buttons on Macros that read as "thin" at 1px.
/// Cards, nav, fields and swatches keep the 1px edge by default.
pub const BUTTON_EDGE_WIDTH: i32 = 2;

/// Canonical size of the single shared "Save and apply" button (Macros
/// reference [510, 554, 151, 37]). Never scaled: it lives outside page
/// panels so it keeps one size and font on every page.
pub const SAVE_APPLY_SIZE: [i32; 2] = [151, 37];
/// Distance from the window's right/bottom edges.
pub const SAVE_APPLY_MARGIN: i32 = 24;

/// Bottom-right anchored rect inside a client area of the given size.
pub fn save_apply_rect(client: [i32; 2]) -> [i32; 4] {
    let [w, h] = SAVE_APPLY_SIZE;
    let m = SAVE_APPLY_MARGIN;
    [client[0] - m - w, client[1] - m - h, w, h]
}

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
        let previous = SetDCBrushColor(dc, fill);
        FillRect(dc, &rect(bounds), GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, previous);
    }
}

// Rasterize each accent in one small stack buffer. Sampling the diagonal
// halfway down each row gives quarter-pixel coverage for a 1:2 slope.
fn accent_strip(dc: HDC, [x, y, w, h]: [i32; 4], pixel: impl Fn(i32, i32) -> u32) {
    let mut pixels = [0u32; 200];
    if w <= 0 || h <= 0 || w.saturating_mul(h) > pixels.len() as i32 { return; }
    for row in 0..h {
        for col in 0..w {
            // Convert COLORREF to a top-down, 32-bit BGR bitmap.
            pixels[(row * w + col) as usize] = pixel(col, row).swap_bytes() >> 8;
        }
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        StretchDIBits(dc, x, y, w, h, 0, 0, w, h, pixels.as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY);
    }
}

fn accent_color(ink: u32, ground: u32, quarters: i32) -> u32 {
    if quarters <= 0 { return ground; }
    if quarters >= 4 { return ink; }
    let mix = |shift: u32| {
        let a = (ink >> shift) & 255;
        let b = (ground >> shift) & 255;
        ((a * quarters as u32 + b * (4 - quarters as u32) + 2) / 4) as u8
    };
    rgb(mix(0), mix(8), mix(16))
}

// Distance from the first stripe in quarter pixels. Blend only the two
// edges of each stroke, keeping the cores and the spaces between them crisp.
fn stripe_coverage(offset: i32, width: i32, count: i32) -> i32 {
    let span = 4 * width;
    if offset < -4 || offset + 4 >= 2 * span * count { return 0; }
    let phase = (offset + 4) % (2 * span) - 4;
    (phase + 4).min(span - phase).clamp(0, 4)
}

pub fn header_line(dc: HDC, x: i32, width: i32) {
    if width < 150 { return; }
    block(dc, [x, 0, width, 1], ACTION_SELECTED_EDGE);
    block(dc, [x + 30, 0, 65, 6], NAV_SELECTED_FILL);
    accent_strip(dc, [x + 95, 0, 29, 6], |col, row| {
        let position = 4 * (95 + col) + 2 * row + 1;
        let taper = 4 * 98 + 2 - position;
        let marks = stripe_coverage(position - (4 * 103 + 2), 4, 3);
        let ground = if row == 0 { ACTION_SELECTED_EDGE } else { BACKGROUND };
        accent_color(NAV_SELECTED_FILL, ground, taper.max(marks))
    });
}

pub fn slashes(dc: HDC, x: i32, y: i32, count: i32, color: u32, ground: u32) {
    accent_strip(dc, [x, y, count * 6 + 2, 10], |col, row| {
        let offset = 4 * (col - 5) + 2 * row + 1;
        accent_color(color, ground, stripe_coverage(offset, 3, count))
    });
}

#[test]
fn diagonal_marks_keep_even_weight_and_clean_gaps() {
    for (width, height, count) in [(3, 10, 2), (3, 10, 3), (4, 6, 3)] {
        for row in 0..height {
            let coverage = (-2..(2 * width * count + height))
                .map(|col| stripe_coverage(col * 4 - 2 * row - 1, width, count))
                .collect::<Vec<_>>();
            assert_eq!(coverage.iter().sum::<i32>(), count * width * 4);
            assert_eq!(coverage.iter().filter(|&&v| v == 1).count(), count as usize);
            assert_eq!(coverage.iter().filter(|&&v| v == 3).count(), count as usize);
            assert_eq!(coverage.iter().filter(|&&v| v == 4).count(), (count * (width - 1)) as usize);
        }
    }
    assert_eq!(accent_color(rgb(255, 0, 0), BACKGROUND, 1), rgb(64, 0, 0));
    assert_eq!(accent_color(BACKGROUND, rgb(255, 0, 0), 1), rgb(191, 0, 0));
}

pub fn card(dc: HDC, bounds: [i32; 4]) {
    beveled(dc, bounds, SURFACE, OUTLINE, CUT_CARD);
    let [x, y, w, _] = bounds;
    if w >= 180 {
        block(dc, [x + CUT_CARD, y, 28, 2], ACTION_SELECTED_EDGE);
    }
}

pub(super) fn bevel_points([x, y, width, height]: [i32; 4], cut: i32) -> [windows_sys::Win32::Foundation::POINT; 6] {
    use windows_sys::Win32::Foundation::POINT;
    let cut = cut.min(width / 2).min(height / 2);
    let right = x + width - 1;
    let bottom = y + height - 1;
    [
        (x + cut, y),
        (right, y),
        (right, bottom - cut),
        (right - cut, bottom),
        (x, bottom),
        (x, y + cut),
    ]
    .map(|(x, y)| POINT { x, y })
}

pub fn beveled(dc: HDC, bounds: [i32; 4], fill: u32, edge: u32, cut: i32) {
    beveled_width(dc, bounds, fill, edge, cut, 1);
}

fn beveled_width(dc: HDC, bounds: [i32; 4], fill: u32, edge: u32, cut: i32, width: i32) {
    let path = bevel_points(bounds, cut);
    unsafe {
        let pen = CreatePen(PS_SOLID, width, edge);
        let previous = SetDCBrushColor(dc, fill);
        let old_pen = SelectObject(dc, pen);
        let old_brush = SelectObject(dc, GetStockObject(DC_BRUSH));
        Polygon(dc, path.as_ptr(), path.len() as i32);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        SetDCBrushColor(dc, previous);
        DeleteObject(pen);
    }
}

pub fn device_icon(dc: HDC, x: i32, y: i32, row: usize) {
    let glyph = ["\u{E950}", "\u{E765}", "\u{E962}", "\u{E7F4}", "\u{E943}"][row.min(4)];
    beveled(dc, [x, y, 32, 32], ACTION_SELECTED_FILL, ACTION_SELECTED_EDGE, 6);
    if row == 0 {
        // Keep the glyph in the same logical coordinates as its tile. A
        // window-origin shift would move it by unscaled device pixels.
        motherboard_icon(dc, ACCENT, x - 6, y - 5);
        return;
    }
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
    rounded_width(dc, bounds, fill, edge, radius, 1);
}

fn rounded_width(
    dc: HDC,
    bounds: windows_sys::Win32::Foundation::RECT,
    fill: u32,
    edge: Option<u32>,
    radius: i32,
    width: i32,
) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = edge
            .map(|color| CreatePen(PS_SOLID, width, color))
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
        .unwrap_or(SWATCH_EMPTY);
    rounded(dc, rect(bounds), fill, Some(OUTLINE), 8);
    if color.is_none() {
        let [x, y, width, height] = bounds;
        unsafe {
            let pen = CreatePen(PS_SOLID, 1, SWATCH_SLASH);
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
        beveled(dc, bounds, rgb(r / 4 + 12, g / 4 + 12, b / 4 + 12), CHIP_EDGE, 9);
        beveled(dc, [x + 4, y + 4, w - 8, h - 8], rgb(r, g, b), rgb(r, g, b), 6);
    } else {
        swatch(dc, bounds, None);
    }
}

#[path = "../../hardware/color_control.rs"]
mod color_control;
pub use color_control::{color_rect, COLOR_HEIGHT, COLOR_WIDTH};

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
    let font = unsafe { SendMessageW(item.hwndItem, super::WM_GETFONT, 0, 0) as usize };
    let caption = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    let disabled = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(item.hwndItem) } == 0;
    let hot = !disabled && super::fields::hovered(item.hwndItem);
    block(dc, [0, 0, width, height], SURFACE);
    beveled_width(
        dc,
        [1, 1, width - 2, height - 2],
        if pressed && !disabled { COLOR_PRESSED } else if hot { ACTION_HOVER_FILL } else { FIELD },
        if focused && !disabled { ACCENT } else if hot { ACTION_HOVER_EDGE } else { OUTLINE },
        CUT_BUTTON,
        BUTTON_EDGE_WIDTH,
    );
    // Single standardized stacked layout: color chip on top, centered
    // "Choose color" caption below. Every Choose color button in the app
    // uses color_rect, including larger device cards.
    let label = if disabled { "Unavailable" } else { "Choose color" };
    let (_, line) = text_size(dc, label, font);
    let (chip, caption_y) = color_control::chip_layout(width, height, line);
    if let Some([r, g, b]) = color {
        beveled(dc, chip, rgb(r, g, b), CHIP_EDGE, 4);
    } else {
        // Empty state keeps the exact same chip slot geometry as the colored
        // chip (rect, radius, CHIP_EDGE outline) with the SWATCH_EMPTY fill;
        // the "No color" text is the empty marker here (bare swatches in
        // swatch()/color_preview() use the diagonal slash instead).
        beveled(dc, chip, SWATCH_EMPTY, CHIP_EDGE, 4);
        if !disabled {
            if chip[3] >= line {
                draw_text(dc, chip, "No color", MUTED, font, caption);
            } else {
                block(dc, [width / 2 - 4, chip[1] + chip[3] / 2, 8, 1], MUTED);
            }
        }
    }
    draw_text(
        dc,
        [0, caption_y, width, line],
        label,
        if disabled { MUTED } else { TEXT },
        font,
        caption,
    );
}

pub fn status(item: &windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT) {
    let text = super::text(item.hwndItem);
    let connected = matches!(text.as_str(), "Ready" | "Connected");
    let (fill, ink) = if connected {
        (STATUS_CONNECTED_FILL, STATUS_CONNECTED_INK)
    } else {
        (STATUS_NEUTRAL_FILL, STATUS_NEUTRAL_INK)
    };
    let bounds = item.rcItem;
    let font = unsafe { SendMessageW(item.hwndItem, super::WM_GETFONT, 0, 0) as usize };
    let font = if font == 0 { resources().small as usize } else { font };
    let (label_width, line) = text_size(item.hDC, &text, font);
    let height = (line + 6).min(bounds.bottom - bounds.top);
    let top = (bounds.bottom - bounds.top - height) / 2;
    let pad = (line / 2).max(4);
    let dot = (line / 3).max(3);
    let label_x = pad + dot + pad;
    let width = (label_x + label_width + pad + 1).min(bounds.right - bounds.left);
    unsafe { FillRect(item.hDC, &bounds, resources().card) };
    beveled(item.hDC, [0, top, width, height], fill, fill, 5);
    block(item.hDC, [pad, top + (height - dot) / 2, dot, dot], ink);
    draw_text(
        item.hDC,
        [label_x, top, width - label_x, height],
        &text,
        ink,
        font,
        DT_SINGLELINE | DT_VCENTER,
    );
}
