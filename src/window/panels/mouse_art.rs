use std::{cell::Cell, mem::size_of, ptr::null_mut};
use windows_sys::Win32::Graphics::Gdi::*;

pub const WIDTH: i32 = 176;
pub const HEIGHT: i32 = 264;
// The embedded image is top-down BGRA with premultiplied alpha.
const PIXELS: &[u8; (WIDTH * HEIGHT * 4) as usize] =
    include_bytes!("../../../assets/mouse-top.bgra");

#[derive(Default)]
pub struct TopView {
    bitmap: Cell<HBITMAP>,
}

impl TopView {
    pub fn draw(&self, dc: HDC, [x, y, width, height]: [i32; 4]) {
        let mut bitmap = self.bitmap.get();
        if bitmap.is_null() {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: WIDTH,
                    biHeight: -HEIGHT,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = null_mut();
            bitmap =
                unsafe { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
            if bitmap.is_null() {
                return;
            }
            if bits.is_null() {
                unsafe { DeleteObject(bitmap) };
                return;
            }
            unsafe { std::ptr::copy_nonoverlapping(PIXELS.as_ptr(), bits.cast(), PIXELS.len()) };
            self.bitmap.set(bitmap);
        }
        let source = unsafe { CreateCompatibleDC(dc) };
        if !source.is_null() {
            unsafe {
                let previous = SelectObject(source, bitmap);
                AlphaBlend(
                    dc,
                    x,
                    y,
                    width,
                    height,
                    source,
                    0,
                    0,
                    WIDTH,
                    HEIGHT,
                    BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                        ..Default::default()
                    },
                );
                SelectObject(source, previous);
                DeleteDC(source);
            }
        }
    }
}

impl Drop for TopView {
    fn drop(&mut self) {
        let bitmap = self.bitmap.get();
        if !bitmap.is_null() {
            unsafe { DeleteObject(bitmap) };
        }
    }
}
