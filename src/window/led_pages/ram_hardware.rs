//! AMD PIIX4 SMBus transport for DIMM lighting with a pinned PawnIO module.

use super::{installed_dimms, Dimm, RAM_LEDS};
use crate::{Color, Result};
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
    let installed = super::super::headset::eq::install_directory()?
        .join("Redline")
        .join("Components")
        .join(MODULE_FILE);
    read_module(&installed)?.ok_or("The signed SMBus module is missing. Repair Redline Setup or extract the full portable bundle.".into())
}

fn open_driver() -> Result<Handle> {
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
        let error = io::Error::last_os_error();
        return Err(if error.kind() == io::ErrorKind::PermissionDenied {
            "Windows denied access to the SMBus driver. Use an elevated Redline session during validation.".into()
        } else if error.kind() == io::ErrorKind::NotFound {
            "Windows could not open PawnIO. Check that Redline Setup finished and complete any requested restart.".into()
        } else {
            format!("Unable to open the signed PawnIO driver ({error}).").into()
        });
    }
    Ok(Handle(handle))
}

pub(crate) fn check_ram_driver() -> Result<()> {
    verified_module()?;
    println!("Signed SMBus module verified against the official package.");
    let _driver = open_driver()?;
    println!("PawnIO device is accessible. No SMBus transactions were sent.");
    Ok(())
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
        if !crate::hardware::Device::Ram.enabled() {
            return Err("The RAM lighting module was omitted during setup.".into());
        }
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

    fn supported(&self, address: u8) -> bool {
        matches!(self.read(address, 0x43).ok(), Some(0x1a..=0x1c))
            && self.read(address, 0x44).ok() == Some(4)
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
        let mut effect = [0; 20];
        effect[0] = 0x10;
        effect[2] = 1;
        effect[7] = 0xff;
        effect[11] = 0xff;
        self.send_buffer(address, &effect, 1)?;
        self.send_buffer(address, &color_frame(colors), 2)
    }

    fn send_buffer(&self, address: u8, data: &[u8], kind: u8) -> Result<()> {
        self.write(address, 0x0b, 0)?;
        self.write(address, 0x21, 0)?;
        for &byte in data {
            self.write(address, 0x20, byte)?;
        }
        if self.read(address, 0x42)? != crc8(data) {
            return Err(
                "The DIMM rejected the RGB checksum. Its new colors were not submitted.".into(),
            );
        }
        self.write(address, 0x82, kind)?;
        let until = Instant::now() + Duration::from_millis(150);
        while self.read(address, 0x30)? & 8 != 0 {
            if Instant::now() >= until {
                return Err("DIMM lighting did not finish applying.".into());
            }
            thread::sleep(Duration::from_millis(3));
        }
        Ok(())
    }
}

fn color_frame(colors: &[Color]) -> Vec<u8> {
    colors
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, 0xff])
        .collect()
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

pub(super) fn apply(frame: &[Color], requested: [bool; 4]) -> Result<usize> {
    if frame.len() != RAM_LEDS {
        return Err("The RAM preset needs four six-LED slots.".into());
    }
    let apps = super::super::background::competing_apps();
    if apps.contains("iCUE") || apps.contains("Aura") {
        return Err("iCUE or Aura is running. The RAM preset can be applied during the isolated hardware test.".into());
    }
    let slots = installed_dimms().ok_or("Windows could not identify the DIMM slots.")?;
    if slots.contains(&Dimm::Unknown)
        || slots.contains(&Dimm::Unsupported)
        || !slots.contains(&Dimm::Rgb)
    {
        return Err(
            "The physical slot layout does not match four verified Corsair RGB or empty slots."
                .into(),
        );
    }
    let expected = slots.map(|slot| slot == Dimm::Rgb);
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
        let mut matched = None;
        for port in [0, 1] {
            bus.select(port)?;
            if SLOT_ADDRESSES.map(|address| bus.supported(address)) == expected
                && matched.replace(port).is_some()
            {
                return Err("Two SMBus ports matched the DIMMs. Port identity is ambiguous.".into());
            }
        }
        bus.select(matched.ok_or("The DIMM addresses do not match the physical slots.")?)?;
        let targets = SLOT_ADDRESSES
            .into_iter()
            .zip(expected)
            .enumerate()
            .filter_map(|(index, (address, installed))| {
                (installed && requested[index]).then_some((index, address))
            });
        for (_, address) in targets.clone() {
            bus.verify_module(address)?;
        }
        let mut sent = 0;
        for (index, address) in targets {
            bus.send_frame(address, &frame[index * 6..index * 6 + 6])
                .map_err(|error| {
                    format!("Sent colors to {sent} DIMMs before the next slot failed. {error}")
                })?;
            sent += 1;
        }
        Ok(sent)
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
fn direct_color_buffer_keeps_led_order_and_has_a_stable_checksum() {
    assert_eq!(crc8(b"123456789"), 0xf4);
    assert_eq!(
        color_frame(&[[1, 2, 3], [4, 5, 6]]),
        [1, 2, 3, 255, 4, 5, 6, 255]
    );
}
