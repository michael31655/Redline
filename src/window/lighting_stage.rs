use super::{appearance as ui, panels::mouse_art::TopView};
use crate::hardware::firefly::{Ink, Layout, Shape};
use windows_sys::Win32::Graphics::Gdi::{RectVisible, DT_SINGLELINE, DT_VCENTER, HDC};

const BOUNDS: [i32; 4] = [247, 334, 713, 237];
const CENTER: [i32; 2] = [604, 452];

#[derive(Default)]
pub(super) struct Stage {
    mouse: TopView,
}

pub(super) fn draw_hotkeys_mouse(dc: HDC, bounds: [i32; 4]) {
    super::CONTROLS.with(|slot| {
        let Ok(controls) = slot.try_borrow() else { return };
        if let Some(view) = controls.as_ref() {
            let rgb = super::parse_color(&super::text(view.colors[2])).unwrap_or_default();
            view.stage.mouse.draw(dc, bounds, rgb);
        }
    });
}

fn light([r, g, b]: [u8; 3], amount: u8) -> u32 {
    let mix = |channel| (u16::from(channel) * u16::from(amount) / 255) as u8;
    ui::rgb(mix(r), mix(g), mix(b))
}

impl Stage {
    pub(super) fn draw(&self, dc: HDC, pad: Option<&Layout>, color: Option<[u8; 3]>) {
        if unsafe { RectVisible(dc, &ui::rect(BOUNDS)) } == 0 {
            return;
        }
        let rgb = color.unwrap_or_default();
        let [cx, cy] = CENTER;
        ui::beveled(dc, BOUNDS, ui::rgb(6, 6, 7), ui::OUTLINE, ui::CUT_CARD);
        let radius = pad.map_or(56, |layout| layout.glow);
        for i in 0..20 {
            let extent = (20 - i) * 4;
            let x = radius + extent;
            let y = 64 + extent / 2;
            let [r, g, b] = rgb.map(|c| (u32::from(c) * (i * i) as u32 / 2300) as u8);
            let tone = ui::rgb(6 + r, 6 + g, 7 + b);
            ui::beveled(dc, [cx - x, cy - y, x * 2, y * 2], tone, tone, y / 2);
        }
        let grid = ui::rgb(50, 47, 50);
        for side in [-1, 1] {
            for tick in -6i32..=6 {
                let len = if tick % 3 == 0 { 14 } else { 6 };
                let x = if side < 0 { 270 } else { 937 - len };
                ui::block(
                    dc,
                    [x, cy + 12 * tick, len, 1],
                    if tick == 0 { ui::ACCENT } else { grid },
                );
            }
            for y in [-1, 1] {
                let x = cx + side * 275;
                let y = cy + y * 77;
                ui::block(dc, [x - 4, y, 9, 1], grid);
                ui::block(dc, [x, y - 4, 1, 9], grid);
            }
        }
        if let Some(pad) = pad {
            let tone = |ink| match ink {
                Ink::Outline => ui::OUTLINE,
                Ink::Edge => ui::CHIP_EDGE,
                Ink::Field => ui::FIELD,
                Ink::Surface => ui::SURFACE,
                Ink::Light => light(rgb, 255),
                Ink::Dim => light(rgb, 120),
            };
            for layer in &pad.layers {
                let [x, y, w, h] = layer.bounds;
                let bounds = [cx + x, cy + y, w, h];
                let fill = tone(layer.fill);
                let edge = tone(layer.edge);
                match layer.shape {
                    Shape::Block => ui::block(dc, bounds, fill),
                    Shape::Bevel(cut) => ui::beveled(dc, bounds, fill, edge, cut),
                    Shape::Stripes(count) => ui::slashes(dc, cx + x, cy + y, count, fill, edge),
                }
            }
        } else {
            self.mouse.draw(dc, [cx - 77, cy - 115, 154, 231], rgb);
        }
        ui::draw_text(
            dc,
            [269, 345, 135, 19],
            "PREVIEW",
            ui::MUTED,
            ui::data_font(),
            DT_SINGLELINE | DT_VCENTER,
        );
        ui::slashes(dc, 918, 546, 3, ui::CHIP_EDGE, ui::rgb(6, 6, 7));
    }
}

#[test]
fn stage_uses_draft_color_and_restores_black_without_a_device() {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 970, 580);
        ReleaseDC(std::ptr::null_mut(), screen);
        let original = SelectObject(dc, bitmap);
        let stage = Stage::default();
        let pad = crate::hardware::firefly::fixture();
        for rgb in [[9, 125, 212], [254, 10, 47], [0; 3]] {
            stage.draw(dc, Some(&pad), Some(rgb));
            assert_eq!(GetPixel(dc, 441, 528), ui::rgb(rgb[0], rgb[1], rgb[2]));
            stage.draw(dc, None, Some(rgb));
            assert_eq!(stage.mouse.tint(), Some(rgb));
            let expected = ui::rgb(rgb[0].min(253), rgb[1].min(253), rgb[2].min(253));
            assert!((583..625).any(|x| (491..531).any(|y| GetPixel(dc, x, y) == expected)));
        }
        let mut alternate = pad;
        alternate.layers.retain(|layer| layer.fill == Ink::Light && matches!(layer.shape, Shape::Bevel(_)));
        alternate.layers[0].bounds = [-40, -20, 80, 40];
        stage.draw(dc, Some(&alternate), Some([10, 130, 210]));
        assert_eq!(GetPixel(dc, 604, 452), ui::rgb(10, 130, 210));
        assert_ne!(GetPixel(dc, 441, 528), ui::rgb(10, 130, 210));
        drop(stage);
        SelectObject(dc, original);
        DeleteObject(bitmap);
        DeleteDC(dc);
    }
}
