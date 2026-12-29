#[path = "../../backend.rs"]
mod backend;
export_role!(b"keyboard");
mod layout;
mod protocol;
use protocol::{open, Result, FRAME_LEN};

// Layout metadata is separate from the frozen probe/write/playback interface.
fn metadata(op: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    if op != 32 || !input.is_empty() {
        return Err("Unknown keyboard metadata request.".into());
    }
    let layout = layout::encode();
    output
        .get_mut(..layout.len())
        .ok_or("Keyboard layout buffer too small.")?
        .copy_from_slice(&layout);
    Ok(layout.len())
}

export_backend!(metadata);

fn execute(operation: u32, input: &[u8]) -> Result<()> {
    match (operation, input) {
        (0, []) => open().map(drop),
        (1, frame) if frame.len() == FRAME_LEN => {
            protocol::apply_frame(&open()?, frame.try_into()?)
        }
        (2, []) => protocol::firmware_playback(&open()?),
        _ => Err("Unsupported keyboard operation or RGB frame length.".into()),
    }
}

/// Probes, applies a 144-key RGB frame, or returns to firmware playback.
///
/// # Safety
/// The host supplies a readable input or a null pointer for an empty request,
/// and a writable error buffer for the stated capacity. Pointers are borrowed
/// for this call only.
#[no_mangle]
pub unsafe extern "C" fn redline_keyboard_v1(
    operation: u32,
    input: *const u8,
    length: u32,
    message: *mut u8,
    capacity: u32,
) -> u32 {
    let result = std::panic::catch_unwind(|| {
        let input = match (input.is_null(), length) {
            (_, 0) => &[][..],
            (false, length) if length as usize == FRAME_LEN => unsafe {
                std::slice::from_raw_parts(input, FRAME_LEN)
            },
            _ => return Err("Invalid keyboard request buffer.".into()),
        };
        execute(operation, input)
    });
    let error = match result {
        Ok(Ok(())) => return 0,
        Ok(Err(error)) => error.to_string(),
        Err(_) => "Keyboard module failed unexpectedly.".into(),
    };
    if !message.is_null() && capacity > 0 {
        let count = error.len().min(capacity as usize - 1);
        unsafe {
            std::ptr::copy_nonoverlapping(error.as_ptr(), message, count);
            *message.add(count) = 0;
        }
    }
    1
}

#[cfg(test)]
#[test]
fn rejects_unknown_operations_and_incomplete_frames_without_opening_a_device() {
    assert!(execute(3, &[]).is_err());
    assert!(execute(1, &[0; FRAME_LEN - 1]).is_err());
}

#[test]
fn layout_query_is_hardware_free_and_bounded() {
    let mut out = [0; 4096];
    let size = metadata(32, &[], &mut out).unwrap();
    assert_eq!(&out[..size], layout::encode());
    assert!(metadata(32, &[], &mut out[..size - 1]).is_err());
    assert!(metadata(32, &[1], &mut out).is_err());
    for op in [0, 1, 2, u32::MAX] {
        assert!(metadata(op, &[], &mut out).is_err());
    }
}
