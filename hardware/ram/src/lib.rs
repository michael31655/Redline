//! RAM Lighting is a separate Rust module linked directly into Redline.
//! Keep the existing page command format, without a DLL or driver lookup.
#![cfg(windows)]

#[path = "../../backend.rs"]
mod backend;
mod ui;

// Keep the old packaging target usable without providing hardware access.
export_backend!(dispatch);

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub const PRESET_ONLY: &str = "Presets only. Live RAM lighting is unavailable.";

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

/// Only the UI and read-only slot inventory are supported. Retire the old
/// hardware commands even when a legacy module is still on disk.
pub fn call(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    if input.len() > 16_384 || output.len() > 16_384 {
        return Err(INVALID.into());
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dispatch(operation, input, output)))
        .map_err(|_| "The RAM module failed unexpectedly.")?
}

fn dispatch(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    match (operation, input, output) {
        (0..=2 | 4, _, _) => Err(PRESET_ONLY.into()),
        // SMBIOS DIMM inventory (moved from the host led_pages.rs): one state
        // byte per slot — 0 editable/unknown, 1 empty, 2 Corsair RGB,
        // 3 other RAM. Fails when Windows exposes no memory table.
        (3, [], out) if out.len() == 4 => {
            let slots = ui::scan().ok_or("Windows could not identify the DIMM slots.")?;
            for (byte, slot) in out.iter_mut().zip(slots) {
                *byte = slot.byte();
            }
            Ok(4)
        }
        (14, meta, output) => {
            // Contract §8: module metadata (17-byte output, Commander shape).
            let _ = read_u32(meta)?;
            let mut writer = Writer::new(output);
            writer.u32(ui::PAGE_ID)?;
            writer.u8(ui::DEVICE_BIT)?;
            writer.u32(ui::BUTTON_ID)?;
            writer.u32(ui::TIMER_ID)?;
            writer.u32(1)?;
            writer.done()
        }
        (15, input, output) => {
            // ui_create: parent HWND as u64, profile directory (NUL-terminated
            // UTF-8), opaque page handle out. The RAM page never reads files
            // (the host seeds presets via op 24); the dir is accepted for ABI
            // symmetry only.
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
            // ui_show: page handle, page id, visibility flag (0 hide, 1 show).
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
            // ui_timer: the RAM page has no per-tick work; lifecycle symmetry.
            let handle = read_handle(input)?;
            let code = unsafe { ui::timer(handle) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            Ok(0)
        }
        (18, input, output) => {
            // ui_command: page handle + WM_COMMAND id; output byte 1 = the
            // host must open its color picker (PICK with a selection).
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
            // ui_resize: the host's panels::scale relayouts the captured page
            // children, so the module keeps no resize work.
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
            // ui_destroy: page handle; the module closes its controls.
            let handle = read_handle(input)?;
            let code = unsafe { ui::destroy(handle) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            Ok(0)
        }
        (21, input, output) => {
            // ui_paint: page handle, hdc, client rect [x, y, width, height],
            // percent, origin -> handled.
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
            // ui_export: page handle -> u32 selection mask + 72 frame bytes.
            let handle = read_handle(input)?;
            let bytes = unsafe { ui::export(handle) }?;
            let mut writer = Writer::new(output);
            writer.bytes(&bytes)?;
            writer.done()
        }
        (24, input, output) => {
            // ui_import: page handle + 72 frame bytes -> committed mask +
            // frame (the host previews live hardware from the reply).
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
            // ui_set_text: page handle, slot (0 hardware, 1 status), u32 len +
            // NUL-terminated UTF-8.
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
            // ui_drag_begin: page handle, scale percent, modifier byte
            // (MK_CONTROL = 8), dashboard x, y -> started.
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
            // ui_drag_update: page handle, percent, x, y, finished -> active.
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
            // ui_drag_cancel: page handle; drops the marquee.
            let handle = read_handle(input)?;
            let code = unsafe { ui::drag_cancel(handle) };
            if code != 0 {
                return Err(ui_error(code).into());
            }
            Ok(0)
        }
        (29, input, output) => {
            // ui_pick_preview: page handle + u8 has_color (+ 3 RGB bytes when
            // set) -> overlay mask + frame (76 bytes) when previewing.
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
            // ui_paint_marquee: page handle + hdc -> draws the active marquee
            // in dashboard client coordinates (after the host paint).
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
            assert_eq!(call(op, &[], &mut []).unwrap_err().to_string(), PRESET_ONLY);
        }
        assert!(call(1, &frame, &mut written).is_err());
        assert!(call(4, &[], &mut written).is_err());
        assert_eq!(written, [0xaa]);
        assert!(call(14, &[0; 16_385], &mut [0; 17]).is_err());
    }

    #[test]
    fn meta_reports_the_page_identity() {
        let mut output = [0u8; 17];
        assert_eq!(dispatch(14, &4u32.to_le_bytes(), &mut output).unwrap(), 17);
        assert_eq!(u32::from_le_bytes(output[..4].try_into().unwrap()), 178);
        assert_eq!(output[4], 2);
        assert_eq!(u32::from_le_bytes(output[5..9].try_into().unwrap()), 0x1040);
        assert_eq!(u32::from_le_bytes(output[9..13].try_into().unwrap()), 0x4910);
        assert_eq!(u32::from_le_bytes(output[13..17].try_into().unwrap()), 1);
    }

    #[test]
    fn malformed_inputs_fail_without_touching_hardware() {
        // Truncated handles and wrong lengths are rejected up front.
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
        // Op 25 text must be NUL-terminated.
        let mut text = Vec::new();
        text.extend(0u64.to_le_bytes());
        text.push(1);
        text.extend(3u32.to_le_bytes());
        text.extend(b"abc");
        assert!(dispatch(25, &text, &mut []).is_err());
        // Op 24 takes exactly 72 frame bytes.
        let mut frame = Vec::new();
        frame.extend(0u64.to_le_bytes());
        frame.extend([0u8; 71]);
        assert!(dispatch(24, &frame, &mut [0; 76]).is_err());
    }

    #[test]
    fn dimm_states_round_trip_through_op_3() {
        // The scan is hardware-dependent: either four state bytes or the
        // documented failure — never a partial or panicking reply.
        let mut output = [0u8; 4];
        match dispatch(3, &[], &mut output) {
            Ok(4) => assert!(output.iter().all(|&byte| byte <= 3)),
            Err(_) => {}
            other => panic!("unexpected op 3 reply: {other:?}"),
        }
    }
}