use super::Device;
use crate::Result;

pub const MAX_LAYOUTS: usize = 4;
pub const MAX_LEDS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    All,
    Center,
    Perimeter,
    Extra,
}

pub struct Point {
    pub x: i32,
    pub y: i32,
    pub zone: Zone,
}

pub struct Manifest {
    pub model: Model,
    pub default_count: usize,
    pub layouts: Vec<Vec<Point>>,
}

pub struct Model {
    pub id: String,
    pub accepts_legacy: bool,
}

pub fn valid_model_id(id: &str) -> bool {
    (1..=48).contains(&id.len()) &&
        id.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

const INVALID: &str = "The AIO module returned an incompatible layout.";

pub fn manifest() -> Result<Manifest> {
    let backend = Device::Pump.module()?;
    let mut reply = [0; 54 + MAX_LAYOUTS * (1 + MAX_LEDS * 5)];
    let size = backend.call(1, &[], &mut reply)?;
    decode_manifest(&reply[..size])
}

fn decode_manifest(data: &[u8]) -> Result<Manifest> {
    // Version one uses the shared Commander transport (binding 1).
    let [1, 1, default, layout_count, legacy, id_len, rest @ ..] = data else {
        return Err(INVALID.into());
    };
    if !(1..=MAX_LAYOUTS).contains(&usize::from(*layout_count)) {
        return Err(INVALID.into());
    }
    let (model, mut rest) = rest.split_at_checked(usize::from(*id_len)).ok_or(INVALID)?;
    let id = std::str::from_utf8(model)?;
    if !valid_model_id(id) || *legacy > 1 {
        return Err(INVALID.into());
    }
    let mut layouts: Vec<Vec<Point>> = Vec::new();
    for _ in 0..*layout_count {
        let (&count, bytes) = rest.split_first().ok_or(INVALID)?;
        let count = usize::from(count);
        if !(1..=MAX_LEDS).contains(&count) || layouts.iter().any(|entry| entry.len() == count) {
            return Err(INVALID.into());
        }
        let (points, suffix) = bytes.split_at_checked(count * 5).ok_or(INVALID)?;
        rest = suffix;
        let mut layout = Vec::with_capacity(count);
        for record in points.as_chunks::<5>().0 {
            let x = i32::from(u16::from_le_bytes([record[0], record[1]]));
            let y = i32::from(u16::from_le_bytes([record[2], record[3]]));
            let zone = match record[4] {
                0 => Zone::All,
                1 => Zone::Center,
                2 => Zone::Perimeter,
                3 => Zone::Extra,
                _ => return Err(INVALID.into()),
            };
            if !(14..=440).contains(&x) || !(14..=355).contains(&y) {
                return Err(INVALID.into());
            }
            layout.push(Point { x, y, zone });
        }
        layouts.push(layout);
    }
    let default_count = usize::from(*default);
    if !rest.is_empty() || !layouts.iter().any(|entry| entry.len() == default_count) {
        return Err(INVALID.into());
    }
    Ok(Manifest { model: Model { id: id.to_owned(), accepts_legacy: *legacy == 1 }, default_count, layouts })
}

pub fn verify_frame(firmware: [u8; 3], ports: [usize; 7], frame_len: usize) -> Result<()> {
    let backend = Device::Pump.module()?;
    let mut input = Vec::with_capacity(19);
    input.extend(firmware);
    for count in ports.into_iter().chain([frame_len]) {
        input.extend(u16::try_from(count)?.to_le_bytes());
    }
    backend.call(2, &input, &mut [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_rejects_unknown_transport_and_invalid_geometry() {
        let mut bytes = [1, 1, 1, 1, 0, 3, b'a', b'i', b'o', 1, 50, 0, 60, 0, 3];
        let manifest = decode_manifest(&bytes).unwrap();
        assert_eq!(manifest.default_count, 1);
        assert_eq!(manifest.layouts[0][0].zone, Zone::Extra);
        bytes[1] = 2;
        assert!(decode_manifest(&bytes).is_err());
        bytes[1] = 1;
        bytes[10] = 2;
        assert!(decode_manifest(&bytes).is_err());
    }
}
