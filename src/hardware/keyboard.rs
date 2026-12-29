use super::{
    loader::{self, Library},
    Device,
};
use crate::Result;
use std::sync::Mutex;

static REPORTS: Mutex<()> = Mutex::new(());

pub fn dispatch(operation: u32, bytes: &[u8]) -> Result<()> {
    if !Device::Keyboard.enabled() {
        return Err("The keyboard module was omitted during setup.".into());
    }
    let _transaction = REPORTS
        .lock()
        .map_err(|_| "Keyboard report access was interrupted.")?;
    type Backend = unsafe extern "C" fn(u32, *const u8, u32, *mut u8, u32) -> u32;
    let library = Library::load(Device::Keyboard)?;
    let call = unsafe {
        std::mem::transmute::<loader::Entry, Backend>(library.entry(c"redline_keyboard_v1")?)
    };
    let mut message = [0; 256];
    let status = unsafe {
        call(
            operation,
            bytes.as_ptr(),
            bytes.len() as u32,
            message.as_mut_ptr(),
            message.len() as u32,
        )
    };
    loader::result(status, &message)
}

#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct Layout {
    pub name: String,
    pub keys: Vec<Key>,
}

#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct Key {
    pub slot: usize,
    pub label: String,
    pub compact_below: u8,
    pub short: String,
    pub rect: [i32; 4],
}

const INVALID: &str = "Incompatible keyboard layout. Use the matching keyboard module.";
const FRAME_SLOTS: usize = crate::devices::KEY_COUNT;

pub fn layout() -> Result<Layout> {
    let module = Device::Keyboard.module()?;
    let mut buffer = [0; 4096];
    let length = module.call(32, &[], &mut buffer)?;
    decode(&buffer[..length])
}

fn name(bytes: &mut &[u8], limit: usize) -> Result<String> {
    let (&len, tail) = bytes.split_first().ok_or(INVALID)?;
    if !(1..=limit).contains(&usize::from(len)) {
        return Err(INVALID.into());
    }
    let (field, remaining) = tail.split_at_checked(usize::from(len)).ok_or(INVALID)?;
    let field = std::str::from_utf8(field)?;
    if field.trim().is_empty() || field.chars().any(char::is_control) {
        return Err(INVALID.into());
    }
    *bytes = remaining;
    Ok(field.to_owned())
}

fn decode(bytes: &[u8]) -> Result<Layout> {
    let mut bytes = bytes.strip_prefix(&[1]).ok_or(INVALID)?;
    let model = name(&mut bytes, 64)?;
    let (&count, mut bytes) = bytes.split_first().ok_or(INVALID)?;
    if !(1..=FRAME_SLOTS).contains(&usize::from(count)) {
        return Err(INVALID.into());
    }
    let mut keys: Vec<Key> = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let (header, tail) = bytes.split_first_chunk::<9>().ok_or(INVALID)?;
        bytes = tail;
        let slot = usize::from(header[0]);
        let [x, y, w, h] =
            [1, 3, 5, 7].map(|i| i32::from(u16::from_le_bytes([header[i], header[i + 1]])));
        if slot >= FRAME_SLOTS
            || w == 0
            || h == 0
            || x + w > 1128
            || y + h > 273
            || keys.iter().any(|other| {
                let [l, t, width, height] = other.rect;
                slot == other.slot || (x < l + width && x + w > l && y < t + height && y + h > t)
            })
        {
            return Err(INVALID.into());
        }
        let label = name(&mut bytes, 16)?;
        let (&compact_below, tail) = bytes.split_first().ok_or(INVALID)?;
        bytes = tail;
        keys.push(Key {
            slot,
            label,
            compact_below,
            short: name(&mut bytes, 16)?,
            rect: [x, y, w, h],
        });
    }
    if !bytes.is_empty() {
        return Err(INVALID.into());
    }
    Ok(Layout { name: model, keys })
}

#[cfg(test)]
#[path = "../../hardware/keyboard/src/identity.rs"]
mod identity;
#[cfg(test)]
#[path = "../../hardware/keyboard/src/layout.rs"]
mod sample;

#[cfg(test)]
pub(crate) fn fixture() -> Layout {
    decode(&sample::encode()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k70_keys_preserve_addresses_and_editor_geometry() {
        let layout = fixture();
        assert_eq!(layout.name, "Corsair K70 RGB MK.2");
        assert_eq!(layout.keys.len(), 112);
        for (label, slot, rect) in [
            ("Profile", 0x7d, [6, 6, 108, 32]),
            ("N+", 0x80, [1069, 117, 45, 69]),
            ("N.", 0x8d, [1020, 228, 45, 32]),
        ] {
            let key = layout.keys.iter().find(|key| key.label == label).unwrap();
            assert_eq!((key.slot, key.rect), (slot, rect));
        }
    }

    #[test]
    fn reject_bad_layouts_before_creating_any_key_controls() {
        let good = [
            1, 1, b'K', 2, 0, 0, 0, 0, 0, 45, 0, 32, 0, 1, b'A', 34, 1, b'A', 1, 49, 0, 0, 0, 45,
            0, 32, 0, 1, b'B', 34, 1, b'B',
        ];
        assert_eq!(decode(&good).unwrap().keys.len(), 2);
        for end in 0..good.len() {
            assert!(decode(&good[..end]).is_err());
        }
        for (offset, value) in [
            (0, 2),
            (1, 0),
            (2, 0),
            (3, 0),
            (3, 1),
            (4, 144),
            (6, 255),
            (8, 255),
            (9, 0),
            (11, 0),
            (14, 255),
            (18, 0),
            (19, 44),
            (31, 0),
        ] {
            let mut bad = good;
            bad[offset] = value;
            assert!(decode(&bad).is_err(), "offset {offset}");
        }
    }
}
