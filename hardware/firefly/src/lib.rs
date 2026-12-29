#[path = "../../backend.rs"]
mod backend;
export_role!(b"mousepad");
mod protocol;

/// Runs operation 0 (open without sending HID reports) or 1 (set solid RGB).
///
/// # Safety
/// `message` must be writable for `capacity` bytes when capacity is nonzero.
/// This function does not retain the pointer.
#[no_mangle]
pub unsafe extern "C" fn redline_firefly_v1(
    operation: u32,
    rgb: u32,
    message: *mut u8,
    capacity: u32,
) -> u32 {
    let result = std::panic::catch_unwind(|| protocol::call(operation, rgb.to_le_bytes()));
    let error = match result {
        Ok(Ok(())) => return 0,
        Ok(Err(error)) => error.to_string(),
        Err(_) => "Firefly module failed unexpectedly.".into(),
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
