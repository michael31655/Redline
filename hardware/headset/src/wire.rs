//! Headset v1. All multi-byte fields are little endian. A dash is zero bytes.
//! No raw HID access, pointers, or OS handles cross the DLL boundary.
pub const ID: [u8; 8] = *b"RLINEHS1";
pub const IDENTIFY: u32 = 0; // - -> ID (offline)
pub const RECEIVER: u32 = 1; // check link -> receiver ID state, wired ID state, linked
pub const BATTERY: u32 = 2; // - -> percent, charging, wireless
pub const STATUS: u32 = 3; // - -> battery, Hz:u16 (0 unknown), settings, receiver
pub const APPLY: u32 = 4; // brightness, sleep enabled, minutes -> -
pub const WIRELESS: u32 = 5; // - -> wireless
pub const OMIT: u8 = 255; // unknown/unchanged brightness or sleep (minutes then 0)

// Session operations after PREPARE require the returned 8-byte token as a prefix.
// The host preserves the existing Windows mute state during TAKE and INITIALIZE.
pub const PREPARE: u32 = 30; // - -> token (read-only identity check)
pub const TAKE: u32 = 31; // - -> -
pub const INITIALIZE: u32 = 32; // - -> -
pub const POLL: u32 = 33; // wait -> presses, battery
pub const LIGHT: u32 = 34; // muted, logo RGB -> -
pub const CONFIGURE: u32 = 35; // settings -> -
pub const RESTORE: u32 = 36; // - -> -

// Recovery only returns an interrupted session to firmware. No caller
// supplies an endpoint, mode or register. 0 = no change, 1 = restored.
pub const RECOVER: u32 = 37;

pub fn recovery_path() -> Option<std::path::PathBuf> {
    let root = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    root.is_absolute()
        .then(|| root.join("Redline").join("mic-session-v1"))
}
