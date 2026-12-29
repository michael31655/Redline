#[path = "../../backend.rs"]
mod backend;
export_role!(b"mousepad");
mod model;
mod protocol;
mod wire;

fn metadata(
    operation: u32,
    input: &[u8],
    output: &mut [u8],
) -> Result<usize, Box<dyn std::error::Error>> {
    if operation != wire::METADATA || !input.is_empty() {
        return Err("Invalid mousepad metadata request.".into());
    }
    let data = model::encode();
    output
        .get_mut(..data.len())
        .ok_or("Mousepad layout buffer too small.")?
        .copy_from_slice(&data);
    Ok(data.len())
}

export_backend!(metadata);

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

#[test]
fn metadata_only_accepts_bounded_offline_queries() {
    let mut buffer = [0; 512];
    let n = metadata(wire::METADATA, &[], &mut buffer).unwrap();
    assert_eq!(&buffer[..n], model::encode());
    assert!(metadata(wire::METADATA, &[], &mut buffer[..n - 1]).is_err());
    assert!(metadata(wire::METADATA, &[1], &mut buffer).is_err());
    for op in [0, 1, u32::MAX] {
        assert!(metadata(op, &[], &mut buffer).is_err());
    }
}
