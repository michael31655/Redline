//! AMD PIIX4 SMBus transport for DIMM lighting with a pinned PawnIO module.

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

// Public driver IOCTL ABI. No vendor app or user-mode PawnIO library is loaded.
const LOAD_SIGNED_MODULE: u32 = (41_394 << 16) | (0x821 << 2);
const INVOKE_MODULE: u32 = (41_394 << 16) | (0x841 << 2);
const BUSY: &str = "The SMBus is busy. Try again after other hardware tools release it.";
const SLOT_ADDRESSES: [u8; 4] = [0x18, 0x19, 0x1a, 0x1b];
// PawnIO maps a missing SMBus acknowledgment to STATUS_NO_SUCH_DEVICE.
const SMBUS_NO_ACK: i32 = 433;
const MODULE_FILE: &str = "SmbusPIIX4.bin";
const MODULE_SIZE: u64 = 42_404;
// Official signed PawnIO.Modules 0.2.12, matched to the portable build script.
const MODULE_SHA256: [u8; 32] = [
    0x91, 0xf9, 0xb4, 0xb1, 0xc3, 0x9e, 0x3d, 0x39, 0x9c, 0xe4, 0x84, 0x77, 0xa8, 0x9d,
    0x8f, 0x6b, 0xd3, 0xe5, 0x8a, 0x22, 0x41, 0x06, 0x4a, 0x4d, 0xae, 0xc3, 0xa1, 0x51,
    0x3d, 0xff, 0x56, 0xe5,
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
        return Err(format!("The signed SMBus module failed verification at {}.", path.display()).into());
    }
    Ok(Some(image))
}

fn verified_module() -> Result<Vec<u8>> {
    let executable = std::env::current_exe()?;
    let directory = executable.parent().ok_or("Redline's folder is unavailable.")?;
    if let Some(module) = read_module(&directory.join("Ram Driver").join(MODULE_FILE))? {
        return Ok(module);
    }
    let installed_next_to_exe = directory.join("Components").join(MODULE_FILE);
    if let Some(module) = read_module(&installed_next_to_exe)? {
        return Ok(module);
    }
    let program_files = std::env::var_os("ProgramFiles").ok_or("Program Files is unavailable.")?;
    let installed = std::path::PathBuf::from(program_files).join("Redline").join("Components").join(MODULE_FILE);
    read_module(&installed)?.ok_or("The signed SMBus module is missing. Repair Redline Setup or extract the full portable bundle.".into())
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
    open_driver_handle().map_err(|error| {
        if error.kind() == io::ErrorKind::PermissionDenied {
            "Windows denied Redline access to the installed PawnIO driver.".into()
        } else if error.kind() == io::ErrorKind::NotFound {
            "Windows could not open PawnIO. Check that Redline Setup finished and complete any requested restart.".into()
        } else {
            format!("Unable to open the signed PawnIO driver ({error}).").into()
        }
    })
}

pub(super) fn verify_module() -> Result<()> {
    verified_module().map(drop)
}

pub(super) fn check_driver() -> Result<()> {
    open_driver().map(drop)
}

pub(super) fn driver_needs_elevation() -> Result<bool> {
    match open_driver_handle() {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Ok(true),
        Err(error) => Err(format!("Unable to open the signed PawnIO driver ({error}).").into()),
    }
}

fn io_status(error: &(dyn std::error::Error + 'static)) -> Option<i32> {
    error.downcast_ref::<io::Error>().and_then(io::Error::raw_os_error)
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
        if ids[2] as u16 != 0x1022 {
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

    fn read_probe(&self, address: u8, register: u8, installed: bool) -> Result<Option<u8>> {
        let retries = if installed { 2 } else { 0 };
        for attempt in 0..=retries {
            match self.read(address, register) {
                Ok(value) => return Ok(Some(value)),
                Err(error) if no_ack(error.as_ref()) && attempt < retries => {
                    thread::sleep(Duration::from_millis(4));
                }
                Err(error) if no_ack(error.as_ref()) => return Ok(None),
                Err(error) => return Err(error),
            }
        }
        Ok(None)
    }

    fn rgb_protocol(&self, address: u8, installed: bool) -> Result<Option<u8>> {
        // These identity registers have no advancing FIFO or write side effects.
        let vendor = self.read_probe(address, 0x43, installed)?;
        if matches!(vendor, Some(0x1a..=0x1c)) {
            self.read_probe(address, 0x44, installed)
        } else {
            Ok(None)
        }
    }

    fn verify_module(&self, address: u8) -> Result<()> {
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

    fn send_frame(&self, address: u8, colors: &[Color]) -> Result<()> {
        let colors = <&[Color; 6]>::try_from(colors)?;
        let (effect, pixels) = static_packets(colors);

        // Binho AN0016 §5.4 bench-tested this sequence on the six-LED
        // Vengeance RGB RS DDR5. Effect selection is volatile and the
        // controller accepts pixel data only while the effect is static.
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
            return Err("The DIMM lighting checksum did not match. The packet was discarded.".into());
        }
        self.write(address, 0x82, kind)?;
        // Give the device time to assert its busy flag before checking it.
        thread::sleep(Duration::from_millis(25));
        self.wait_until_ready(address)?;
        self.require_runtime_mode(address)
    }

    fn require_runtime_mode(&self, address: u8) -> Result<()> {
        match self.rgb_protocol(address, true)? {
            Some(4) => Ok(()),
            Some(1) => Err("The RGB controller entered firmware-update mode.".into()),
            _ => Err("The normal RGB controller stopped responding.".into()),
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
    effect[0] = 0x10; // Static.
    effect[2] = 1; // Custom color.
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

fn slot_mask(slots: [bool; 4]) -> u8 {
    slots.into_iter().enumerate().fold(0, |mask, (slot, found)| mask | (u8::from(found) << slot))
}

fn choose_rgb_port(observed: [[bool; 4]; 2], expected: [bool; 4]) -> Result<usize> {
    let [a, b] = observed.map(slot_mask);
    let want = slot_mask(expected);
    match (a == want, b == want) {
        (true, false) => return Ok(0),
        (false, true) => return Ok(1),
        (true, true) => return Err("Two SMBus ports matched the DIMMs. Port identity is ambiguous.".into()),
        (false, false) => (),
    }
    // Only use a partial port when it is the sole responder and every
    // responding address belongs to a Corsair DIMM confirmed by SMBIOS.
    if a != 0 && b == 0 && a & !want == 0 {
        return Ok(0);
    }
    if b != 0 && a == 0 && b & !want == 0 {
        return Ok(1);
    }
    Err(format!("Could not identify the RAM RGB bus (expected {want:#x}, ports {a:#x}/{b:#x}).").into())
}

pub(super) fn apply(frame: &[Color], requested: [bool; 4], expected: [bool; 4]) -> Result<usize> {
    if !requested
        .into_iter()
        .zip(expected)
        .any(|(selected, installed)| selected && installed)
    {
        return Ok(0);
    }
    let _lock = BusLock::acquire()?;
    let bus = Bus::open()?;
    let original = bus.select(u64::MAX)?;
    let result = (|| {
        let mut protocols = [[None; 4]; 2];
        for (port, states) in protocols.iter_mut().enumerate() {
            bus.select(port as u64)?;
            for (slot, (state, address)) in states.iter_mut().zip(SLOT_ADDRESSES).enumerate() {
                *state = bus.rgb_protocol(address, expected[slot])?;
            }
        }
        let observed = protocols.map(|slots| slots.map(|version| version == Some(4)));
        let selected_port = choose_rgb_port(observed, expected)?;
        bus.select(selected_port as u64)?;
        let available = observed[selected_port];
        let targets = SLOT_ADDRESSES
            .into_iter()
            .zip(expected)
            .enumerate()
            .filter_map(|(index, (address, installed))| {
                (installed && requested[index] && available[index]).then_some((index, address))
            });
        let mut sent = 0;
        let mut failures = Vec::new();
        let labels = ["A1", "A2", "B1", "B2"];
        for (index, label) in labels.into_iter().enumerate() {
            if expected[index] && requested[index] && !available[index] {
                let message = match protocols[selected_port][index] {
                    Some(1) => "RGB controller reports firmware-update mode.",
                    Some(_) => "RGB controller reports an unsupported protocol.",
                    None => "RGB controller did not respond.",
                };
                failures.push(format!("{label}: {message}"));
            }
        }
        for (index, address) in targets {
            let result = bus.verify_module(address).and_then(|()| {
                bus.send_frame(address, &frame[index * 6..index * 6 + 6])
            });
            match result {
                Ok(()) => sent += 1,
                Err(error) => {
                    failures.push(format!("{}: {error}", labels[index]));
                    if io_status(error.as_ref()).is_some_and(|status| status != SMBUS_NO_ACK) {
                        // A shared-bus error can affect the following DIMMs too.
                        break;
                    }
                }
            }
        }
        if failures.is_empty() {
            Ok(sent)
        } else {
            Err(format!("Applied to {sent} DIMMs. {}", failures.join(" ")).into())
        }
    })();
    let restore = bus.select(original);
    match (result, restore) {
        (Ok(sent), Ok(_)) => Ok(sent),
        (Err(error), Ok(_)) => Err(error),
        (_, Err(error)) => {
            Err(format!("Could not restore the SMBus port selection. {error}").into())
        }
    }
}

#[cfg(test)]
#[test]
fn partial_discovery_is_limited_to_one_port_and_known_populated_slots() {
    let empty = [false; 4];
    let all = [true; 4];
    let partial = [true, true, false, true];
    assert_eq!(choose_rgb_port([partial, empty], all).unwrap(), 0);
    assert_eq!(choose_rgb_port([empty, partial], all).unwrap(), 1);
    assert_eq!(choose_rgb_port([all, partial], all).unwrap(), 0);
    assert!(choose_rgb_port([partial, partial], all).is_err());
    assert!(choose_rgb_port([all, all], all).is_err());
    assert!(choose_rgb_port([empty, empty], all).is_err());
    assert!(choose_rgb_port([partial, empty], [false, true, true, true]).is_err());
}

#[cfg(test)]
#[test]
fn static_packets_keep_the_six_rgb_values_in_led_order() {
    assert_eq!(crc8(b"123456789"), 0xf4);
    let colors = [[1, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12], [13, 14, 15], [16, 17, 18]];
    let (effect, pixels) = static_packets(&colors);
    assert_eq!(effect, [0x10, 0, 1, 0, 1, 2, 3, 255, 1, 2, 3, 255, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(pixels, [1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255, 13, 14, 15, 255, 16, 17, 18, 255]);
}
