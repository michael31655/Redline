use super::{Result, RECORDING_DONE};
use std::{cell::RefCell, collections::BTreeSet, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::VK_ESCAPE, WindowsAndMessaging::*},
};

pub const TIMER: usize = 0x5245;

struct Recording {
    root: HWND,
    editor: HWND,
    target: HWND,
    keyboard: HHOOK,
    mouse: HHOOK,
    last_event: Option<u32>,
    steps: Vec<String>,
    held: BTreeSet<(bool, String)>,
    stopping: bool,
}

thread_local! {
    static RECORDING: RefCell<Option<Recording>> = const { RefCell::new(None) };
}

pub fn active() -> bool {
    RECORDING.with(|recording| recording.borrow().is_some())
}

pub fn start(root: HWND, editor: HWND) -> Result<()> {
    if active() {
        return Err("Stop the current recording first.".into());
    }
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), instance, 0);
        if keyboard.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), instance, 0);
        if mouse.is_null() || SetTimer(root, TIMER, 60_000, None) == 0 {
            let error = std::io::Error::last_os_error();
            UnhookWindowsHookEx(keyboard);
            if !mouse.is_null() {
                UnhookWindowsHookEx(mouse);
            }
            return Err(error.into());
        }
        RECORDING.with(|slot| {
            slot.replace(Some(Recording {
                root,
                editor,
                target: null_mut(),
                keyboard,
                mouse,
                last_event: None,
                steps: Vec::new(),
                held: BTreeSet::new(),
                stopping: false,
            }))
        });
    }
    Ok(())
}

pub fn finish() -> Option<(HWND, Vec<String>)> {
    let mut recording = RECORDING.with(|slot| slot.take())?;
    unsafe {
        KillTimer(recording.root, TIMER);
        UnhookWindowsHookEx(recording.keyboard);
        UnhookWindowsHookEx(recording.mouse);
    }
    for (mouse, key) in recording.held {
        recording
            .steps
            .push(format!("{}-up {key}", if mouse { "mouse" } else { "key" }));
    }
    Some((recording.editor, recording.steps))
}

pub fn cancel() {
    finish();
}

fn record(mouse: bool, name: String, down: bool, time: u32) {
    let foreground = unsafe { GetForegroundWindow() };
    RECORDING.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(recording) = slot.as_mut() else {
            return;
        };
        if recording.stopping
            || foreground.is_null()
            || unsafe { GetAncestor(foreground, GA_ROOTOWNER) } == recording.root
        {
            return;
        }
        if recording.target.is_null() && down {
            recording.target = foreground;
        }
        if recording.target != foreground {
            return;
        }
        let key = (mouse, name.clone());
        let changed = if down {
            recording.held.insert(key)
        } else {
            recording.held.remove(&key)
        };
        if changed {
            if let Some(last) = recording.last_event.replace(time) {
                let elapsed = time.wrapping_sub(last).min(60_000);
                if elapsed != 0 {
                    recording.steps.push(format!("wait {elapsed}"));
                }
            }
            recording.steps.push(format!(
                "{}-{} {name}",
                if mouse { "mouse" } else { "key" },
                if down { "down" } else { "up" }
            ));
            if recording.steps.len() >= 1000 {
                recording.stopping = true;
                unsafe { PostMessageW(recording.root, RECORDING_DONE, 0, 0) };
            }
        }
    });
}

unsafe extern "system" fn keyboard_hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && l != 0 {
        let key = unsafe { &*(l as *const KBDLLHOOKSTRUCT) };
        if key.flags & LLKHF_INJECTED == 0 {
            let down = matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if key.vkCode == u32::from(VK_ESCAPE) {
                let stop = RECORDING.with(|slot| {
                    if let Some(recording) = slot.borrow_mut().as_mut() {
                        recording.stopping = true;
                        unsafe { PostMessageW(recording.root, RECORDING_DONE, 0, 0) };
                        return true;
                    }
                    false
                });
                if stop {
                    return 1;
                }
            } else if (1..=254).contains(&key.vkCode) {
                let name = match key.vkCode {
                    key @ (0x30..=0x39 | 0x41..=0x5a) => char::from(key as u8).to_string(),
                    key @ 0x70..=0x87 => format!("F{}", key - 0x6f),
                    key => format!("VK:{key:02X}"),
                };
                record(false, name, down, key.time);
            }
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, w, l) }
}

unsafe extern "system" fn mouse_hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && l != 0 {
        let mouse = unsafe { &*(l as *const MSLLHOOKSTRUCT) };
        let message = w as u32;
        if mouse.flags & LLMHF_INJECTED == 0 {
            let name = match message {
                WM_LBUTTONDOWN | WM_LBUTTONUP => Some("left"),
                WM_RBUTTONDOWN | WM_RBUTTONUP => Some("right"),
                WM_MBUTTONDOWN | WM_MBUTTONUP => Some("middle"),
                WM_XBUTTONDOWN | WM_XBUTTONUP => Some(if mouse.mouseData >> 16 == 1 {
                    "back"
                } else {
                    "forward"
                }),
                _ => None,
            };
            if let Some(name) = name {
                let down = matches!(
                    message,
                    WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
                );
                record(true, name.into(), down, mouse.time);
            }
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, w, l) }
}
