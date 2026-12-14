use super::{Device, Module};
use crate::{Color, Profile, Result};
use std::sync::Mutex;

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
        let _reports = REPORTS.lock().map_err(|_| "Aura report access was interrupted.")?;
        let mut bytes = [0; N];
        if self.0.call(operation, input, &mut bytes)? != N {
            return Err("Aura module returned an incomplete reply.".into());
        }
        Ok(bytes)
    }

    pub(crate) fn topology(&self) -> Result<Topology> {
        let [headers, a, b, c] = self.call(0, &[])?;
        Ok(Topology { headers, connected: [a != 0, b != 0, c != 0] })
    }

    pub(crate) fn apply(&self, profile: Profile, counts: [u8; 3]) -> Result<()> {
        let mut input = [0; 25];
        input[1..4].copy_from_slice(&counts);
        for (index, color) in profile.into_iter().enumerate() {
            if let Some(color) = color {
                input[0] |= 1 << index;
                input[4 + index * 3..7 + index * 3].copy_from_slice(&color);
            }
        }
        self.call::<0>(1, &input)?;
        Ok(())
    }

    pub(crate) fn firmware_snapshot(&self) -> Result<[u8; 10]> {
        self.call(2, &[])
    }

    pub(crate) fn save_firmware(&self, expected: [u8; 10], color: Color) -> Result<()> {
        let mut input = [0; 13];
        input[..10].copy_from_slice(&expected);
        input[10..].copy_from_slice(&color);
        self.call::<0>(3, &input)?;
        Ok(())
    }
}
