use super::{apply_with, RAM_LEDS};
use crate::{hardware::Device, Color, Result};
use std::{
    io,
    sync::mpsc::{self, Receiver, Sender},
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

pub(crate) fn start(
    previous: Option<JoinHandle<()>>,
    dashboard: HWND,
) -> io::Result<(Sender<Frame>, JoinHandle<()>)> {
    let (send, receive) = mpsc::channel();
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

fn latest(receiver: &Receiver<Frame>, mut frame: Frame) -> Frame {
    while let Ok(newer) = receiver.try_recv() {
        frame = newer;
    }
    frame
}

fn run(receiver: Receiver<Frame>) -> Result<()> {
    let Ok(mut frame) = receiver.recv() else { return Ok(()) };
    let module = Device::Ram.module()?;
    loop {
        frame = latest(&receiver, frame);
        apply_with(&module, &frame.colors, frame.slots)?;
        thread::sleep(Duration::from_millis(35));
        let Ok(next) = receiver.recv() else { return Ok(()) };
        frame = next;
    }
}

#[test]
fn preview_uses_the_last_queued_frame_even_after_the_picker_closes() {
    let (send, receive) = mpsc::channel();
    let frame = |red| Frame { slots: [true, false, false, false], colors: [[red, 0, 0]; RAM_LEDS] };
    send.send(frame(30)).unwrap();
    send.send(frame(255)).unwrap();
    drop(send);
    assert_eq!(latest(&receive, frame(5)).colors, [[255, 0, 0]; RAM_LEDS]);
    assert!(receive.recv().is_err());
}
