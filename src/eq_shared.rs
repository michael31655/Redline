use crate::eq_parametric::Parametric;
use std::{
    ffi::c_void,
    fs::{self, OpenOptions},
    io,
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
    fn LockFile(file: Handle, offset: u32, offset_high: u32, count: u32, count_high: u32) -> i32;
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

fn control_path(file: &str) -> io::Result<PathBuf> {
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
    Ok(folder.join("Redline").join(file))
}

struct Mapping<const N: usize>(NonNull<[AtomicU64; N]>);

impl<const N: usize> Mapping<N> {
    const BYTES: usize = N * 8;

    fn file(name: &str, write: bool) -> io::Result<fs::File> {
        let path = control_path(name)?;
        if write {
            fs::create_dir_all(path.parent().expect("control file has a parent"))?;
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => file.set_len(Self::BYTES as u64)?,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
                Err(error) => return Err(error),
            }
        }
        let file = OpenOptions::new().read(true).write(write).open(path)?;
        if file.metadata()?.len() != Self::BYTES as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "The shared Redline EQ file has an invalid size.",
            ));
        }
        Ok(file)
    }

    fn map(file: &fs::File, write: bool) -> io::Result<Self> {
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
                Self::BYTES,
            )
        };
        let result = NonNull::new(address.cast())
            .map(Self)
            .ok_or_else(io::Error::last_os_error);
        unsafe { CloseHandle(mapping) };
        result
    }

    fn words(&self) -> &[AtomicU64; N] {
        unsafe { self.0.as_ref() }
    }

    fn flush(&self) -> io::Result<()> {
        if unsafe { FlushViewOfFile(self.0.as_ptr().cast(), Self::BYTES) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl<const N: usize> Drop for Mapping<N> {
    fn drop(&mut self) {
        unsafe { UnmapViewOfFile(self.0.as_ptr().cast()) };
    }
}

pub struct SharedCurve(Mapping<1>);

impl SharedCurve {
    #[allow(dead_code)]
    pub fn reader(effect: Effect) -> io::Result<Self> {
        let file = Mapping::<1>::file(effect.state_file(), false)?;
        Ok(Self(Mapping::map(&file, false)?))
    }

    #[allow(dead_code)]
    pub fn publish(effect: Effect, bits: u64) -> io::Result<()> {
        let file = Mapping::<1>::file(effect.state_file(), true)?;
        let mapping: Mapping<1> = Mapping::map(&file, true)?;
        mapping.words()[0].store(bits, Ordering::Release);
        mapping.flush()
    }

    #[allow(dead_code)]
    pub fn read(&self) -> u64 {
        self.0.words()[0].load(Ordering::Acquire)
    }
}

pub struct SharedParametric(Mapping<22>);

impl SharedParametric {
    const FILE: &'static str = "playback-parametric-v1.bin";

    #[allow(dead_code)]
    pub fn reader() -> io::Result<Self> {
        let file = Mapping::<22>::file(Self::FILE, false)?;
        Ok(Self(Mapping::map(&file, false)?))
    }

    #[allow(dead_code)]
    pub fn publish(setting: Option<Parametric>) -> io::Result<()> {
        let file = Mapping::<22>::file(Self::FILE, true)?;
        // Serialize publishers, including across account switches. The file
        // handle releases the lock if the process ends mid-update.
        if unsafe { LockFile(file.as_raw_handle(), 0, 0, Mapping::<22>::BYTES as u32, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mapping: Mapping<22> = Mapping::map(&file, true)?;
        let (version, data) = mapping.words().split_first().unwrap();
        let writing = version.load(Ordering::SeqCst) | 1;
        version.store(writing, Ordering::SeqCst);
        for (word, value) in data.iter().zip(setting.map_or([0; 21], Parametric::encode)) {
            word.store(value, Ordering::SeqCst);
        }
        version.store(writing.wrapping_add(1), Ordering::SeqCst);
        mapping.flush()
    }

    #[allow(dead_code)]
    pub fn update(&self, version: &mut u64, setting: &mut Option<Parametric>) {
        let (sequence, data) = self.0.words().split_first().unwrap();
        let before = sequence.load(Ordering::SeqCst);
        if before == *version || before & 1 != 0 {
            return;
        }
        let mut snapshot = [0; 21];
        for (target, word) in snapshot.iter_mut().zip(data) {
            *target = word.load(Ordering::SeqCst);
        }
        if sequence.load(Ordering::SeqCst) == before {
            *setting = Parametric::decode(snapshot);
            *version = before;
        }
    }
}
