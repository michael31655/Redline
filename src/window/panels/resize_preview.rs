use super::{appearance, child, HWND, SIDEBAR_WIDTH};
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::*,
    UI::{
        Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, SetFocus},
        WindowsAndMessaging::*,
    },
};

const PREVIEW_ID: i32 = 110;

thread_local! {
    static PREVIEW: RefCell<Option<Preview>> = const { RefCell::new(None) };
}

struct Frame {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    width: i32,
    height: i32,
}

impl Frame {
    fn capture(page: HWND) -> Option<Self> {
        unsafe {
            let mut bounds = RECT::default();
            GetClientRect(page, &mut bounds);
            let (width, height) = (bounds.right - SIDEBAR_WIDTH, bounds.bottom);
            if width <= 0 || height <= 0 {
                return None;
            }
            let screen = GetDC(page);
            if screen.is_null() {
                return None;
            }
            let dc = CreateCompatibleDC(screen);
            let bitmap = if dc.is_null() {
                null_mut()
            } else {
                CreateCompatibleBitmap(screen, width, height)
            };
            ReleaseDC(page, screen);
            if bitmap.is_null() {
                if !dc.is_null() {
                    DeleteDC(dc);
                }
                return None;
            }
            let original = SelectObject(dc, bitmap);
            if original.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            let frame = Self {
                dc,
                bitmap,
                original,
                width,
                height,
            };
            PatBlt(dc, 0, 0, width, height, BLACKNESS);
            SetViewportOrgEx(dc, -SIDEBAR_WIDTH, 0, null_mut());
            SendMessageW(
                page,
                WM_PRINT,
                dc as usize,
                (PRF_CLIENT | PRF_CHILDREN | PRF_ERASEBKGND) as isize,
            );
            super::super::CONTROLS.with(|controls| {
                if let Some(controls) = controls.borrow().as_ref() {
                    if let Some(bridge) = controls.commander() {
                        bridge.paint_resize_inputs(dc);
                    }
                }
            });
            SetViewportOrgEx(dc, 0, 0, null_mut());
            Some(frame)
        }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub(super) struct Preview {
    window: HWND,
    page: HWND,
    focus: HWND,
    frame: Frame,
}

pub(super) fn active() -> bool {
    PREVIEW.with(|preview| preview.borrow().is_some())
}

pub(super) fn arrange(viewport: HWND, page: HWND, x: i32, width: i32, height: i32) -> bool {
    let existing = PREVIEW.with(|preview| preview.borrow().as_ref().map(|preview| preview.window));
    let window = if let Some(window) = existing {
        window
    } else {
        let Some(frame) = Frame::capture(page) else {
            return false;
        };
        let Ok(window) = child(
            viewport,
            "RedlineResizePreview",
            "",
            PREVIEW_ID,
            WS_DISABLED,
            Some(preview_proc),
        ) else {
            return false;
        };
        let focus = unsafe { GetFocus() };
        let focus = if unsafe { IsChild(page, focus) } != 0 {
            focus
        } else {
            null_mut()
        };
        PREVIEW.with(|preview| {
            preview.replace(Some(Preview {
                window,
                page,
                focus,
                frame,
            }))
        });
        window
    };
    let positioned = unsafe {
        SetWindowPos(
            window,
            HWND_TOP,
            x,
            0,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOREDRAW | SWP_SHOWWINDOW,
        ) != 0
            && (existing.is_some()
                || SetWindowPos(
                    page,
                    null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOZORDER
                        | SWP_NOACTIVATE
                        | SWP_NOREDRAW
                        | SWP_HIDEWINDOW,
                ) != 0)
    };
    if !positioned {
        finish(page, true);
    }
    positioned
}

pub(super) fn finish(page: HWND, restore_focus: bool) {
    let Some(preview) = PREVIEW.with(|preview| preview.take()) else {
        return;
    };
    unsafe {
        if preview.page == page {
            SetWindowPos(
                page,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOZORDER
                    | SWP_NOACTIVATE
                    | SWP_NOREDRAW
                    | SWP_SHOWWINDOW,
            );
        }
        DestroyWindow(preview.window);
        if restore_focus
            && preview.page == page
            && !preview.focus.is_null()
            && GetActiveWindow() == GetAncestor(page, GA_ROOT)
            && IsWindowVisible(preview.focus) != 0
        {
            SetFocus(preview.focus);
        }
    }
}

unsafe extern "system" fn preview_proc(
    window: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    match message {
        WM_ERASEBKGND => 1,
        WM_PAINT | WM_PRINTCLIENT => appearance::paint_client(window, message, w, |dc| {
            PREVIEW.with(|preview| {
                if let Some(preview) = preview.borrow().as_ref() {
                    let mut bounds = RECT::default();
                    unsafe {
                        GetClientRect(window, &mut bounds);
                        let saved = SaveDC(dc);
                        SetStretchBltMode(dc, HALFTONE);
                        SetBrushOrgEx(dc, 0, 0, null_mut());
                        StretchBlt(
                            dc,
                            0,
                            0,
                            bounds.right,
                            bounds.bottom,
                            preview.frame.dc,
                            0,
                            0,
                            preview.frame.width,
                            preview.frame.height,
                            SRCCOPY,
                        );
                        if saved != 0 {
                            RestoreDC(dc, saved);
                        }
                    }
                }
            });
        }),
        WM_NCDESTROY => {
            PREVIEW.with(|preview| preview.take());
            unsafe { DefWindowProcW(window, message, w, l) }
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

#[cfg(test)]
pub(crate) fn check_cooling_resize() {
    use crate::window as app;
    use std::ptr::null;
    use windows_sys::Win32::{Foundation::POINT, System::LibraryLoader::GetModuleHandleW};

    unsafe extern "system" fn test_window(
        window: HWND,
        message: u32,
        w: WPARAM,
        l: LPARAM,
    ) -> LRESULT {
        if matches!(
            message,
            WM_SIZE
                | WM_ENTERSIZEMOVE
                | WM_EXITSIZEMOVE
                | WM_TIMER
                | WM_DRAWITEM
                | WM_CTLCOLORSTATIC
                | WM_CTLCOLORBTN
                | WM_CTLCOLOREDIT
                | WM_CTLCOLORLISTBOX
        ) {
            app::window_proc(window, message, w, l)
        } else {
            DefWindowProcW(window, message, w, l)
        }
    }

    unsafe {
        let class = windows_sys::core::w!("RedlineCoolingResizeTest");
        let instance = GetModuleHandleW(null());
        assert_ne!(
            RegisterClassW(&WNDCLASSW {
                lpszClassName: class,
                hInstance: instance,
                lpfnWndProc: Some(test_window),
                ..Default::default()
            }),
            0
        );
        let root = CreateWindowExW(
            WS_EX_COMPOSITED,
            class,
            null(),
            WS_POPUP | WS_CLIPCHILDREN,
            -16_000,
            -16_000,
            1200,
            780,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!root.is_null());
        let dashboard = super::create_dashboard(root).unwrap();
        let module = crate::hardware::Device::Cooling.module().unwrap();
        for _ in 0..12 {
            app::check_module_ui_lifecycle(&module, dashboard as usize, app::COOLING as u32).unwrap();
            for id in 0x1010..=0x1037 {
                assert!(GetDlgItem(dashboard, id).is_null(), "orphaned control {id}");
            }
        }
        let cooling = app::cooling::Controls::new(dashboard);
        let bridge = app::commander_bridge::Bridge::new(dashboard).unwrap();
        let plan = [4, 4, 4, 4, 4, 4, 25, 40, 35, 65, 45, 100, 35, 1000];
        bridge.import_plan(plan).unwrap();
        bridge.show_with_flag(2).unwrap();
        bridge.command(0x1010).unwrap();
        assert_eq!(bridge.plan().unwrap(), plan);
        let field = GetDlgItem(dashboard, 0x102f);
        assert!(!field.is_null());
        app::CONTROLS.with(|controls| {
            controls.replace(Some(app::Controls {
                lighting: app::LightingLayout::default(),
                colors: [null_mut(); 7],
                availability: [null_mut(); 7],
                startup: null_mut(),
                close_to_tray: null_mut(),
                settings_feedback: null_mut(),
                review: app::background::ProfileReview::new(dashboard),
                summary: null_mut(),
                feedback: null_mut(),
                counts: [120; 3].into(),
                opened_colors: None.into(),
                stage: Default::default(),
                displayed_page: Default::default(),
                last_scan: Default::default(),
                groups: Vec::new(),
                title: null_mut(),
                caption: null_mut(),
                cooling,
                commander: std::cell::OnceCell::from(Some(bridge)),
                ram: Default::default(),
                headset: app::headset::Controls::new(dashboard),
                leds: app::led_pages::Controls::new(dashboard),
                dashboard,
            }))
        });
        app::ACTIVE_PAGE.set(app::COOLING);
        super::show(root, app::COOLING, [225, 36, 49]).unwrap();
        super::scale::capture_children(dashboard);
        app::relayout(root);

        let bounds = || {
            let mut rect = RECT::default();
            GetWindowRect(field, &mut rect);
            MapWindowPoints(
                null_mut(),
                dashboard,
                (&mut rect as *mut RECT).cast::<POINT>(),
                2,
            );
            rect
        };
        let old = bounds();
        let mut snapshot: HBITMAP = null_mut();
        SendMessageW(root, WM_ENTERSIZEMOVE, 0, 0);
        for (width, height) in [(740, 558), (1460, 900), (896, 622)] {
            SetWindowPos(
                root,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            SendMessageW(root, WM_TIMER, app::RESIZE_TIMER, 0);
            PREVIEW.with(|preview| {
                let preview = preview.borrow();
                let frame = &preview.as_ref().unwrap().frame;
                if snapshot.is_null() {
                    snapshot = frame.bitmap;
                    let light_pixels = (old.top..old.bottom)
                        .flat_map(|y| {
                            (old.left - SIDEBAR_WIDTH..old.right - SIDEBAR_WIDTH)
                                .map(move |x| GetPixel(frame.dc, x, y))
                        })
                        .filter(|&rgb| rgb & 0x00ff_ffff > 0x00a0_a0a0 && rgb != u32::MAX)
                        .count();
                    assert!(
                        light_pixels > 0,
                        "the resize frame must include the numeric edit value"
                    );
                }
                assert_eq!(frame.bitmap, snapshot);
            });
            assert_eq!(GetWindowLongW(dashboard, GWL_STYLE) as u32 & WS_VISIBLE, 0);
            let current = bounds();
            assert_eq!((current.left, current.top), (old.left, old.top));
        }
        SendMessageW(root, WM_EXITSIZEMOVE, 0, 0);
        assert!(!active());
        assert_ne!(GetWindowLongW(dashboard, GWL_STYLE) as u32 & WS_VISIBLE, 0);
        assert_ne!(bounds().top, old.top);
        app::CONTROLS.with(|controls| controls.take());
        DestroyWindow(root);
        appearance::release_editor_resources();
    }
}
