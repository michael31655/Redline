#![cfg(windows)]

#[path = "../../backend.rs"]
mod backend;
#[path = "../../installation.rs"]
mod installation;
mod protocol;
mod ui;
mod wire;

export_role!(b"ram_ui03");
export_backend!(dispatch);

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

use wire::PRESET_ONLY;

const INVALID: &str = "Invalid RAM lighting module command.";
const TRUNCATED: &str = "Invalid RAM lighting module input.";
const OVERFLOW: &str = "Invalid RAM lighting module reply length.";
const NO_PAGE: &str = "The module UI page was already closed.";
const CREATE_FAILED: &str = "Could not create the module UI controls.";

fn read_u32(bytes: &[u8]) -> Result<(u32, &[u8])> {
    if bytes.len() < 4 {
        return Err(TRUNCATED.into());
    }
    Ok((u32::from_le_bytes(bytes[..4].try_into().unwrap()), &bytes[4..]))
}

fn read_u64(bytes: &[u8]) -> Result<(u64, &[u8])> {
    if bytes.len() < 8 {
        return Err(TRUNCATED.into());
    }
    Ok((u64::from_le_bytes(bytes[..8].try_into().unwrap()), &bytes[8..]))
}

fn read_i32(bytes: &[u8]) -> Result<(i32, &[u8])> {
    let (value, rest) = read_u32(bytes)?;
    Ok((value as i32, rest))
}

fn read_rect(bytes: &[u8]) -> Result<([i32; 4], &[u8])> {
    let (a, rest) = read_i32(bytes)?;
    let (b, rest) = read_i32(rest)?;
    let (c, rest) = read_i32(rest)?;
    let (d, rest) = read_i32(rest)?;
    Ok(([a, b, c, d], rest))
}

fn read_handle(bytes: &[u8]) -> Result<u64> {
    let (handle, rest) = read_u64(bytes)?;
    if !rest.is_empty() {
        return Err(INVALID.into());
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

fn take(bytes: &[u8], len: usize) -> Result<(&[u8], &[u8])> {
    if len > bytes.len() {
        return Err(TRUNCATED.into());
    }
    Ok((&bytes[..len], &bytes[len..]))
}

fn rgb_frame(bytes: &[u8]) -> Result<[[u8; 3]; 24]> {
    if bytes.len() != 72 {
        return Err(INVALID.into());
    }
    Ok(std::array::from_fn(|index| {
        [bytes[index * 3], bytes[index * 3 + 1], bytes[index * 3 + 2]]
    }))
}

struct Writer<'a> {
    out: &'a mut [u8],
    at: usize,
}

impl<'a> Writer<'a> {
    fn new(out: &'a mut [u8]) -> Self {
        Self { out, at: 0 }
    }
    fn bytes(&mut self, data: &[u8]) -> Result<()> {
        if self.at + data.len() > self.out.len() {
            return Err(OVERFLOW.into());
        }
        self.out[self.at..self.at + data.len()].copy_from_slice(data);
        self.at += data.len();
        Ok(())
    }
    fn u8(&mut self, value: u8) -> Result<()> {
        self.bytes(&[value])
    }
    fn u32(&mut self, value: u32) -> Result<()> {
        self.bytes(&value.to_le_bytes())
    }
    fn u64(&mut self, value: u64) -> Result<()> {
        self.bytes(&value.to_le_bytes())
    }
    fn done(self) -> Result<usize> {
        Ok(self.at)
    }
}

fn dispatch(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    let required = match operation {
        14 => 17,
        15 => 8,
        18 | 21 | 22 | 26 | 27 => 1,
        23 | 24 => 76,
        29 if input.get(8) == Some(&1) => 76,
        _ => 0,
    };
    if output.len() < required {
        return Err(OVERFLOW.into());
    }
    match (operation, input, output) {
        (0..=2 | 4, _, _) => Err(PRESET_ONLY.into()),
        (wire::APPLY, [mask @ 1..=15, bytes @ ..], []) if bytes.len() == 72 => {
            protocol::apply(&rgb_frame(bytes)?, *mask)?;
            Ok(0)
        }
        (3, [], out) if out.len() == 4 => {
            let slots = ui::scan().ok_or("Windows could not identify the DIMM slots.")?;
            for (byte, slot) in out.iter_mut().zip(slots) {
                *byte = slot.byte();
            }
            Ok(4)
        }
        (14, meta, output) if meta == 4u32.to_le_bytes() => {
            let mut writer = Writer::new(output);
            writer.u32(ui::PAGE_ID)?;
            writer.u8(ui::DEVICE_BIT)?;
            writer.u32(ui::BUTTON_ID)?;
            writer.u32(ui::TIMER_ID)?;
            writer.u32(wire::VERSION)?;
            writer.done()
        }
        (15, input, output) => {
            let (hwnd, rest) = read_u64(input)?;
            let (len, rest) = read_u32(rest)?;
            if len > 512 {
                return Err(INVALID.into());
            }
            let (dir, rest) = take(rest, len as usize)?;
            if dir.last() != Some(&0) {
                return Err(INVALID.into());
            }
            let dir = std::str::from_utf8(&dir[..dir.len() - 1]).map_err(|_| INVALID)?;
            if !rest.is_empty() {
                return Err(INVALID.into());
            }
            let mut handle = 0u64;
            let code = unsafe { ui::create(hwnd, if dir.is_empty() { None } else { Some(dir) }, &mut handle) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            let mut writer = Writer::new(output);
            writer.u64(handle)?;
            writer.done()
        }
        (16, input, _) => {
            let (handle, rest) = read_u64(input)?;
            let (page, rest) = read_u32(rest)?;
            let (flag, rest) = match rest {
                [flag, rest @ ..] => (*flag, rest),
                _ => return Err(TRUNCATED.into()),
            };
            if !rest.is_empty() {
                return Err(INVALID.into());
            }
            let code = unsafe { ui::show(handle, page, flag) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            Ok(0)
        }
        (17, input, _) => {
            let (handle, data) = read_u64(input)?;
            let slots = match data {
                [] => None,
                [a, b, c, d] if data.iter().all(|&state| state <= 3) => {
                    Some([*a, *b, *c, *d].map(ui::Dimm::from_byte))
                }
                _ => return Err(INVALID.into()),
            };
            let code = ui::update_inventory(handle, slots);
            if code != 0 {
                return Err(ui_error(code).into());
            }
            Ok(0)
        }
        (18, input, output) => {
            let (handle, rest) = read_u64(input)?;
            let (command, rest) = read_u32(rest)?;
            if !rest.is_empty() || output.is_empty() {
                return Err(INVALID.into());
            }
            let (code, pick) = unsafe { ui::command(handle, command) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            let mut writer = Writer::new(output);
            writer.u8(u8::from(pick))?;
            writer.done()
        }
        (19, input, _) => {
            let (handle, rest) = read_u64(input)?;
            let (width, rest) = read_i32(rest)?;
            let (height, rest) = read_i32(rest)?;
            if !rest.is_empty() {
                return Err(INVALID.into());
            }
            let code = unsafe { ui::resize(handle, width, height) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            Ok(0)
        }
        (20, input, _) => {
            let handle = read_handle(input)?;
            let code = unsafe { ui::destroy(handle) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            Ok(0)
        }
        (21, input, output) => {
            let (handle, rest) = read_u64(input)?;
            let (hdc, rest) = read_u64(rest)?;
            let (rect, rest) = read_rect(rest)?;
            let (percent, rest) = read_u32(rest)?;
            let (origin, rest) = read_u32(rest)?;
            if !rest.is_empty() {
                return Err(INVALID.into());
            }
            let code = unsafe { ui::paint(handle, hdc, rect, percent, origin) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            let mut writer = Writer::new(output);
            writer.u8(1)?;
            writer.done()
        }
        (22, input, output) => {
            let (handle, rest) = read_u64(input)?;
            let (ctl, rest) = read_u32(rest)?;
            let (action, rest) = read_u32(rest)?;
            let (state, rest) = read_u32(rest)?;
            let (rect, rest) = read_rect(rest)?;
            let (hdc, rest) = read_u64(rest)?;
            let (hwnd, rest) = read_u64(rest)?;
            if !rest.is_empty() {
                return Err(INVALID.into());
            }
            let code = unsafe { ui::paint_item(handle, ctl, action, state, rect, hdc, hwnd) };
            if code >= 2 {
                return Err(ui_error(code).into());
            }
            let mut writer = Writer::new(output);
            writer.u8(u8::from(code == 0))?;
            writer.done()
        }
        (23, input, output) => {
            let handle = read_handle(input)?;
            let bytes = unsafe { ui::export(handle) }?;
            let mut writer = Writer::new(output);
            writer.bytes(&bytes)?;
            writer.done()
        }
        (24, input, output) => {
            let (handle, rest) = read_u64(input)?;
            let (bytes, rest) = take(rest, 72)?;
            if !rest.is_empty() {
                return Err(INVALID.into());
            }
            let frame = rgb_frame(bytes)?;
            let bytes = unsafe { ui::import(handle, &frame) }?;
            let mut writer = Writer::new(output);
            writer.bytes(&bytes)?;
            writer.done()
        }
        (25, input, _) => {
            let (handle, rest) = read_u64(input)?;
            let (slot, rest) = match rest {
                [slot, rest @ ..] => (*slot, rest),
                _ => return Err(TRUNCATED.into()),
            };
            let (len, rest) = read_u32(rest)?;
            if len > 512 {
                return Err(INVALID.into());
            }
            let (text, rest) = take(rest, len as usize)?;
            if text.last() != Some(&0) {
                return Err(INVALID.into());
            }
            let text = std::str::from_utf8(&text[..text.len() - 1]).map_err(|_| INVALID)?;
            if !rest.is_empty() {
                return Err(INVALID.into());
            }
            unsafe { ui::set_text(handle, slot, text) }?;
            Ok(0)
        }
        (26, input, output) => {
            let (handle, rest) = read_u64(input)?;
            let (percent, rest) = read_i32(rest)?;
            let (modifiers, rest) = match rest {
                [modifiers, rest @ ..] => (*modifiers, rest),
                _ => return Err(TRUNCATED.into()),
            };
            let (x, rest) = read_i32(rest)?;
            let (y, rest) = read_i32(rest)?;
            if !rest.is_empty() || output.is_empty() {
                return Err(INVALID.into());
            }
            let code = unsafe { ui::drag_begin(handle, percent, modifiers, x, y) };
            if code >= 2 {
                return Err(ui_error(code).into());
            }
            let mut writer = Writer::new(output);
            writer.u8(code as u8)?;
            writer.done()
        }
        (27, input, output) => {
            let (handle, rest) = read_u64(input)?;
            let (percent, rest) = read_i32(rest)?;
            let (x, rest) = read_i32(rest)?;
            let (y, rest) = read_i32(rest)?;
            let (finished, rest) = match rest {
                [finished, rest @ ..] => (*finished != 0, rest),
                _ => return Err(TRUNCATED.into()),
            };
            if !rest.is_empty() || output.is_empty() {
                return Err(INVALID.into());
            }
            let code = unsafe { ui::drag_update(handle, percent, x, y, finished) };
            if code >= 2 {
                return Err(ui_error(code).into());
            }
            let mut writer = Writer::new(output);
            writer.u8(code as u8)?;
            writer.done()
        }
        (28, input, _) => {
            let handle = read_handle(input)?;
            let code = unsafe { ui::drag_cancel(handle) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            Ok(0)
        }
        (29, input, output) => {
            let (handle, rest) = read_u64(input)?;
            let (has, rest) = match rest {
                [has @ 0..=1, rest @ ..] => (*has, rest),
                _ => return Err(INVALID.into()),
            };
            let color = if has != 0 {
                let (bytes, rest) = take(rest, 3)?;
                if !rest.is_empty() {
                    return Err(INVALID.into());
                }
                Some([bytes[0], bytes[1], bytes[2]])
            } else {
                if !rest.is_empty() {
                    return Err(INVALID.into());
                }
                None
            };
            let bytes = unsafe { ui::pick_preview(handle, color) }?;
            let mut writer = Writer::new(output);
            writer.bytes(&bytes)?;
            writer.done()
        }
        (30, input, _) => {
            let (handle, rest) = read_u64(input)?;
            let (hdc, rest) = read_u64(rest)?;
            if !rest.is_empty() {
                return Err(INVALID.into());
            }
            let code = unsafe { ui::paint_marquee(handle, hdc) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            Ok(0)
        }
        _ => Err(INVALID.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_hardware_commands_cannot_reach_a_driver() {
        let mut written = [0xaa];
        let mut frame = [0; 74];
        frame[..2].copy_from_slice(&[15, 15]);
        for op in [0, 2] {
            assert_eq!(dispatch(op, &[], &mut []).unwrap_err().to_string(), PRESET_ONLY);
        }
        assert!(dispatch(1, &frame, &mut written).is_err());
        assert!(dispatch(4, &[], &mut written).is_err());
        assert_eq!(written, [0xaa]);
        for len in 0..=74 {
            if len != 73 { assert!(dispatch(wire::APPLY, &frame[..len], &mut []).is_err()); }
        }
        for mask in [0, 16, 255] {
            frame[0] = mask;
            assert!(dispatch(wire::APPLY, &frame[..73], &mut []).is_err());
        }
        frame[0] = 1;
        assert!(dispatch(wire::APPLY, &frame[..73], &mut written).is_err());
    }

    #[test]
    fn verify_exports_and_reject_malformed_page_messages() {
        assert_eq!(redline_module_role_v1().to_le_bytes(), *b"ram_ui03");
        let mut reply = [0xaa; 17];
        let mut error = [0xaa; 12];
        let input = [0; 16_385];
        let status = unsafe {
            redline_backend_v1(14, input.as_ptr(), input.len() as u32, reply.as_mut_ptr(),
                17, error.as_mut_ptr(), 12)
        };
        assert_eq!(status, -1);
        assert_eq!(reply, [0xaa; 17]);
        assert_eq!(error[11], 0);
        assert!(dispatch(14, &[0; 4], &mut reply).is_err());
        assert!(dispatch(14, &4u32.to_le_bytes(), &mut reply[..16]).is_err());
        assert!(dispatch(17, &[0; 11], &mut []).is_err());
        assert!(dispatch(17, &[4; 12], &mut []).is_err());
        for (op, minimum) in [(15, 8), (24, 76), (29, 76)] {
            assert_eq!(dispatch(op, &[1; 80], &mut [0; 76][..minimum - 1]).unwrap_err().to_string(), OVERFLOW);
        }
    }

    #[test]
    fn meta_reports_the_page_identity() {
        let mut output = [0u8; 17];
        assert_eq!(dispatch(14, &4u32.to_le_bytes(), &mut output).unwrap(), 17);
        assert_eq!(u32::from_le_bytes(output[..4].try_into().unwrap()), 178);
        assert_eq!(output[4], 2);
        assert_eq!(u32::from_le_bytes(output[5..9].try_into().unwrap()), 0x1040);
        assert_eq!(u32::from_le_bytes(output[9..13].try_into().unwrap()), 0x4910);
        assert_eq!(u32::from_le_bytes(output[13..17].try_into().unwrap()), 3);
    }

    #[test]
    fn malformed_inputs_fail_without_touching_hardware() {
        assert!(dispatch(15, &[1, 2, 3], &mut [0; 8]).is_err());
        assert!(dispatch(16, &0u64.to_le_bytes(), &mut []).is_err());
        assert!(dispatch(17, &[], &mut []).is_err());
        assert!(dispatch(18, &[1, 2, 3], &mut [0; 1]).is_err());
        assert!(dispatch(19, &0u64.to_le_bytes(), &mut []).is_err());
        assert!(dispatch(20, &[], &mut []).is_err());
        assert!(dispatch(21, &[1, 2, 3], &mut [0; 8]).is_err());
        assert!(dispatch(22, &[1], &mut [0; 8]).is_err());
        assert!(dispatch(23, &[], &mut [0; 76]).is_err());
        assert!(dispatch(24, &[0; 12], &mut [0; 76]).is_err());
        assert!(dispatch(25, &[], &mut []).is_err());
        assert!(dispatch(26, &[0; 8], &mut [0; 1]).is_err());
        assert!(dispatch(27, &[0; 8], &mut [0; 1]).is_err());
        assert!(dispatch(28, &[], &mut []).is_err());
        assert!(dispatch(29, &[0; 8], &mut [0; 76]).is_err());
        assert!(dispatch(30, &[1, 2, 3], &mut []).is_err());
        assert!(dispatch(u32::MAX, &[1, 2, 3], &mut [0; 4]).is_err());
        let mut text = Vec::new();
        text.extend(0u64.to_le_bytes());
        text.push(1);
        text.extend(3u32.to_le_bytes());
        text.extend(b"abc");
        assert!(dispatch(25, &text, &mut []).is_err());
        let mut frame = Vec::new();
        frame.extend(0u64.to_le_bytes());
        frame.extend([0u8; 71]);
        assert!(dispatch(24, &frame, &mut [0; 76]).is_err());
    }

    #[test]
    #[ignore = "reads the local SMBIOS inventory"]
    fn dimm_states_round_trip_through_op_3() {
        let mut output = [0u8; 4];
        match dispatch(3, &[], &mut output) {
            Ok(4) => assert!(output.iter().all(|&byte| byte <= 3)),
            Err(_) => {}
            other => panic!("unexpected op 3 reply: {other:?}"),
        }
    }
}