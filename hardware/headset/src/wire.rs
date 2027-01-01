pub const ID: [u8; 8] = *b"RLINEHS1";
pub const IDENTIFY: u32 = 0;
pub const RECEIVER: u32 = 1;
pub const BATTERY: u32 = 2;
pub const STATUS: u32 = 3;
pub const APPLY: u32 = 4;
pub const WIRELESS: u32 = 5;
pub const OMIT: u8 = 255;

pub const PREPARE: u32 = 30;
pub const TAKE: u32 = 31;
pub const INITIALIZE: u32 = 32;
pub const POLL: u32 = 33;
pub const RADIO_RETURNED: [u8; 4] = [0, 255, 0, 1];
pub const MUTE_UNCERTAIN: &str = "The last mute press is uncertain.";
pub const LIGHT: u32 = 34;
pub const DARK: u8 = 0;
pub const MUTED: u8 = 1;
pub const ACTIVE: u8 = 2;

pub const CONFIGURE: u32 = 35;
pub const RESTORE: u32 = 36;

pub const RECOVER: u32 = 37;

pub const PREPARE_USB: u32 = 38;
pub const RECOVER_USB: u32 = 39;

pub fn recovery_path(wireless: bool) -> Option<std::path::PathBuf> {
    let root = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let name = if wireless { "mic-session-v1" } else { "mic-session-usb-v1" };
    root.is_absolute().then(|| root.join("Redline").join(name))
}
