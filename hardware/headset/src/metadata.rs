use super::{
    audio_identity,
    description_wire::*,
    identity::{CONTROLLERS, CORSAIR, MAX_SLEEP_MINUTES, RATES, USB_HEADSET, WIRELESS_RECEIVER},
};
use crate::Result;

const PARAMETRIC: &str = include_str!("../../../assets/autoeq-virtuoso-se.txt");
const FIXED: &str = include_str!("../../../assets/autoeq-virtuoso-se-fixed.txt");
const PRESETS: [(&str, u8, &str); 3] = [
    ("RTINGS parametric", 100, PARAMETRIC),
    ("RTINGS fixed bands", 100, FIXED),
    ("RTINGS gentle correction", 65, PARAMETRIC),
];

fn describe(output: &mut [u8]) -> Result<usize> {
    const _: () = assert!(PRESETS.len() <= MAX_PRESETS && MAX_SLEEP_MINUTES <= 255);
    let mut data = vec![VERSION, PRESETS.len() as u8];
    for id in [CORSAIR, USB_HEADSET, WIRELESS_RECEIVER] {
        data.extend(id.to_le_bytes());
    }
    data.extend([
        MAX_SLEEP_MINUTES as u8,
        RATES.len() as u8,
        CONTROLLERS.len() as u8,
    ]);
    for hz in RATES {
        data.extend(hz.to_le_bytes());
    }
    for label in ["Corsair Virtuoso SE", "Virtuoso SE", "Slipstream"]
        .into_iter()
        .chain(PRESETS.iter().map(|entry| entry.0))
        .chain(CONTROLLERS)
    {
        data.push(label.len().try_into()?);
        data.extend(label.as_bytes());
    }
    output
        .get_mut(..data.len())
        .ok_or("Headset model buffer too short")?
        .copy_from_slice(&data);
    Ok(data.len())
}

fn endpoint(input: &[u8]) -> Result<u8> {
    let (size, fields) = input
        .split_first_chunk::<2>()
        .ok_or("Missing headset endpoint name length")?;
    let (name, ids) = fields
        .split_at_checked(usize::from(u16::from_le_bytes(*size)))
        .ok_or("Invalid headset endpoint fields")?;
    let name = std::str::from_utf8(name)?;
    if name.contains('\0') {
        return Err("Invalid headset endpoint name".into());
    }
    let ids = std::str::from_utf8(ids)?.split('\0');
    Ok(match audio_identity::classify(ids, name) {
        None => OTHER,
        Some(None) => UNSPECIFIED,
        Some(Some(false)) => WIRED,
        Some(Some(true)) => WIRELESS,
    })
}

pub fn dispatch(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    match (operation, input, output.len()) {
        (MODEL, [], MODEL_BYTES) => describe(output),
        (ENDPOINT, data, 1) if data.len() <= MAX_QUERY => {
            output[0] = endpoint(data)?;
            Ok(1)
        }
        (PRESET, [index], PRESET_BYTES) => {
            let (_, percent, source) = PRESETS
                .get(usize::from(*index))
                .ok_or("Unknown headset EQ preset")?;
            let end = 1 + source.len();
            output
                .get_mut(1..end)
                .ok_or("Headset EQ preset too large")?
                .copy_from_slice(source.as_bytes());
            output[0] = *percent;
            Ok(end)
        }
        _ => Err("Invalid headset model request".into()),
    }
}
