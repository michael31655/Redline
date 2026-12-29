pub const VENDOR: u16 = 0x1b1c;
pub const PUMP: [(u16, u16, &str); 2] = [
    (VENDOR, 0x0c32, "Corsair Commander ST"),
    (VENDOR, 0x0c1c, "Corsair Commander Core"),
];
pub const XT: (u16, u16, &str) = (VENDOR, 0x0c2a, "Corsair Commander Core XT");
pub const PRO: (u16, u16, &str) = (VENDOR, 0x0c10, "Corsair Commander Pro");
pub const ALL: [(u16, u16, &str); 4] = [PUMP[0], PUMP[1], XT, PRO];

pub fn supports_pump(pid: u16) -> bool {
    PUMP.iter().any(|model| model.1 == pid)
}
