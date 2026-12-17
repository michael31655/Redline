use super::{Device, Module};
use crate::{Profile, Result};
use std::{fs, io, sync::{Mutex, OnceLock}};

static REPORTS: Mutex<()> = Mutex::new(());
static INITIALIZED: OnceLock<()> = OnceLock::new();

pub(crate) struct Aura(Module);

pub(crate) struct Topology {
    pub headers: u8,
    pub connected: [bool; 3],
}

pub(crate) fn open() -> Result<Aura> {
    Device::Aura.module().map(Aura)
}

pub(crate) fn initialize() {
    if Device::Aura.enabled() {
        std::thread::spawn(|| {
            if let Ok(board) = open() {
                if let Ok(_reports) = REPORTS.lock() {
                    board.ensure_dark_boot();
                }
            }
        });
    }
}

impl Aura {
    // All dispatches are serialized by the caller, including setup followed by
    // replay of the running profile. A live preview must win over that replay.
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

    pub(crate) fn apply(&self, profile: Profile, counts: [u8; 3]) -> Result<()> {
        let _reports = REPORTS.lock().map_err(|_| "Aura report access was interrupted.")?;
        self.ensure_dark_boot();
        self.apply_runtime(profile, counts)
    }

    fn apply_runtime(&self, profile: Profile, counts: [u8; 3]) -> Result<()> {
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

    fn ensure_dark_boot(&self) {
        INITIALIZED.get_or_init(|| {
            if let Err(error) = self.configure_dark_boot_once() {
                crate::settings::log("aura-dark-boot", &error.to_string());
            }
        });
    }

    fn configure_dark_boot_once(&self) -> Result<()> {
        let path = crate::settings::directory()?.join(".aura-dark-boot-v1");
        let identity = self.call::<8>(7, &[])?;
        match fs::read(&path) {
            Ok(previous) if previous == identity => return Ok(()),
            Ok(_) => (),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(error.into()),
        }
        self.call::<0>(6, &identity)?;
        let recorded = crate::settings::atomic_write(&path, &identity);
        let restore = if let Ok((mut profile, counts)) = crate::load_profile() {
            for index in [1, 2, 3] {
                profile[index] = None;
            }
            let brightness = crate::lighting_brightness();
            let colors = profile.map(|color| color.map(|color| crate::dim_color(color, brightness)));
            if colors.iter().any(Option::is_some) {
                self.apply_runtime(colors, counts)
            } else {
                Ok(())
            }
        } else {
            Ok(())
        };
        recorded?;
        restore?;
        crate::settings::log("aura-dark-boot", "Configured dark boot for the motherboard controller.");
        Ok(())
    }
}
