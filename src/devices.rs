use crate::{profile_path, Result};

#[path = "../hardware/keyboard.rs"]
mod keyboard;
pub use keyboard::*;
#[path = "../hardware/naga.rs"]
mod naga;
pub use naga::*;

pub fn put_file(name: &str, text: &str) -> Result<()> {
    crate::settings::atomic_write(&profile_path()?.with_file_name(name), text.as_bytes())
}
