use super::{appearance, HDC, HWND};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Graphics::Gdi::*;

const AREA: [i32; 4] = [247, 376, 714, 181];
const SIZE: usize = 160;

thread_local! {
    static DRAFT: Cell<([u8;3], u32)> = const { Cell::new(([0;3], 100)) };
    static ART: RefCell<Option<Art>> = const { RefCell::new(None) };
}

pub(super) fn release() {
    ART.replace(None);
}

pub(super) fn set(window: HWND, rgb: [u8; 3], percent: u32) {
    let draft = (rgb, percent.min(100));
    if DRAFT.replace(draft) != draft && super::super::active_page() == super::LIGHTING {
        let rect = super::super::panels::scale::rect(
            window,
            super::super::panels::SIDEBAR_WIDTH,
            appearance::rect(AREA),
        );
        unsafe { InvalidateRect(window, &rect, 0) };
    }
}

pub(super) fn brightness(window: HWND, percent: u32) {
    set(window, DRAFT.get().0, percent);
}

pub(super) fn color(window: HWND, rgb: [u8; 3]) {
    set(window, rgb, DRAFT.get().1);
}

struct Art {
    mask: Vec<[u8; 2]>,
    pixels: Vec<u32>,
    last: Option<[u8; 3]>,
}

fn surface(x: f32, y: f32) -> (f32, f32) {
    let r = (x * x + y * y).sqrt();
    let gleam = ((x + y) * 0.707 / r.max(1.)).powi(4).clamp(0., 1.);
    let edge = 50. + gleam * 125.;
    let material = match r {
        _ if r > 76. => 13.,
        _ if r > 74. => edge * 0.5,
        _ if r > 68. => 18. + (r - 68.) * (3. + gleam * 5.),
        _ if r > 65. => 6.,
        _ if r > 62. => edge,
        _ if r > 60. => 9.,
        _ if r > 58. => edge * 0.55,
        _ => 18. + gleam * 12. + (r * 1.7).sin() * 1.3,
    };
    let sail = y <= 18. - x * 0.24
        && (0..4).any(|i| {
            let height = 55. - 11. * i as f32;
            let t = (y + height - 23.) / height;
            if !(0.0..=1.0).contains(&t) {
                return false;
            }
            let sweep = (y + 32.) / 50.;
            let left = 1. + 8. * (std::f32::consts::PI * sweep).sin()
                - 4. * sweep * sweep
                - 11. * i as f32;
            let right = if i == 0 {
                1. + 30. * (t * 1.62).sin()
            } else {
                left + (t * 36.).min(8.)
            };
            x >= left && x < right
        });
    if sail {
        (0., 255.)
    } else {
        (material, 32. * (1. - r / 55.).max(0.))
    }
}

impl Art {
    fn new() -> Self {
        let mut mask = Vec::with_capacity(SIZE * SIZE);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let mut shade = 0.;
                let mut alpha = 0.;
                for dy in [0.25, 0.75] {
                    for dx in [0.25, 0.75] {
                        let (s, a) = surface(x as f32 + dx - 80., y as f32 + dy - 80.);
                        shade += s;
                        alpha += a;
                    }
                }
                mask.push([(shade * 0.25).round() as u8, (alpha * 0.25).round() as u8]);
            }
        }
        Self {
            mask,
            pixels: vec![0; SIZE * SIZE],
            last: None,
        }
    }

    fn tint(&mut self, rgb: [u8; 3], percent: u32) {
        let ink = rgb.map(|v| ((u32::from(v) * percent.min(100) + 50) / 100) as u8);
        if self.last == Some(ink) {
            return;
        }
        for (out, &[base, alpha]) in self.pixels.iter_mut().zip(&self.mask) {
            let [r, g, b] = ink.map(|v| {
                base.saturating_add(((u16::from(v) * u16::from(alpha) + 127) / 255) as u8)
            });
            *out = u32::from_le_bytes([b, g, r, 0]);
        }
        self.last = Some(ink);
    }
}

pub(super) fn paint(dc: HDC) {
    appearance::card(dc, AREA);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIZE as i32,
            biHeight: -(SIZE as i32),
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    ART.with_borrow_mut(|cache| {
        let art = cache.get_or_insert_with(Art::new);
        let (rgb, percent) = DRAFT.get();
        art.tint(rgb, percent);
        for (x, label) in [(394, "L"), (654, "R")] {
            unsafe {
                StretchDIBits(
                    dc,
                    x,
                    386,
                    160,
                    160,
                    0,
                    0,
                    160,
                    160,
                    art.pixels.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
            }
            let left = if label == "L" { x - 83 } else { x + 197 };
            appearance::block(dc, [left, 451, 46, 1], appearance::OUTLINE);
            super::super::panels::scale::paint_text(
                dc,
                [left, 459, 46, 22],
                appearance::font_for("STATIC", appearance::LABEL_MUTED),
                |bounds, font| {
                    appearance::draw_text(
                        dc,
                        bounds,
                        label,
                        appearance::MUTED,
                        font,
                        DT_SINGLELINE | DT_CENTER,
                    )
                },
            );
        }
    });
}

#[test]
fn both_logos_share_the_draft_brightness_and_editor_lifetime() {
    ART.with_borrow_mut(|cache| {
        let art = cache.get_or_insert_with(Art::new);
        let i = art.mask.iter().position(|v| *v == [0, 255]).unwrap();
        art.tint([200, 100, 40], 50);
        assert_eq!(art.pixels[i], 0x643214);
        art.tint([255; 3], 0);
        assert_eq!(art.pixels[i], 0);
        assert_eq!(art.pixels[0], 0x0d0d0d);
    });
    release();
    assert!(ART.with_borrow(Option::is_none));
}
