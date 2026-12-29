//! Shared only with the read-only USB inventory. Opening a controller also
//! requires the exact interface and usage checks in protocol::identify.
pub(crate) const INVENTORY: (u16, u16, &str) = (0x0b05, 0x19af, "ASUS Aura");
