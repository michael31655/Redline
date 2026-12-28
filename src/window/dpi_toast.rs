use super::{appearance, Result};
use crate::devices;
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{
            GetDpiForSystem, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_SYSTEM_AWARE,
        },
        WindowsAndMessaging::*,
    },
};

const CLASS: *const u16 = windows_sys::core::w!("RedlineDpiToast");
const TOAST_RED: u32 = appearance::rgb(255, 0, 0);
const TOAST_BLACK: u32 = appearance::rgb(0, 0, 0);
const TIMER: usize = 1;
const TIMEOUT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(350);
const RETRY: Duration = Duration::from_secs(2);
pub const DPI_READBACK: u32 = WM_APP + 18;
const STYLE: u32 = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT;

#[derive(Clone, Copy)]
struct Toast {
    window: HWND,
    axes: [u16; 2],
    scale: i32,
    expires: Instant,
}

struct Monitor {
    stop: mpsc::Sender<()>,
    task: JoinHandle<()>,
    version: Arc<AtomicUsize>,
}

thread_local! {
    static ACTIVE: Cell<Option<Toast>> = const { Cell::new(None) };
    static WATCH: RefCell<Option<Monitor>> = const { RefCell::new(None) };
    static DPI: Cell<Option<[u16; 2]>> = const { Cell::new(None) };
}

static NEXT_VERSION: AtomicUsize = AtomicUsize::new(1);

fn next_version() -> usize {
    NEXT_VERSION.fetch_add(1, Ordering::Relaxed)
}

static MANUAL_CHANGE: AtomicUsize = AtomicUsize::new(0);

pub(super) fn manual_change() -> usize {
    MANUAL_CHANGE.load(Ordering::Acquire)
}

pub(super) fn begin_manual_change() {
    MANUAL_CHANGE.fetch_add(1, Ordering::AcqRel);
}

pub fn apply(axes: [u16; 2]) -> Result<()> {
    begin_manual_change();
    devices::apply_dpi(axes)?;
    record_applied(axes);
    Ok(())
}

pub(super) fn record_applied(axes: [u16; 2]) {
    DPI.set(Some(axes));
    resample();
}

pub(super) fn resample() {
    WATCH.with(|slot| {
        if let Some(watch) = slot.borrow().as_ref() {
            watch.version.store(next_version(), Ordering::Release);
        }
    });
}

pub fn start_monitor(root: HWND) {
    if !crate::hardware::Device::Mouse.enabled() {
        return;
    }
    if WATCH.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|watch| !watch.task.is_finished())
    }) {
        return;
    }
    stop_monitor();
    if !devices::has_onboard_dpi_backup() {
        return;
    }
    let (stop, cancelled) = mpsc::channel();
    let version = Arc::new(AtomicUsize::new(next_version()));
    let generation = Arc::clone(&version);
    let owner = root as usize;
    let task = thread::Builder::new()
        .name("redline-dpi-readback".into())
        .spawn(move || {
            let Ok(Some(mouse)) = devices::onboard_dpi_device() else {
                return;
            };
            let mut sampled = None;
            let mut failures = 0;
            loop {
                let observed_version = generation.load(Ordering::Acquire);
                let interval = match devices::try_read_dpi(&mouse) {
                    Ok(Some(axes)) => {
                        failures = 0;
                        let value = (observed_version, axes);
                        if sampled != Some(value)
                            && generation.load(Ordering::Acquire) == observed_version
                        {
                            sampled = Some(value);
                            let packed = (u32::from(axes[1]) << 16) | u32::from(axes[0]);
                            if unsafe {
                                PostMessageW(
                                    owner as HWND,
                                    DPI_READBACK,
                                    observed_version,
                                    packed as LPARAM,
                                )
                            } == 0
                            {
                                return;
                            }
                        }
                        POLL
                    }
                    Ok(None) => POLL,
                    Err(_) => {
                        failures += 1;
                        if failures >= 3 {
                            return;
                        }
                        RETRY
                    }
                };
                if !matches!(
                    cancelled.recv_timeout(interval),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        });
    if let Ok(task) = task {
        WATCH.with(|slot| {
            slot.replace(Some(Monitor {
                stop,
                task,
                version,
            }))
        });
    }
}

pub fn stop_monitor() {
    if let Some(watch) = WATCH.with(|slot| slot.take()) {
        let _ = watch.stop.send(());
    }
    DPI.set(None);
}

pub fn readback(version: usize, packed: u32) {
    if super::panels::naga::dpi_saving() { return; }
    if !WATCH.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|watch| watch.version.load(Ordering::Acquire) == version)
    }) {
        return;
    }
    let axes = [packed as u16, (packed >> 16) as u16];
    if observe(axes) { show(axes); }
}

pub(super) fn current() -> Option<[u16; 2]> {
    DPI.get()
}

// Seed the editor on the first reading, but only pop up on a change.
// A verified software write already seeded DPI, so its echo is silent.
pub(super) fn observe(axes: [u16; 2]) -> bool {
    let previous = DPI.replace(Some(axes));
    if previous == Some(axes) { return false; }
    super::panels::naga::observe_hardware_dpi(axes);
    previous.is_some()
}

fn scaled(value: i32, scale: i32) -> i32 {
    (value * scale + 48) / 96
}

fn placement(work: RECT, scale: i32) -> (i32, i32, i32, i32) {
    let width = scaled(206, scale);
    let height = scaled(78, scale);
    let margin = scaled(18, scale);
    (
        (work.right - width - margin).max(work.left),
        (work.bottom - height - margin).max(work.top),
        width,
        height,
    )
}

pub fn show(axes: [u16; 2]) {
    unsafe {
        // The work area is in physical pixels. Match the primary display's
        // DPI context for positioning and drawing this standalone popup.
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        if previous.is_null() {
            return;
        }
        let mut work = RECT::default();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0) != 0 {
            present(axes, work, (GetDpiForSystem() as i32).max(96));
        }
        SetThreadDpiAwarenessContext(previous);
    }
}

fn present(axes: [u16; 2], work: RECT, scale: i32) {
    let (x, y, width, height) = placement(work, scale);
    let window = match ACTIVE.get() {
        Some(toast) => toast.window,
        None => unsafe {
            let instance = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: CLASS,
                ..Default::default()
            });
            let window = CreateWindowExW(
                STYLE,
                CLASS,
                windows_sys::core::w!("Mouse DPI"),
                WS_POPUP,
                x,
                y,
                width,
                height,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                return;
            }
            if SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) == 0 {
                DestroyWindow(window);
                return;
            }
            window
        },
    };
    ACTIVE.set(Some(Toast {
        window,
        axes,
        scale,
        expires: Instant::now() + TIMEOUT,
    }));
    unsafe {
        let edge = outline(width, height, scale);
        if !edge.is_null() && SetWindowRgn(window, edge, 0) == 0 {
            DeleteObject(edge);
        }
        SetWindowPos(
            window,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        InvalidateRect(window, null(), 0);
        if SetTimer(window, TIMER, TIMEOUT.as_millis() as u32, None) == 0 {
            dismiss();
        }
    }
}

fn outline(width: i32, height: i32, scale: i32) -> HRGN {
    let points = appearance::bevel_points([0, 0, width + 1, height + 1], scaled(12, scale));
    unsafe { CreatePolygonRgn(points.as_ptr(), points.len() as i32, WINDING) }
}

pub fn dismiss() {
    if let Some(toast) = ACTIVE.get() {
        unsafe {
            DestroyWindow(toast.window);
        }
    }
}

fn paint(window: HWND, dc: HDC, toast: Toast) {
    let mut bounds = RECT::default();
    unsafe {
        GetClientRect(window, &mut bounds);
    }
    let px = |value| scaled(value, toast.scale);
    let edge = outline(bounds.right, bounds.bottom, toast.scale);
    if !edge.is_null() {
        unsafe {
            let fill = CreateSolidBrush(TOAST_BLACK);
            let frame = CreateSolidBrush(TOAST_RED);
            FillRgn(dc, edge, fill);
            FrameRgn(dc, edge, frame, px(2), px(2));
            DeleteObject(frame);
            DeleteObject(fill);
            DeleteObject(edge);
        }
    }
    let flags = DT_SINGLELINE | DT_VCENTER;
    let [x, y] = toast.axes;
    let value = if x == y {
        x.to_string()
    } else {
        format!("{x} × {y}")
    };
    let font_scale = (toast.scale * 100 + 48) / 96;
    appearance::draw_text(
        dc,
        [px(18), px(10), px(170), px(20)],
        "MOUSE DPI",
        appearance::TEXT,
        super::panels::scale::font_at(appearance::toast_label_font(), font_scale),
        flags,
    );
    let value_scale = if x == y {
        font_scale
    } else {
        font_scale * 2 / 3
    };
    appearance::draw_text(
        dc,
        [px(18), px(29), px(170), px(41)],
        &value,
        TOAST_RED,
        super::panels::scale::font_at(appearance::title_font(), value_scale),
        flags,
    );
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_PAINT | WM_PRINTCLIENT => appearance::paint_client(window, message, w, |dc| {
            if let Some(toast) = ACTIVE.get() {
                paint(window, dc, toast);
            }
        }),
        WM_TIMER if w == TIMER => {
            if let Some(toast) = ACTIVE.get() {
                let remaining = toast.expires.saturating_duration_since(Instant::now());
                if remaining.is_zero()
                    || unsafe { SetTimer(window, TIMER, remaining.as_millis() as u32 + 1, None) }
                        == 0
                {
                    dismiss();
                }
            }
            0
        }
        WM_NCDESTROY => {
            if ACTIVE.get().is_some_and(|toast| toast.window == window) {
                ACTIVE.set(None);
                if super::CONTROLS
                    .with(|controls| controls.try_borrow().is_ok_and(|result| result.is_none()))
                {
                    appearance::release_editor_resources();
                }
            }
            unsafe { DefWindowProcW(window, message, w, l) }
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_position_respects_work_area_and_display_scale() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        assert_eq!(placement(work, 96), (1696, 944, 206, 78));
        assert_eq!(placement(work, 144), (1584, 896, 309, 117));
    }

    #[test]
    fn popup_reuses_window_updates_dpi_and_closes_on_timer() {
        let work = RECT {
            left: -24_000,
            top: -24_000,
            right: -23_000,
            bottom: -23_000,
        };
        let foreground = unsafe { GetForegroundWindow() };
        present([1600; 2], work, 96);
        let first = ACTIVE.get().expect("DPI popup should create a window");
        let window = first.window;
        unsafe {
            assert_eq!(GetForegroundWindow(), foreground);
            assert_eq!(GetWindowLongW(window, GWL_EXSTYLE) as u32 & STYLE, STYLE);
            let edge = CreateRectRgn(0, 0, 0, 0);
            assert_ne!(GetWindowRgn(window, edge), ERROR);
            assert_eq!(PtInRegion(edge, 0, 0), 0);
            assert_eq!(PtInRegion(edge, 205, 77), 0);
            assert_ne!(PtInRegion(edge, 205, 0), 0);
            assert_ne!(PtInRegion(edge, 0, 77), 0);
            DeleteObject(edge);

            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, 206, 78);
            let old = SelectObject(dc, bitmap);
            SendMessageW(window, WM_PRINTCLIENT, dc as WPARAM, PRF_CLIENT as LPARAM);
            assert_eq!(GetPixel(dc, 24, 0), TOAST_RED);
            assert_eq!(GetPixel(dc, 194, 24), TOAST_BLACK);
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }

        thread::sleep(Duration::from_millis(30));
        present([2400; 2], work, 96);
        let updated = ACTIVE.get().unwrap();
        assert_eq!(updated.window, window);
        assert_eq!(updated.axes, [2400; 2]);
        assert!(updated.expires > first.expires);
        unsafe { SendMessageW(window, WM_TIMER, TIMER, 0) };
        assert!(ACTIVE.get().is_some());

        let deadline = updated.expires + Duration::from_secs(1);
        let mut message = MSG::default();
        while ACTIVE.get().is_some() && Instant::now() < deadline {
            while unsafe { PeekMessageW(&mut message, window, 0, 0, PM_REMOVE) } != 0 {
                unsafe { DispatchMessageW(&message) };
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(ACTIVE.get().is_none());
        assert_eq!(unsafe { IsWindow(window) }, 0);
    }
}
