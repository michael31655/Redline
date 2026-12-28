use super::{appearance, control, set_text, text, wide, HWND};
use crate::{format_color, parse_color, Color};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    sync::{Condvar, Mutex},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::{EnableWindow, ReleaseCapture, SetCapture, VK_ESCAPE, VK_RETURN},
        WindowsAndMessaging::*,
    },
};

const HEX: i32 = 20;
const RED: i32 = 21;
pub const INPUT_VALUES: std::ops::Range<usize> = HEX as usize..(RED + 3) as usize;
const WHEEL: [i32; 4] = [24, 22, 216, 216];
const LEVEL: [i32; 4] = [24, 269, 216, 18];
const RADIUS: f32 = 105.0;
const CENTER: f32 = 108.0;

thread_local! {
    static PICKER: Cell<HWND> = const { Cell::new(null_mut()) };
    static ORIGINAL: Cell<Color> = const { Cell::new([0; 3]) };
    static ACCEPTED: Cell<Option<Color>> = const { Cell::new(None) };
    static COLOR: Cell<Hsv> = const { Cell::new(Hsv { hue: 0.0, saturation: 1.0, value: 0.9 }) };
    static SYNCING: Cell<bool> = const { Cell::new(false) };
    static DRAG: Cell<Option<Drag>> = const { Cell::new(None) };
    static WHEEL_PIXELS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static CALLBACK: RefCell<Option<Callbacks>> = const { RefCell::new(None) };
    static LAST_PREVIEW: Cell<Option<Color>> = const { Cell::new(None) };
}

pub struct Callbacks {
    pub preview: Box<dyn Fn(Color)>,
    pub finish: Box<dyn FnOnce(Option<Color>)>,
}

type Job = Box<dyn FnOnce() + Send>;
static QUEUE: Mutex<(bool, Option<Job>)> = Mutex::new((false, None));
static IDLE: Condvar = Condvar::new();

pub fn preview(job: impl FnOnce() + Send + 'static) {
    let mut state = QUEUE.lock().unwrap();
    state.1 = Some(Box::new(job));
    if state.0 {
        return;
    }
    state.0 = true;
    let worker = std::thread::Builder::new()
        .name("redline-color-preview".into())
        .spawn(|| loop {
            let mut state = QUEUE.lock().unwrap();
            let Some(job) = state.1.take() else {
                state.0 = false;
                IDLE.notify_all();
                break;
            };
            drop(state);
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).is_err() {
                crate::settings::log("lighting-preview", "A preview task stopped before it could finish.");
            }
            std::thread::sleep(Duration::from_millis(35));
        });
    if worker.is_err() {
        state.0 = false;
        state.1 = None;
        IDLE.notify_all();
        drop(state);
        crate::settings::log("lighting-preview", "Windows could not start the preview worker.");
    }
}

pub fn settle() {
    drop(
        IDLE.wait_while(QUEUE.lock().unwrap(), |state| state.0)
            .unwrap(),
    );
}

#[derive(Clone, Copy)]
enum Drag {
    Wheel,
    Brightness,
}

#[derive(Clone, Copy)]
struct Hsv {
    hue: f32,
    saturation: f32,
    value: f32,
}

impl Hsv {
    fn rgb(self) -> Color {
        let sector = (self.hue * 6.0) % 6.0;
        let chroma = self.value * self.saturation;
        let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
        let base = self.value - chroma;
        let channels = match sector as u8 {
            0 => [chroma, x, 0.0],
            1 => [x, chroma, 0.0],
            2 => [0.0, chroma, x],
            3 => [0.0, x, chroma],
            4 => [x, 0.0, chroma],
            _ => [chroma, 0.0, x],
        };
        channels.map(|value| ((value + base) * 255.0).round() as u8)
    }

    fn from_rgb(rgb: Color) -> Self {
        let [r, g, b] = rgb.map(|value| f32::from(value) / 255.0);
        let max = r.max(g).max(b);
        let spread = max - r.min(g).min(b);
        let hue = if spread == 0.0 {
            0.0
        } else if max == r {
            (g - b) / spread
        } else if max == g {
            2.0 + (b - r) / spread
        } else {
            4.0 + (r - g) / spread
        };
        Self {
            hue: (hue / 6.0).rem_euclid(1.0),
            saturation: if max == 0.0 { 0.0 } else { spread / max },
            value: max,
        }
    }
}

pub fn dialog_window() -> HWND {
    PICKER.get()
}

pub fn handle_key(picker: HWND, message: &MSG) -> bool {
    if picker.is_null() || message.message != WM_KEYDOWN {
        return false;
    }
    let command = match message.wParam as u16 {
        VK_ESCAPE => IDCANCEL,
        VK_RETURN if (HEX..RED + 3).contains(&unsafe { GetDlgCtrlID(message.hwnd) }) => IDOK,
        _ => return false,
    };
    unsafe { SendMessageW(picker, WM_COMMAND, command as usize, 0) };
    true
}

pub fn open(owner: HWND, target: HWND, name: &str, callbacks: Callbacks) {
    let initial = parse_color(&text(target)).unwrap_or([225, 36, 49]);
    let Callbacks { preview, finish } = callbacks;
    open_color(owner, initial, name, Callbacks {
        preview,
        finish: Box::new(move |choice| {
            if choice.is_some() {
                set_text(target, &format_color(choice));
            }
            finish(choice);
        }),
    });
}

// Multi-LED editors own independent drafts. The picker must not read from
// or write to a hidden control belonging to another page.
pub fn open_color(owner: HWND, initial: Color, name: &str, callbacks: Callbacks) {
    if !PICKER.get().is_null() {
        unsafe { SetForegroundWindow(PICKER.get()) };
        return;
    }
    let class = wide("RgbToolColorPicker");
    unsafe {
        let instance = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: appearance::background(),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        });
        let mut bounds = Default::default();
        GetWindowRect(owner, &mut bounds);
        // Reserve the full client area independent of Windows title-bar metrics.
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        let extended = WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT;
        let mut frame = appearance::rect([0, 0, 432, 375]);
        AdjustWindowRectEx(&mut frame, style, 0, extended);
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        let window = CreateWindowExW(
            extended,
            class.as_ptr(),
            wide(name).as_ptr(),
            style,
            bounds.left + (bounds.right - bounds.left - width) / 2,
            bounds.top + (bounds.bottom - bounds.top - height) / 2,
            width,
            height,
            owner,
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return;
        }
        ACCEPTED.set(None);
        PICKER.set(window);
        CALLBACK.replace(Some(callbacks));
        LAST_PREVIEW.set(None);
        ORIGINAL.set(initial);
        COLOR.set(Hsv::from_rgb(initial));
        appearance::title_bar(window);
        control(
            window,
            "STATIC",
            "HEX",
            0,
            [263, 22, 90, 21],
            appearance::LABEL_SECTION,
        );
        control(
            window,
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            [264, 49, 140, 25],
            HEX as usize,
        );
        for (index, label) in ["R", "G", "B"].into_iter().enumerate() {
            let x = 263 + 49 * index as i32;
            control(
                window,
                "STATIC",
                label,
                0,
                [x, 91, 43, 22],
                appearance::LABEL_MUTED,
            );
            control(
                window,
                "EDIT",
                "",
                WS_TABSTOP | ES_NUMBER as u32,
                [x, 115, 43, 25],
                RED as usize + index,
            );
        }
        control(
            window,
            "STATIC",
            "Brightness",
            0,
            [24, 244, 160, 22],
            appearance::LABEL_MUTED,
        );
        control(
            window,
            "BUTTON",
            "Cancel",
            WS_TABSTOP,
            [218, 317, 86, 36],
            IDCANCEL as usize,
        );
        control(
            window,
            "BUTTON",
            "Use color",
            WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            [315, 317, 93, 36],
            IDOK as usize,
        );
        sync_fields(window, 0);
        EnableWindow(owner, 0);
        ShowWindow(window, SW_SHOW);
        windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(GetDlgItem(window, HEX));
    }
}

fn send_preview() {
    let color = COLOR.get().rgb();
    if LAST_PREVIEW.replace(Some(color)) != Some(color) {
        CALLBACK.with_borrow(|callbacks| {
            if let Some(callbacks) = callbacks {
                (callbacks.preview)(color);
            }
        });
    }
}

fn finish(color: Option<Color>) {
    if let Some(callbacks) = CALLBACK.take() {
        if color.is_some() || LAST_PREVIEW.get().is_some() {
            (callbacks.finish)(color);
        }
    }
}

fn sync_fields(window: HWND, source: i32) {
    let rgb = COLOR.get().rgb();
    SYNCING.set(true);
    if source != HEX {
        set_text(unsafe { GetDlgItem(window, HEX) }, &format_color(Some(rgb)));
    }
    if !(RED..RED + 3).contains(&source) {
        for (index, value) in rgb.into_iter().enumerate() {
            set_text(
                unsafe { GetDlgItem(window, RED + index as i32) },
                &value.to_string(),
            );
        }
    }
    SYNCING.set(false);
    unsafe {
        EnableWindow(GetDlgItem(window, IDOK), 1);
        InvalidateRect(window, null(), 0);
    }
}

fn read_rgb(window: HWND) -> Option<Color> {
    let mut rgb = [0; 3];
    for (index, value) in rgb.iter_mut().enumerate() {
        *value = text(unsafe { GetDlgItem(window, RED + index as i32) })
            .parse()
            .ok()?;
    }
    Some(rgb)
}

fn update_drag(window: HWND, drag: Drag, x: i32, y: i32) {
    let mut color = COLOR.get();
    match drag {
        Drag::Wheel => {
            let dx = (x - WHEEL[0]) as f32 - CENTER;
            let dy = (y - WHEEL[1]) as f32 - CENTER;
            color.hue = (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
            color.saturation = (dx.hypot(dy) / RADIUS).min(1.0);
        }
        Drag::Brightness => {
            color.value = ((x - LEVEL[0]) as f32 / (LEVEL[2] - 1) as f32).clamp(0.0, 1.0);
        }
    }
    COLOR.set(color);
    sync_fields(window, 0);
    send_preview();
}

fn paint(window: HWND, dc: HDC) {
    let mut bounds = Default::default();
    unsafe { GetClientRect(window, &mut bounds) };
    appearance::block(
        dc,
        [0, 0, bounds.right, bounds.bottom],
        appearance::BACKGROUND,
    );
    appearance::header_line(dc, 0, bounds.right);
    let [x, y, width, height] = WHEEL;
    WHEEL_PIXELS.with(|cache| {
        let mut pixels = cache.borrow_mut();
        if pixels.is_empty() {
            pixels.reserve_exact((width * height) as usize);
            for py in 0..height {
                for px in 0..width {
                    let dx = px as f32 - CENTER;
                    let dy = py as f32 - CENTER;
                    let distance = dx.hypot(dy);
                    let [r, g, b] = if distance < RADIUS + 0.5 {
                        Hsv {
                            hue: (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0),
                            saturation: (distance / RADIUS).min(1.0),
                            value: 1.0,
                        }
                        .rgb()
                        .map(|channel| {
                            let coverage = (RADIUS + 0.5 - distance).min(1.0);
                            (f32::from(channel) * coverage).round() as u8
                        })
                    } else {
                        [0; 3]
                    };
                    pixels.push(appearance::rgb(b, g, r));
                }
            }
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            SetDIBitsToDevice(
                dc,
                x,
                y,
                width as u32,
                height as u32,
                0,
                0,
                0,
                height as u32,
                pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
            );
        }
    });
    let selected = COLOR.get();
    let angle = selected.hue * std::f32::consts::TAU;
    let dx = (angle.cos() * selected.saturation * RADIUS).round() as i32;
    let dy = (angle.sin() * selected.saturation * RADIUS).round() as i32;
    appearance::rounded(
        dc,
        appearance::rect([x + 102 + dx, y + 102 + dy, 13, 13]),
        appearance::rgb(246, 246, 246),
        Some(appearance::BACKGROUND),
        13,
    );
    let [x, y, w, h] = LEVEL;
    // One 32-bit scanline stretched vertically gives a smooth ramp without
    // creating a GDI brush for every step on each drag frame.
    let ramp: [u32; LEVEL[2] as usize] = std::array::from_fn(|offset| {
        let [r, g, b] = Hsv {
            value: offset as f32 / (w - 1) as f32,
            ..selected
        }
        .rgb();
        appearance::rgb(b, g, r)
    });
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: 1,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        StretchDIBits(dc, x, y, w, h, 0, 0, w, 1, ramp.as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY);
    }
    let marker = (selected.value * (w - 1) as f32).round() as i32;
    appearance::rounded(
        dc,
        appearance::rect([x + marker - 3, y - 3, 7, h + 6]),
        appearance::rgb(246, 246, 246),
        Some(appearance::BACKGROUND),
        5,
    );
    let flags = DT_SINGLELINE | DT_VCENTER;
    for (x, name, color) in [(263, "Current", ORIGINAL.get()), (338, "New", selected.rgb())] {
        appearance::draw_text(dc, [x, 155, 67, 20], name, appearance::MUTED, appearance::font(), flags);
        appearance::color_preview(dc, [x, 181, 67, 106], Some(color));
    }
    appearance::block(dc, [24, 302, 384, 1], appearance::OUTLINE);
    let value = format!("{:.0}%", selected.value * 100.0);
    appearance::draw_text(dc, [185, 244, 55, 22], &value, appearance::TEXT, appearance::data_font(), flags | DT_RIGHT);
}

unsafe extern "system" fn proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND => {
            let id = (w & 0xffff) as i32;
            if id == IDOK {
                let entry = parse_color(&text(unsafe { GetDlgItem(window, HEX) })).ok();
                if entry.is_some() && entry == read_rgb(window) {
                    ACCEPTED.set(entry);
                    unsafe {
                        DestroyWindow(window);
                    }
                } else {
                    unsafe {
                        MessageBoxW(
                            window,
                            wide("Enter a six-digit hex code or RGB values from 0 to 255.")
                                .as_ptr(),
                            wide("Choose a color").as_ptr(),
                            MB_OK | MB_ICONWARNING,
                        );
                    }
                }
            } else if id == IDCANCEL {
                unsafe {
                    DestroyWindow(window);
                }
            } else if !SYNCING.get() && (w >> 16) as u32 == EN_CHANGE {
                let color = if id == HEX {
                    parse_color(&text(l as HWND)).ok()
                } else {
                    read_rgb(window)
                };
                if let Some(color) = color {
                    COLOR.set(Hsv::from_rgb(color));
                    sync_fields(window, id);
                    send_preview();
                } else {
                    unsafe { EnableWindow(GetDlgItem(window, IDOK), 0) };
                }
            }
            0
        }
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => {
            let x = i32::from(l as i16);
            let y = i32::from((l >> 16) as i16);
            if message == WM_LBUTTONDOWN {
                let dx = (x - WHEEL[0]) as f32 - CENTER;
                let dy = (y - WHEEL[1]) as f32 - CENTER;
                let drag = if dx.hypot(dy) <= RADIUS + 4.0 {
                    Some(Drag::Wheel)
                } else if (LEVEL[0]..LEVEL[0] + LEVEL[2]).contains(&x)
                    && (LEVEL[1] - 5..LEVEL[1] + LEVEL[3] + 5).contains(&y)
                {
                    Some(Drag::Brightness)
                } else {
                    None
                };
                DRAG.set(drag);
                if drag.is_some() {
                    unsafe {
                        SetCapture(window);
                    }
                }
            }
            if let Some(drag) = DRAG.get() {
                update_drag(window, drag, x, y);
            }
            if message == WM_LBUTTONUP {
                unsafe {
                    ReleaseCapture();
                }
            }
            0
        }
        WM_CAPTURECHANGED => {
            DRAG.set(None);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => appearance::paint(message, w, l as HWND),
        WM_DRAWITEM if l != 0 => {
            appearance::draw_button(unsafe { &*(l as *const _) });
            1
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut ps) };
            appearance::paint_buffered(window, dc, |surface| paint(window, surface));
            unsafe {
                EndPaint(window, &ps);
            }
            0
        }
        WM_DESTROY => {
            let choice = ACCEPTED.take();
            PICKER.set(null_mut());
            DRAG.set(None);
            WHEEL_PIXELS.with(|pixels| pixels.replace(Vec::new()));
            let owner = unsafe { GetWindow(window, GW_OWNER) };
            unsafe {
                EnableWindow(owner, 1);
            }
            // Update the value before the owner repaints its enabled swatch.
            finish(choice);
            unsafe {
                SetForegroundWindow(owner);
            }
            0
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

#[cfg(test)]
#[test]
fn picker_previews_valid_entries_and_commits_only_on_use_color() {
    use std::rc::Rc;
    unsafe {
        let owner = CreateWindowExW(
            0,
            windows_sys::core::w!("STATIC"),
            null(),
            WS_POPUP,
            -16_000,
            -16_000,
            704,
            510,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!owner.is_null());
        let field = control(owner, "EDIT", "#123456", 0, [0; 4], 70);
        let button = control(owner, "BUTTON", "Choose color", WS_TABSTOP, [0, 0, 140, 46], 71);
        let events = Rc::new(RefCell::new(Vec::new()));
        for accept in [false, true] {
            let live = Rc::clone(&events);
            let closed = Rc::clone(&events);
            open(
                owner,
                field,
                "Test color",
                Callbacks {
                    preview: Box::new(move |color| live.borrow_mut().push((false, Some(color)))),
                    finish: Box::new(move |color| closed.borrow_mut().push((true, color))),
                },
            );
            let picker = dialog_window();
            assert!(!picker.is_null());
            set_text(GetDlgItem(picker, HEX), "#A4");
            assert!(events.borrow().is_empty());
            assert_eq!(windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(GetDlgItem(picker, IDOK)), 0);
            set_text(GetDlgItem(picker, HEX), "#A4B5C6");
            assert_ne!(windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(GetDlgItem(picker, IDOK)), 0);
            assert_eq!(
                events.borrow().as_slice(),
                &[(false, Some([164, 181, 198]))]
            );
            assert_eq!(text(field), "#123456");
            SendMessageW(
                picker,
                WM_COMMAND,
                if accept { IDOK } else { IDCANCEL } as usize,
                0,
            );
            assert!(dialog_window().is_null());
            assert_eq!(
                events.borrow()[1],
                (true, accept.then_some([164, 181, 198]))
            );
            assert_eq!(text(field), if accept { "#A4B5C6" } else { "#123456" });
            let expected = if accept { [164, 181, 198] } else { [18, 52, 86] };
            assert_color_chip(button, field, expected);
            events.borrow_mut().clear();
        }
        DestroyWindow(owner);
    }
}

#[cfg(test)]
fn assert_color_chip(button: HWND, field: HWND, [r, g, b]: Color) {
    use windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT;
    unsafe {
        let screen = GetDC(button);
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 200, 60);
        assert!(!dc.is_null() && !bitmap.is_null());
        let previous = SelectObject(dc, bitmap);
        for (width, height) in [(140, 46), (184, 52), (193, 46)] {
            let item = DRAWITEMSTRUCT {
                hwndItem: button,
                hDC: dc,
                rcItem: appearance::rect([0, 0, width, height]),
                ..Default::default()
            };
            appearance::color_button(&item, parse_color(&text(field)).ok());
            assert_eq!(GetPixel(dc, width / 2, height / 4), appearance::rgb(r, g, b));
        }
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(button, screen);
    }
}
