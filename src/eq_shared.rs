use std::{
    ffi::c_void,
    fs::{self, OpenOptions},
    io::{self, Write},
    os::windows::{ffi::OsStringExt, io::AsRawHandle},
    path::PathBuf,
    ptr::{null, null_mut, NonNull},
    sync::atomic::{AtomicU64, Ordering},
};

#[allow(dead_code)]
pub const CLSID_TEXT: &str = "{D4C85F81-DA92-4E13-93AD-3C06F86A91B5}";
#[allow(dead_code)]
pub const CLSID_VALUE: u128 = 0xd4c85f81_da92_4e13_93ad_3c06f86a91b5;
#[allow(dead_code)]
pub const CAPTURE_CLSID_TEXT: &str = "{E4A6C11D-B153-4768-B76C-103661643FC5}";
#[allow(dead_code)]
pub const CAPTURE_CLSID_VALUE: u128 = 0xe4a6c11d_b153_4768_b76c_103661643fc5;

#[derive(Clone, Copy)]
pub enum Effect {
    Playback,
    Capture,
}

impl Effect {
    #[allow(dead_code)]
    pub fn name(self) -> &'static str {
        match self {
            Self::Playback => "Redline Headset EQ",
            Self::Capture => "Redline Mic Boost",
        }
    }

    #[allow(dead_code)]
    pub fn clsid(self) -> &'static str {
        match self {
            Self::Playback => CLSID_TEXT,
            Self::Capture => CAPTURE_CLSID_TEXT,
        }
    }

    fn state_file(self) -> &'static str {
        match self {
            Self::Playback => "playback-eq.bin",
            Self::Capture => "capture-boost.bin",
        }
    }
}

const PAGE_READONLY: u32 = 2;
const PAGE_READWRITE: u32 = 4;
const FILE_MAP_READ: u32 = 4;
const FILE_MAP_WRITE: u32 = 2;
type Handle = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileMappingW(
        file: Handle,
        security: Handle,
        protection: u32,
        high: u32,
        low: u32,
        name: *const u16,
    ) -> Handle;
    fn MapViewOfFile(mapping: Handle, access: u32, high: u32, low: u32, size: usize)
        -> *mut c_void;
    fn FlushViewOfFile(address: *const c_void, size: usize) -> i32;
    fn UnmapViewOfFile(address: *const c_void) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetKnownFolderPath(
        folder: *const [u32; 4],
        flags: u32,
        token: Handle,
        out: *mut *mut u16,
    ) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(data: *mut c_void);
}

fn control_path(effect: Effect) -> io::Result<PathBuf> {
    // FOLDERID_PublicDocuments resolves to the same directory for Redline
    // and the Windows audio engine, which normally runs as Local Service.
    const PUBLIC_DOCUMENTS: [u32; 4] = [0xed4824af, 0x45a8_dce4, 0x79fc_e281, 0x3436_0865];
    let mut pointer = null_mut();
    if unsafe { SHGetKnownFolderPath(&PUBLIC_DOCUMENTS, 0, null_mut(), &mut pointer) } < 0
        || pointer.is_null()
    {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Windows could not locate Public Documents.",
        ));
    }
    let folder = unsafe {
        let length = (0..32_768)
            .find(|&offset| *pointer.add(offset) == 0)
            .unwrap_or(0);
        let folder = PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(
            pointer, length,
        )));
        CoTaskMemFree(pointer.cast());
        folder
    };
    if !folder.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Windows returned an invalid audio settings directory.",
        ));
    }
    Ok(folder.join("Redline").join(effect.state_file()))
}

pub struct SharedCurve(NonNull<AtomicU64>);

impl SharedCurve {
    fn map(effect: Effect, write: bool) -> io::Result<Self> {
        let path = control_path(effect)?;
        if write {
            fs::create_dir_all(path.parent().expect("control file has a parent"))?;
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => file.write_all(&0u64.to_le_bytes())?,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
                Err(error) => return Err(error),
            }
        }
        let file = OpenOptions::new().read(true).write(write).open(path)?;
        if file.metadata()?.len() != 8 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "The shared Redline EQ file has an invalid size.",
            ));
        }
        let mapping = unsafe {
            CreateFileMappingW(
                file.as_raw_handle(),
                null_mut(),
                if write { PAGE_READWRITE } else { PAGE_READONLY },
                0,
                0,
                null(),
            )
        };
        if mapping.is_null() {
            return Err(io::Error::last_os_error());
        }
        let address = unsafe {
            MapViewOfFile(
                mapping,
                if write { FILE_MAP_WRITE } else { FILE_MAP_READ },
                0,
                0,
                8,
            )
        };
        let result = NonNull::new(address.cast())
            .map(Self)
            .ok_or_else(io::Error::last_os_error);
        unsafe { CloseHandle(mapping) };
        result
    }

    #[allow(dead_code)]
    pub fn reader(effect: Effect) -> io::Result<Self> {
        Self::map(effect, false)
    }

    #[allow(dead_code)]
    pub fn publish(effect: Effect, bits: u64) -> io::Result<()> {
        let mapping = Self::map(effect, true)?;
        unsafe { mapping.0.as_ref() }.store(bits, Ordering::Release);
        if unsafe { FlushViewOfFile(mapping.0.as_ptr().cast(), 8) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn read(&self) -> u64 {
        unsafe { self.0.as_ref() }.load(Ordering::Acquire)
    }
}

impl Drop for SharedCurve {
    fn drop(&mut self) {
        unsafe { UnmapViewOfFile(self.0.as_ptr().cast()) };
    }
}
