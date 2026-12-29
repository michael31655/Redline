//! One-shot playback checks have a separate channel from headset commands.
//! A slow read must never prevent saving EQ or servicing the mute button.
use super::{eq, set_text, Controls, HWND, READY};
use std::{
    cell::RefCell,
    sync::mpsc::{self, Receiver, TryRecvError},
};
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

const CHECKING: &str = "Checking playback…";
const UNAVAILABLE: &str = "Playback check unavailable";

#[derive(Default)]
struct Check {
    running: Option<Receiver<String>>,
    again: bool,
    restore: bool,
}

thread_local! {
    static CHECK: RefCell<Check> = RefCell::new(Check::default());
}

impl Check {
    fn request(&mut self, root: HWND, restore: bool, inspect: bool) -> std::io::Result<()> {
        if self.running.is_some() {
            self.again |= inspect;
            self.restore |= restore;
            return Ok(());
        }
        let owner = root as usize;
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new()
            .name("redline-eq-check".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(|| {
                    if cfg!(test) {
                        // Hidden window tests never enumerate a real playback device.
                        "Wireless · EQ not linked    /    USB · preset linked".to_owned()
                    } else {
                        if restore {
                            if let Err(error) = eq::restore_native() {
                                crate::settings::log("playback-eq", &error.to_string());
                            }
                        }
                        if inspect {
                            eq::health::inspect().text
                        } else {
                            String::new()
                        }
                    }
                })
                .unwrap_or_else(|_| UNAVAILABLE.to_owned());
                if send.send(result).is_ok() {
                    unsafe { PostMessageW(owner as HWND, READY, 0, 0) };
                }
            })?;
        self.running = Some(receive);
        Ok(())
    }

    fn take(&mut self) -> Option<String> {
        let text = match self.running.as_ref()?.try_recv() {
            Ok(text) => text,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => UNAVAILABLE.to_owned(),
        };
        self.running = None;
        Some(text)
    }
}

pub(super) fn refresh(root: HWND, label: Option<HWND>) {
    let started = CHECK
        .with_borrow_mut(|check| check.request(root, false, true))
        .is_ok();
    if let Some(label) = label {
        set_text(label, if started { CHECKING } else { UNAVAILABLE });
    }
}

// Independent of mic recovery and the battery timer. The worker exits after
// one pass. Opening the EQ page or invoking the diagnostic stays read-only.
pub(super) fn restore(root: HWND) {
    if !crate::hardware::Device::Headset.enabled() {
        return;
    }
    let inspect = super::super::active_page() == super::EQ;
    if let Err(error) = CHECK.with_borrow_mut(|check| check.request(root, true, inspect)) {
        crate::settings::log("playback-eq", &error.to_string());
    }
}

pub(super) fn complete(root: HWND, controls: Option<&Controls>) {
    let done = CHECK.with_borrow_mut(|check| {
        let text = check.take()?;
        Some((
            text,
            std::mem::take(&mut check.again),
            std::mem::take(&mut check.restore),
        ))
    });
    let Some((text, again, retry_restore)) = done else {
        return;
    };
    if retry_restore {
        restore(root);
        return;
    }
    let Some(view) = controls.filter(|_| super::super::active_page() == super::EQ) else {
        return;
    };
    if again {
        refresh(root, Some(view.eq_status));
    } else if !text.is_empty() {
        set_text(view.eq_status, &text);
    }
}

pub(super) fn release() {
    CHECK.replace(Check::default());
}

#[cfg(test)]
#[test]
fn repeated_checks_coalesce_and_closing_discards_pending_results() {
    let (send, receive) = mpsc::channel();
    CHECK.replace(Check {
        running: Some(receive),
        again: false,
        restore: false,
    });
    for _ in 0..8 {
        refresh(std::ptr::null_mut(), None);
    }
    CHECK.with_borrow_mut(|check| {
        assert!(check.again);
        assert!(!check.restore);
        check.request(std::ptr::null_mut(), true, false).unwrap();
        check.request(std::ptr::null_mut(), false, true).unwrap();
        assert!(check.restore && check.again);
        assert!(check.take().is_none());
        send.send("prior".to_owned()).unwrap();
        assert_eq!(check.take().as_deref(), Some("prior"));
        assert!(check.running.is_none());
    });
    let (send, receive) = mpsc::channel();
    CHECK.replace(Check {
        running: Some(receive),
        again: true,
        restore: true,
    });
    release();
    assert!(send.send("stale".to_owned()).is_err());
    CHECK.with_borrow(|check| assert!(!check.again && !check.restore && check.running.is_none()));
}
