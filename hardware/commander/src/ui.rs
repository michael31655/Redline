// Proof-of-concept page for the module UI lifecycle (CONTRACT §8, ops 14-20).
// Deliberately plain: standard controls only, no owner-draw or theme hooks.
// Its job is to pin the ui_* ABI end-to-end (host harness:
// `Redline.exe check-module-ui`) before the full Cooling page ports over.
// Handles are opaque u64 ids, never HWNDs; the parent HWND rides along as a
// numeric value in op 15 so nothing pointer-shaped crosses the boundary twice.
use std::sync::Mutex;
use windows_sys::Win32::{
    Foundation::{POINT, RECT, HWND},
    Graphics::Gdi::{
        CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect,
        ModifyWorldTransform, Polygon, RestoreDC, SaveDC, SelectObject, SetBkMode,
        SetGraphicsMode, SetTextColor, XFORM, ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS,
        DEFAULT_CHARSET, FF_DONTCARE, FW_NORMAL, GM_ADVANCED, HDC, HFONT, MWT_LEFTMULTIPLY,
        OUT_DEFAULT_PRECIS, PS_SOLID, TRANSPARENT, VARIABLE_PITCH, DT_END_ELLIPSIS,
        DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    },
    UI::WindowsAndMessaging::{
        GetWindowTextW,
        CreateWindowExW, DestroyWindow, SetWindowPos, SetWindowTextW, ShowWindow, SW_HIDE,
        SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOWNA, WS_CHILD, WS_VISIBLE,
    },
};

// Standard button styles are not exported by windows-sys 0.61; BS_PUSHBUTTON
// is the documented Win32 value (userenv.h / winuser.h).
const BS_PUSHBUTTON: u32 = 0;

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

struct Page {
    handle: u64,
    dir: Option<std::path::PathBuf>,
    label: Hwnd,
    button: Hwnd,
    font: Font,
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
    // Theme font (D11: the module owns its fonts). The PoC uses Segoe UI;
    // task 5b embeds the real theme TTFs.
    let font = unsafe {
        CreateFontW(
            16, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0,
            DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32, VARIABLE_PITCH as u32 | FF_DONTCARE as u32,
            wide("Segoe UI").as_ptr(),
        )
    };
    if font.is_null() {
        return 5;
    }
    unsafe {
        let label = CreateWindowExW(
            0, wide("STATIC").as_ptr(), wide(LABEL_TEXT).as_ptr(),
            WS_CHILD | WS_VISIBLE, 20, 40, 300, 30, hwnd as HWND, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(),
        );
        let button = CreateWindowExW(
            0, wide("BUTTON").as_ptr(), wide(BUTTON_TEXT).as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON, 20, 90, 200, 34,
            hwnd as HWND, BUTTON_ID as _, std::ptr::null_mut(), std::ptr::null(),
        );
        if label == std::ptr::null_mut() || button == std::ptr::null_mut() {
            if label != std::ptr::null_mut() { DestroyWindow(label); }
            if button != std::ptr::null_mut() { DestroyWindow(button); }
            DeleteObject(font);
            return 5;
        }
        match PAGES.lock() {
            Ok(mut pages) => pages.push(Page { handle: id, dir, label: Hwnd(label), button: Hwnd(button), font: Font(font), ticks: 0, width: 0, height: 0 }),
            Err(_) => {
                DestroyWindow(label);
                DestroyWindow(button);
                DeleteObject(font);
                return 4;
            }
        }
        *page_handle = id;
    }
    0
}
/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn show(handle: u64, page: u32, show: bool) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(mut pages) = PAGES.lock() else { return 2 };
    let Some(page_ref) = pages.get_mut(index) else { return 2 };
    if page == PAGE_ID {
        unsafe {
            for control in [page_ref.label.0, page_ref.button.0] {
                ShowWindow(control, if show { SW_SHOWNA } else { SW_HIDE });
            }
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
    0
}

/// # Safety
/// `handle` must have been returned by `create` and not yet destroyed.
pub unsafe extern "system" fn command(handle: u64, _command: u32) -> i32 {
    let Some(index) = find(handle) else { return 1 };
    let Ok(pages) = PAGES.lock() else { return 2 };
    let Some(dir) = pages.get(index).and_then(|page| page.dir.clone()) else { return 2 };
    let _ = std::fs::write(dir.join(MARKER_FILE), b"clicked\n");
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
        DeleteObject(page.font.0);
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
        block(dc, rect, FIELD);
        draw_text(dc, [rect[0] + 12, rect[1] + 10, 320, 24], LABEL_TEXT, page.font.0, TEXT, DT_SINGLELINE);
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
    if ctl_id != BUTTON_ID {
        return 1;
    }
    let Some(index) = find(handle) else { return 1 };
    let Ok(pages) = PAGES.lock() else { return 2 };
    let Some(page) = pages.get(index) else { return 2 };
    let dc = hdc as HDC;
    let [left, top, right, bottom] = item_rect;
    let bounds = [0, 0, right - left, bottom - top];
    let pressed = item_state & 1 != 0;
    let focused = item_state & 0x10 != 0;
    let mut title = [0u16; 64];
    let length = GetWindowTextW(hwnd_item as HWND, title.as_mut_ptr(), title.len() as i32);
    let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
    let title = if title.is_empty() { BUTTON_TEXT.to_string() } else { title };
        let fill = if pressed || focused { rgb(39, 15, 17) } else { SURFACE };
        beveled(dc, bounds, fill, if focused { ACCENT } else { OUTLINE }, CUT_BUTTON);
        draw_text(dc, [9, 0, bounds[2] - 18, bounds[3]], &title, page.font.0, TEXT, DT_SINGLELINE | DT_VCENTER);
    0
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_reserve_only_declared_blocks() {
        assert_eq!(PAGE_ID, 173);
        assert_eq!(TIMER_ID, 0x4900);
        assert_eq!(DEVICE_BIT, 3);
        assert!(BUTTON_ID >= 0x1000);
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
}
