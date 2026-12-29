//! Board-specific editor description. Layout queries must never enumerate
//! USB devices, send reports or start the firmware setup path.
use super::protocol::{AuraTopology, Result};

// Indices in the shared profile are permanent. Only display order is flexible.
const ZONES: &[(u8, &str, &str)] = &[
    (0, "Motherboard logo", "ASUS motherboard logo"),
    (4, "ARGB header 1", "ARGB header 1"),
    (5, "ARGB header 2", "ARGB header 2"),
    (6, "ARGB header 3", "ARGB header 3"),
];

pub fn supports(slot: usize) -> bool {
    ZONES.iter().any(|&(id, _, _)| usize::from(id) == slot)
}

pub fn describe(output: &mut [u8]) -> Result<usize> {
    fn text(bytes: &mut Vec<u8>, label: &str) -> Result<()> {
        bytes.push(u8::try_from(label.len())?);
        bytes.extend_from_slice(label.as_bytes());
        Ok(())
    }
    let mut bytes = vec![1, u8::try_from(ZONES.len())?];
    for label in [
        "Set the motherboard logo and ARGB colors Redline applies in Windows.",
        "ARGB headers",
        "Aura",
        "Connected means Aura detected a device. Older strips may show Unknown.",
        "ASUS Aura lighting interface is unavailable.",
    ] {
        text(&mut bytes, label)?;
    }
    for &(slot, caption, picker) in ZONES {
        bytes.push(slot);
        text(&mut bytes, caption)?;
        text(&mut bytes, picker)?;
    }
    output
        .get_mut(..bytes.len())
        .ok_or("Board layout buffer too small.")?
        .copy_from_slice(&bytes);
    Ok(bytes.len())
}

// Runtime status is indexed by physical zone, independent of display order.
// A zero Gen 2 subchannel count cannot rule out a working Gen 1 strip.
pub fn status(topology: &AuraTopology) -> [u8; 4] {
    let mut result = [0; 4];
    if topology.onboard > 0 && supports(0) {
        result[0] = 1;
    }
    for (index, &connected) in topology.connected.iter().enumerate() {
        if index < usize::from(topology.headers) && supports(4 + index) {
            result[index + 1] = if connected { 3 } else { 2 };
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_request_is_offline_and_bounded() {
        let mut reply = [0; 512];
        let len = crate::dispatch(8, &[], &mut reply).unwrap();
        assert_eq!(&reply[..2], &[1, 4]);
        assert!(crate::dispatch(8, &[], &mut reply[..len - 1]).is_err());
        assert!(crate::dispatch(8, &[1], &mut reply).is_err());
        assert!(crate::dispatch(9, &[], &mut [0; 3]).is_err());
        assert!(crate::dispatch(9, &[1], &mut [0; 4]).is_err());
        assert_eq!(
            (0..7).filter(|&s| supports(s)).collect::<Vec<_>>(),
            [0, 4, 5, 6]
        );
    }

    #[test]
    fn presence_is_independent_of_logo_and_never_guessed() {
        for headers in 0..=4 {
            for onboard in [0, 2] {
                for mask in 0..8 {
                    let connected = std::array::from_fn(|i| mask & (1 << i) != 0);
                    let states = status(&AuraTopology {
                        headers,
                        onboard,
                        connected,
                    });
                    assert_eq!(states[0], u8::from(onboard != 0));
                    for (i, &state) in states[1..].iter().enumerate() {
                        assert_eq!(
                            state,
                            if i >= usize::from(headers) {
                                0
                            } else if connected[i] {
                                3
                            } else {
                                2
                            }
                        );
                    }
                }
            }
        }
    }
}
