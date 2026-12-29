// Compatibility check for trusted, packaged DLLs. No HID access or allocation.
// Keep this independent of the command table. Even op 0 can open a device.
#[macro_export]
macro_rules! export_role {
    ($tag:literal) => {
        #[no_mangle]
        pub extern "C" fn redline_module_role_v1() -> u64 {
            u64::from_le_bytes(*$tag)
        }
    };
}

// The host owns every buffer. Successful calls return the number of output
// bytes and failures return -1 with a message in the caller's error buffer.
#[macro_export]
macro_rules! export_backend {
    ($dispatch:path) => {
        /// # Safety
        /// Input and output buffers must be valid and disjoint for their lengths.
        /// The backend borrows them only for this call.
        #[no_mangle]
        pub unsafe extern "C" fn redline_backend_v1(
            operation: u32,
            input: *const u8,
            input_len: u32,
            output: *mut u8,
            output_len: u32,
            error: *mut u8,
            error_len: u32,
        ) -> i32 {
            let result = std::panic::catch_unwind(|| {
                if (input.is_null() && input_len != 0) || (output.is_null() && output_len != 0)
                    || input_len > 16_384 || output_len > 16_384
                {
                    return Err("Invalid hardware module buffers.".into());
                }
                let input = if input_len == 0 { &[][..] } else {
                    unsafe { std::slice::from_raw_parts(input, input_len as usize) }
                };
                let output = if output_len == 0 { &mut [][..] } else {
                    unsafe { std::slice::from_raw_parts_mut(output, output_len as usize) }
                };
                $dispatch(operation, input, output)
            });
            let message = match result {
                Ok(Ok(count)) if count <= output_len as usize => return count as i32,
                Ok(Ok(_)) => "Invalid hardware module reply length.".into(),
                Ok(Err(error)) => error.to_string(),
                Err(_) => "The hardware module failed unexpectedly.".into(),
            };
            if !error.is_null() && error_len != 0 {
                let count = message.len().min(error_len as usize - 1);
                unsafe {
                    std::ptr::copy_nonoverlapping(message.as_ptr(), error, count);
                    *error.add(count) = 0;
                }
            }
            -1
        }
    };
}
