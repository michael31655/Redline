// v1. All multi-byte host fields use little endian. Onboard snapshots retain device byte order.
pub const MAGIC: &[u8; 8] = b"RLNAGA01";
pub const IDENTIFY: u32 = 0;
pub const OPEN: u32 = 1;
pub const CLOSE: u32 = 2;
pub const SERIAL: u32 = 3;
pub const DPI: u32 = 4;
pub const SET_DPI: u32 = 5;
pub const RGB: u32 = 6;
pub const STAGES: u32 = 7;
pub const BINDING: u32 = 8;
pub const SET_STAGES: u32 = 9;
pub const SET_BINDINGS: u32 = 10;
pub const RAW_ID: u32 = 11;
pub const MAX_BATCH: usize = 240;
pub const SERIAL_BYTES: usize = 512;
pub const MIN_DPI: u16 = 100;
pub const MAX_DPI: u16 = 16_000;

pub fn naga_assignable(source: u8) -> bool {
    matches!(source, 3..=5 | 0x0b..=0x0c | 0x34..=0x35 | 0x40..=0x4b | 0x50..=0x56)
}
