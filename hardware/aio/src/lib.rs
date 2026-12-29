// Capellix AIO model support. The Commander owns physical access and the
// hardware session. This DLL defines the replaceable AIO side of that contract.
#[path = "../../backend.rs"]
mod backend;
export_role!(b"pump____");

const LAYOUTS: [u8; 2] = [29, 24];
const COMMANDER: u8 = 1;
const MODEL: &[u8] = b"capellix-xt";
const CENTER: u8 = 1;
const PERIMETER: u8 = 2;
const EXTRA: u8 = 3;

fn position(count: u8, index: u8) -> (u16, u16, u8) {
    let (x, y) = (227.0, 184.0);
    let (radius, degrees, group) = if count == 29 {
        const INNER: [f64; 8] = [-135., 135., 45., -45., 180., -90., 0., 90.];
        match index {
            0..=7 => (48., INNER[usize::from(index)], CENTER),
            8 => return (227, 184, CENTER),
            9..=16 => (86., 180. - f64::from(index - 9) * 45., EXTRA),
            _ => (132., 195. - f64::from(index - 17) * 30., PERIMETER),
        }
    } else {
        (128., 180. + f64::from(index) * 15., 0)
    };
    let angle = degrees.to_radians();
    ((x + radius * angle.cos()).round() as u16, (y + radius * angle.sin()).round() as u16, group)
}

fn manifest() -> Vec<u8> {
    let mut bytes = vec![1, COMMANDER, LAYOUTS[0], LAYOUTS.len() as u8, 1, MODEL.len() as u8];
    bytes.extend_from_slice(MODEL);
    for count in LAYOUTS {
        bytes.push(count);
        for address in 0..count {
            let (x, y, group) = position(count, address);
            bytes.extend_from_slice(&x.to_le_bytes());
            bytes.extend_from_slice(&y.to_le_bytes());
            bytes.push(group);
        }
    }
    bytes
}

fn verify_frame(input: &[u8]) -> Result<(), &'static str> {
    let [firmware, _, _, low, high, tail @ ..] = input else {
        return Err("AIO topology is incomplete.");
    };
    if tail.len() != 14 {
        return Err("AIO topology is incomplete.");
    }
    let count = u16::from_le_bytes([*low, *high]);
    let frame_len = u16::from_le_bytes([tail[12], tail[13]]);
    if *firmware != 2 || !LAYOUTS.map(u16::from).contains(&count) || count != frame_len {
        return Err("Pump colors do not match a supported AIO firmware and LED layout.");
    }
    if tail[..12].iter().any(|&byte| byte != 0) {
        return Err("This pump frame cannot safely replace the connected fan RGB stream.");
    }
    Ok(())
}

fn dispatch(op: u32, input: &[u8], output: &mut [u8]) -> Result<usize, String> {
    match op {
        0 if input.is_empty() && output.is_empty() => Ok(0),
        1 if input.is_empty() => {
            let data = manifest();
            output.get_mut(..data.len()).ok_or("AIO manifest buffer is too small.")?.copy_from_slice(&data);
            Ok(data.len())
        }
        2 if output.is_empty() => {
            verify_frame(input)?;
            Ok(0)
        }
        _ => Err("Unknown AIO operation.".into()),
    }
}

export_backend!(dispatch);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_manifest_preserves_led_addresses_and_zones() {
        let bytes = manifest();
        assert_eq!(&bytes[..6], &[1, COMMANDER, 29, 2, 1, MODEL.len() as u8]);
        assert_eq!(&bytes[6..6 + MODEL.len()], MODEL);
        assert_eq!((0..29).filter(|&index| position(29, index).2 != EXTRA).count(), 21);
        assert_eq!(position(29, 8), (227, 184, CENTER));
        let mut perimeter: Vec<_> = (17..29).map(|index| position(29, index)).collect();
        perimeter.sort_by_key(|point| point.1);
        assert_eq!(perimeter[0].1, perimeter[1].1);
        assert_eq!(perimeter[0].0 + perimeter[1].0, 454);
        assert_eq!(bytes[7 + MODEL.len() + 29 * 5], 24);
    }

    #[test]
    fn frame_requires_matching_firmware_and_dedicated_pump_stream() {
        let mut input = [0; 19];
        input[0] = 2;
        input[3] = 29;
        input[17] = 29;
        assert_eq!(verify_frame(&input), Ok(()));
        input[5] = 8;
        assert!(verify_frame(&input).is_err());
        input[5] = 0;
        input[17] = 24;
        assert!(verify_frame(&input).is_err());
    }
}
