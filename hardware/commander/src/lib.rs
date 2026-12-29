// RedlineCommander.dll — Pump + Cooling backend module (CONTRACT §3, §8, §10).
// Wire frames are byte-identical to the pre-split host driver; the op table
// below (hardware ops 0-13, module UI lifecycle ops 14-20 per D10) is
// documented in docs/modular/CONTRACT.md §8/§10 and is additive (D2).
#![cfg(windows)]

#[path = "../../backend.rs"]
mod backend;
export_role!(b"cooling_");
mod attachments;
mod plan;
mod session;
mod ui;
mod wire;

use plan::Plan;
use std::ffi::CString;
use wire::Controller;

const INVALID: &str = "Invalid Commander module command.";
const TRUNCATED: &str = "Invalid Commander module input.";
const OVERFLOW: &str = "Invalid Commander module reply length.";
const NO_PAGE: &str = "The module UI page was already closed.";
const CREATE_FAILED: &str = "Could not create the module UI controls.";

fn read_u32(bytes: &[u8]) -> Result<(u32, &[u8]), &'static str> {
    if bytes.len() < 4 {
        return Err(TRUNCATED);
    }
    Ok((u32::from_le_bytes(bytes[..4].try_into().unwrap()), &bytes[4..]))
}

fn read_u64(bytes: &[u8]) -> Result<(u64, &[u8]), &'static str> {
    if bytes.len() < 8 {
        return Err(TRUNCATED);
    }
    Ok((u64::from_le_bytes(bytes[..8].try_into().unwrap()), &bytes[8..]))
}

fn read_i32(bytes: &[u8]) -> Result<(i32, &[u8]), &'static str> {
    let (value, rest) = read_u32(bytes)?;
    Ok((value as i32, rest))
}

fn read_rect(bytes: &[u8]) -> Result<([i32; 4], &[u8]), &'static str> {
    let (a, rest) = read_i32(bytes)?;
    let (b, rest) = read_i32(rest)?;
    let (c, rest) = read_i32(rest)?;
    let (d, rest) = read_i32(rest)?;
    Ok(([a, b, c, d], rest))
}
fn read_handle(bytes: &[u8]) -> Result<u64, &'static str> {
    let (handle, rest) = read_u64(bytes)?;
    if !rest.is_empty() {
        return Err(INVALID);
    }
    Ok(handle)
}

fn ui_error(code: i32) -> &'static str {
    match code {
        1 => NO_PAGE,
        2 => INVALID,
        3 => TRUNCATED,
        4 => OVERFLOW,
        5 => CREATE_FAILED,
        _ => INVALID,
    }
}

fn take(bytes: &[u8], len: usize) -> Result<(&[u8], &[u8]), &'static str> {
    if len > bytes.len() {
        return Err(TRUNCATED);
    }
    Ok((&bytes[..len], &bytes[len..]))
}

// A little-endian u32 length followed by NUL-terminated path bytes, exactly
// what op 1 hands the host, so paths round-trip without loss.
fn nul_path(bytes: &[u8]) -> Result<(CString, &[u8]), &'static str> {
    let (len, rest) = read_u32(bytes)?;
    if len < 2 || len as usize > rest.len() {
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
        [pump @ 0..=1, rest @ ..] => (*pump != 0, rest),
        _ => return Err(TRUNCATED),
    };
    Ok((Controller { path, pump }, rest))
}

fn rgb(bytes: &[u8]) -> Result<Vec<[u8; 3]>, &'static str> {
    // Bound the allocation even for a malformed host frame. Physical
    // topology is separately verified before any RGB transfer.
    let (pixels, trailing) = bytes.as_chunks::<3>();
    if !trailing.is_empty() || pixels.len() > 128 {
        return Err(INVALID);
    }
    Ok(pixels.to_vec())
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
    fn u64(&mut self, value: u64) -> Result<(), &'static str> {
        self.bytes(&value.to_le_bytes())
    }
    fn done(self) -> Result<usize, &'static str> {
        Ok(self.at)
    }
}

fn dispatch(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize, &'static str> {
    match operation {
        0 if input.is_empty() && output.is_empty() => Ok(0),
        1 | 26 if input.is_empty() => {
            let mut writer = Writer::new(output);
            let entries = wire::enumerate()?;
            writer.u32(entries.len() as u32)?;
            for entry in &entries {
                writer.u32(entry.path.as_bytes().len() as u32)?;
                writer.bytes(entry.path.as_bytes())?;
                let label = if operation == 26 { &entry.key } else { &entry.name };
                writer.u32(label.len() as u32)?;
                writer.bytes(label.as_bytes())?;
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
            let lighting = controller.pump_lighting()?;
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
            let mut writer = Writer::new(output);
            writer.bytes(&sample_bytes(controller.sample()?))?;
            writer.done()
        }
        4 => {
            let (controller, rest) = controller_input(input)?;
            let (pump_module, rest) = match rest {
                [flag @ 0..=1, rest @ ..] => (*flag != 0, rest),
                _ => return Err(TRUNCATED),
            };
            let (plan_len, rest) = read_u32(rest)?;
            let (plan_bytes, rest) = take(rest, plan_len as usize)?;
            let plan = Plan::from_bytes(plan_bytes)?;
            let (frame_len, rest) = read_u32(rest)?;
            let (frame, rest) = take(rest, frame_len as usize)?;
            let frame = rgb(frame)?;
            let (has_color, rest) = match rest {
                [flag @ 0..=1, rest @ ..] => (*flag != 0, rest),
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
        30 if input.is_empty() && output.is_empty() => {
            session::request_stop()?;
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
        8 if output.len() >= 4 => {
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
                [flag @ 0..=1, rest @ ..] => (*flag != 0, rest),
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
        14 => {
            // Contract §8: module metadata. Input is the caller struct_size;
            // output is page id, device bit, WM_APP and timer ids.
            let _ = read_u32(input)?;
            let mut writer = Writer::new(output);
            writer.u32(ui::PAGE_ID)?;
            writer.u8(ui::DEVICE_BIT)?;
            writer.u32(ui::BUTTON_ID)?;
            writer.u32(ui::TIMER_ID)?;
            writer.u32(1)?;
            writer.done()
        }
        15 => {
            // ui_create: parent HWND as u64, profile directory (NUL-terminated
            // UTF-8), opaque page handle out.
            let (hwnd, rest) = read_u64(input)?;
            let (len, rest) = read_u32(rest)?;
            if len > 512 {
                return Err(INVALID);
            }
            let (dir, rest) = take(rest, len as usize)?;
            if dir.last() != Some(&0) {
                return Err(INVALID);
            }
            let dir = std::str::from_utf8(&dir[..dir.len() - 1]).map_err(|_| INVALID)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let mut handle = 0u64;
            let code = unsafe { ui::create(hwnd, if dir.is_empty() { None } else { Some(dir) }, &mut handle) };
            if code != 0 {
                return Err(ui_error(code));
            }
            let mut writer = Writer::new(output);
            writer.u64(handle)?;
            writer.done()
        }
        16 => {
            // ui_show: page handle, page id, visibility flag.
            let (handle, rest) = read_u64(input)?;
            let (page, rest) = read_u32(rest)?;
            let (flag, rest) = match rest {
                [flag, rest @ ..] => (*flag, rest),
                _ => return Err(TRUNCATED),
            };
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let code = unsafe { ui::show(handle, page, flag) };
            if code != 0 {
                return Err(ui_error(code));
            }
            Ok(0)
        }
        17 => {
            let (handle, state) = read_u64(input)?;
            let code = match state {
                [] => unsafe { ui::timer(handle) },
                [flags, sample @ ..] if flags & !15 == 0 => {
                    let reading = match (flags & 4 != 0, sample.len()) {
                        (false, 0) => None,
                        (true, 16) => Some(std::array::from_fn(|channel| {
                            let start = channel * 2;
                            let value = u16::from_le_bytes([sample[start], sample[start + 1]]);
                            (value != u16::MAX).then_some(value)
                        })),
                        _ => return Err(INVALID),
                    };
                    unsafe { ui::host_tick(handle, flags & 1 != 0, flags & 2 != 0, flags & 8 != 0, reading) }
                }
                _ => return Err(INVALID),
            };
            if code != 0 {
                return Err(ui_error(code));
            }
            Ok(0)
        }
        18 => {
            // ui_command: page handle, WM_COMMAND id.
            let (handle, rest) = read_u64(input)?;
            let (command, rest) = read_u32(rest)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let code = unsafe { ui::command(handle, command) };
            if code != 0 {
                return Err(ui_error(code));
            }
            Ok(0)
        }
        19 => {
            // ui_resize: page handle, client width, client height.
            let (handle, rest) = read_u64(input)?;
            let (width, rest) = read_i32(rest)?;
            let (height, rest) = read_i32(rest)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let code = unsafe { ui::resize(handle, width, height) };
            if code != 0 {
                return Err(ui_error(code));
            }
            Ok(0)
        }
        20 => {
            // ui_destroy: page handle; the module closes its controls.
            let handle = read_handle(input)?;
            let code = unsafe { ui::destroy(handle) };
            if code != 0 {
                return Err(ui_error(code));
            }
            Ok(0)
        }
        21 => {
            // ui_paint: page handle, hdc, client rect [x, y, width, height],
            // percent, origin -> handled.
            let (handle, rest) = read_u64(input)?;
            let (hdc, rest) = read_u64(rest)?;
            let (rect, rest) = read_rect(rest)?;
            let (percent, rest) = read_u32(rest)?;
            let (origin, rest) = read_u32(rest)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let code = unsafe { ui::paint(handle, hdc, rect, percent, origin) };
            if code != 0 {
                return Err(ui_error(code));
            }
            let mut writer = Writer::new(output);
            writer.u8(1)?;
            writer.done()
        }
        22 => {
            // ui_paint_item: page handle, ctl id, item action, item state,
            // item rect (raw rcItem), hdc, hwnd item -> handled (0 = the host
            // draws its generic button).
            let (handle, rest) = read_u64(input)?;
            let (ctl, rest) = read_u32(rest)?;
            let (action, rest) = read_u32(rest)?;
            let (state, rest) = read_u32(rest)?;
            let (rect, rest) = read_rect(rest)?;
            let (hdc, rest) = read_u64(rest)?;
            let (hwnd, rest) = read_u64(rest)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            let code = unsafe { ui::paint_item(handle, ctl, action, state, rect, hdc, hwnd) };
            if code >= 2 {
                return Err(ui_error(code));
            }
            let mut writer = Writer::new(output);
            writer.u8(u8::from(code == 0))?;
            writer.done()
        }
        23 => {
            // ui_export_plan: page handle -> u32 len + draft plan bytes,
            // read from the EDIT controls (feeds host SAVE plan-file write,
            // op 6 live update and RUN session start via op 4).
            let handle = read_handle(input)?;
            let bytes = unsafe { ui::export_plan(handle) }?;
            let mut writer = Writer::new(output);
            writer.u32(bytes.len() as u32)?;
            writer.bytes(&bytes)?;
            writer.done()
        }
        24 => {
            // ui_import_plan: page handle + u32 len + plan bytes; seeds the
            // draft (host source switch / saved-plan load).
            let (handle, rest) = read_u64(input)?;
            let (len, rest) = read_u32(rest)?;
            if len > 64 {
                return Err(INVALID);
            }
            let (bytes, rest) = take(rest, len as usize)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            unsafe { ui::import_plan(handle, bytes) }?;
            Ok(0)
        }
        29 => {
            let (controller, rest) = controller_input(input)?;
            if !rest.is_empty() || output.len() < 2 * attachments::FIRMWARE_CURVE_REPORT_LEN {
                return Err(INVALID);
            }
            let mut reply = Writer::new(output);
            reply.bytes(&attachments::firmware_curve_reports(&controller)?)?;
            reply.done()
        }
        28 => {
            let (controller, rest) = controller_input(input)?;
            if !rest.is_empty() || output.len() < 24 {
                return Err(INVALID);
            }
            let mut reply = Writer::new(output);
            reply.bytes(&attachments::firmware_fan_table(&controller)?)?;
            reply.done()
        }
        27 if output.len() >= attachments::REPLY_LEN => {
            let (controller, rest) = controller_input(input)?;
            let capture = match rest {
                [mode @ 0..=2] => *mode,
                _ => return Err(INVALID),
            };
            let mut reply = Writer::new(output);
            reply.bytes(&attachments::read(&controller, capture)?)?;
            reply.done()
        }
        25 => {
            // ui_set_text: page handle, slot (0 detail, 1 message), u32 len +
            // NUL-terminated UTF-8; pushes host status text into the labels.
            let (handle, rest) = read_u64(input)?;
            let (slot, rest) = match rest {
                [slot, rest @ ..] => (*slot, rest),
                _ => return Err(TRUNCATED),
            };
            let (len, rest) = read_u32(rest)?;
            if len > 512 {
                return Err(INVALID);
            }
            let (text, rest) = take(rest, len as usize)?;
            if text.last() != Some(&0) {
                return Err(INVALID);
            }
            let text = std::str::from_utf8(&text[..text.len() - 1]).map_err(|_| INVALID)?;
            if !rest.is_empty() {
                return Err(INVALID);
            }
            unsafe { ui::set_text(handle, slot, text) }?;
            Ok(0)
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
        assert!(dispatch(27, &[1, 0, 0, 0, 0, 1, 2], &mut [0; 31]).is_err());
        assert!(dispatch(6, &[1, 0, 0, 0, b'a', 0, 1], &mut []).is_err());
        assert!(dispatch(8, &[1, 2], &mut []).is_err());
        assert!(dispatch(9, &[0], &mut []).is_err());
        assert!(dispatch(12, &[1, 0, 0, 0, b'a'], &mut []).is_err());
    }

    #[test]
    fn reject_ambiguous_flags_and_oversized_frames_before_io() {
        assert!(controller_input(&[2, 0, 0, 0, b'a', 0, 2]).is_err());
        assert!(nul_path(&[1, 0, 0, 0, 0]).is_err());
        assert!(dispatch(10, &[2, 1, 2, 3], &mut []).is_err());
        assert!(rgb(&[1; 129 * 3]).is_err());
        assert_eq!(rgb(&[1; 29 * 3]).unwrap(), [[1; 3]; 29]);
    }

    #[test]
    fn valid_start_frame_for_non_pump_controller_stops_before_device_access() {
        let plan = Plan::default().to_bytes();
        let mut input = vec![2, 0, 0, 0, b'a', 0, 0, 1];
        input.extend_from_slice(&(plan.len() as u32).to_le_bytes());
        input.extend(plan);
        input.extend_from_slice(&3u32.to_le_bytes());
        input.extend_from_slice(&[4, 5, 6, 1, 7, 8, 9]);
        assert_eq!(dispatch(4, &input, &mut []), Err("Select one supported liquid cooler."));
        assert!(dispatch(4, &input[..input.len() - 1], &mut []).is_err());
    }

    #[test]
    fn paint_ops_reject_malformed_input() {
        // Op 21 truncated handle/rect, op 22 truncated handle, op 23 unknown
        // page or truncated handle.
        assert!(dispatch(21, &[1, 2, 3], &mut [0; 8]).is_err());
        assert!(dispatch(22, &[1], &mut [0; 8]).is_err());
        assert!(dispatch(23, &[], &mut []).is_err());
        assert!(dispatch(23, &[1, 2, 3], &mut [0; 8]).is_err());
        assert!(dispatch(23, &0u64.to_le_bytes(), &mut [0; 8]).is_err());
    }

    #[test]
    fn draft_ops_reject_malformed_input() {
        // Op 24: truncated length, oversized plan, unknown page / bad bytes.
        assert!(dispatch(24, &[0; 8], &mut [0; 8]).is_err());
        let mut oversized = Vec::new();
        oversized.extend(0u64.to_le_bytes());
        oversized.extend(65u32.to_le_bytes());
        oversized.extend([0u8; 65]);
        assert!(dispatch(24, &oversized, &mut [0; 8]).is_err());
        assert!(dispatch(24, &[0; 12], &mut [0; 8]).is_err());
        // Op 25: missing slot/length, non-NUL-terminated text.
        assert!(dispatch(25, &[], &mut []).is_err());
        assert!(dispatch(25, &[0; 8], &mut []).is_err());
        assert!(dispatch(25, &[0; 9], &mut []).is_err());
        let mut text = Vec::new();
        text.extend(0u64.to_le_bytes());
        text.push(1);
        text.extend(3u32.to_le_bytes());
        text.extend(b"abc");
        assert!(dispatch(25, &text, &mut []).is_err());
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
        assert_eq!(dispatch(30, &[], &mut []), Ok(0));
        assert!(dispatch(30, &[1], &mut []).is_err());
        assert!(dispatch(30, &[], &mut [0]).is_err());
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
