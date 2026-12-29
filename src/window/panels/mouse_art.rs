use std::{cell::Cell, mem::size_of, ptr::null_mut};
use windows_sys::Win32::Graphics::Gdi::*;

pub use crate::devices::{PREVIEW_HEIGHT as HEIGHT, PREVIEW_WIDTH as WIDTH};
const IMAGE_BYTES: usize = (WIDTH * HEIGHT * 4) as usize;

#[cfg_attr(test, derive(Default))]
pub struct TopView {
    #[cfg(not(test))]
    preview: Option<crate::devices::MousePreview>,
    bitmap: Cell<HBITMAP>,
    tint: Cell<Option<[u8; 3]>>,
}

#[cfg(not(test))]
impl Default for TopView {
    fn default() -> Self {
        Self {
            preview: crate::devices::MousePreview::load().ok(),
            bitmap: Cell::default(),
            tint: Cell::default(),
        }
    }
}

impl TopView {
    #[cfg(test)]
    pub fn tint(&self) -> Option<[u8; 3]> {
        self.tint.get()
    }

    // Rebuild from the original pixels after a color change. The cached
    // bitmap belongs to this editor and drops when the view closes.
    pub fn draw(&self, dc: HDC, [x, y, width, height]: [i32; 4], color: [u8; 3]) {
        #[cfg(not(test))]
        let Some(preview) = self.preview.as_ref() else {
            return;
        };
        if self.tint.get() != Some(color) {
            let old = self.bitmap.replace(null_mut());
            if !old.is_null() {
                unsafe { DeleteObject(old) };
            }
        }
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
            // Initialize the entire DIB before borrowing it across the ABI.
            unsafe { bits.cast::<u8>().write_bytes(0, IMAGE_BYTES) };
            let pixels = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), IMAGE_BYTES) };
            #[cfg(not(test))]
            let result = preview.render(color, pixels);
            #[cfg(test)]
            let result = crate::devices::render_fixture(color, pixels);
            if result.is_err() {
                unsafe { DeleteObject(bitmap) };
                return;
            }
            self.tint.set(Some(color));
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
