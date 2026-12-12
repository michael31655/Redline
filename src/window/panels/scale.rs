use super::super::HWND;
use std::{cell::RefCell, collections::HashMap, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

struct Control {
    window: HWND,
    bounds: RECT,
    font: usize,
    combo: bool,
}

struct Page {
    controls: Vec<Control>,
    percent: i32,
    fonts: HashMap<usize, HFONT>,
}

thread_local! {
    static PAGES: RefCell<HashMap<HWND, Page>> = RefCell::new(HashMap::new());
}

pub fn capture(window: HWND, children: impl IntoIterator<Item = HWND>) {
    let controls = children
        .into_iter()
        .map(|child| unsafe {
            let mut class = [0; 16];
            let length =
                GetClassNameW(child, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
            let combo = String::from_utf16_lossy(&class[..length]).eq_ignore_ascii_case("ComboBox");
            let mut bounds = RECT::default();
            if combo {
                SendMessageW(
                    child,
                    CB_GETDROPPEDCONTROLRECT,
                    0,
                    (&mut bounds as *mut RECT) as isize,
                );
            } else {
                GetWindowRect(child, &mut bounds);
            }
            MapWindowPoints(null_mut(), window, (&mut bounds as *mut RECT).cast(), 2);
            Control {
                window: child,
                bounds,
                combo,
                font: SendMessageW(child, WM_GETFONT, 0, 0) as usize,
            }
        })
        .collect();
    PAGES.with(|pages| {
        pages.borrow_mut().insert(
            window,
            Page {
                controls,
                percent: 100,
                fonts: HashMap::new(),
            },
        )
    });
}

pub fn capture_children(window: HWND) {
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    capture(
        window,
        std::iter::from_fn(|| {
            if child.is_null() {
                return None;
            }
            let current = child;
            child = unsafe { GetWindow(child, GW_HWNDNEXT) };
            Some(current)
        }),
    );
}

pub fn forget(window: HWND) {
    let removed = PAGES.with(|pages| pages.borrow_mut().remove(&window));
    if let Some(page) = removed {
        release_fonts(page.fonts);
    }
}

fn release_fonts(fonts: HashMap<usize, HFONT>) {
    for font in fonts.into_values() {
        unsafe { DeleteObject(font) };
    }
}

fn scale(value: i32, percent: i32) -> i32 {
    (value * percent + 50 * value.signum()) / 100
}

fn font_at(original: usize, percent: i32) -> Option<HFONT> {
    let mut spec = LOGFONTW::default();
    unsafe {
        if GetObjectW(
            original as HFONT,
            std::mem::size_of::<LOGFONTW>() as i32,
            (&mut spec as *mut LOGFONTW).cast(),
        ) == 0
        {
            return None;
        }
        spec.lfHeight = scale(spec.lfHeight, percent).min(-10);
        let font = CreateFontIndirectW(&spec);
        (!font.is_null()).then_some(font)
    }
}

pub fn layout(window: HWND, percent: i32, origin: i32) {
    PAGES.with(|pages| {
        let mut pages = pages.borrow_mut();
        let Some(page) = pages.get_mut(&window) else {
            return;
        };
        if page.percent == percent {
            return;
        }
        page.percent = percent;
        let previous = std::mem::take(&mut page.fonts);
        for control in &page.controls {
            let b = control.bounds;
            let [x, y, right, bottom] = [
                origin + scale(b.left - origin, percent),
                scale(b.top, percent),
                origin + scale(b.right - origin, percent),
                scale(b.bottom, percent),
            ];
            let font = if percent == 100 || control.font == 0 {
                control.font
            } else if let Some(font) = page.fonts.get(&control.font) {
                *font as usize
            } else if let Some(font) = font_at(control.font, percent) {
                page.fonts.insert(control.font, font);
                font as usize
            } else {
                control.font
            };
            unsafe {
                SendMessageW(control.window, WM_SETFONT, font, 0);
                if control.combo {
                    SendMessageW(
                        control.window,
                        CB_SETITEMHEIGHT,
                        usize::MAX,
                        scale(24, percent) as isize,
                    );
                    SendMessageW(
                        control.window,
                        CB_SETITEMHEIGHT,
                        0,
                        scale(31, percent) as isize,
                    );
                }
                SetWindowPos(
                    control.window,
                    null_mut(),
                    x,
                    y,
                    right - x,
                    bottom - y,
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW,
                );
            }
        }
        release_fonts(previous);
    });
    unsafe {
        RedrawWindow(
            window,
            std::ptr::null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
        )
    };
}

pub fn bounds(window: HWND, coords: [i32; 4]) -> [i32; 4] {
    let percent = percent(window);
    coords.map(|coordinate| scale(coordinate, percent))
}

pub fn rect(window: HWND, origin: i32, rect: RECT) -> RECT {
    let percent = percent(window);
    RECT {
        left: origin + scale(rect.left - origin, percent),
        right: origin + scale(rect.right - origin, percent),
        top: scale(rect.top, percent),
        bottom: scale(rect.bottom, percent),
    }
}

pub fn logical_point(window: HWND, point: POINT) -> POINT {
    let percent = percent(window);
    POINT {
        x: point.x * 100 / percent,
        y: point.y * 100 / percent,
    }
}

fn percent(window: HWND) -> i32 {
    PAGES.with(|pages| {
        pages
            .try_borrow()
            .ok()
            .and_then(|pages| pages.get(&window).map(|page| page.percent))
            .unwrap_or(100)
    })
}

pub fn paint(window: HWND, dc: HDC, origin: i32, draw: impl FnOnce()) {
    let ratio = percent(window) as f32 / 100.0;
    unsafe {
        let state = SaveDC(dc);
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
        draw();
        if state != 0 {
            RestoreDC(dc, state);
        }
    }
}
