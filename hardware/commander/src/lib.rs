// RedlineCommander.dll — Pump + Cooling backend module (CONTRACT §3, §10).
// Wire frames are byte-identical to the pre-split host driver; the op table
// below is documented in docs/modular/CONTRACT.md §10 and is additive (D2).
#![cfg(windows)]

#[path = "../../backend.rs"]
mod backend;
mod plan;
mod session;
mod wire;

use hidapi::HidApi;
use plan::Plan;
use std::ffi::CString;
use wire::Controller;

const INVALID: &str = "Invalid Commander module command.";
const TRUNCATED: &str = "Invalid Commander module input.";
const OVERFLOW: &str = "Invalid Commander module reply length.";

fn read_u32(bytes: &[u8]) -> Result<(u32, &[u8]), &'static str> {
    if bytes.len() < 4 {
        return Err(TRUNCATED);
    }
    Ok((u32::from_le_bytes(bytes[..4].try_into().unwrap()), &bytes[4..]))
}

fn take<'a>(bytes: &'a [u8], len: usize) -> Result<(&'a [u8], &'a [u8]), &'static str> {
    if len > bytes.len() {
        return Err(TRUNCATED);
    }
    Ok((&bytes[..len], &bytes[len..]))
}

// A little-endian u32 length followed by NUL-terminated path bytes, exactly
// what op 1 hands the host, so paths round-trip without loss.
fn nul_path(bytes: &[u8]) -> Result<(CString, &[u8]), &'static str> {
    let (len, rest) = read_u32(bytes)?;
    if len == 0 || len as usize > rest.len() {
        return Err(TRUNCATED);
    }
    let (path, rest) = take(rest, len as usize)?;
    if *path.last().unwrap() != 0 {
        return Err(INVALID);
    }
    Ok((
        CString::new(&path[..path.len() - 1]).map_err(|_| INVALID)?,
        rest,
    ))
}

fn controller_input(input: &[u8]) -> Result<(Controller, &[u8]), &'static str> {
    let (path, rest) = nul_path(input)?;
    let (pump, rest) = match rest {
        [pump, rest @ ..] => (*pump != 0, rest),
        _ => return Err(TRUNCATED),
    };
    Ok((Controller { path, pump }, rest))
}

fn rgb(bytes: &[u8]) -> Result<Vec<[u8; 3]>, &'static str> {
    if bytes.len() % 3 != 0 {
        return Err(INVALID);
    }
    Ok(bytes
        .chunks_exact(3)
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect())
}

fn sample_bytes(sample: wire::Sample) -> [u8; 16] {
    let mut bytes = [0; 16];
    for (slot, value) in sample.into_iter().enumerate() {
        // 0xFFFF is unreachable: RPM <= 30000 and coolant <= 1000 are valid.
        bytes[slot * 2..][..2].copy_from_slice(&value.unwrap_or(u16::MAX).to_le_bytes());
    }
    bytes
}

struct Writer<'a> {
    out: &'a mut [u8],
    at: usize,
}

impl<'a> Writer<'a> {
    fn new(out: &'a mut [u8]) -> Self {
        Self { out, at: 0 }
    }
    fn bytes(&mut self, data: &[u8]) -> Result<(), &'static str> {
        if self.at + data.len() > self.out.len() {
            return Err(OVERFLOW);
        }
        self.out[self.at..self.at + data.len()].copy_from_slice(data);
        self.at += data.len();
        Ok(())
    }
    fn u8(&mut self, value: u8) -> Result<(), &'static str> {
        self.bytes(&[value])
    }
    fn u16(&mut self, value: u16) -> Result<(), &'static str> {
        self.bytes(&value.to_le_bytes())
    }
    fn u32(&mut self, value: u32) -> Result<(), &'static str> {
        self.bytes(&value.to_le_bytes())
    }
    fn done(self) -> Result<usize, &'static str> {
        Ok(self.at)
    }
}

fn dispatch(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize, &'static str> {
    match operation {
        0 if input.is_empty() && output.is_empty() => Ok(0),
        1 if input.is_empty() => {
            let mut writer = Writer::new(output);
            let entries = wire::enumerate()?;
            writer.u32(entries.len() as u32)?;
            for entry in &entries {
                writer.u32(entry.path.as_bytes().len() as u32)?;
                writer.bytes(entry.path.as_bytes())?;
                writer.u32(entry.name.len() as u32)?;
                writer.bytes(entry.name.as_bytes())?;
                writer.u8(u8::from(entry.controller))?;
                writer.u8(u8::from(entry.pump))?;
            }
            writer.done()
        }
        2 => {
            let (controller, rest) = controller_input(input)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let api = HidApi::new().map_err(|_| wire::BUSY)?;
            let device = api.open_path(&controller.path).map_err(|_| wire::BUSY)?;
            let lighting = wire::PumpLighting::read(&device)?;
            let mut writer = Writer::new(output);
            writer.bytes(&lighting.firmware)?;
            for port in lighting.ports {
                writer.u16(port as u16)?;
            }
            writer.done()
        }
        3 => {
            let (controller, rest) = controller_input(input)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let api = HidApi::new().map_err(|_| wire::BUSY)?;
            let mut writer = Writer::new(output);
            writer.bytes(&sample_bytes(controller.sample(&api)?))?;
            writer.done()
        }
        4 => {
            let (controller, rest) = controller_input(input)?;
            let (pump_module, rest) = match rest {
                [flag, rest @ ..] => (*flag != 0, rest),
                _ => return Err(TRUNCATED),
            };
            let (plan_len, rest) = read_u32(rest)?;
            let (plan_bytes, rest) = take(rest, plan_len as usize)?;
            let plan = Plan::from_bytes(plan_bytes)?;
            let (frame_len, rest) = read_u32(rest)?;
            let (frame, rest) = take(rest, frame_len as usize)?;
            let frame = rgb(frame)?;
            let (has_color, rest) = match rest {
                [flag, rest @ ..] => (*flag != 0, rest),
                _ => return Err(TRUNCATED),
            };
            let color = if has_color {
                let (value, rest) = take(rest, 3)?;
                (Some([value[0], value[1], value[2]]), rest)
            } else {
                (None, rest)
            };
            if !color.1.is_empty() {
                return Err(INVALID);
            }
            session::start(controller, plan, pump_module, frame, color.0)?;
            Ok(0)
        }
        5 if input.is_empty() && output.is_empty() => {
            session::stop()?;
            Ok(0)
        }
        6 => {
            let (controller, rest) = controller_input(input)?;
            let (plan_len, rest) = read_u32(rest)?;
            let (plan_bytes, rest) = take(rest, plan_len as usize)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            session::update_plan(&controller.path, Plan::from_bytes(plan_bytes)?)?;
            Ok(0)
        }
        7 if input.is_empty() => {
            let mut writer = Writer::new(output);
            match session::latest() {
                None => writer.u8(0)?,
                Some(Ok(sample)) => {
                    writer.u8(1)?;
                    writer.bytes(&sample_bytes(sample))?;
                }
                Some(Err(error)) => return Err(error),
            }
            writer.done()
        }
        8 => {
            let frame = rgb(input)?;
            let mut writer = Writer::new(output);
            writer.u32(session::set_pump_frame(frame)?)?;
            writer.done()
        }
        9 => {
            let (revision, rest) = read_u32(input)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let mut writer = Writer::new(output);
            match session::pump_result(revision) {
                None => writer.u8(0)?,
                Some(Ok(())) => writer.u8(1)?,
                Some(Err(error)) => return Err(error),
            }
            writer.done()
        }
        10 => {
            let (has_color, rest) = match input {
                [flag, rest @ ..] => (*flag != 0, rest),
                _ => return Err(TRUNCATED),
            };
            let color = if has_color {
                let (value, rest) = take(rest, 3)?;
                if !rest.is_empty() {
                    return Err(INVALID);
                }
                Some([value[0], value[1], value[2]])
            } else {
                if !rest.is_empty() {
                    return Err(INVALID);
                }
                None
            };
            session::set_color(color);
            Ok(0)
        }
        11 if input.is_empty() => {
            let mut writer = Writer::new(output);
            writer.u8(u8::from(session::active()))?;
            writer.u8(u8::from(session::finished()))?;
            writer.done()
        }
        12 => {
            let (path, rest) = nul_path(input)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let mut writer = Writer::new(output);
            writer.u8(u8::from(session::matches(&path)))?;
            writer.done()
        }
        13 if input.is_empty() => {
            // Topology cached by a running session; op 2 cannot answer then
            // because passive reads are busy while the session holds ACCESS.
            let mut writer = Writer::new(output);
            match session::pump_hardware() {
                None => writer.u8(0)?,
                Some(lighting) => {
                    writer.u8(1)?;
                    writer.bytes(&lighting.firmware)?;
                    for port in lighting.ports {
                        writer.u16(port as u16)?;
                    }
                }
            }
            writer.done()
        }
        _ => Err(INVALID),
    }
}

export_backend!(dispatch);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_and_unknown_operations_never_open_a_device() {
        assert_eq!(dispatch(0, &[], &mut []), Ok(0));
        assert!(dispatch(13, &[], &mut []).is_err());
        assert!(dispatch(u32::MAX, &[1, 2, 3], &mut [0; 4]).is_err());
    }

    #[test]
    fn malformed_inputs_fail_without_touching_hardware() {
        // Truncated and non-NUL-terminated paths are rejected up front.
        assert!(dispatch(2, &[5, 0, 0, 0, b'a'], &mut []).is_err());
        assert!(dispatch(3, &[], &mut []).is_err());
        assert!(dispatch(6, &[1, 0, 0, 0, b'a', 0, 1], &mut []).is_err());
        assert!(dispatch(8, &[1, 2], &mut []).is_err());
        assert!(dispatch(9, &[0], &mut []).is_err());
        assert!(dispatch(12, &[1, 0, 0, 0, b'a'], &mut []).is_err());
    }

    #[test]
    fn session_free_queries_answer_without_a_controller() {
        let mut output = [0; 16];
        assert_eq!(dispatch(7, &[], &mut output), Ok(1));
        assert_eq!(output[0], 0);
        assert_eq!(dispatch(9, &1u32.to_le_bytes(), &mut output), Ok(1));
        assert_eq!(output[0], 0);
        assert_eq!(dispatch(11, &[], &mut output), Ok(2));
        assert_eq!(output[..2], [0, 0]);
        assert_eq!(dispatch(13, &[], &mut output), Ok(1));
        assert_eq!(output[0], 0);
        // Stopping without a session is a no-op; setting a color is ignored.
        assert_eq!(dispatch(5, &[], &mut []), Ok(0));
        assert_eq!(dispatch(10, &[0], &mut []), Ok(0));
    }

    #[test]
    fn sample_encoding_marks_missing_channels() {
        let bytes = sample_bytes([Some(300), None, Some(0), Some(1000), None, None, Some(2285), None]);
        assert_eq!(u16::from_le_bytes([bytes[0], bytes[1]]), 300);
        assert_eq!(u16::from_le_bytes([bytes[2], bytes[3]]), u16::MAX);
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 0);
    }
}