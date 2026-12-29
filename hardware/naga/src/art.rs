//! Render a strip of the Trinity preview into a borrowed host buffer.
//! Never open HID or store a bitmap, DLL pointer or editor handle.
use super::wire::{PREVIEW_HEIGHT as HEIGHT, PREVIEW_WIDTH as WIDTH, STRIP_BYTES, STRIP_ROWS};
// The embedded image is top-down BGRA with premultiplied alpha.
const PIXELS: &[u8; (WIDTH * HEIGHT * 4) as usize] =
    include_bytes!("../../../assets/mouse-top.bgra");

// Razer mark from Simple Icons 13.0.0, icons/razer.svg. Coverage only.
// https://github.com/simple-icons/simple-icons/blob/13.0.0/icons/razer.svg
const LOGO: &[u8; 48 * 48] = include_bytes!("../../../assets/razer-48.alpha");

fn illuminate_logo(pixels: &mut [u8], first: usize, [r, g, b]: [u8; 3]) {
    if first >= 175 + 48 || first + STRIP_ROWS <= 175 {
        return;
    }
    for (index, &opacity) in LOGO.iter().enumerate() {
        let x = 64 + index % 48;
        let y = 175 + index / 48;
        if !(first..first + STRIP_ROWS).contains(&y) {
            continue;
        }
        let start = ((y - first) * WIDTH as usize + x) * 4;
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

fn illuminate_keys(pixels: &mut [u8], first: usize, [r, g, b]: [u8; 3]) {
    if first >= 95 + 82 || first + STRIP_ROWS <= 95 {
        return;
    }
    for (index, &emission) in GRIP.iter().enumerate() {
        if emission == 0 {
            continue;
        }
        let x = 9 + index % 40;
        let y = 95 + index / 40;
        if !(first..first + STRIP_ROWS).contains(&y) {
            continue;
        }
        let start = ((y - first) * WIDTH as usize + x) * 4;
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
fn top_down_contour(pixels: &mut [u8], first: usize) {
    for y in 65.max(first as i32)..195.min((first + STRIP_ROWS) as i32) {
        let dy = y as f32 - 138.0;
        let left = 21.25 + dy * dy * 0.0012;
        for x in 0..28 {
            let coverage = (x as f32 + 1.0 - left).clamp(0.0, 1.0);
            if coverage >= 1.0 {
                continue;
            }
            let start = (((y - first as i32) * WIDTH + x) * 4) as usize;
            for channel in &mut pixels[start..start + 4] {
                *channel = (f32::from(*channel) * coverage).round() as u8;
            }
        }
    }
}

#[test]
fn lighting_silhouette_has_no_thumb_plate_step() {
    let mut pixels = PIXELS.to_vec();
    for (i, part) in pixels
        .as_chunks_mut::<STRIP_BYTES>()
        .0
        .iter_mut()
        .enumerate()
    {
        illuminate_keys(part, i * STRIP_ROWS, [255; 3]);
    }
    for (i, part) in pixels
        .as_chunks_mut::<STRIP_BYTES>()
        .0
        .iter_mut()
        .enumerate()
    {
        top_down_contour(part, i * STRIP_ROWS);
    }
    for (row, original) in pixels
        .as_chunks::<{ WIDTH as usize * 4 }>()
        .0
        .iter()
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
    for (i, part) in blue.as_chunks_mut::<STRIP_BYTES>().0.iter_mut().enumerate() {
        illuminate_keys(part, i * STRIP_ROWS, [0, 0, 255]);
    }
    for (i, part) in dark.as_chunks_mut::<STRIP_BYTES>().0.iter_mut().enumerate() {
        illuminate_keys(part, i * STRIP_ROWS, [0; 3]);
    }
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

pub fn render(input: &[u8], pixels: &mut [u8]) -> Result<usize, &'static str> {
    let &[strip, r, g, b] = input else {
        return Err("Invalid mouse preview request");
    };
    if pixels.len() != STRIP_BYTES {
        return Err("Invalid mouse preview buffer");
    }
    let offset = usize::from(strip) * STRIP_BYTES;
    let first = usize::from(strip) * STRIP_ROWS;
    pixels.copy_from_slice(
        PIXELS
            .get(offset..offset + STRIP_BYTES)
            .ok_or("Invalid mouse preview strip")?,
    );
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let base = *pixel[..3].iter().min().unwrap();
        let intensity = pixel[..3].iter().max().unwrap() - base;
        if intensity > 18 {
            for (value, channel) in pixel[..3].iter_mut().zip([b, g, r]) {
                *value = base + (u16::from(channel) * u16::from(intensity) / 255) as u8;
            }
        }
    }
    illuminate_logo(pixels, first, [r, g, b]);
    illuminate_keys(pixels, first, [r, g, b]);
    top_down_contour(pixels, first);

    Ok(STRIP_BYTES)
}

#[test]
fn strip_renderer_preserves_the_original_preview() {
    // FNV-1a reference values from the previous full-frame renderer.
    for (color, expected) in [
        ([9, 125, 212], 0x093fcbcf51de6975),
        ([254, 10, 47], 0xead5f299edb48ab3),
        ([0; 3], 0xc1c651e9a4811b93),
        ([255; 3], 0x3da7baf3d4299a93),
    ] {
        let [r, g, b] = color;
        let mut frame = vec![0; PIXELS.len()];
        for (index, part) in frame
            .as_chunks_mut::<STRIP_BYTES>()
            .0
            .iter_mut()
            .enumerate()
        {
            assert_eq!(render(&[index as u8, r, g, b], part), Ok(STRIP_BYTES));
        }
        let hash = frame.iter().fold(0xcbf29ce484222325u64, |state, &b| {
            (state ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        assert_eq!(hash, expected);
    }
    let mut part = [7; STRIP_BYTES];
    assert!(render(&[12, 0, 0, 0], &mut part).is_err());
    assert!(render(&[0, 0, 0], &mut part).is_err());
    assert!(render(&[0; 4], &mut part[1..]).is_err());
    assert!(part.iter().all(|&byte| byte == 7));
}
