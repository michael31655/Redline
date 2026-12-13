use hidapi::HidApi;

#[path = "../../razer.rs"]
mod razer;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn call(operation: u32, color: [u8; 4]) -> Result<()> {
    if operation > 1 {
        return Err("Unknown Firefly module operation.".into());
    }
    let api = HidApi::new()?;
    let mut interfaces = api.device_list().filter(|device| {
        device.vendor_id() == 0x1532
            && device.product_id() == 0x0c04
            && device.interface_number() == 0
            && (device.usage_page(), device.usage()) == (1, 2)
    });
    let Some(device) = interfaces.next() else {
        return Err("Firefly V2 disconnected.".into());
    };
    if interfaces.next().is_some() {
        return Err("More than one Firefly V2 matched.".into());
    }
    let device = device.open_device(&api)?;
    if operation == 1 {
        let [red, green, blue, _] = color;
        razer::exchange(&device, 0x3f, 0x0f, 2, &[1, 0, 1, 0, 0, 1, red, green, blue])?;
    }
    Ok(())
}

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
    let result = std::panic::catch_unwind(|| call(operation, rgb.to_le_bytes()));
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
