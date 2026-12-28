use std::{cell::Cell, mem::size_of, ptr::null_mut};
use windows_sys::Win32::Graphics::Gdi::*;

pub const WIDTH: i32 = 176;
pub const HEIGHT: i32 = 264;
// The embedded image is top-down BGRA with premultiplied alpha.
const PIXELS: &[u8; (WIDTH * HEIGHT * 4) as usize] =
    include_bytes!("../../../assets/mouse-top.bgra");

// Razer mark from Simple Icons 13.0.0, icons/razer.svg. Coverage only.
// https://github.com/simple-icons/simple-icons/blob/13.0.0/icons/razer.svg
const LOGO: &[u8; 48 * 48] = include_bytes!("../../../assets/razer-48.alpha");

fn illuminate_logo(pixels: &mut [u8], [r, g, b]: [u8; 3]) {
    for (index, &opacity) in LOGO.iter().enumerate() {
        let x = 64 + index % 48;
        let y = 175 + index / 48;
        let start = (y * WIDTH as usize + x) * 4;
        // Compensate for the fine outline at small preview sizes.
        let ceiling = pixels[start + 3];
        let alpha = u32::from(opacity.saturating_mul(2));
        for (base, channel) in pixels[start..start + 3].iter_mut().zip([b, g, r]) {
            *base = (((u32::from(*base) * (255 - alpha) + u32::from(channel) * alpha + 127) / 255)
                as u8)
                .min(ceiling);
        }
    }
}

// Photographed number engravings projected onto the existing top-view
// keycaps. Never replace the plastic, draw extra buttons or extend the
// silhouette. The outer column recedes into the curve of the grip.
const GRIP: &[u8; 40 * 82] = include_bytes!("../../../assets/naga-trinity-grip.bin");

fn illuminate_keys(pixels: &mut [u8], [r, g, b]: [u8; 3]) {
    for (index, &emission) in GRIP.iter().enumerate() {
        if emission == 0 {
            continue;
        }
        let x = 9 + index % 40;
        let y = 95 + index / 40;
        let start = (y * WIDTH as usize + x) * 4;
        let pixel = &mut pixels[start..start + 4];
        let alpha = pixel[3];
        // The nominally opaque shell is mostly alpha 253. Skip the antialiased edge.
        if alpha < 250 {
            continue;
        }
        for (base, channel) in pixel.iter_mut().zip([b, g, r]) {
            let light = (u16::from(emission) * u16::from(channel) / 255) as u8;
            *base = base.saturating_add(light).min(alpha);
        }
    }
}

// Only taper the thumb plate in the overhead view. The opposite ledge
// is the Naga's molded ring-finger rest and must keep its full silhouette.
fn top_down_contour(pixels: &mut [u8]) {
    for y in 65..195 {
        let dy = y as f32 - 138.0;
        let left = 21.25 + dy * dy * 0.0012;
        for x in 0..28 {
            let coverage = (x as f32 + 1.0 - left).clamp(0.0, 1.0);
            if coverage >= 1.0 {
                continue;
            }
            let start = ((y * WIDTH + x) * 4) as usize;
            for channel in &mut pixels[start..start + 4] {
                *channel = (f32::from(*channel) * coverage).round() as u8;
            }
        }
    }
}

#[test]
fn lighting_silhouette_has_no_thumb_plate_step() {
    let mut pixels = PIXELS.to_vec();
    illuminate_keys(&mut pixels, [255; 3]);
    top_down_contour(&mut pixels);
    for (row, original) in pixels
        .as_chunks::<{ WIDTH as usize * 4 }>()
        .0.iter()
        .zip(PIXELS.as_chunks::<{ WIDTH as usize * 4 }>().0)
    {
        assert_eq!(&row[130 * 4..], &original[130 * 4..]);
    }
    for y in 105..=170 {
        let alpha = |x: i32| pixels[((y * WIDTH + x) * 4 + 3) as usize];
        let first = (0..WIDTH).find(|&x| alpha(x) >= 128).unwrap();
        assert!((21..=23).contains(&first), "edge at {first}, row {y}");
    }
    assert!(pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(PIXELS.as_chunks::<4>().0)
        .all(|(dst, src)| dst[3] <= src[3]));
}

#[test]
fn grip_preserves_molded_keys_and_lights_all_twelve_engravings() {
    let mut blue = PIXELS.to_vec();
    let mut dark = PIXELS.to_vec();
    illuminate_keys(&mut blue, [0, 0, 255]);
    illuminate_keys(&mut dark, [0; 3]);
    assert_eq!(dark, PIXELS.as_slice());
    for (lit, source) in blue
        .as_chunks::<4>()
        .0
        .iter()
        .zip(PIXELS.as_chunks::<4>().0)
    {
        assert_eq!(lit[3], source[3]);
        if source[3] < 250 {
            assert_eq!(lit, source);
        }
    }
    for (row, centers) in [
        [(17, 116), (24, 113), (33, 109)],
        [(18, 129), (24, 127), (34, 125)],
        [(19, 146), (26, 144), (36, 142)],
        [(20, 162), (27, 162), (38, 161)],
    ]
    .into_iter()
    .enumerate()
    {
        for (x, y) in centers {
            let mut lit = 0;
            for j in y - 5..=y + 5 {
                for i in x - 3..=x + 3 {
                    let p = ((j * WIDTH + i) * 4) as usize;
                    assert_eq!(blue[p + 1..p + 4], dark[p + 1..p + 4]);
                    if blue[p].saturating_sub(dark[p]) > 60 {
                        lit += 1;
                    }
                }
            }
            assert!(lit >= 2, "missing engraving in row {row}, x={x}");
        }
    }
}

#[derive(Default)]
pub struct TopView {
    bitmap: Cell<HBITMAP>,
    tint: Cell<Option<[u8; 3]>>,
}

impl TopView {
    pub fn draw(&self, dc: HDC, bounds: [i32; 4]) {
        self.draw_lit(dc, bounds, None);
    }

    #[cfg(test)]
    pub fn tint(&self) -> Option<[u8; 3]> {
        self.tint.get()
    }

    // Rebuild from the original pixels after a color change. The cached
    // bitmap belongs to this editor and drops when the view closes.
    pub fn draw_lit(&self, dc: HDC, [x, y, width, height]: [i32; 4], color: Option<[u8; 3]>) {
        if self.tint.replace(color) != color {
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
            unsafe { std::ptr::copy_nonoverlapping(PIXELS.as_ptr(), bits.cast(), PIXELS.len()) };
            if let Some([r, g, b]) = color {
                let pixels =
                    unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), PIXELS.len()) };
                for pixel in pixels.as_chunks_mut::<4>().0 {
                    let base = *pixel[..3].iter().min().unwrap();
                    let intensity = pixel[..3].iter().max().unwrap() - base;
                    if intensity > 18 {
                        for (value, channel) in pixel[..3].iter_mut().zip([b, g, r]) {
                            *value = base + (u16::from(channel) * u16::from(intensity) / 255) as u8;
                        }
                    }
                }
                illuminate_logo(pixels, [r, g, b]);
                illuminate_keys(pixels, [r, g, b]);
                top_down_contour(pixels);
            }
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
