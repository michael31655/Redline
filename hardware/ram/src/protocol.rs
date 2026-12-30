type Color = [u8; 3];
pub(super) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    },
    Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE},
    Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    },
    System::{
        Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
        IO::DeviceIoControl,
    },
};

const LOAD_SIGNED_MODULE: u32 = (41_394 << 16) | (0x821 << 2);
const INVOKE_MODULE: u32 = (41_394 << 16) | (0x841 << 2);
const BUSY: &str = "The SMBus is busy. Try again after other hardware tools release it.";
const SLOT_ADDRESSES: [u8; 4] = [0x18, 0x19, 0x1a, 0x1b];
const SMBUS_NO_ACK: i32 = 433;
const MODULE_FILE: &str = "SmbusPIIX4.bin";
const MODULE_SIZE: u64 = 42_404;
const MODULE_SHA256: [u8; 32] = [
    0x91, 0xf9, 0xb4, 0xb1, 0xc3, 0x9e, 0x3d, 0x39, 0x9c, 0xe4, 0x84, 0x77, 0xa8, 0x9d, 0x8f, 0x6b,
    0xd3, 0xe5, 0x8a, 0x22, 0x41, 0x06, 0x4a, 0x4d, 0xae, 0xc3, 0xa1, 0x51, 0x3d, 0xff, 0x56, 0xe5,
];

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn sha256(image: &[u8]) -> Result<[u8; 32]> {
    let mut digest = [0; 32];
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            image.as_ptr(),
            u32::try_from(image.len())?,
            digest.as_mut_ptr(),
            digest.len() as u32,
        )
    };
    if status != 0 {
        return Err(format!("Windows could not verify the SMBus module ({status:#x}).").into());
    }
    Ok(digest)
}

fn read_module(path: &Path) -> Result<Option<Vec<u8>>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut image = Vec::with_capacity(MODULE_SIZE as usize);
    file.take(MODULE_SIZE + 1).read_to_end(&mut image)?;
    if image.len() as u64 != MODULE_SIZE || sha256(&image)? != MODULE_SHA256 {
        return Err(format!(
            "The signed SMBus module failed verification at {}.",
            path.display()
        )
        .into());
    }
    Ok(Some(image))
}

fn verified_module() -> Result<Vec<u8>> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::UI::Shell::IsUserAnAdmin;
    if unsafe { IsUserAnAdmin() } == 0 || !std::env::args_os().skip(1).eq(["--admin-startup"]) {
        return Err("RAM control requires installed administrator startup.".into());
    }
    let base = crate::installation::program_files()?;
    let app = base.join("Redline");
    let hardware = app.join("Hardware");
    let module = hardware.join(MODULE_FILE);
    if !base.is_absolute() || std::env::current_exe()? != app.join("Redline.exe") {
        return Err("Invalid Redline installation.".into());
    }
    for path in [&base, &app, &hardware, &module] {
        if path.symlink_metadata()?.file_attributes() & 0x400 != 0 {
            return Err("Redirected RAM path refused.".into());
        }
    }
    read_module(&module)?.ok_or("Missing signed RAM component.".into())
}

fn open_driver_handle() -> io::Result<Handle> {
    let handle = unsafe {
        CreateFileW(
            windows_sys::core::w!(r"\\?\GLOBALROOT\Device\PawnIO"),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(Handle(handle))
}

fn open_driver() -> Result<Handle> {
    open_driver_handle().map_err(driver_error)
}

fn driver_error(error: io::Error) -> Box<dyn std::error::Error> {
    match error.kind() {
        io::ErrorKind::PermissionDenied =>
            "PawnIO access denied. Check RAM startup in Settings and sign in again.".into(),
        io::ErrorKind::NotFound =>
            "PawnIO unavailable. Use Redline Setup with RAM startup enabled.".into(),
        _ => format!("Could not open PawnIO. Check the driver installation. {error}").into(),
    }
}

#[test]
fn driver_errors_distinguish_missing_from_access_denied() {
    let message = |code| driver_error(io::Error::from_raw_os_error(code)).to_string();
    assert!(message(5).contains("access denied"));
    assert!(message(2).contains("Setup"));
    assert!(message(32).contains("32"));
}

fn io_status(error: &(dyn std::error::Error + 'static)) -> Option<i32> {
    error
        .downcast_ref::<io::Error>()
        .and_then(io::Error::raw_os_error)
        .or_else(|| error.source().and_then(io_status))
}

fn no_ack(error: &(dyn std::error::Error + 'static)) -> bool {
    io_status(error) == Some(SMBUS_NO_ACK)
}

struct BusLock(Handle);

impl BusLock {
    fn acquire() -> Result<Self> {
        let raw = unsafe {
            CreateMutexW(
                null(),
                0,
                windows_sys::core::w!("Global\\Access_SMBUS.HTP.Method"),
            )
        };
        if raw.is_null() {
            return Err(BUSY.into());
        }
        let handle = Handle(raw);
        let state = unsafe { WaitForSingleObject(raw, 800) };
        if state == WAIT_OBJECT_0 {
            return Ok(Self(handle));
        }
        if state == 0x80 {
            unsafe { ReleaseMutex(raw) };
        }
        Err(BUSY.into())
    }
}

impl Drop for BusLock {
    fn drop(&mut self) {
        unsafe { ReleaseMutex(self.0 .0) };
    }
}

struct Bus(Handle);

impl Bus {
    fn open() -> Result<Self> {
        let image = verified_module()?;
        let bus = Self(open_driver()?);
        bus.request(LOAD_SIGNED_MODULE, &image, &mut [])?;
        let ids = bus.call::<3>(b"ioctl_identity", &[])?;
        if ids[2] as u32 != 0x790b_1022 {
            return Err("This SMBus controller is outside the supported AMD path.".into());
        }
        Ok(bus)
    }

    fn request(&self, command: u32, input: &[u8], output: &mut [u8]) -> Result<()> {
        let mut bytes = 0;
        let received = unsafe {
            DeviceIoControl(
                self.0 .0,
                command,
                input.as_ptr().cast(),
                input.len() as u32,
                output.as_mut_ptr().cast(),
                output.len() as u32,
                &mut bytes,
                null_mut(),
            )
        };
        if received == 0 {
            return Err(io::Error::last_os_error().into());
        }
        if bytes as usize != output.len() {
            return Err("Incomplete response from the SMBus driver.".into());
        }
        Ok(())
    }

    fn call<const N: usize>(&self, operation: &[u8], input: &[u64]) -> Result<[u64; N]> {
        if operation.len() > 32 || input.len() > 5 {
            return Err("Invalid SMBus operation or argument count.".into());
        }
        let mut request = [0; 72];
        request[..operation.len()].copy_from_slice(operation);
        for (word, value) in request[32..].as_chunks_mut::<8>().0.iter_mut().zip(input) {
            *word = value.to_le_bytes();
        }
        let mut output = [0u64; N];
        let bytes = unsafe { std::slice::from_raw_parts_mut(output.as_mut_ptr().cast(), N * 8) };
        self.request(INVOKE_MODULE, &request[..32 + input.len() * 8], bytes)?;
        Ok(output)
    }

    fn select(&self, port: u64) -> Result<u64> {
        Ok(self.call::<1>(b"ioctl_piix4_port_sel", &[port])?[0])
    }

    fn read(&self, address: u8, register: u8) -> Result<u8> {
        let word = self.call::<1>(
            b"ioctl_smbus_xfer",
            &[address.into(), 1, register.into(), 2],
        )?[0];
        Ok(u8::try_from(word)?)
    }

    fn write(&self, address: u8, register: u8, value: u8) -> Result<()> {
        self.call::<0>(
            b"ioctl_smbus_xfer",
            &[address.into(), 0, register.into(), 2, value.into()],
        )?;
        Ok(())
    }
}

trait LightingBus {
    fn select_port(&self, port: u64) -> Result<u64>;
    fn identity(&self, address: u8) -> Result<bool>;
    fn verify(&self, address: u8) -> Result<()>;
    fn send(&self, address: u8, colors: &[Color; 6]) -> Result<()>;
}

impl LightingBus for Bus {
    fn select_port(&self, port: u64) -> Result<u64> {
        self.select(port)
    }

    fn identity(&self, address: u8) -> Result<bool> {
        let vendor = match self.read(address, 0x43) {
            Ok(v) => v,
            Err(err) if no_ack(err.as_ref()) => return Ok(false),
            Err(err) => return Err(err),
        };
        if !matches!(vendor, 0x1a..=0x1c) {
            return Ok(false);
        }
        self.require_runtime_mode(address)?;
        Ok(true)
    }

    fn verify(&self, address: u8) -> Result<()> {
        self.verify_module(address)
    }
    fn send(&self, address: u8, colors: &[Color; 6]) -> Result<()> {
        self.send_frame(address, colors)
    }
}

impl Bus {
    fn verify_module(&self, address: u8) -> Result<()> {
        self.require_runtime_mode(address)?;
        self.write(address, 0x61, 0)?;
        self.write(address, 0x21, 0)?;
        let mut info = [0; 32];
        for byte in &mut info {
            *byte = self.read(address, 0x40)?;
        }
        if info[..4] != [0x1c, 0x1b, 0x01, 0x0b]
            || info[28] != 4
            || self.read(address, 0x42)? != crc8(&info)
        {
            return Err(
                "A DIMM did not confirm the expected Corsair RGB controller identity.".into(),
            );
        }
        Ok(())
    }

    fn send_frame(&self, address: u8, colors: &[Color; 6]) -> Result<()> {
        let (effect, pixels) = static_packets(colors);

        self.commit_lighting_packet(address, &effect, 1)?;
        self.commit_lighting_packet(address, &pixels, 2)?;
        thread::sleep(Duration::from_millis(200));
        self.verify_module(address)
    }

    fn commit_lighting_packet(&self, address: u8, bytes: &[u8], kind: u8) -> Result<()> {
        self.require_runtime_mode(address)?;
        self.write(address, 0x0b, 0)?;
        self.write(address, 0x21, 0)?;
        for &byte in bytes {
            self.write(address, 0x20, byte)?;
        }
        if self.read(address, 0x42)? != crc8(bytes) {
            return Err(
                "The DIMM lighting checksum did not match. The packet was discarded.".into(),
            );
        }
        self.write(address, 0x82, kind)?;
        thread::sleep(Duration::from_millis(25));
        self.wait_until_ready(address)?;
        self.require_runtime_mode(address)
    }

    fn require_runtime_mode(&self, address: u8) -> Result<()> {
        if !matches!(self.read(address, 0x43)?, 0x1a..=0x1c) {
            return Err("The RGB controller identity changed.".into());
        }
        match self.read(address, 0x44)? {
            4 => Ok(()),
            1 => Err("The RGB controller entered firmware-update mode.".into()),
            _ => Err("RAM lighting stopped responding. Close other RGB tools before retrying.".into()),
        }
    }

    fn wait_until_ready(&self, address: u8) -> Result<()> {
        let deadline = Instant::now() + Duration::from_millis(400);
        loop {
            match self.read(address, 0x30) {
                Ok(status) if status & 8 == 0 => return Ok(()),
                Ok(_) => (),
                Err(error) if no_ack(error.as_ref()) => (),
                Err(error) => return Err(error),
            }
            if Instant::now() >= deadline {
                return Err("The DIMM did not become ready for RGB data.".into());
            }
            thread::sleep(Duration::from_millis(8));
        }
    }
}

fn static_packets(colors: &[Color; 6]) -> ([u8; 20], [u8; 24]) {
    let mut effect = [0; 20];
    effect[0] = 0x10;
    effect[2] = 1;
    effect[4..7].copy_from_slice(&colors[0]);
    effect[7] = 0xff;
    effect[8..11].copy_from_slice(&colors[0]);
    effect[11] = 0xff;

    let mut pixels = [0xff; 24];
    for (pixel, color) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(colors) {
        pixel[..3].copy_from_slice(color);
    }
    (effect, pixels)
}

fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0, |mut crc, &byte| {
        crc ^= byte;
        for _ in 0..8 {
            crc = (crc << 1) ^ if crc & 0x80 != 0 { 7 } else { 0 };
        }
        crc
    })
}

pub(super) fn apply(frame: &[[u8; 3]; 24], mask: u8) -> Result<()> {
    if mask == 0 || mask > 15 {
        return Err("Invalid DIMM selection.".into());
    }
    if super::ui::scan() != Some([super::ui::Dimm::Rgb; 4]) {
        return Err("Expected four supported Corsair DDR5 modules.".into());
    }
    let _lock = BusLock::acquire()?;
    let bus = Bus::open()?;
    transaction(&bus, frame, mask)
}

fn transaction(bus: &impl LightingBus, frame: &[Color; 24], mask: u8) -> Result<()> {
    if mask == 0 || mask > 15 {
        return Err("Invalid DIMM selection.".into());
    }
    let original = bus.select_port(u64::MAX)?;
    if original > 4 {
        return Err("Invalid original SMBus port.".into());
    }
    let result = (|| {
        let mut ports = [0u8; 2];
        for (port, found) in ports.iter_mut().enumerate() {
            bus.select_port(port as u64)?;
            for (i, address) in SLOT_ADDRESSES.into_iter().enumerate() {
                if bus.identity(address)? {
                    *found |= 1 << i;
                }
            }
        }
        let port = match ports {
            [15, 0] => 0,
            [0, 15] => 1,
            _ => return Err("Incomplete or ambiguous RAM lighting bus. No colors sent.".into()),
        };
        bus.select_port(port)?;
        for addr in SLOT_ADDRESSES {
            bus.verify(addr)?;
        }
        for (index, (address, colors)) in SLOT_ADDRESSES
            .into_iter()
            .zip(frame.as_chunks::<6>().0)
            .enumerate()
        {
            if mask & (1 << index) != 0 {
                bus.send(address, colors)?;
            }
        }
        Ok(())
    })();
    match (result, bus.select_port(original)) {
        (outcome, Ok(_)) => outcome,
        (Ok(()), Err(error)) => Err(format!("Could not restore the SMBus port. {error}").into()),
        (Err(cause), Err(error)) => Err(format!("Could not restore the SMBus port. {error} RGB transfer failed. {cause}").into()),
    }
}

#[cfg(test)]
mod offline {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct Mock {
        port: Cell<u64>,
        ports: [u8; 2],
        bad: Option<u8>,
        fail: Option<u8>,
        sent: RefCell<Vec<(u8, Color)>>,
    }

    struct Interrupted {
        bus: Mock,
        calls: Cell<usize>,
        failure: usize,
        fail_restore: bool,
        restored: Cell<bool>,
    }

    impl Interrupted {
        fn stage(&self) -> Result<()> {
            let next = self.calls.get() + 1;
            self.calls.set(next);
            if next == self.failure { return Err("interrupted".into()); }
            Ok(())
        }
    }

    impl LightingBus for Interrupted {
        fn select_port(&self, port: u64) -> Result<u64> {
            if port == 3 {
                assert!(!self.restored.replace(true));
                if self.fail_restore { return Err("port unavailable".into()); }
            } else {
                self.stage()?;
            }
            self.bus.select_port(port)
        }
        fn identity(&self, address: u8) -> Result<bool> {
            self.stage()?;
            self.bus.identity(address)
        }
        fn verify(&self, address: u8) -> Result<()> {
            self.stage()?;
            self.bus.verify(address)
        }
        fn send(&self, address: u8, colors: &[Color; 6]) -> Result<()> {
            self.stage()?;
            self.bus.send(address, colors)
        }
    }

    #[test]
    fn every_failed_bus_stage_stops_and_reports_port_recovery() {
        for failure in 1usize..=21 {
            for fail_restore in [false, true] {
                let bus = Interrupted {
                    bus: Mock { ports: [15, 0], ..Default::default() },
                    calls: Cell::new(0),
                    failure,
                    fail_restore,
                    restored: Cell::new(false),
                };
                let result = transaction(&bus, &[[7; 3]; 24], 15);
                assert_eq!(bus.calls.get(), failure.min(20));
                assert_eq!(bus.bus.sent.borrow().len(), failure.saturating_sub(17));
                assert_eq!(bus.restored.get(), failure > 1);
                if failure > 1 && !fail_restore { assert_eq!(bus.bus.port.get(), 3); }
                if failure == 21 && !fail_restore {
                    result.unwrap();
                } else {
                    let error = result.unwrap_err().to_string();
                    assert_eq!(error.contains("interrupted"), failure <= 20);
                    assert_eq!(error.contains("port unavailable"), failure > 1 && fail_restore);
                }
            }
        }
    }

    impl LightingBus for Mock {
        fn select_port(&self, port: u64) -> Result<u64> {
            if port == u64::MAX {
                return Ok(3);
            }
            Ok(self.port.replace(port))
        }
        fn identity(&self, address: u8) -> Result<bool> {
            Ok(self.ports[self.port.get() as usize] & (1 << (address - 0x18)) != 0)
        }
        fn verify(&self, address: u8) -> Result<()> {
            if Some(address) == self.bad {
                return Err("wrong identity".into());
            }
            Ok(())
        }
        fn send(&self, address: u8, colors: &[Color; 6]) -> Result<()> {
            if Some(address) == self.fail {
                return Err("checksum".into());
            }
            self.sent.borrow_mut().push((address, colors[0]));
            Ok(())
        }
    }

    #[test]
    fn discovery_requires_all_four_on_exactly_one_port_before_color() {
        for a in 0..16 {
            for b in 0..16 {
                let bus = Mock {
                    ports: [a, b],
                    ..Default::default()
                };
                let ok = matches!([a, b], [15, 0] | [0, 15]);
                assert_eq!(transaction(&bus, &[[0; 3]; 24], 15).is_ok(), ok);
                assert_eq!(bus.sent.borrow().len(), if ok { 4 } else { 0 });
                assert_eq!(bus.port.get(), 3);
            }
        }
    }

    #[test]
    fn preflight_precedes_pixels_and_errors_stop_the_transaction() {
        for (bad, fail, count) in [(Some(0x1b), None, 0), (None, Some(0x1a), 2)] {
            let bus = Mock {
                ports: [0, 15],
                bad,
                fail,
                ..Default::default()
            };
            assert!(transaction(&bus, &[[0; 3]; 24], 15).is_err());
            assert_eq!(bus.sent.borrow().len(), count);
            assert_eq!(bus.port.get(), 3);
        }
    }

    #[test]
    fn only_requested_slots_are_written_for_every_mask() {
        for mask in 0..=255 {
            let bus = Mock {
                ports: [0, 15],
                ..Default::default()
            };
            let valid = (1..=15).contains(&mask);
            assert_eq!(transaction(&bus, &[[0; 3]; 24], mask).is_ok(), valid);
            let sent = bus.sent.borrow();
            let bits = sent
                .iter()
                .fold(0u8, |acc, (address, _)| acc | 1 << (address - 0x18));
            assert_eq!(bits, if valid { mask } else { 0 });
        }
    }

    #[test]
    fn selected_slots_use_six_led_strides() {
        let bus = Mock {
            ports: [15, 0],
            ..Default::default()
        };
        transaction(&bus, &std::array::from_fn(|i| [i as u8; 3]), 10).unwrap();
        assert_eq!(*bus.sent.borrow(), [(0x19, [6; 3]), (0x1b, [18; 3])]);
        assert_eq!(bus.port.get(), 3);
    }
}

#[cfg(test)]
#[test]
fn static_packets_keep_the_six_rgb_values_in_led_order() {
    assert_eq!(crc8(b"123456789"), 0xf4);
    let colors = [
        [1, 2, 3],
        [4, 5, 6],
        [7, 8, 9],
        [10, 11, 12],
        [13, 14, 15],
        [16, 17, 18],
    ];
    let (effect, pixels) = static_packets(&colors);
    assert_eq!(
        effect,
        [0x10, 0, 1, 0, 1, 2, 3, 255, 1, 2, 3, 255, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(
        pixels,
        [
            1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255, 13, 14, 15, 255, 16, 17, 18,
            255
        ]
    );
}
