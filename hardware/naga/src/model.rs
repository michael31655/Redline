use super::wire::*;

pub const VID: u16 = 0x1532;
pub const PID: u16 = 0x0067;
pub const DEFAULT_DPI_PAIR: (u8, u8) = (0x0c, 0x0b);
const DEFAULTS: [u16; DPI_SLOTS] = [800, 1800, 4500, 9000, 16000];
const COUNT: usize = 5;
const INITIAL: usize = 2;
const MARKERS: u8 = MAX_MARKERS;
pub const MIN_DPI: u16 = 100;
pub const MAX_DPI: u16 = 16_000;

pub fn naga_assignable(source: u8) -> bool {
    matches!(source, 3..=5 | 0x0b..=0x0c | 0x34..=0x35 | 0x40..=0x4b | 0x50..=0x56)
}

pub fn valid_axes(x: u16, y: u16) -> bool {
    [x, y]
        .iter()
        .all(|value| (MIN_DPI..=MAX_DPI).contains(value))
}

pub fn valid_stages(data: &[u8]) -> bool {
    data.len() == 38
        && data[0] == 1
        && (1..=COUNT as u8).contains(&data[2])
        && (1..=data[2]).contains(&data[1])
        && data[3..]
            .as_chunks::<7>()
            .0
            .iter()
            .take(data[2] as usize)
            .all(|s| {
                valid_axes(
                    u16::from_be_bytes([s[1], s[2]]),
                    u16::from_be_bytes([s[3], s[4]]),
                )
            })
}

pub fn valid_batch(data: &[u8]) -> bool {
    let (entries, rest) = data.as_chunks::<10>();
    !entries.is_empty()
        && rest.is_empty()
        && data.len() <= MAX_BATCH
        && entries.iter().enumerate().all(|(i, e)| {
            (1..=2).contains(&e[0])
                && naga_assignable(e[1])
                && e[2] == 0
                && e[4] <= 5
                && !entries[..i].iter().any(|prev| prev[..2] == e[..2])
        })
}

fn describe(out: &mut [u8]) -> Result<usize, &'static str> {
    out[..6].copy_from_slice(&[
        MODEL_VERSION,
        COUNT as u8,
        INITIAL as u8,
        MARKERS,
        DEFAULT_DPI_PAIR.0,
        DEFAULT_DPI_PAIR.1,
    ]);
    for (pair, value) in out[6..24]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip([VID, PID, MIN_DPI, MAX_DPI].into_iter().chain(DEFAULTS))
    {
        *pair = value.to_le_bytes();
    }
    let mask = &mut out[24..56];
    mask.fill(0);
    for id in (1..=u8::MAX).filter(|&id| naga_assignable(id)) {
        mask[usize::from(id / 8)] |= 1 << (id % 8);
    }
    let mut used = 56;
    for label in ["Razer Naga Trinity", "Synapse"] {
        let end = used + 1 + label.len();
        let field = out
            .get_mut(used..end)
            .ok_or("Mouse description buffer too small")?;
        field[0] = label.len() as u8;
        field[1..].copy_from_slice(label.as_bytes());
        used = end;
    }
    Ok(used)
}

fn stages(data: &[u8], out: &mut [u8]) -> Result<(), &'static str> {
    let [count, active, values @ ..] = data else {
        return Err("Missing DPI profile");
    };
    if values.len() != DPI_SLOTS * 2 || !(1..=COUNT as u8).contains(count) || active >= count {
        return Err("Invalid DPI selection");
    }
    let mut result = [0u8; 38];
    result[0] = 1;
    for (index, &bytes) in values
        .as_chunks::<2>()
        .0
        .iter()
        .take(usize::from(*count))
        .enumerate()
    {
        let dpi = u16::from_le_bytes(bytes);
        if dpi == 0 {
            continue;
        }
        result[2] += 1;
        let stage = result[2];
        if index == usize::from(*active) {
            result[1] = stage;
        }
        let start = 3 + usize::from(stage - 1) * 7;
        let [hi, lo] = dpi.to_be_bytes();
        result[start..start + 5].copy_from_slice(&[stage, hi, lo, hi, lo]);
    }
    if !valid_stages(&result) {
        return Err("Invalid DPI stages");
    }
    out.copy_from_slice(&result);
    Ok(())
}

fn snapshot(data: &[u8]) -> bool {
    if data.len() != 78 || !valid_stages(&data[..38]) || !valid_batch(&data[38..]) {
        return false;
    }
    let records = data[38..].as_chunks::<10>().0;
    records.iter().map(|r| r[0]).eq([2, 2, 1, 1])
        && records[0][1] == records[2][1]
        && records[1][1] == records[3][1]
}

pub fn plan(op: u32, input: &[u8], out: &mut [u8]) -> Result<usize, &'static str> {
    match (op, input, out.len()) {
        (MODEL, [], MODEL_BYTES) => return describe(out),
        (PACK_STAGES, data, 38) => stages(data, out)?,
        (CHECK_STAGES, data, 0) if valid_stages(data) => (),
        (CHECK_SNAPSHOT, data, 0) if snapshot(data) => (),
        (DPI_PAIR, &[previous, next], 40)
            if previous != next && naga_assignable(previous) && naga_assignable(next) =>
        {
            for (entry, (slot, source, action)) in out.as_chunks_mut::<10>().0.iter_mut().zip([
                (2, previous, 2),
                (2, next, 1),
                (1, previous, 2),
                (1, next, 1),
            ]) {
                *entry = [slot, source, 0, 6, 1, action, 0, 0, 0, 0];
            }
        }
        (MARKER, &[source, key], 20) if naga_assignable(source) && key < MARKERS => {
            for (entry, slot) in out.as_chunks_mut::<10>().0.iter_mut().zip([2, 1]) {
                *entry = [slot, source, 0, 2, 2, 0, 0x68 + key, 0, 0, 0];
            }
        }
        (CHECK_REPLACEMENT, data, 0)
            if !data.is_empty()
                && data.len() <= usize::from(MARKERS) * 22
                && data.as_chunks::<22>().1.is_empty()
                && data.as_chunks::<22>().0.iter().all(|entry| {
                    let source = entry[0];
                    let records = &entry[2..];
                    entry[1] < MARKERS
                        && valid_batch(records)
                        && records[..2] == [2, source]
                        && records[10..12] == [1, source]
                }) => {}
        (CHECK_PAIR, [previous, next, records @ ..], 1)
            if records.len() == 20
                && valid_batch(records)
                && records[..2] == [1, *previous]
                && records[10..12] == [1, *next] =>
        {
            out[0] = u8::from(records[3..6] == [6, 1, 2] && records[13..16] == [6, 1, 1]);
        }
        _ => return Err("Invalid mouse profile, recovery data or assignment request"),
    }
    Ok(out.len())
}
