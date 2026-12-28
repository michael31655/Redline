use std::{fs, path::Path};
#[path = "../../../src/window/battery_art.rs"]
mod battery_art;
const SIZES: &[usize] = &[
    16, 20, 24, 28, 32, 36, 40, 44, 48, 56, 64, 72, 80, 96, 128, 256,
];

fn pixel(x: f32, y: f32, size: usize) -> Option<[u8; 3]> {
    if !(18.0..=182.0).contains(&(x + y)) {
        return None;
    }
    let (u, v) = (x - 48., y - 56.);
    let r = u.hypot(v);
    let a = (v.atan2(u).to_degrees() - 144.).rem_euclid(360.) + 144.;
    let tiny = size <= 24;
    let arc = (if tiny { 26. } else { 29. }..=43.).contains(&r)
        && a < 395.
        && !(304.0..=330.).contains(&a)
        && !(if tiny { 261.0..=274. } else { 263.0..=270. }).contains(&a)
        && (tiny || !(283.0..=290.).contains(&a));
    let along = u * 0.735 - v * 0.678;
    let across = u * 0.678 + v * 0.735;
    let needle = (-19.0..=62.).contains(&along)
        && across.abs() < (if tiny { 9.8 } else { 8. }) * (1. - along.max(0.) / 65.);
    let hub = r < if tiny { 12. } else { 10.5 };
    let ink = (arc || needle || hub) && (tiny || r > 4.4);
    Some(if ink { [255, 36, 52] } else { [0, 0, 0] })
}

fn render(size: usize) -> Vec<u8> {
    let mut data = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let mut sums = [0u32; 3];
            let mut n = 0;
            let pos = |v| (v as f32 + 0.5) * 100. / (size * 12) as f32;
            for j in 0..12 {
                for i in 0..12 {
                    if let Some(p) = pixel(pos(x * 12 + i), pos(y * 12 + j), size) {
                        n += 1;
                        for c in 0..3 {
                            sums[c] += u32::from(p[c]);
                        }
                    }
                }
            }
            data.extend(sums.map(|v| ((v + n / 2) / n.max(1)) as u8));
            data.push(((n * 255 + 72) / 144) as u8);
        }
    }
    data
}
fn png_bytes(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut encoder = png::Encoder::new(&mut buf, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(rgba)
        .unwrap();
    buf
}
fn frame(size: usize, rgba: &[u8]) -> Vec<u8> {
    if size >= 64 {
        return png_bytes(size, size, rgba);
    }
    let stride = size.div_ceil(32) * 4;
    let mut mask = vec![0; size * stride];
    let mut data = Vec::new();
    for v in [
        40,
        size as u32,
        2 * size as u32,
        0x00200001,
        0,
        (size * size * 4) as u32,
        0,
        0,
        0,
        0,
    ] {
        data.extend(v.to_le_bytes());
    }
    for (y, row) in rgba.chunks_exact(size * 4).rev().enumerate() {
        for (x, p) in row.chunks_exact(4).enumerate() {
            data.extend([p[2], p[1], p[0], p[3]]);
            if p[3] == 0 {
                mask[y * stride + x / 8] |= 128 >> (x % 8);
            }
        }
    }
    data.extend(mask);
    data
}
fn main() {
    assert!(Path::new("assets").is_dir(), "run from Redline root");
    let mut ico = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
    let mut frames = Vec::new();
    for &s in SIZES {
        let bytes = frame(s, &render(s));
        ico.extend([s as u8, s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((bytes.len() as u32).to_le_bytes());
        ico.extend(((6 + 16 * SIZES.len() + frames.len()) as u32).to_le_bytes());
        frames.extend(bytes);
    }
    ico.extend(frames);
    fs::write("assets/app.ico", ico).unwrap();
    let mut art = [10, 10, 12, 255].repeat(516 * 184);
    let mut stamp = |left: usize, top: usize, s: usize, image: Vec<u8>| {
        for (i, p) in image.chunks_exact(4).enumerate() {
            let idx = 4 * ((top + i / s) * 516 + left + i % s);
            for c in 0..3 {
                art[idx + c] = ((p[c] as u32 * p[3] as u32
                    + art[idx + c] as u32 * (255 - p[3] as u32))
                    / 255) as u8;
            }
        }
    };
    stamp(28, 28, 128, render(128));
    for (x, s) in [(196, 16), (244, 20), (296, 24), (352, 32), (420, 48)] {
        stamp(x, 58 - s / 2, s, render(s));
        let mut data = Vec::new();
        for j in 0..s {
            for i in 0..s {
                data.extend(battery_art::pixel(
                    [10, 38, 65, 98, 85][match s {
                        16 => 0,
                        20 => 1,
                        24 => 2,
                        32 => 3,
                        _ => 4,
                    }],
                    s == 48,
                    s,
                    i,
                    j,
                ));
            }
        }
        stamp(x, 125 - s / 2, s, data);
    }
    fs::create_dir_all("target/astra").unwrap();
    fs::write("target/astra/icon-preview.png", png_bytes(516, 184, &art)).unwrap();
}
