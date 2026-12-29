#[path = "../../backend.rs"]
mod backend;
export_role!(b"mousepad");
mod protocol;

#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/handoffs/08_MODULE_SAFETY.md"))]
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
