use super::{appearance, text, HWND};
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    UI::{
        Controls::{
            BST_CHECKED, DRAWITEMSTRUCT, EM_SETSEL, ODS_COMBOBOXEDIT, ODS_DISABLED, ODS_SELECTED,
            ODT_COMBOBOX, TBM_GETCHANNELRECT, TBM_GETTHUMBRECT, TBM_SETPOS, TBS_VERT,
        },
        Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

// Only repaint on an edge crossing. No hover timer, polling or extra window.
thread_local! {
    static HOT: std::cell::Cell<HWND> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

pub(super) fn hovered(control: HWND) -> bool {
    !control.is_null() && HOT.get() == control
}

unsafe extern "system" fn interaction(
    control: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, pointer: usize,
) -> LRESULT {
    const LEAVE: u32 = 0x02A3; // WM_MOUSELEAVE
    unsafe {
        match message {
            WM_MOUSEMOVE if !hovered(control) && IsWindowEnabled(control) != 0 => {
                let mut tracking = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: control,
                    dwHoverTime: 0,
                };
                if TrackMouseEvent(&mut tracking) != 0 {
                    let old = HOT.replace(control);
                    if !old.is_null() { InvalidateRect(old, null(), 0); }
                    InvalidateRect(control, null(), 0);
                }
            }
            LEAVE | WM_NCDESTROY | WM_SHOWWINDOW | WM_ENABLE => {
                let clear = hovered(control) && (matches!(message, LEAVE | WM_NCDESTROY) || w == 0);
                if clear { HOT.set(std::ptr::null_mut()); }
                if message == WM_ENABLE || (clear && message == LEAVE) {
                    InvalidateRect(control, null(), 0);
                }
            }
            WM_SETCURSOR if pointer != 0 && l as u16 == HTCLIENT as u16 && IsWindowEnabled(control) != 0 => {
                let cursor = LoadCursorW(std::ptr::null_mut(), IDC_HAND);
                if !cursor.is_null() {
                    SetCursor(cursor);
                    return 1;
                }
            }
            _ => {}
        }
        DefSubclassProc(control, message, w, l)
    }
}

// A nested owner-drawn button has no dialog default ID. Send Enter to the
// actual focused control so it follows the same route as a pointer click.
pub(super) fn activate_button(owner: HWND, message: &MSG) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;
    if message.message != WM_KEYDOWN || message.wParam != VK_RETURN as usize {
        return false;
    }
    let button = message.hwnd;
    unsafe {
        if button.is_null() || GetFocus() != button || IsChild(owner, button) == 0
            || IsWindowEnabled(owner) == 0 || IsWindowEnabled(button) == 0
            || IsWindowVisible(button) == 0
            || GetWindowLongW(button, GWL_STYLE) as u32 & BS_TYPEMASK as u32 != BS_OWNERDRAW as u32
        {
            return false;
        }
        let mut class = [0; 16];
        let len = GetClassNameW(button, class.as_mut_ptr(), class.len() as i32);
        if len != 6 || !String::from_utf16_lossy(&class[..6]).eq_ignore_ascii_case("button") {
            return false;
        }
        if message.lParam & (1 << 30) == 0 {
            SendMessageW(button, BM_CLICK, 0, 0);
        }
    }
    true
}

pub fn install(control: HWND, class: &str, style: u32) {
    if control.is_null() { return; }
    if matches!(class, "BUTTON" | "COMBOBOX" | "msctls_trackbar32") {
        unsafe { SetWindowSubclass(control, Some(interaction), 2, usize::from(class == "BUTTON")) };
    }
    if class == "LISTBOX" {
        unsafe { SetWindowSubclass(control, Some(list_proc), 1, 0) };
        return;
    }
    if class == "EDIT" && style & ES_MULTILINE as u32 == 0 {
        unsafe {
            let font = SendMessageW(control, WM_GETFONT, 0, 0) as HFONT;
            center_edit(control, font);
        }
        return;
    }
    let combo = class == "COMBOBOX";
    let slider = class == "msctls_trackbar32";
    if !combo
        && !slider
        && !(class == "BUTTON" && style & BS_TYPEMASK as u32 == BS_AUTOCHECKBOX as u32)
    {
        return;
    }
    unsafe {
        if combo {
            SendMessageW(control, CB_SETITEMHEIGHT, usize::MAX, 24);
            SendMessageW(control, CB_SETITEMHEIGHT, 0, 31);
        }
        SetWindowSubclass(
            control,
            Some(field_proc),
            1,
            if slider { 2 } else { usize::from(combo) },
        );
    }
}

unsafe extern "system" fn list_proc(control: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, wheel: usize) -> LRESULT {
    if message == WM_MOUSEWHEEL {
        unsafe {
            let delta = wheel as i32 + i32::from((w >> 16) as i16);
            SetWindowSubclass(control, Some(list_proc), 1, (delta % 120) as usize);
            let current = SendMessageW(control, LB_GETTOPINDEX, 0, 0);
            let count = SendMessageW(control, LB_GETCOUNT, 0, 0);
            let row = SendMessageW(control, LB_GETITEMHEIGHT, 0, 0).max(1);
            let mut bounds = RECT::default();
            GetClientRect(control, &mut bounds);
            let visible = (bounds.bottom as isize / row).max(1);
            let next = (current - 3 * (delta / 120) as isize).clamp(0, (count - visible).max(0));
            SendMessageW(control, LB_SETTOPINDEX, next as usize, 0);
        }
        return 0;
    }
    unsafe { DefSubclassProc(control, message, w, l) }
}

// Keep the full native client area and caret geometry on compact numeric fields.
pub fn install_native_edit(control: HWND) {
    unsafe {
        SetWindowSubclass(control, Some(edit_proc), 1, 0);
        SetWindowPos(control, std::ptr::null_mut(), 0, 0, 0, 0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

unsafe fn center_edit(control: HWND, font: HFONT) {
    unsafe {
        let dc = GetDC(control);
        let old = SelectObject(dc, font);
        let mut metrics = TEXTMETRICW::default();
        GetTextMetricsW(dc, &mut metrics);
        SelectObject(dc, old);
        ReleaseDC(control, dc);
        if metrics.tmHeight > 0 {
            SetWindowSubclass(control, Some(edit_proc), 1, metrics.tmHeight as usize);
            SetWindowPos(control, std::ptr::null_mut(), 0, 0, 0, 0,
                SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }
}

// Center a native single-line edit's client area while preserving its caret,
// selection, clipboard and IME behavior.
unsafe extern "system" fn edit_proc(control: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, line: usize) -> LRESULT {
    unsafe {
        if message == WM_CHAR && w == 1 {
            SendMessageW(control, EM_SETSEL, 0, -1);
            return 0;
        }
        if message == WM_SETFONT && line != 0 {
            let result = DefSubclassProc(control, message, w, l);
            center_edit(control, w as HFONT);
            return result;
        }
        if message == WM_NCCALCSIZE && l != 0 && line != 0 {
            // NCCALCSIZE_PARAMS starts with the same RECT used for wParam == 0.
            let rect = &mut *(l as *mut RECT);
            let inset = (rect.bottom - rect.top - line as i32).max(0) / 2;
            rect.top += inset;
            rect.bottom -= inset;
            return 0;
        }
        if message == WM_NCPAINT && line != 0 {
            let dc = GetWindowDC(control);
            let mut rect = RECT::default();
            GetWindowRect(control, &mut rect);
            let height = rect.bottom - rect.top;
            let width = rect.right - rect.left;
            let inset = (height - line as i32).max(0) / 2;
            appearance::block(dc, [0, 0, width, inset], appearance::FIELD);
            appearance::block(dc, [0, height-inset, width, inset], appearance::FIELD);
            ReleaseDC(control, dc);
            return 0;
        }
        DefSubclassProc(control, message, w, l)
    }
}

unsafe extern "system" fn field_proc(
    control: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    kind: usize,
) -> LRESULT {
    match message {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(control, &mut paint) };
            draw_field(control, dc, kind);
            unsafe { EndPaint(control, &paint) };
            0
        }
        WM_PRINTCLIENT => {
            draw_field(control, w as HDC, kind);
            0
        }
        _ => {
            let result = unsafe { DefSubclassProc(control, message, w, l) };
            if matches!(
                message,
                WM_SETFOCUS
                    | WM_KILLFOCUS
                    | WM_ENABLE
                    | WM_SETTEXT
                    | WM_LBUTTONDOWN
                    | WM_LBUTTONUP
                    | WM_MOUSEWHEEL
                    | WM_KEYDOWN
                    | WM_KEYUP
                    | WM_CHAR
                    | WM_CAPTURECHANGED
                    | CB_SHOWDROPDOWN
                    | CB_SETCURSEL
                    | CB_RESETCONTENT
                    | BM_SETCHECK
                    | BM_SETSTATE
                    | BM_CLICK
                    | TBM_SETPOS
            ) || (kind == 2 && message == WM_MOUSEMOVE && w & 1 != 0)
            {
                unsafe { InvalidateRect(control, null(), 0) };
            }
            result
        }
    }
}

fn draw_field(control: HWND, dc: HDC, kind: usize) {
    let mut bounds = RECT::default();
    unsafe { GetClientRect(control, &mut bounds) };
    let width = bounds.right;
    let height = bounds.bottom;
    let enabled = unsafe { IsWindowEnabled(control) != 0 };
    let focused = enabled && unsafe { GetFocus() == control };
    let hot = enabled && hovered(control);
    if kind == 2 {
        draw_slider(control, dc, width, height, enabled, focused || hot);
        return;
    }
    let ink = if enabled {
        appearance::TEXT
    } else {
        appearance::MUTED
    };
    let align = DT_VCENTER | DT_SINGLELINE;
    let font = unsafe { SendMessageW(control, WM_GETFONT, 0, 0) as usize };
    let id = unsafe { GetDlgCtrlID(control) } as usize;
    let on_card = matches!(id, super::background::CLOSE_TO_TRAY | super::background::LAUNCH_AT_STARTUP)
        || super::headset::button_on_card(id)
        || id == super::panels::naga::DPI_COUNT
        || (id == 0 && (super::active_page() == super::MACROS
            || (kind == 1 && super::active_page() == super::KEYBOARD)));
    appearance::block(dc, [0, 0, width, height],
        if on_card { appearance::SURFACE } else { appearance::BACKGROUND });
    if kind == 1 {
        let expanded = unsafe { SendMessageW(control, CB_GETDROPPEDSTATE, 0, 0) != 0 };
        let edge = if focused || expanded {
            appearance::ACCENT
        } else if hot {
            appearance::ACTION_HOVER_EDGE
        } else {
            appearance::OUTLINE
        };
        appearance::beveled(dc, [0, 0, width, height], appearance::FIELD, edge, 6);
        let arrow_slot = (height * 2 / 3).clamp(14, 26).min(width);
        let inset = (height / 4).clamp(4, 9);
        let choice = unsafe { SendMessageW(control, CB_GETCURSEL, 0, 0) };
        if let Ok(choice) = usize::try_from(choice) {
            appearance::draw_text(
                dc,
                [inset, 0, (width - arrow_slot - inset - 2).max(0), height],
                &combo_text(control, choice),
                ink,
                font,
                align,
            );
        }
        let x = width - (arrow_slot + 1) / 2;
        let y = height / 2;
        let tilt = if expanded { -1 } else { 1 };
        stroke(
            dc,
            [
                (x - 4, y - 2 * tilt),
                (x, y + 2 * tilt),
                (x + 4, y - 2 * tilt),
            ],
            if focused || expanded || hot { appearance::ACCENT } else { appearance::MUTED },
        );
    } else {
        let checked = unsafe { SendMessageW(control, BM_GETCHECK, 0, 0) } == BST_CHECKED as isize;
        let y = (height - 18) / 2;
        let fill = if !enabled {
            appearance::OUTLINE
        } else if checked {
            appearance::ACTION_PRIMARY
        } else if hot {
            appearance::ACTION_HOVER_FILL
        } else {
            appearance::FIELD
        };
        let edge = if !enabled {
            appearance::CHIP_EDGE
        } else if focused || checked || hot {
            appearance::ACCENT
        } else {
            appearance::MUTED
        };
        appearance::beveled(dc, [3, y, 18, 18], fill, edge, 4);
        if checked {
            stroke(
                dc,
                [(7, y + 9), (11, y + 13), (17, y + 5)],
                ink,
            );
        }
        appearance::draw_text(
            dc,
            [30, 0, (width - 31).max(0), height],
            &text(control),
            ink,
            font,
            align,
        );
    }
}

fn draw_slider(control: HWND, dc: HDC, width: i32, height: i32, enabled: bool, focused: bool) {
    let mut channel = RECT::default();
    let mut thumb = RECT::default();
    unsafe {
        SendMessageW(
            control,
            TBM_GETCHANNELRECT,
            0,
            (&mut channel as *mut RECT) as isize,
        );
        SendMessageW(
            control,
            TBM_GETTHUMBRECT,
            0,
            (&mut thumb as *mut RECT) as isize,
        );
    }
    appearance::block(dc, [0, 0, width, height], appearance::SURFACE);
    let accent = if enabled { appearance::ACCENT } else { appearance::CHIP_EDGE };
    let vertical = unsafe { GetWindowLongW(control, GWL_STYLE) as u32 } & TBS_VERT != 0;
    let (x, y) = if vertical {
        let x = width / 2;
        let y = (thumb.top + thumb.bottom) / 2;
        let center = (channel.top + channel.bottom) / 2;
        appearance::block(dc, [x - 1, channel.top, 3, channel.bottom - channel.top], appearance::OUTLINE);
        appearance::block(dc, [x - 1, center.min(y), 3, (y - center).abs()], accent);
        (x, y)
    } else {
        let x = (thumb.left + thumb.right) / 2;
        let y = height / 2;
        appearance::block(dc, [channel.left, y - 1, channel.right - channel.left, 3], appearance::OUTLINE);
        appearance::block(dc, [channel.left, y - 1, (x - channel.left).max(0), 3], accent);
        (x, y)
    };
    // Mirror the native thumb's true center so the visual grip and drag
    // hit area stay together for both the EQ and horizontal sliders.
    let (w, h) = if vertical { (18, 10) } else { (10, 18) };
    let left = (x - w / 2).clamp(0, (width - w).max(0));
    let top = (y - h / 2).clamp(0, (height - h).max(0));
    appearance::beveled(dc, [left, top, w, h], accent, if focused { appearance::TEXT } else { accent }, 3);
    if enabled {
        let grip = if vertical { [left + 4, top + 4, 10, 2] } else { [left + 4, top + 4, 2, 10] };
        appearance::block(dc, grip, appearance::BACKGROUND);
    }
}

fn stroke(dc: HDC, points: [(i32, i32); 3], ink: u32) {
    let path = points.map(|(x, y)| POINT { x, y });
    unsafe {
        let pen = CreatePen(PS_SOLID, 2, ink);
        let previous = SelectObject(dc, pen);
        Polyline(dc, path.as_ptr(), path.len() as i32);
        SelectObject(dc, previous);
        DeleteObject(pen);
    }
}

pub(super) fn combo_text(control: HWND, index: usize) -> String {
    let len = unsafe { SendMessageW(control, CB_GETLBTEXTLEN, index, 0) };
    let Ok(len) = usize::try_from(len) else {
        return String::new();
    };
    let mut buffer = vec![0; len + 1];
    let copied =
        unsafe { SendMessageW(control, CB_GETLBTEXT, index, buffer.as_mut_ptr() as isize) };
    if copied < 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..copied as usize])
}

pub fn draw_combo_item(item: &DRAWITEMSTRUCT) -> bool {
    if item.CtlType != ODT_COMBOBOX {
        return false;
    }
    if item.itemState & ODS_COMBOBOXEDIT != 0 {
        return true;
    }
    let bounds = item.rcItem;
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    let selected = item.itemState & ODS_SELECTED != 0;
    let fill = if selected {
        appearance::rgb(61, 20, 26)
    } else {
        appearance::FIELD
    };
    appearance::block(item.hDC, [bounds.left, bounds.top, width, height], fill);
    if selected {
        appearance::block(
            item.hDC,
            [bounds.left, bounds.top + 3, 2, height - 6],
            appearance::ACCENT,
        );
    }
    if item.itemID != u32::MAX {
        let ink = if item.itemState & ODS_DISABLED != 0 {
            appearance::MUTED
        } else {
            appearance::TEXT
        };
        appearance::draw_text(
            item.hDC,
            [bounds.left + 10, bounds.top, (width - 19).max(0), height],
            &combo_text(item.hwndItem, item.itemID as usize),
            ink,
            unsafe { SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as usize },
            DT_SINGLELINE | DT_VCENTER,
        );
    }
    true
}
