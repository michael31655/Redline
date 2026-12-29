pub const METADATA: u32 = 32;
pub const VERSION: u8 = 1;
pub const STRIPES: u8 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ink {
    Outline = 0,
    Edge = 1,
    Field = 2,
    Surface = 3,
    Light = 4,
    Dim = 5,
}
