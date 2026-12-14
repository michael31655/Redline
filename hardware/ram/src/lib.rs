#![cfg(windows)]

#[path = "../../backend.rs"]
mod backend;
mod protocol;

use protocol::Result;

fn dispatch(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    match (operation, input, output) {
        (0, [], []) => {
            protocol::verify_module()?;
            Ok(0)
        }
        (1, [selected, installed, bytes @ ..], [written])
            if *selected <= 15 && (1..=15).contains(installed) && bytes.len() == 72 =>
        {
            let leds = bytes.as_chunks::<3>().0;
            let selected = std::array::from_fn(|index| selected & (1 << index) != 0);
            let installed = std::array::from_fn(|index| installed & (1 << index) != 0);
            *written = protocol::apply(leds, selected, installed)? as u8;
            Ok(1)
        }
        (2, [], []) => {
            protocol::check_driver()?;
            Ok(0)
        }
        _ => Err("Invalid RAM lighting module command.".into()),
    }
}

export_backend!(dispatch);
