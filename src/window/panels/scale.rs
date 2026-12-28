use super::super::HWND;
use std::{cell::RefCell, collections::{HashMap, HashSet}, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

struct Control {
    window: HWND,
    bounds: RECT,
    font: usize,
    current_font: usize,
    combo: bool,
}

struct Page {
    controls: Vec<Control>,
    // Controls appended by a lazy module still have design-time bounds.
    // Preserve the current transform until layout publishes the next one.
    laid_out: usize,
    percent: i32,
    origin: i32,
    overrides: Vec<(HWND, [i32; 4])>,
}

thread_local! {
    static PAGES: RefCell<HashMap<HWND, Page>> = RefCell::new(HashMap::new());
    static FONTS: RefCell<HashMap<(usize, i32), HFONT>> = RefCell::new(HashMap::new());
}

pub fn capture(window: HWND, children: impl IntoIterator<Item = HWND>) {
    capture_controls(window, children, false);
}

fn capture_controls(window: HWND, children: impl IntoIterator<Item = HWND>, append: bool) {
    let controls: Vec<_> = children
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
            let font = SendMessageW(child, WM_GETFONT, 0, 0) as usize;
            Control {
                window: child,
                bounds,
                combo,
                font,
                current_font: font,
            }
        })
        .collect();
    PAGES.with(|pages| {
        let mut pages = pages.borrow_mut();
        if append {
            if let Some(page) = pages.get_mut(&window) {
                page.controls.extend(controls);
                return;
            }
        }
        pages.insert(window, Page {
            laid_out: controls.len(),
            controls,
            percent: 100,
            origin: 0,
            overrides: Vec::new(),
        });
    });
}

fn children(window: HWND) -> impl Iterator<Item = HWND> {
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    std::iter::from_fn(move || {
        if child.is_null() {
            return None;
        }
        let current = child;
        child = unsafe { GetWindow(child, GW_HWNDNEXT) };
        Some(current)
    })
}

pub fn capture_children(window: HWND) {
    capture(window, children(window));
}

pub fn capture_new_children(window: HWND) {
    let existing: HashSet<_> = PAGES.with_borrow(|pages| {
        pages.get(&window).into_iter()
            .flat_map(|page| page.controls.iter().map(|entry| entry.window))
            .collect()
    });
    let new_controls: Vec<_> = children(window).filter(|child| !existing.contains(child)).collect();
    if !new_controls.is_empty() {
        capture_controls(window, new_controls, true);
    }
}

pub fn forget(window: HWND) {
    PAGES.with(|pages| pages.borrow_mut().remove(&window));
}

pub fn release_fonts() {
    FONTS.with(|fonts| {
        for font in fonts.take().into_values() {
            unsafe { DeleteObject(font) };
        }
    });
}

fn scale(value: i32, percent: i32) -> i32 {
    (value * percent + 50 * value.signum()) / 100
}

pub(crate) fn font_at(original: usize, percent: i32) -> usize {
    if original == 0 || percent == 100 {
        return original;
    }
    let mut spec = LOGFONTW::default();
    unsafe {
        if GetObjectW(
            original as HFONT,
            std::mem::size_of::<LOGFONTW>() as i32,
            (&mut spec as *mut LOGFONTW).cast(),
        ) == 0
        {
            return original;
        }
        let height = scale(spec.lfHeight, percent).min(-10);
        if height == spec.lfHeight {
            return original;
        }
        spec.lfHeight = height;
        let font = FONTS.with(|fonts| {
            *fonts
                .borrow_mut()
                .entry((original, height))
                .or_insert_with(|| CreateFontIndirectW(&spec))
        });
        if font.is_null() {
            original
        } else {
            font as usize
        }
    }
}

// Commit sibling moves together so Windows never paints an intermediate layout.
pub fn place_children(moves: &[(HWND, [i32; 4])]) {
    let valid = || moves.iter().filter(|(child, _)| !child.is_null());
    if moves.is_empty() {
        return;
    }
    let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW;
    unsafe {
        let mut batch = BeginDeferWindowPos(moves.len() as i32);
        for &(child, [x, y, w, h]) in valid() {
            if batch.is_null() {
                break;
            }
            batch = DeferWindowPos(batch, child, null_mut(), x, y, w, h, flags);
        }
        if batch.is_null() || EndDeferWindowPos(batch) == 0 {
            for &(child, [x, y, w, h]) in valid() {
                SetWindowPos(child, null_mut(), x, y, w, h, flags);
            }
        }
    }
}

pub fn invalidate_children(window: HWND) {
    unsafe {
        RedrawWindow(
            window,
            std::ptr::null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
        )
    };
}

pub fn layout(window: HWND, percent: i32, origin: i32, overrides: &[(HWND, [i32; 4])]) {
    let percent = percent.max(1);
    let Some((moves, updates)) = PAGES.with(|pages| {
        let mut pages = pages.borrow_mut();
        let page = pages.get_mut(&window)?;
        let rescale = page.percent != percent || (percent != 100 && page.origin != origin);
        let remap = page.overrides != overrides;
        let first = if rescale || remap { 0 } else { page.laid_out };
        if first == page.controls.len() && !rescale && !remap {
            return None;
        }
        let mut moves = Vec::with_capacity(page.controls.len() - first);
        let mut updates = Vec::new();
        let mut fonts = HashMap::new();
        let lookup = |list: &[(HWND, [i32; 4])], window| {
            list.iter().find(|(child, _)| *child == window).map(|entry| entry.1)
        };
        for (index, control) in page.controls.iter_mut().enumerate().skip(first) {
            let position = lookup(overrides, control.window);
            let new_control = index >= page.laid_out;
            if !rescale && !new_control && position == lookup(&page.overrides, control.window) {
                continue;
            }
            let b = position.map_or(control.bounds, super::appearance::rect);
            let [x, y, right, bottom] = [
                origin + scale(b.left - origin, percent),
                scale(b.top, percent),
                origin + scale(b.right - origin, percent),
                scale(b.bottom, percent),
            ];
            if new_control || page.percent != percent {
                // Query each original GDI font only once per scale change.
                // This cache lives for a single pass, so reloaded controls
                // cannot inherit a stale handle or DPI.
                let font = *fonts.entry(control.font).or_insert_with(|| font_at(control.font, percent));
                let font_changed = control.current_font != font;
                if font_changed || control.combo {
                    updates.push((control.window, font_changed.then_some(font), control.combo));
                }
                control.current_font = font;
            }
            // Equal-sized controls must stay equal even when their left
            // edges land on opposite sides of a fractional pixel.
            let (width, height) = if b.right - b.left == super::appearance::COLOR_WIDTH
                && b.bottom - b.top == super::appearance::COLOR_HEIGHT
            {
                (scale(b.right - b.left, percent), scale(b.bottom - b.top, percent))
            } else {
                (right - x, bottom - y)
            };
            moves.push((control.window, [x, y, width, height]));
        }
        page.percent = percent;
        page.origin = origin;
        page.laid_out = page.controls.len();
        if remap {
            page.overrides.clear();
            page.overrides.extend_from_slice(overrides);
        }
        Some((moves, updates))
    }) else {
        return;
    };
    // These messages can repaint native fields. Publish the scale and release
    // the layout borrow before a paint handler asks for it.
    for (control, font, combo) in updates {
        unsafe {
            if let Some(font) = font {
                SendMessageW(control, WM_SETFONT, font, 0);
            }
            if combo {
                SendMessageW(
                    control,
                    CB_SETITEMHEIGHT,
                    usize::MAX,
                    scale(24, percent) as isize,
                );
                SendMessageW(control, CB_SETITEMHEIGHT, 0, scale(31, percent) as isize);
            }
        }
    }
    place_children(&moves);
}

pub fn bounds(window: HWND, coords: [i32; 4]) -> [i32; 4] {
    let percent = percent(window);
    let [x, y, width, height] = coords;
    let left = scale(x, percent);
    let top = scale(y, percent);
    [
        left,
        top,
        scale(x + width, percent) - left,
        scale(y + height, percent) - top,
    ]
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

pub(crate) fn percent(window: HWND) -> i32 {
    PAGES.with(|pages| pages.borrow().get(&window).map_or(100, |page| page.percent))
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

// Paint text using a font at the final pixel size. GDI's fractional world
// transform can bunch glyphs together when applied directly to DrawText.
pub fn paint_text(dc: HDC, bounds: [i32; 4], font: usize, draw: impl FnOnce([i32; 4], usize)) {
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
        draw(
            [
                map_x(x),
                map_y(y),
                map_x(x + width) - map_x(x),
                map_y(y + height) - map_y(y),
            ],
            font_at(font, (transform.eM22 * 100.0).round() as i32),
        );
        RestoreDC(dc, state);
    }
}

#[cfg(test)]
#[test]
fn native_font_messages_observe_the_published_page_scale() {
    use std::cell::Cell;
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

    unsafe extern "system" fn observe(
        control: HWND,
        message: u32,
        w: usize,
        l: isize,
        _: usize,
        data: usize,
    ) -> isize {
        if message == WM_SETFONT {
            let seen = unsafe { &*(data as *const Cell<i32>) };
            seen.set(percent(unsafe { GetParent(control) }));
        }
        unsafe { DefSubclassProc(control, message, w, l) }
    }

    unsafe {
        let class = windows_sys::core::w!("STATIC");
        let page = CreateWindowExW(
            0,
            class,
            std::ptr::null(),
            WS_POPUP,
            0,
            0,
            240,
            180,
            null_mut(),
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        let control = CreateWindowExW(
            0,
            class,
            std::ptr::null(),
            WS_CHILD,
            20,
            10,
            50,
            40,
            page,
            null_mut(),
            null_mut(),
            std::ptr::null(),
        );
        assert!(!page.is_null() && !control.is_null());
        let font = CreateFontIndirectW(&LOGFONTW {
            lfHeight: -20,
            ..Default::default()
        });
        SendMessageW(control, WM_SETFONT, font as usize, 0);
        let seen = Cell::new(0);
        assert_ne!(
            SetWindowSubclass(
                control,
                Some(observe),
                1,
                &seen as *const Cell<i32> as usize
            ),
            0
        );
        capture_children(page);

        let override_bounds = [33, 25, 73, 40];
        layout(page, 72, 0, &[(control, override_bounds)]);
        assert_eq!(seen.get(), 72);
        let mut on_screen = RECT::default();
        GetWindowRect(control, &mut on_screen);
        MapWindowPoints(null_mut(), page, (&mut on_screen as *mut RECT).cast(), 2);
        assert_eq!(
            [
                on_screen.left,
                on_screen.top,
                on_screen.right - on_screen.left,
                on_screen.bottom - on_screen.top
            ],
            bounds(page, override_bounds)
        );

        // A module added after scaling must not undo a manual placement,
        // invalidate the scale for input, or rescale earlier controls twice.
        let position = |child| {
            let mut b = RECT::default();
            GetWindowRect(child, &mut b);
            MapWindowPoints(null_mut(), page, (&mut b as *mut RECT).cast(), 2);
            [b.left, b.top, b.right - b.left, b.bottom - b.top]
        };
        SetWindowPos(control, null_mut(), 9, 11, 30, 28, SWP_NOZORDER | SWP_NOACTIVATE);
        let extra = CreateWindowExW(
            0, class, std::ptr::null(), WS_CHILD, 12, 19, 40, 54, page,
            null_mut(), null_mut(), std::ptr::null(),
        );
        assert!(!extra.is_null());
        capture_new_children(page);
        assert_eq!(percent(page), 72);
        assert_eq!(logical_point(page, POINT { x: 72, y: 72 }).x, 100);
        layout(page, 72, 0, &[(control, override_bounds)]);
        assert_eq!(position(extra), bounds(page, [12, 19, 40, 54]));
        assert_eq!(position(control), [9, 11, 30, 28]);

        // Mouse callouts can move at the same scale when the drawer opens.
        let shifted = [54, 17, 68, 32];
        layout(page, 72, 0, &[(control, shifted)]);
        assert_eq!(position(control), bounds(page, shifted));
        layout(page, 72, 0, &[]);
        assert_eq!(position(control), bounds(page, [20, 10, 50, 40]));
        layout(page, 72, 10, &[]);
        assert_eq!(position(control)[0], 10 + scale(20 - 10, 72));
        layout(page, 100, 10, &[]);
        assert_eq!(position(control), [20, 10, 50, 40]);
        assert_eq!(position(extra), [12, 19, 40, 54]);

        forget(page);
        assert_eq!(percent(page), 100);
        DestroyWindow(page);
        release_fonts();
        DeleteObject(font);
    }
}
