use super::{Device, Module};

type Model = (u16, u16, String);

fn decode(bytes: &[u8]) -> Option<Vec<Model>> {
    let [1, count @ 1..=8, rest @ ..] = bytes else { return None };
    let mut rest = rest;
    let mut models = Vec::with_capacity(*count as usize);
    for _ in 0..*count {
        let [a, b, c, d, len @ 1..=64, tail @ ..] = rest else { return None };
        let (text, remaining) = tail.split_at_checked(*len as usize)?;
        let label = std::str::from_utf8(text).ok()?;
        let vid = u16::from_le_bytes([*a, *b]);
        let pid = u16::from_le_bytes([*c, *d]);
        if vid == 0 || label.trim().is_empty() || label.chars().any(char::is_control)
            || models.iter().any(|(v, p, _)| (*v, *p) == (vid, pid))
        {
            return None;
        }
        models.push((vid, pid, label.to_owned()));
        rest = remaining;
    }
    rest.is_empty().then_some(models)
}

fn query(module: crate::Result<Module>, input: &[u8]) -> Option<Vec<Model>> {
    let mut output = [0u8; 2 + 8 * 69];
    let len = module.ok()?.call(33, input, &mut output).ok()?;
    decode(output.get(..len)?)
}

pub fn models() -> Vec<Model> {
    let mut result = Vec::new();
    for device in [Device::Aura, Device::Keyboard, Device::Cooling] {
        if let Some(entries) = query(device.module(), &[]) {
            result.extend(entries);
        }
    }
    if !Device::Cooling.enabled() && Device::Pump.enabled() {
        if let Some(entries) = query(Device::Pump.commander_transport(), &[1]) {
            result.extend(entries);
        }
    }
    result
}

#[test]
fn reject_truncated_ambiguous_or_unsafe_inventory() {
    let valid = [1, 1, 5, 0, 6, 0, 1, b'A'];
    assert_eq!(decode(&valid).unwrap(), [(5, 6, "A".to_string())]);
    for len in 0..valid.len() {
        assert!(decode(&valid[..len]).is_none());
    }
    for (index, bad) in [(0, 2), (1, 0), (1, 9), (2, 0), (6, 0), (6, 65), (7, 255), (7, 10)] {
        let mut bytes = valid;
        bytes[index] = bad;
        assert!(decode(&bytes).is_none());
    }
    let mut duplicate = valid.to_vec();
    duplicate.extend_from_slice(&valid[2..]);
    assert!(decode(&duplicate).is_none());
    duplicate[1] = 2;
    assert!(decode(&duplicate).is_none());
}

#[cfg(test)]
#[path = "../../hardware/inventory.rs"]
mod encoder;

#[test]
fn inventory_roundtrips_and_never_publishes_partial_records() {
    let valid = [(1, 10, "One"), (2, 10, "Two")];
    let mut out = [0xa5; 554];
    let len = encoder::encode(&valid, &mut out).unwrap();
    assert_eq!(decode(&out[..len]).unwrap(), [(1, 10, "One".into()), (2, 10, "Two".into())]);
    for limit in 0..len {
        out.fill(0xa5);
        assert!(encoder::encode(&valid, &mut out[..limit]).is_err());
        assert_eq!(out, [0xa5; 554]);
    }
    for last in [(0, 11, "Invalid"), (1, 10, "Duplicate"), (3, 10, " "), (4, 10, "Bad\n")] {
        assert!(encoder::encode(&[valid[0], last], &mut out).is_err());
        assert_eq!(out, [0xa5; 554]);
    }
    let label = "a".repeat(64);
    let full: [_; 8] = std::array::from_fn(|i| (1, i as u16, label.as_str()));
    assert_eq!(encoder::encode(&full, &mut out).unwrap(), out.len());
    assert_eq!(decode(&out).unwrap().len(), 8);
}
