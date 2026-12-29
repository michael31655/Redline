use super::{wire::*, Backend, Result};
use std::sync::OnceLock;

const INVALID: &str = "Invalid mouse description. Use the matching mouse module.";
struct Cached {
    model: MouseModel,
    bytes: [u8; MODEL_BYTES],
    size: usize,
}

static CACHED: OnceLock<Cached> = OnceLock::new();

#[derive(Clone, Debug, PartialEq)]
pub struct MouseModel {
    pub vendor: u16,
    pub product: u16,
    pub name: String,
    pub owner: String,
    pub min: u16,
    pub max: u16,
    pub count: usize,
    pub initial: usize,
    pub defaults: [u16; DPI_SLOTS],
    pub markers: u8,
    pub pair: (u8, u8),
    allowed: [u8; 32],
}

impl MouseModel {
    pub fn assignable(&self, id: u8) -> bool {
        self.allowed[usize::from(id / 8)] & (1 << (id % 8)) != 0
    }

    pub fn validate(&self, dpi: u16) -> Result<u16> {
        if !(self.min..=self.max).contains(&dpi) {
            return Err(format!("DPI must be between {} and {}", self.min, self.max).into());
        }
        Ok(dpi)
    }

    fn decode(data: &[u8]) -> Result<Self> {
        let &[MODEL_VERSION, count, initial, markers, previous, next, ref tail @ ..] = data else {
            return Err(INVALID.into());
        };
        if !(1..=DPI_SLOTS as u8).contains(&count)
            || initial >= count
            || !(1..=MAX_MARKERS).contains(&markers)
            || previous == next
        {
            return Err(INVALID.into());
        }
        let (numbers, tail) = tail.split_first_chunk::<18>().ok_or(INVALID)?;
        let [vendor, product, min, max, a, b, c, d, e] = numbers
            .as_chunks::<2>()
            .0
            .try_into()
            .map(|values: [[u8; 2]; 9]| values.map(u16::from_le_bytes))?;
        let defaults = [a, b, c, d, e];
        if vendor == 0
            || product == 0
            || min == 0
            || min >= max
            || max > i16::MAX as u16
            || defaults
                .iter()
                .take(count as usize)
                .any(|v| !(min..=max).contains(v))
        {
            return Err(INVALID.into());
        }
        let (allowed, mut rest) = tail.split_first_chunk().ok_or(INVALID)?;
        let mut label = |max: usize| -> Result<String> {
            let (&len, tail) = rest.split_first().ok_or(INVALID)?;
            let (bytes, tail) = tail.split_at_checked(len as usize).ok_or(INVALID)?;
            let text = std::str::from_utf8(bytes)?;
            if text.trim().is_empty() || text.len() > max || text.chars().any(char::is_control) {
                return Err(INVALID.into());
            }
            rest = tail;
            Ok(text.into())
        };
        let model = Self {
            vendor,
            product,
            min,
            max,
            count: count.into(),
            initial: initial.into(),
            markers,
            pair: (previous, next),
            defaults,
            allowed: *allowed,
            name: label(48)?,
            owner: label(22)?,
        };
        if !rest.is_empty()
            || model.assignable(0)
            || !model.assignable(previous)
            || !model.assignable(next)
        {
            return Err(INVALID.into());
        }
        Ok(model)
    }
}

pub(super) fn verify(backend: &Backend) -> Result<()> {
    let mut bytes = [0; MODEL_BYTES];
    let size = backend.call(MODEL, &[], &mut bytes)?;
    let mut ids = [0; 4];
    if size < 10 || backend.call(RAW_ID, &[], &mut ids)? != ids.len() || ids != bytes[6..10] {
        return Err(INVALID.into());
    }
    remember(bytes, size)?;
    Ok(())
}

fn remember(bytes: [u8; MODEL_BYTES], size: usize) -> Result<&'static MouseModel> {
    if CACHED.get().is_none() {
        let model = MouseModel::decode(&bytes[..size])?;
        let _ = CACHED.set(Cached { model, bytes, size });
    }
    let cached = CACHED.get().ok_or(INVALID)?;
    if bytes[..size] != cached.bytes[..cached.size] {
        return Err("Mouse module changed. Restart Redline before using it.".into());
    }
    Ok(&cached.model)
}

pub fn mouse_model() -> Result<&'static MouseModel> {
    if let Some(cached) = CACHED.get() {
        return Ok(&cached.model);
    }
    #[cfg(test)]
    if use_fixture() {
        let mut bytes = [0; MODEL_BYTES];
        let n = super::model::plan(MODEL, &[], &mut bytes)?;
        return remember(bytes, n);
    }
    Backend::load()?;
    CACHED
        .get()
        .map(|cached| &cached.model)
        .ok_or_else(|| INVALID.into())
}

#[cfg(test)]
fn use_fixture() -> bool {
    std::env::var_os("REDLINE_TEST_MODULE_FIXTURE").is_none()
}

pub(super) fn plan<const N: usize>(op: u32, input: &[u8]) -> Result<[u8; N]> {
    let mut out = [0; N];
    #[cfg(test)]
    if use_fixture() {
        if super::model::plan(op, input, &mut out)? != N {
            return Err(INVALID.into());
        }
        return Ok(out);
    }
    if Backend::load()?.call(op, input, &mut out)? != N {
        return Err(INVALID.into());
    }
    Ok(out)
}

#[test]
fn reject_invalid_mouse_descriptions() {
    let mut bytes = [0; MODEL_BYTES];
    let n = super::model::plan(MODEL, &[], &mut bytes).unwrap();
    let model = MouseModel::decode(&bytes[..n]).unwrap();
    assert_eq!(
        (model.min, model.max, model.count, model.initial),
        (100, 16000, 5, 2)
    );
    for len in 0..n {
        assert!(MouseModel::decode(&bytes[..len]).is_err());
    }
    for (i, value) in [
        (0, 0),
        (1, 0),
        (1, 6),
        (2, 5),
        (3, 13),
        (4, bytes[5]),
        (4, 1),
        (10, 0),
        (13, 255),
        (15, 255),
        (24, 1),
        (56, 0),
        (57, 10),
    ] {
        let mut bad = bytes;
        bad[i] = value;
        assert!(MouseModel::decode(&bad[..n]).is_err(), "field {i}");
    }
    assert!(MouseModel::decode(&bytes[..n + 1]).is_err());
}
