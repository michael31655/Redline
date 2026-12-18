use super::{apply_with, elevation_required, launch_elevated, slot_mask, RAM_LEDS};
use crate::{hardware::Device, Color, Result};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_BROKEN_PIPE, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, ERROR_PIPE_NOT_CONNECTED,
        GENERIC_READ, GENERIC_WRITE, HANDLE, HWND, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    },
    Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG},
    Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING,
        PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
    },
    System::{
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId,
            GetNamedPipeServerProcessId, SetNamedPipeHandleState, PIPE_NOWAIT,
            PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE,
        },
        Threading::{GetProcessId, WaitForSingleObject},
    },
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub(crate) const UNAVAILABLE: u32 = WM_APP + 0x101;
const FRAME_LEN: usize = 1 + RAM_LEDS * 3;
const POLL: Duration = Duration::from_millis(15);

pub(crate) struct Frame {
    pub slots: [bool; 4],
    pub colors: [Color; RAM_LEDS],
}

impl Frame {
    fn encode(&self) -> [u8; FRAME_LEN] {
        let mut value = [0; FRAME_LEN];
        value[0] = slot_mask(self.slots);
        value[1..].copy_from_slice(self.colors.as_flattened());
        value
    }

    fn decode(bytes: [u8; FRAME_LEN]) -> Result<Self> {
        let mask = bytes[0];
        if !(1..=15).contains(&mask) {
            return Err("Invalid RAM preview slot mask.".into());
        }
        let mut colors = [[0; 3]; RAM_LEDS];
        colors.as_flattened_mut().copy_from_slice(&bytes[1..]);
        Ok(Self { slots: std::array::from_fn(|slot| mask & (1 << slot) != 0), colors })
    }
}

pub(crate) fn start(
    previous: Option<JoinHandle<()>>,
    owner: HWND,
    dashboard: HWND,
) -> io::Result<(Sender<Frame>, JoinHandle<()>)> {
    let (send, receive) = mpsc::channel();
    let (owner, dashboard) = (owner as usize, dashboard as usize);
    let worker = thread::Builder::new().name("redline-ram-preview".into()).spawn(move || {
        if let Some(previous) = previous {
            let _ = previous.join();
        }
        if let Err(error) = run(receive, owner as HWND) {
            crate::settings::log("ram", &format!("Live preview ended. {error}"));
            unsafe { PostMessageW(dashboard as HWND, UNAVAILABLE, 0, 0) };
        }
    })?;
    Ok((send, worker))
}

fn latest(receiver: &Receiver<Frame>, mut frame: Frame) -> Frame {
    while let Ok(newer) = receiver.try_recv() {
        frame = newer;
    }
    frame
}

fn run(receiver: Receiver<Frame>, owner: HWND) -> Result<()> {
    let Ok(first) = receiver.recv() else { return Ok(()) };
    let module = Device::Ram.module()?;
    let needs_approval = elevation_required(&module)?;
    crate::settings::log("ram", if needs_approval { "Live preview requested Windows approval." } else { "Live preview started with direct driver access." });
    let elevated = needs_approval.then(|| open_session(owner)).transpose()?;
    let mut frame = first;
    let mut first_applied = true;
    loop {
        frame = latest(&receiver, frame);
        if let Some(pipe) = &elevated {
            pipe.write(&frame.encode())?;
            if pipe.read::<1>(Duration::from_secs(10))? != Some([1]) {
                return Err("The RAM helper stopped or rejected a preview frame.".into());
            }
        } else {
            apply_with(&module, &frame.colors, frame.slots)?;
        }
        if first_applied {
            crate::settings::log("ram", "Live preview applied its first frame.");
            first_applied = false;
        }
        thread::sleep(Duration::from_millis(35));
        let Ok(next) = receiver.recv() else { return Ok(()) };
        frame = next;
    }
}

struct Pipe(OwnedHandle);

impl Pipe {
    fn new(raw: HANDLE) -> io::Result<Self> {
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(raw) }))
    }

    fn raw(&self) -> HANDLE {
        self.0.as_raw_handle()
    }

    fn write(&self, bytes: &[u8]) -> Result<()> {
        let mut sent = 0;
        if unsafe { WriteFile(self.raw(), bytes.as_ptr(), bytes.len() as u32, &mut sent, null_mut()) } == 0 {
            return Err(io::Error::last_os_error().into());
        }
        if sent as usize != bytes.len() {
            return Err("Incomplete RAM preview pipe message.".into());
        }
        Ok(())
    }

    fn read<const N: usize>(&self, wait: Duration) -> Result<Option<[u8; N]>> {
        let deadline = Instant::now() + wait;
        let mut message = [0; N];
        loop {
            let mut count = 0;
            if unsafe { ReadFile(self.raw(), message.as_mut_ptr(), N as u32, &mut count, null_mut()) } != 0 {
                if count as usize != N {
                    return Err("Invalid RAM preview message length.".into());
                }
                return Ok(Some(message));
            }
            let error = io::Error::last_os_error();
            match error.raw_os_error().map(|code| code as u32) {
                Some(ERROR_BROKEN_PIPE | ERROR_PIPE_NOT_CONNECTED) => return Ok(None),
                Some(ERROR_NO_DATA) if Instant::now() < deadline => thread::sleep(POLL),
                Some(ERROR_NO_DATA) => return Ok(None),
                _ => return Err(error.into()),
            }
        }
    }
}

fn pipe_name(nonce: &str) -> Result<Vec<u16>> {
    if nonce.len() != 32 || !nonce.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Invalid RAM preview session identifier.".into());
    }
    Ok(crate::window::wide(&format!(r"\\.\pipe\RedlineRamPreview-{nonce}")))
}

fn open_session(owner: HWND) -> Result<Pipe> {
    use std::fmt::Write;
    let mut random = [0; 16];
    if unsafe { BCryptGenRandom(null_mut(), random.as_mut_ptr(), 16, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } < 0 {
        return Err("Could not generate a RAM preview session identifier.".into());
    }
    let mut nonce = String::with_capacity(32);
    for byte in random {
        write!(nonce, "{byte:02x}")?;
    }
    let name = pipe_name(&nonce)?;
    let pipe = create_server(&name)?;
    let args = format!("--preview-ram-lighting {nonce} {}", std::process::id());
    let process = launch_elevated(&args, owner)?;
    accept(&pipe, process.as_raw_handle())?;
    Ok(pipe)
}

fn create_server(name: &[u16]) -> io::Result<Pipe> {
    Pipe::new(unsafe {
        CreateNamedPipeW(
            name.as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS | PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_NOWAIT,
            1, 128, 128, 0, null(),
        )
    })
}

fn accept(pipe: &Pipe, process: HANDLE) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if unsafe { ConnectNamedPipe(pipe.raw(), null_mut()) } != 0 {
            break;
        }
        let error = io::Error::last_os_error();
        match error.raw_os_error().map(|code| code as u32) {
            Some(ERROR_PIPE_CONNECTED) => break,
            Some(ERROR_PIPE_LISTENING)
                if Instant::now() < deadline
                    && unsafe { WaitForSingleObject(process, 0) } != WAIT_OBJECT_0 =>
            {
                thread::sleep(POLL);
            }
            _ => return Err(error.into()),
        }
    }
    let mut peer = 0;
    if unsafe { GetNamedPipeClientProcessId(pipe.raw(), &mut peer) } == 0
        || peer == 0
        || peer != unsafe { GetProcessId(process) }
    {
        return Err("Unexpected RAM preview client.".into());
    }
    Ok(())
}

fn connect_client(name: &[u16], parent: u32) -> Result<Pipe> {
    let pipe = Pipe::new(unsafe {
        // Do not let the standard-session pipe server impersonate this client.
        CreateFileW(
            name.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, null(), OPEN_EXISTING,
            SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, null_mut(),
        )
    })?;
    let mut peer = 0;
    if unsafe { GetNamedPipeServerProcessId(pipe.raw(), &mut peer) } == 0 || peer == 0 || peer != parent {
        return Err("Unexpected RAM preview server.".into());
    }
    let mode = PIPE_READMODE_MESSAGE | PIPE_NOWAIT;
    if unsafe { SetNamedPipeHandleState(pipe.raw(), &mode, null(), null()) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(pipe)
}

pub(crate) fn serve(nonce: &str, parent: &str) -> Result<()> {
    let parent: u32 = parent.parse()?;
    let name = pipe_name(nonce)?;
    let pipe = connect_client(&name, parent)?;
    let module = Device::Ram.module()?;
    while let Some(packet) = pipe.read::<FRAME_LEN>(Duration::from_secs(120))? {
        let frame = Frame::decode(packet)?;
        if let Err(error) = apply_with(&module, &frame.colors, frame.slots) {
            crate::settings::log("ram", &format!("Live preview failed. {error}"));
            pipe.write(&[0])?;
            return Err(error);
        }
        pipe.write(&[1])?;
    }
    Ok(())
}

#[test]
fn preview_frame_accepts_only_four_slot_bits_and_preserves_led_order() {
    let frame = Frame { slots: [false, true, false, true], colors: std::array::from_fn(|n| [n as u8, 0, 255]) };
    let mut packet = frame.encode();
    assert_eq!(packet[0], 10);
    let decoded = Frame::decode(packet).unwrap();
    assert_eq!(decoded.slots, frame.slots);
    assert_eq!(decoded.colors, frame.colors);
    packet[0] |= 16;
    assert!(Frame::decode(packet).is_err());
    assert!(pipe_name(r"..\test").is_err());
}

#[test]
fn local_pipe_relays_a_frame_and_stops_on_disconnect() {
    let name = pipe_name(&format!("{:032x}", std::process::id())).unwrap();
    let server = create_server(&name).unwrap();
    let client = thread::spawn(move || {
        let client = connect_client(&name, std::process::id()).unwrap();
        let bytes = client.read::<FRAME_LEN>(Duration::from_secs(1)).unwrap().unwrap();
        let frame = Frame::decode(bytes).unwrap();
        assert_eq!(frame.slots, [true, false, false, false]);
        client.write(&[1]).unwrap();
        assert!(client.read::<FRAME_LEN>(Duration::from_secs(1)).unwrap().is_none());
    });
    accept(&server, unsafe { windows_sys::Win32::System::Threading::GetCurrentProcess() }).unwrap();
    server.write(&Frame { slots: [true, false, false, false], colors: [[0; 3]; RAM_LEDS] }.encode()).unwrap();
    assert_eq!(server.read::<1>(Duration::from_secs(1)).unwrap(), Some([1]));
    drop(server);
    client.join().unwrap();
}
