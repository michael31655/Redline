use super::{apply_with, RAM_LEDS};
use crate::{hardware::Device, Color, Result};
use std::{
    io,
    sync::{mpsc, Arc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub(crate) const UNAVAILABLE: u32 = WM_APP + 0x101;

pub(crate) struct Frame {
    pub slots: [bool; 4],
    pub colors: [Color; RAM_LEDS],
}

// Only the worker and the picker own frames. A wake-up token carries no
// color data, so a slow SMBus transaction cannot accumulate stale frames.
#[derive(Clone)]
pub(crate) struct Sender {
    pending: Arc<Mutex<Option<Frame>>>,
    wake: mpsc::SyncSender<()>,
}

impl Sender {
    pub(crate) fn send(&self, frame: Frame) {
        self.pending.lock().unwrap().replace(frame);
        // Full means the worker already has a wake-up. Disconnected means
        // the worker already reported an error to the dashboard.
        let _ = self.wake.try_send(());
    }
}

struct Inbox {
    pending: Arc<Mutex<Option<Frame>>>,
    wake: mpsc::Receiver<()>,
}

impl Inbox {
    fn next(&self) -> Option<Frame> {
        while self.wake.recv().is_ok() {
            if let Some(frame) = self.pending.lock().unwrap().take() {
                return Some(frame);
            }
        }
        None
    }
}

fn mailbox() -> (Sender, Inbox) {
    let pending = Arc::new(Mutex::new(None));
    let (wake, receive) = mpsc::sync_channel(1);
    (Sender { pending: pending.clone(), wake }, Inbox { pending, wake: receive })
}

pub(crate) fn start(
    previous: Option<JoinHandle<()>>,
    dashboard: HWND,
) -> io::Result<(Sender, JoinHandle<()>)> {
    let (send, receive) = mailbox();
    let dashboard = dashboard as usize;
    let worker = thread::Builder::new().name("redline-ram-preview".into()).spawn(move || {
        if let Some(previous) = previous {
            let _ = previous.join();
        }
        if let Err(error) = run(receive) {
            crate::settings::log("ram", &format!("Live preview ended. {error}"));
            unsafe { PostMessageW(dashboard as HWND, UNAVAILABLE, 0, 0) };
        }
    })?;
    Ok((send, worker))
}

fn run(receiver: Inbox) -> Result<()> {
    let Some(mut frame) = receiver.next() else { return Ok(()) };
    let module = Device::Ram.module()?;
    loop {
        apply_with(&module, &frame.colors, frame.slots)?;
        thread::sleep(Duration::from_millis(35));
        let Some(next) = receiver.next() else { return Ok(()) };
        frame = next;
    }
}

#[test]
fn closing_a_busy_picker_keeps_only_the_final_restore_frame() {
    let (send, receive) = mailbox();
    let frame = |red| Frame { slots: [true, false, false, false], colors: [[red, 0, 0]; RAM_LEDS] };
    let live = send.clone();
    live.send(frame(5));
    assert_eq!(receive.next().unwrap().colors[0], [5, 0, 0]);
    for i in 0..10000 {
        live.send(frame(i as u8));
    }
    drop(live);
    send.send(frame(255));
    drop(send);
    assert_eq!(receive.next().unwrap().colors, [[255, 0, 0]; RAM_LEDS]);
    assert!(receive.next().is_none());
}
