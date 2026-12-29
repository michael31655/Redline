//! Decode one bounded, hardware-free reply when the editor opens. Both
//! the map and the onboard pickers must use this exact snapshot.
use super::{
    wire::{naga_assignable, BUTTON_MAP, DEFAULT_DPI_PAIR},
    Backend, Result,
};

#[derive(Debug, Default, PartialEq)]
pub struct ButtonMap {
    pub top: Vec<Callout>,
    pub plates: Vec<Vec<SideKey>>,
    pub choices: Vec<(u8, String)>,
}

#[derive(Debug, PartialEq)]
pub struct Callout {
    pub label: String,
    pub right: bool,
    pub row: i32,
    pub anchor: [i32; 2],
    pub code: Option<u32>,
    source: Option<u8>,
}

#[derive(Debug, PartialEq)]
pub struct SideKey {
    pub rect: [i32; 4],
    pub code: Option<u32>,
    source: u8,
}

impl ButtonMap {
    pub fn count(&self, view: usize) -> usize {
        if view == 0 {
            self.top.len()
        } else {
            self.plates.get(view - 1).map_or(0, Vec::len)
        }
    }

    pub fn source(&self, view: usize, index: usize) -> Option<u8> {
        if view == 0 {
            return self.top.get(index)?.source;
        }
        Some(self.plates.get(view - 1)?.get(index)?.source)
    }
}

pub fn naga_button_map() -> Result<ButtonMap> {
    let mut data = [0; 2048];
    let len = Backend::load()?.call(BUTTON_MAP, &[], &mut data)?;
    decode(&data[..len])
}

const INVALID: &str = "Incompatible mouse button map.";
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (value, tail) = self.0.split_first_chunk().ok_or(INVALID)?;
        self.0 = tail;
        Ok(*value)
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.take::<1>()?[0])
    }

    fn label(&mut self) -> Result<String> {
        let len = self.byte()?;
        if !(1..=48).contains(&len) {
            return Err(INVALID.into());
        }
        let (label, rest) = self.0.split_at_checked(usize::from(len)).ok_or(INVALID)?;
        let text = std::str::from_utf8(label)?;
        if text.trim().is_empty() || text.chars().any(char::is_control) {
            return Err(INVALID.into());
        }
        self.0 = rest;
        Ok(text.to_owned())
    }
}

fn decode(data: &[u8]) -> Result<ButtonMap> {
    let mut input = Reader(data);
    let [version, top] = input.take()?;
    if version != 1 || !(1..=10).contains(&top) {
        return Err(INVALID.into());
    }
    let mut map = ButtonMap::default();
    let mut assigned = [false; 256];
    let mut assign = |source: u8| -> Result<()> {
        if !naga_assignable(source) || std::mem::replace(&mut assigned[usize::from(source)], true) {
            return Err(INVALID.into());
        }
        Ok(())
    };
    for _ in 0..top {
        let [right, row, x, y, code, source] = input.take()?;
        let anchor = [i32::from(x), i32::from(y)];
        if right > 1
            || row > 4
            || !(1..176).contains(&x)
            || y == 0
            || !matches!(code, 0..=3 | 6..=9)
            || (source != 0 && !matches!(code, 3 | 8 | 9))
            || map.top.iter().any(|other| {
                (other.right == (right == 1) && other.row == i32::from(row))
                    || other.anchor == anchor
                    || other.code == Some(u32::from(code))
            })
        {
            return Err(INVALID.into());
        }
        if source != 0 {
            assign(source)?;
        }
        map.top.push(Callout {
            right: right == 1,
            row: row.into(),
            anchor,
            code: (code != 0).then_some(code.into()),
            source: (source != 0).then_some(source),
            label: input.label()?,
        });
    }
    let views = input.byte()?;
    if views > 3 {
        return Err(INVALID.into());
    }
    for _ in 0..views {
        let count = input.byte()?;
        if !(1..=12).contains(&count)
            || map
                .plates
                .iter()
                .any(|plate| plate.len() == usize::from(count))
        {
            return Err(INVALID.into());
        }
        let mut keys: Vec<SideKey> = Vec::new();
        for _ in 0..count {
            let [source, code] = input.take()?;
            assign(source)?;
            let bytes: [u8; 8] = input.take()?;
            let [x, y, w, h] =
                [0, 2, 4, 6].map(|i| i32::from(u16::from_le_bytes([bytes[i], bytes[i + 1]])));
            if !matches!(code, 0 | 4 | 5)
                || (code != 0 && code != source)
                || w == 0
                || h == 0
                || x + w > 282
                || y + h > 232
                || keys.iter().any(|other| {
                    let [l, t, width, height] = other.rect;
                    x < l + width && x + w > l && y < t + height && y + h > t
                })
            {
                return Err(INVALID.into());
            }
            keys.push(SideKey {
                source,
                code: (code != 0).then_some(code.into()),
                rect: [x, y, w, h],
            });
        }
        map.plates.push(keys);
    }
    let choices = input.byte()?;
    if choices < 2 {
        return Err(INVALID.into());
    }
    let mut offered = [false; 256];
    for _ in 0..choices {
        let id = input.byte()?;
        if !naga_assignable(id) || std::mem::replace(&mut offered[usize::from(id)], true) {
            return Err(INVALID.into());
        }
        map.choices.push((id, input.label()?));
    }
    // The first pair are the preselected physical stage controls. A damaged
    // descriptor must not silently redirect the defaults to unrelated buttons.
    if (map.choices[0].0, map.choices[1].0) != DEFAULT_DPI_PAIR
        || !input.0.is_empty()
        || assigned
            .iter()
            .zip(offered)
            .any(|(&used, listed)| used && !listed)
    {
        return Err(INVALID.into());
    }
    Ok(map)
}

#[cfg(test)]
pub fn fixture() -> ButtonMap {
    decode(&super::button_map::encode()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_trinity_views_match_onboard_targets() {
        let map = fixture();
        assert_eq!([0, 1, 2, 3, 4].map(|i| map.count(i)), [9, 2, 7, 12, 0]);
        assert_eq!(
            map.choices,
            super::super::button_map::naga_physical_buttons()
        );
        for view in 0..=4 {
            for i in 0..=12 {
                assert_eq!(
                    map.source(view, i),
                    super::super::button_map::naga_map_source(view, i)
                );
            }
        }
    }

    #[test]
    fn reject_duplicate_side_keys_overlaps_and_ambiguous_defaults() {
        let data = super::super::button_map::encode();
        let mut input = Reader(&data[2..]);
        for _ in 0..data[1] {
            input.take::<6>().unwrap();
            input.label().unwrap();
        }
        let views = input.byte().unwrap();
        let first = data.len() - input.0.len() + 1;
        for _ in 0..views {
            let count = usize::from(input.byte().unwrap());
            input.0 = &input.0[count * 10..];
        }
        let previous = data.len() - input.0.len() + 1;
        let next = previous + 2 + usize::from(data[previous + 1]);
        let mut bad = data.clone();
        bad.swap(previous, next);
        assert!(decode(&bad).is_err());
        for (offset, value) in [
            (first + 10, data[first]),
            (first + 12, data[first + 2]),
            (first + 3, 255),
            (first + 1, 1),
            (next, data[previous]),
        ] {
            let mut bad = data.clone();
            bad[offset] = value;
            assert!(decode(&bad).is_err());
        }
    }

    #[test]
    fn malformed_metadata_never_becomes_a_map() {
        let bytes = super::super::button_map::encode();
        for i in 0..bytes.len() {
            assert!(decode(&bytes[..i]).is_err());
        }
        for (i, b) in [
            (0, 2),
            (1, 11),
            (2, 2),
            (3, 5),
            (4, 176),
            (5, 0),
            (6, 255),
            (7, 3),
            (8, 255),
            (9, 0),
        ] {
            let mut bad = bytes.clone();
            bad[i] = b;
            assert!(decode(&bad).is_err());
        }
        let mut extra = bytes;
        extra.push(0);
        assert!(decode(&extra).is_err());
    }
}
