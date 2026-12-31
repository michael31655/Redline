mod editor;
pub(crate) use editor::{layout, Layout, Status};
#[cfg(test)]
pub(crate) use editor::fixture;

use super::{Device, Module};
use crate::{Profile, Result};
use std::sync::Mutex;

pub(crate) mod boot;

static REPORTS: Mutex<()> = Mutex::new(());

pub(crate) struct Aura(Module);

pub(crate) struct Topology {
    pub headers: u8,
    pub connected: [bool; 3],
}

pub(crate) fn open() -> Result<Aura> {
    Device::Aura.module().map(Aura)
}

impl Aura {
    fn call<const N: usize>(&self, operation: u32, input: &[u8]) -> Result<[u8; N]> {
        let mut bytes = [0; N];
        if self.0.call(operation, input, &mut bytes)? != N {
            return Err("Aura module returned an incomplete reply.".into());
        }
        Ok(bytes)
    }

    pub(crate) fn topology(&self) -> Result<Topology> {
        let _reports = REPORTS.lock().map_err(|_| "Aura report access was interrupted.")?;
        let [headers, a, b, c] = self.call(0, &[])?;
        Ok(Topology { headers, connected: [a != 0, b != 0, c != 0] })
    }

    pub(crate) fn status(&self) -> Result<[Status; 4]> {
        let _reports = REPORTS.lock().map_err(|_| "Aura report access was interrupted.")?;
        editor::decode_status(self.call(9, &[])?)
    }

    pub(crate) fn apply(&self, profile: Profile, counts: [u8; 3]) -> Result<()> {
        let _reports = REPORTS.lock().map_err(|_| "Aura report access was interrupted.")?;
        let input = runtime_request(profile, counts);
        if input[0] != 0 {
            self.call::<0>(1, &input)?;
        }
        Ok(())
    }
}

fn runtime_request(profile: Profile, counts: [u8; 3]) -> [u8; 25] {
    let mut input = [0; 25];
    input[1..4].copy_from_slice(&counts);
    for index in [0, 4, 5, 6] {
        if let Some(color) = profile[index] {
            input[0] |= 1 << index;
            input[4 + index * 3..7 + index * 3].copy_from_slice(&color);
        }
    }
    input
}

#[test]
fn runtime_frame_contains_only_board_colors_at_the_original_offsets() {
    let colors = std::array::from_fn(|i| Some([i as u8 + 1; 3]));
    let request = runtime_request(colors, [10,20,30]);
    assert_eq!(&request[..7], &[0x71,10,20,30,1,1,1]);
    assert_eq!(&request[7..16], &[0;9]);
    assert_eq!(&request[16..], &[5,5,5,6,6,6,7,7,7]);
    let mut single = [None;7];
    single[6] = Some([0,255,100]);
    let request = runtime_request(single, [120;3]);
    assert_eq!(request[0], 1 << 6);
    assert_eq!(&request[4..22], &[0;18]);
    assert_eq!(&request[22..], &[0,255,100]);
}
