use super::{led_pages, ram, Color, HWND, RAM_FILE};
use crate::hardware::Device;
use std::{
    cell::RefCell,
    thread::{self, JoinHandle},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

pub(in crate::window) const TIMER: usize = 0x4911;

#[derive(Clone, Copy)]
pub(super) struct Request {
    pub colors: [Color; 24],
    pub slots: u8,
    pub save: Option<u64>,
}

impl Request {
    pub(super) fn selection(colors: [Color; 24], leds: u32) -> Self {
        let mut slots = 0;
        for i in 0..4 {
            if leds & (63 << (i * 6)) != 0 {
                slots |= 1 << i;
            }
        }
        Self {
            colors,
            slots,
            save: None,
        }
    }

    fn merge(self, previous: Option<Self>) -> Self {
        Self {
            slots: self.slots | previous.map_or(0, |old| old.slots),
            ..self
        }
    }
}

type Task = JoinHandle<Result<(), String>>;

#[derive(Default)]
struct Queue {
    running: Option<(Request, Task)>,
    next: Option<Request>,
    faulted: bool,
}

impl Queue {
    fn push(&mut self, request: Request) -> bool {
        if self.faulted && request.save.is_none() {
            return false;
        }
        self.faulted = false;
        if let Some((active, _)) = &self.running {
            if active.slots & request.slots == request.slots
                && active.colors == request.colors
                && request.save.is_none()
                && self.next.is_none()
            {
                return false;
            }
            self.next = Some(request.merge(self.next));
            return false;
        }
        self.next = Some(request);
        true
    }

    fn fail(&mut self) {
        self.next = None;
        self.faulted = true;
    }
}

thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::default();
    pub(super) static STATUS: RefCell<String> = RefCell::new("Choose a color to preview on RAM.".into());
}

fn competing_writer(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "icue.exe"
            | "corsair.service.exe"
            | "corsairdevicecontrolservice.exe"
            | "armourycrate.exe"
            | "lightingservice.exe"
            | "openrgb.exe"
            | "signalrgb.exe"
            | "signalrgbcore.exe"
            | "openlinkhub.exe"
    )
}

fn send(request: Request) -> Result<(), String> {
    let mut busy = false;
    super::super::background::visit_processes(|_, name| busy |= competing_writer(name))
        .map_err(|_| "Could not check for other RAM lighting apps.".to_owned())?;
    if busy {
        return Err("Another lighting app is running. Close it before applying RAM colors.".into());
    }
    ram::apply(&request.colors, request.slots).map_err(|e| e.to_string())
}

fn status(message: String) {
    super::super::CONTROLS.with_borrow(|controls| {
        if let Some(bridge) = controls.as_ref().and_then(|ui| ui.ram()) {
            bridge.set_text(1, &message);
        }
    });
    STATUS.replace(message);
}

pub(in crate::window) fn restore(root: HWND) {
    if !crate::admin::active() || !Device::Ram.enabled() {
        return;
    }
    let result = (|| -> crate::Result<()> {
        let path = crate::profile_path()?.with_file_name(RAM_FILE);
        if !path.try_exists()? {
            return Ok(());
        }
        let data = crate::settings::read_setting(path)?;
        let colors = led_pages::parse_colors(&data, true)?
            .try_into()
            .map_err(|_| "Invalid RAM color count.")?;
        enqueue(
            root,
            Request {
                colors,
                slots: 15,
                save: None,
            },
        );
        Ok(())
    })();
    if let Err(error) = result {
        crate::settings::log("ram", &error.to_string());
        status("Invalid RAM preset. Lighting unchanged.".into());
    }
}

pub(super) fn enqueue(root: HWND, request: Request) {
    if !crate::admin::active() || request.slots == 0 {
        return;
    }
    let launch = QUEUE.with_borrow_mut(|q| q.push(request));
    if launch {
        if unsafe { SetTimer(root, TIMER, 50, None) } == 0 {
            QUEUE.with_borrow_mut(|q| q.next = None);
            status("Could not start the lighting update.".into());
            return;
        }
        status("Applying RAM lighting...".into());
        poll(root, false);
    }
}

pub(in crate::window) fn poll(root: HWND, exiting: bool) {
    let outcome = QUEUE.with_borrow_mut(|q| {
        let mut done = None;
        if q.running
            .as_ref()
            .is_some_and(|(_, job)| !exiting && !job.is_finished())
        {
            return None;
        }
        if let Some((request, task)) = q.running.take() {
            let result = task
                .join()
                .unwrap_or_else(|_| Err("RAM worker stopped.".into()));
            if result.is_err() {
                q.fail();
            }
            done = Some((request, result));
        }
        if let Some(request) = q.next.take() {
            if exiting {
                return Some((request, send(request)));
            }
            match thread::Builder::new()
                .name("ram-lighting".into())
                .spawn(move || send(request))
            {
                Ok(job) => {
                    q.running = Some((request, job));
                    return None;
                }
                Err(error) => return Some((request, Err(error.to_string()))),
            }
        }
        done
    });
    if let Some((request, result)) = outcome {
        unsafe { KillTimer(root, TIMER) };
        if let Err(error) = result {
            crate::settings::log("ram", &error);
            if !exiting {
                status(format!("Preview paused. {error}"));
            }
        } else if !exiting {
            status("RAM lighting applied.".into());
            if request.save == Some(super::super::save_revision()) {
                super::super::confirm_saved(root, led_pages::RAM);
            }
        }
    }
}

#[test]
fn rapid_previews_coalesce_and_cancel_wins_without_losing_other_slots() {
    for i in 0..24 {
        assert_eq!(Request::selection([[0; 3]; 24], 1 << i).slots, 1 << (i / 6));
    }
    let red = [[255, 0, 0]; 24];
    let first = Request::selection(red, 1);
    let last = Request::selection([[0, 0, 255]; 24], 1 << 23).merge(Some(first));
    let cancel = Request::selection(red, 1 << 23).merge(Some(last));
    assert_eq!(cancel.slots, 9);
    assert_eq!(cancel.colors, red);
}

#[test]
fn fault_discards_previews_until_an_explicit_retry() {
    let frame = Request::selection([[1; 3]; 24], 1);
    let mut queue = Queue::default();
    assert!(queue.push(frame));
    queue.fail();
    assert!(queue.next.is_none());
    assert!(!queue.push(frame));
    assert!(queue.push(Request {
        save: Some(19),
        ..frame
    }));
    assert_eq!(queue.next.unwrap().save, Some(19));
    assert!(!queue.faulted);
}

#[test]
fn repeated_frames_do_not_start_a_second_worker_or_skip_a_save() {
    let frame = Request::selection([[1; 3]; 24], 1);
    let mut queue = Queue {
        running: Some((frame, thread::spawn(|| Ok(())))),
        ..Default::default()
    };
    assert!(!queue.push(frame));
    assert!(queue.next.is_none());
    assert!(!queue.push(Request {
        save: Some(20),
        ..frame
    }));
    assert_eq!(queue.next.unwrap().save, Some(20));
    queue.running.take().unwrap().1.join().unwrap().unwrap();
}

#[test]
fn competing_writers_are_identified_by_exact_process_name() {
    for name in [
        "iCUE.exe",
        "Corsair.Service.exe",
        "LightingService.exe",
        "OpenRGB.exe",
        "SIGNALRGBcore.EXE",
        "OpenLinkHub.exe",
    ] {
        assert!(competing_writer(name));
    }
    for name in ["", "redline.exe", "NotOpenRGB.exe", "OpenRGB.exe.disabled"] {
        assert!(!competing_writer(name));
    }
}
