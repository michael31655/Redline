#[path = "../../backend.rs"]
mod backend;
#[path = "../../inventory.rs"]
mod inventory;

export_role!(b"example_");

fn dispatch(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize, String> {
    match (operation, input) {
        (33, []) => Ok(inventory::encode(
            &[(0xffff, 1, "Offline example")],
            output,
        )?),
        _ => Err("Unsupported example request.".into()),
    }
}

export_backend!(dispatch);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_only_example_metadata() {
        assert_eq!(redline_module_role_v1().to_le_bytes(), *b"example_");
        let mut output = [0; 554];
        let mut error = [0; 32];
        let size = unsafe {
            redline_backend_v1(
                33,
                std::ptr::null(),
                0,
                output.as_mut_ptr(),
                output.len() as u32,
                error.as_mut_ptr(),
                error.len() as u32,
            )
        };
        assert_eq!(size, 22);
        assert_eq!(&output[..7], &[1, 1, 255, 255, 1, 0, 15]);
        assert_eq!(&output[7..22], b"Offline example");
        assert_eq!(error, [0; 32]);
    }

    #[test]
    fn rejects_unknown_operations_bad_input_and_short_buffers() {
        let mut output = [0xa5; 21];
        let mut error = [0; 64];
        for (operation, input) in [(33, &[][..]), (33, &[1]), (0, &[]), (u32::MAX, &[])] {
            let result = unsafe {
                redline_backend_v1(
                    operation,
                    input.as_ptr(),
                    input.len() as u32,
                    output.as_mut_ptr(),
                    output.len() as u32,
                    error.as_mut_ptr(),
                    error.len() as u32,
                )
            };
            assert_eq!(result, -1);
            assert_eq!(output, [0xa5; 21]);
            assert_ne!(error[0], 0);
            error.fill(0);
        }
    }
}
