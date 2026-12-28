// Render at the actual taskbar scale, using the same clipped corners as navigation.
pub fn pixel(percent: u8, charging: bool, size: usize, x: usize, y: usize) -> [u8; 4] {
    let mut sum = [0u32; 3];
    let mut hits = 0;
    let fill = match percent {
        0..=15 => [255u8, 54, 65],
        16..=40 => [255, 170, 40],
        _ => [72, 231, 151],
    };
    let width = (f32::from(percent.min(100)) * 0.10).max(if percent == 0 { 0. } else { 1.75 });
    for j in 0..4 {
        for i in 0..4 {
            let u = (x as f32 + (i as f32 + 0.5) / 4.) * 16. / size as f32;
            let v = (y as f32 + (j as f32 + 0.5) / 4.) * 16. / size as f32;
            let terminal = u >= 14. && (6.0..10.).contains(&v);
            let body = u < 14. && (3.0..13.).contains(&v) && (5.0..=25.).contains(&(u + v));
            if !body && !terminal {
                continue;
            }
            let inside = (1.0..13.).contains(&u)
                && (4.0..12.).contains(&v)
                && (6.5..=23.5).contains(&(u + v));
            let charge = (2.0..2. + width).contains(&u) && (5.0..11.).contains(&v);
            let bolt = charging
                && if v < 8.6 {
                    v >= 4.6 && u >= 4.3 + (8.6 - v) * 0.8 && u < 8.5 - (v - 4.6) * 0.38
                } else {
                    v < 11.7 && u >= 6.8 - (v - 8.6) * 0.43 && u < 10.2 - (v - 8.6) * 1.42
                };
            let color = if !inside {
                [255, 48, 65]
            } else if bolt {
                [255, 255, 255]
            } else if charge {
                fill
            } else {
                [0; 3]
            };
            hits += 1;
            for c in 0..3 {
                sum[c] += u32::from(color[c]);
            }
        }
    }
    let [r, g, b] = sum.map(|v| ((v + hits / 2) / hits.max(1)) as u8);
    [r, g, b, ((hits * 255 + 8) / 16) as u8]
}
