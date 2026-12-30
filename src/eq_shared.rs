use crate::eq_parametric::Parametric;
use std::{
    ffi::c_void,
    fs::{self, OpenOptions},
    io,
    os::windows::{
        ffi::OsStringExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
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
    const PROGRAM_FILES: [u32; 4] = [0x905e63b6, 0x494e_c1bf, 0xb765_9cb2, 0x1ad2_d332];
    let mut pointer = null_mut();
    if unsafe { SHGetKnownFolderPath(&PROGRAM_FILES, 0, null_mut(), &mut pointer) } < 0
        || pointer.is_null()
    {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Windows could not locate Program Files.",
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
    let app = folder.join("Redline");
    let components = app.join("Components");
    for parent in [&app, &components] {
        let metadata = parent.symlink_metadata()?;
        if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
            return Err(unsafe_state());
        }
    }
    Ok(components.join(file))
}

fn unsafe_state() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Missing or unsafe Redline audio controls. Repair the headset component in Setup.",
    )
}

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(
        key: Handle,
        sub: *const u16,
        name: *const u16,
        flags: u32,
        kind: *mut u32,
        data: Handle,
        size: *mut u32,
    ) -> i32;
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        rev: u32,
        descriptor: *mut Handle,
        len: *mut u32,
    ) -> i32;
    fn GetSecurityInfo(
        object: Handle,
        kind: u32,
        fields: u32,
        owner: *mut Handle,
        group: *mut Handle,
        dacl: *mut Handle,
        sacl: *mut Handle,
        descriptor: *mut Handle,
    ) -> u32;
    fn GetSecurityDescriptorDacl(
        descriptor: Handle,
        present: *mut i32,
        acl: *mut Handle,
        defaulted: *mut i32,
    ) -> i32;
    fn IsWellKnownSid(sid: Handle, kind: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(memory: Handle) -> Handle;
    fn CreateFileW(
        path: *const u16,
        access: u32,
        sharing: u32,
        attributes: Handle,
        creation: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
}

struct Descriptor(Handle);
impl Drop for Descriptor {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0);
        }
    }
}

impl Descriptor {
    fn installed() -> io::Result<Self> {
        let key: Vec<_> = "SOFTWARE\\Redline\\Audio\0".encode_utf16().collect();
        let name: Vec<_> = "WriterSid\0".encode_utf16().collect();
        let mut sid = [0u16; 192];
        let mut size = std::mem::size_of_val(&sid) as u32;
        let status = unsafe {
            RegGetValueW(
                -2147483646isize as Handle,
                key.as_ptr(),
                name.as_ptr(),
                0x10002,
                null_mut(),
                sid.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != 0 || size < 4 || !size.is_multiple_of(2) {
            return Err(unsafe_state());
        }
        let sid = String::from_utf16(&sid[..size as usize / 2 - 1]).map_err(|_| unsafe_state())?;
        Self::for_writer(&sid)
    }

    fn for_writer(sid: &str) -> io::Result<Self> {
        if !(sid.starts_with("S-1-5-21-") || sid.starts_with("S-1-12-1-"))
            || !sid[2..].bytes().all(|b| b.is_ascii_digit() || b == b'-')
        {
            return Err(unsafe_state());
        }
        let text: Vec<_> = format!("D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FR;;;LS)(A;;FRFW;;;{sid})\0")
            .encode_utf16()
            .collect();
        let mut raw = null_mut();
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                1,
                &mut raw,
                null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(raw))
    }

    fn acl(&self) -> io::Result<&[u8]> {
        let (mut present, mut defaulted, mut acl) = (0, 0, null_mut());
        if unsafe { GetSecurityDescriptorDacl(self.0, &mut present, &mut acl, &mut defaulted) } == 0
            || present == 0
            || acl.is_null()
        {
            return Err(unsafe_state());
        }
        unsafe {
            let size = acl.cast::<u16>().add(1).read_unaligned() as usize;
            Ok(std::slice::from_raw_parts(acl.cast(), size))
        }
    }

    fn verify(&self, file: &fs::File) -> io::Result<()> {
        let (mut owner, mut descriptor) = (null_mut(), null_mut());
        if unsafe {
            GetSecurityInfo(
                file.as_raw_handle(),
                1,
                5,
                &mut owner,
                null_mut(),
                null_mut(),
                null_mut(),
                &mut descriptor,
            )
        } != 0
        {
            return Err(unsafe_state());
        }
        let actual = Descriptor(descriptor);
        if owner.is_null()
            || unsafe { IsWellKnownSid(owner, 22) == 0 && IsWellKnownSid(owner, 26) == 0 }
            || self.acl()? != actual.acl()?
        {
            return Err(unsafe_state());
        }
        Ok(())
    }
}

#[allow(dead_code)]
pub fn provision() -> io::Result<()> {
    #[repr(C)]
    struct Attributes {
        length: u32,
        descriptor: Handle,
        inherit: i32,
    }
    let security = Descriptor::installed()?;
    let mut attributes = Attributes {
        length: std::mem::size_of::<Attributes>() as u32,
        descriptor: security.0,
        inherit: 0,
    };
    for (name, size) in [
        (Effect::Playback.state_file(), 8),
        (Effect::Capture.state_file(), 8),
        (SharedParametric::FILE, Mapping::<22>::BYTES),
    ] {
        let path = control_path(name)?;
        use std::os::windows::{ffi::OsStrExt, io::FromRawHandle};
        let name_wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let raw = unsafe {
            CreateFileW(
                name_wide.as_ptr(),
                0xc0000000,
                0,
                (&mut attributes as *mut Attributes).cast(),
                1,
                0x80,
                null_mut(),
            )
        };
        if raw == -1isize as Handle {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error);
            }
            open_control(name, false, size)?;
        } else {
            let file = unsafe { fs::File::from_raw_handle(raw) };
            security.verify(&file)?;
            file.set_len(size as u64)?;
        }
    }
    Ok(())
}

fn open_control(name: &str, write: bool, size: usize) -> io::Result<fs::File> {
    let security = Descriptor::installed()?;
    let file = OpenOptions::new()
        .read(true)
        .write(write)
        .custom_flags(0x00200000)
        .open(control_path(name)?)?;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.file_attributes() & 0x400 != 0
        || metadata.len() != size as u64
    {
        return Err(unsafe_state());
    }
    security.verify(&file)?;
    Ok(file)
}

#[test]
fn audio_policy_binds_one_account_and_rejects_injected_permissions() {
    let first = Descriptor::for_writer("S-1-5-21-1-2-3-1001").unwrap();
    let second = Descriptor::for_writer("S-1-5-21-1-2-3-1002").unwrap();
    assert_ne!(first.acl().unwrap(), second.acl().unwrap());
    assert!(Descriptor::for_writer("S-1-5-21-1-2-3-1001)(A;;FA;;;WD").is_err());
    assert!(Descriptor::for_writer("S-1-1-0").is_err());
}

struct Mapping<const N: usize>(NonNull<[AtomicU64; N]>);

impl<const N: usize> Mapping<N> {
    const BYTES: usize = N * 8;

    fn file(name: &str, write: bool) -> io::Result<fs::File> {
        open_control(name, write, Self::BYTES)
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
    pub fn publish_playback(bits: u64, setting: Option<Parametric>) -> io::Result<()> {
        Self::publish_checked(bits, setting, None)
    }

    pub fn publish_checked(bits: u64, setting: Option<Parametric>, expected: Option<u64>) -> io::Result<()> {
        let file = Mapping::<22>::file(Self::FILE, true)?;
        let graphic = Mapping::<1>::file(Effect::Playback.state_file(), true)?;
        Self::publish_pair(&graphic, &file, bits, setting, expected)
    }

    fn publish_pair(
        graphic: &fs::File,
        file: &fs::File,
        bits: u64,
        setting: Option<Parametric>,
        expected: Option<u64>,
    ) -> io::Result<()> {
        if unsafe { LockFile(file.as_raw_handle(), 0, 0, Mapping::<22>::BYTES as u32, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mapping: Mapping<22> = Mapping::map(file, true)?;
        let curve: Mapping<1> = Mapping::map(graphic, true)?;
        let (version, data) = mapping.words().split_first().unwrap();
        let current = version.load(Ordering::SeqCst);
        if expected.is_some_and(|revision| revision != current) {
            return Err(io::Error::other("Playback changed during restore. Kept the newer settings."));
        }
        let writing = current | 1;
        version.store(writing, Ordering::SeqCst);
        curve.words()[0].store(bits, Ordering::SeqCst);
        for (word, value) in data.iter().zip(setting.map_or([0; 21], Parametric::encode)) {
            word.store(value, Ordering::SeqCst);
        }
        version.store(writing.wrapping_add(1), Ordering::SeqCst);
        let flushed = curve.flush();
        flushed.and(mapping.flush())
    }

    #[allow(dead_code)]
    pub fn revision(&self) -> u64 {
        self.0.words()[0].load(Ordering::SeqCst)
    }

    #[allow(dead_code)]
    pub fn read_change(
        &self,
        curve: &SharedCurve,
        version: &mut u64,
    ) -> Option<(u64, Option<Parametric>)> {
        let (sequence, data) = self.0.words().split_first().unwrap();
        let before = sequence.load(Ordering::SeqCst);
        if before == *version || before & 1 != 0 {
            return None;
        }
        let bits = curve.0.words()[0].load(Ordering::SeqCst);
        let mut snapshot = [0; 21];
        for (target, word) in snapshot.iter_mut().zip(data) {
            *target = word.load(Ordering::SeqCst);
        }
        if sequence.load(Ordering::SeqCst) != before {
            return None;
        }
        *version = before;
        Some((bits, Parametric::decode(snapshot)))
    }
}

#[cfg(test)]
fn playback_fixture(case: &str) -> (fs::File, fs::File) {
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;
    let temporary = |suffix: &str, bytes: usize| {
        let path = std::env::current_exe().unwrap().with_file_name(
            format!("eq-fixture-{}-{case}-{suffix}", std::process::id())
        );
        let file = OpenOptions::new().read(true).write(true).create_new(true)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(path).unwrap();
        file.set_len(bytes as u64).unwrap();
        file
    };
    (temporary("bands", Mapping::<1>::BYTES), temporary("filters", Mapping::<22>::BYTES))
}

#[cfg(test)]
#[test]
fn mapped_playback_never_combines_two_revisions() {
    let (graphic, bank) = playback_fixture("paired");
    let receiver = SharedCurve(Mapping::map(&graphic, false).unwrap());
    let filters = SharedParametric(Mapping::map(&bank, false).unwrap());
    let preset =
        Parametric::parse_config("Preamp: -2 dB\nFilter 1: ON PK Fc 1000 Hz Gain -6 dB Q 1")
            .unwrap();
    let mut seen = 1;
    assert_eq!(filters.read_change(&receiver, &mut seen), Some((0, None)));
    SharedParametric::publish_pair(&graphic, &bank, 17, Some(preset), None).unwrap();
    assert_eq!(
        filters.read_change(&receiver, &mut seen),
        Some((17, Some(preset)))
    );
    assert_eq!(filters.read_change(&receiver, &mut seen), None);
    let writing = Mapping::<22>::map(&bank, true).unwrap();
    writing.words()[0].store(seen + 1, Ordering::SeqCst);
    Mapping::<1>::map(&graphic, true).unwrap().words()[0].store(99, Ordering::SeqCst);
    assert_eq!(filters.read_change(&receiver, &mut seen), None);
    assert_eq!(seen, 2);
}

#[cfg(test)]
#[test]
fn interrupted_playback_restore_requires_the_same_revision_and_an_idle_writer() {
    for (case, revision, expected, busy) in [
        ("orphan", 3, 3, false),
        ("stale", 4, 4, false),
        ("newer", 4, 3, false),
        ("active", 3, 3, true),
        ("wrap", u64::MAX, u64::MAX, false),
    ] {
        let (graphic, bank) = playback_fixture(case);
        let receiver = SharedCurve(Mapping::map(&graphic, false).unwrap());
        let filters = SharedParametric(Mapping::map(&bank, false).unwrap());
        let writing = Mapping::<22>::map(&bank, true).unwrap();
        writing.words()[0].store(revision, Ordering::SeqCst);
        writing.words()[1].store(987, Ordering::SeqCst);
        if busy {
            assert_ne!(unsafe { LockFile(bank.as_raw_handle(), 0, 0, Mapping::<22>::BYTES as u32, 0) }, 0);
        }
        let result = SharedParametric::publish_pair(&graphic, &bank, 99, None, Some(expected));
        if revision == expected && !busy {
            result.unwrap();
            let mut seen = 1;
            assert_eq!(filters.read_change(&receiver, &mut seen), Some((99, None)));
            assert_eq!(seen, (revision | 1).wrapping_add(1));
            assert_eq!(writing.words()[1].load(Ordering::SeqCst), 0);
        } else {
            assert!(result.is_err());
            assert_eq!(filters.revision(), revision);
            assert_eq!(receiver.read(), 0);
            assert_eq!(writing.words()[1].load(Ordering::SeqCst), 987);
        }
    }
}
