use super::{loader, Backend, Device, Module};
use crate::{Color, Result};
use std::sync::Mutex;

#[cfg(test)]
#[path = "../../hardware/firefly/src/model.rs"]
mod model;
#[path = "../../hardware/firefly/src/wire.rs"]
mod wire;
pub(crate) use wire::Ink;

const INVALID: &str = "Invalid mousepad layout. Use the matching mousepad module.";
static REPORTS: Mutex<()> = Mutex::new(());
type Command = unsafe extern "C" fn(u32, u32, *mut u8, u32) -> u32;

fn command(module: &Module) -> Result<loader::Entry> {
    let Backend::Library(library) = &module.0 else {
        return Err(INVALID.into());
    };
    library.entry(c"redline_firefly_v1")
}

pub fn dispatch(color: Option<Color>) -> Result<()> {
    let _transaction = REPORTS
        .lock()
        .map_err(|_| "Mousepad report access was interrupted.")?;
    let module = Device::Firefly.module()?;
    let call = unsafe { std::mem::transmute::<loader::Entry, Command>(command(&module)?) };
    let rgb = u32::from_le_bytes(color.map_or([0; 4], |[red, green, blue]| [red, green, blue, 0]));
    let mut message = [0; 256];
    let status = unsafe {
        call(
            u32::from(color.is_some()),
            rgb,
            message.as_mut_ptr(),
            message.len() as u32,
        )
    };
    loader::result(status, &message)
}

#[derive(Debug, PartialEq)]
pub struct Layout {
    pub vendor: u16,
    pub product: u16,
    pub name: String,
    pub owner: String,
    pub detail: String,
    pub glow: i32,
    pub layers: Vec<Layer>,
}

#[derive(Debug, PartialEq)]
pub struct Layer {
    pub bounds: [i32; 4],
    pub shape: Shape,
    pub fill: Ink,
    pub edge: Ink,
}

#[derive(Debug, PartialEq)]
pub enum Shape {
    Block,
    Bevel(i32),
    Stripes(i32),
}

pub fn layout() -> Result<Layout> {
    let module = Device::Firefly.module()?;
    command(&module)?;
    let mut bytes = [0; 512];
    let size = module.call(wire::METADATA, &[], &mut bytes)?;
    decode(&bytes[..size])
}

fn label(data: &mut &[u8], max: usize) -> Result<String> {
    let (&len, rest) = data.split_first().ok_or(INVALID)?;
    let (label, rest) = rest.split_at_checked(usize::from(len)).ok_or(INVALID)?;
    let label = std::str::from_utf8(label)?;
    if label.trim().is_empty() || label.len() > max || label.chars().any(char::is_control) {
        return Err(INVALID.into());
    }
    *data = rest;
    Ok(label.to_owned())
}

fn ink(value: u8) -> Result<Ink> {
    [
        Ink::Outline,
        Ink::Edge,
        Ink::Field,
        Ink::Surface,
        Ink::Light,
        Ink::Dim,
    ]
    .get(usize::from(value))
    .copied()
    .ok_or_else(|| INVALID.into())
}

fn decode(bytes: &[u8]) -> Result<Layout> {
    let &[wire::VERSION, a, b, c, d, ref rest @ ..] = bytes else {
        return Err(INVALID.into());
    };
    let vendor = u16::from_le_bytes([a, b]);
    let product = u16::from_le_bytes([c, d]);
    if vendor == 0 || product == 0 {
        return Err(INVALID.into());
    }
    let mut data = rest;
    let name = label(&mut data, 48)?;
    let owner = label(&mut data, 24)?;
    let detail = label(&mut data, 96)?;
    let &[glow @ 1..=190, count @ 1..=24, ref body @ ..] = data else {
        return Err(INVALID.into());
    };
    let (records, remainder) = body.as_chunks::<11>();
    if !remainder.is_empty() || records.len() != usize::from(count) {
        return Err(INVALID.into());
    }
    let mut layers = Vec::with_capacity(records.len());
    for record in records {
        let bounds = std::array::from_fn(|i| {
            i32::from(i16::from_le_bytes([record[2 * i], record[2 * i + 1]]))
        });
        let [x, y, w, h] = bounds;
        if x < -260 || y < -117 || w <= 0 || h <= 0 || x + w > 260 || y + h > 117 {
            return Err(INVALID.into());
        }
        let shape = match record[8] {
            0 => Shape::Block,
            wire::STRIPES if h == 10 && (8..=26).contains(&w) && (w - 2) % 6 == 0 => {
                Shape::Stripes((w - 2) / 6)
            }
            cut if i32::from(cut) * 2 <= w.min(h) => Shape::Bevel(i32::from(cut)),
            _ => return Err(INVALID.into()),
        };
        layers.push(Layer {
            bounds,
            shape,
            fill: ink(record[9])?,
            edge: ink(record[10])?,
        });
    }
    if !layers.iter().any(|layer| layer.fill == Ink::Light) {
        return Err(INVALID.into());
    }
    Ok(Layout {
        vendor,
        product,
        name,
        owner,
        detail,
        glow: i32::from(glow),
        layers,
    })
}

#[cfg(test)]
pub(crate) fn fixture() -> Layout {
    decode(&model::encode()).unwrap()
}

#[test]
fn reject_malformed_mousepad_art_and_inventory() {
    let data = model::encode();
    let descriptor = fixture();
    assert_eq!(descriptor.layers.len(), 8);
    assert_eq!(
        (
            descriptor.vendor,
            descriptor.product,
            descriptor.name.as_str()
        ),
        model::INVENTORY
    );
    for len in 0..data.len() {
        assert!(decode(&data[..len]).is_err());
    }
    let offset = data.len() - 11 * descriptor.layers.len();
    for (i, v) in [
        (0, 2),
        (5, 0),
        (6, 0xff),
        (6, 10),
        (offset - 2, 0),
        (offset - 1, 0),
        (offset + 1, 0x80),
        (offset + 4, 0),
        (offset + 8, 100),
        (offset + 9, 99),
        (offset + 10, 99),
        (data.len() - 7, 27),
    ] {
        let mut bad = data.clone();
        bad[i] = v;
        assert!(decode(&bad).is_err(), "invalid field {i}");
    }
    let mut trailing = data;
    trailing.push(0);
    assert!(decode(&trailing).is_err());
}
