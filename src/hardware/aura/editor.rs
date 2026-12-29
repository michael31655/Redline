//! Offline layout data is copied once per editor. Sensor status arrives
//! independently on the existing discovery worker.
use super::Device;
use crate::Result;

#[derive(Debug, PartialEq)]
pub(crate) struct Layout {
    pub detail: String,
    pub group: String,
    pub owner: String,
    pub hint: String,
    pub unavailable: String,
    pub zones: Vec<Zone>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Zone {
    pub slot: usize,
    pub caption: String,
    pub picker: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Unavailable,
    Ready,
    Unknown,
    Connected,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unavailable => "Unavailable",
            Self::Ready => "Ready",
            Self::Unknown => "Unknown",
            Self::Connected => "Connected",
        }
    }
}

pub(super) fn decode_status(data: [u8; 4]) -> Result<[Status; 4]> {
    let mut states = [Status::Unavailable; 4];
    for (index, byte) in data.into_iter().enumerate() {
        states[index] = match (index, byte) {
            (_, 0) => Status::Unavailable,
            (0, 1) => Status::Ready,
            (1.., 2) => Status::Unknown,
            (1.., 3) => Status::Connected,
            _ => return Err("Incompatible board status.".into()),
        };
    }
    Ok(states)
}

pub(crate) fn layout() -> Result<Layout> {
    let module = Device::Aura.module()?;
    let mut bytes = [0; 512];
    let size = module.call(8, &[], &mut bytes)?;
    decode(&bytes[..size])
}

const INVALID: &str = "Incompatible motherboard editor data.";

fn label(input: &mut &[u8], maximum: usize) -> Result<String> {
    let (&len, rest) = input.split_first().ok_or(INVALID)?;
    if !(1..=maximum).contains(&usize::from(len)) {
        return Err(INVALID.into());
    }
    let (bytes, tail) = rest.split_at_checked(usize::from(len)).ok_or(INVALID)?;
    let name = std::str::from_utf8(bytes)?;
    if name.trim().is_empty() || name.chars().any(char::is_control) {
        return Err(INVALID.into());
    }
    *input = tail;
    Ok(name.to_owned())
}

fn decode(data: &[u8]) -> Result<Layout> {
    let [1, count @ 1..=4, rest @ ..] = data else {
        return Err(INVALID.into());
    };
    let mut bytes = rest;
    let mut layout = Layout {
        detail: label(&mut bytes, 96)?,
        group: label(&mut bytes, 32)?,
        owner: label(&mut bytes, 24)?,
        hint: label(&mut bytes, 112)?,
        unavailable: label(&mut bytes, 96)?,
        zones: Vec::with_capacity(usize::from(*count)),
    };
    for _ in 0..*count {
        let (&slot, tail) = bytes.split_first().ok_or(INVALID)?;
        let slot = usize::from(slot);
        if !matches!(slot, 0 | 4..=6) || layout.zones.iter().any(|zone| zone.slot == slot) {
            return Err(INVALID.into());
        }
        bytes = tail;
        let caption = label(&mut bytes, 24)?;
        let picker = label(&mut bytes, 48)?;
        if layout
            .zones
            .iter()
            .any(|z| z.caption == caption || z.picker == picker)
        {
            return Err(INVALID.into());
        }
        layout.zones.push(Zone {
            slot,
            caption,
            picker,
        });
    }
    if !bytes.is_empty() {
        return Err(INVALID.into());
    }
    Ok(layout)
}

#[cfg(test)]
pub(crate) fn fixture(slots: &[u8]) -> Layout {
    decode(&fixture_bytes(slots)).unwrap()
}

#[cfg(test)]
fn fixture_bytes(slots: &[u8]) -> Vec<u8> {
    let mut out = vec![1, slots.len() as u8];
    let put = |out: &mut Vec<u8>, name: &str| {
        out.push(name.len() as u8);
        out.extend_from_slice(name.as_bytes());
    };
    for name in [
        "Fixture colors",
        "Output group",
        "Fixture",
        "Fixture detection",
        "Controller unavailable",
    ] {
        put(&mut out, name);
    }
    for slot in slots {
        out.push(*slot);
        put(&mut out, &format!("Output {slot}"));
        put(&mut out, &format!("Choose {slot}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptors_keep_order_and_cannot_claim_other_devices() {
        let layout = fixture(&[6, 0, 4]);
        assert_eq!(
            layout
                .zones
                .iter()
                .map(|zone| zone.slot)
                .collect::<Vec<_>>(),
            [6, 0, 4]
        );
        for slots in [
            &[][..],
            &[1],
            &[2],
            &[3],
            &[7],
            &[0, 0],
            &[4, 5, 5],
            &[0, 4, 5, 6, 7],
        ] {
            assert!(decode(&fixture_bytes(slots)).is_err());
        }
    }

    #[test]
    fn malformed_labels_versions_and_lengths_fail_closed() {
        let mut bytes = fixture_bytes(&[0, 4, 5, 6]);
        for n in 0..bytes.len() {
            assert!(decode(&bytes[..n]).is_err());
        }
        for (index, value) in [(0, 2), (1, 1), (2, 0), (2, 97), (3, 255), (3, 0), (3, 10)] {
            let mut bad = bytes.clone();
            bad[index] = value;
            assert!(decode(&bad).is_err());
        }
        bytes.push(0);
        assert!(decode(&bytes).is_err());
    }

    #[test]
    fn only_explicit_header_detection_is_connected() {
        use Status::*;
        assert_eq!(
            decode_status([1, 2, 0, 3]).unwrap(),
            [Ready, Unknown, Unavailable, Connected]
        );
        for bad in [[3, 0, 0, 0], [2, 0, 0, 0], [1, 1, 0, 0], [0, 4, 2, 3]] {
            assert!(decode_status(bad).is_err());
        }
    }
}
