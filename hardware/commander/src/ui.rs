// Proof-of-concept page for the module UI lifecycle (CONTRACT §8, ops 14-20).
// Deliberately plain: standard controls only, no owner-draw or theme hooks.
// Its job is to pin the ui_* ABI end-to-end (host harness:
// `Redline.exe check-module-ui`) before the full Cooling page ports over.
// Handles are opaque u64 ids, never HWNDs; the parent HWND rides along as a
// numeric value in op 15 so nothing pointer-shaped crosses the boundary twice.
use std::sync::Mutex;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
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

struct Page {
    handle: u64,
    dir: Option<std::path::PathBuf>,
    label: Hwnd,
    button: Hwnd,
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
            return 5;
        }
        match PAGES.lock() {
            Ok(mut pages) => pages.push(Page { handle: id, dir, label: Hwnd(label), button: Hwnd(button), ticks: 0, width: 0, height: 0 }),
            Err(_) => {
                DestroyWindow(label);
                DestroyWindow(button);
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
    }
    pages.remove(index);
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
