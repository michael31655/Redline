use super::super::super::audio::PinnedMic;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

struct Hold(AtomicBool);

impl Hold {
    fn end(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }

    fn ended(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

static HOLDS: Mutex<[Option<Arc<Hold>>; 2]> = Mutex::new([None, None]);

fn watch(hold: &Hold, mut muted: impl FnMut() -> Option<bool>, mut pause: impl FnMut(bool)) {
    while !hold.ended() {
        let state = muted();
        if state == Some(false) {
            hold.end();
        } else {
            pause(state.is_some());
        }
    }
}

pub(super) fn begin(wireless: bool) -> bool {
    let mut holds = HOLDS.lock().unwrap_or_else(|e| e.into_inner());
    let slot = &mut holds[usize::from(wireless)];
    if slot.as_ref().is_some_and(|hold| !hold.ended()) {
        return true;
    }
    let hold = Arc::new(Hold(AtomicBool::new(false)));
    let watched = hold.clone();
    let started = std::thread::Builder::new()
        .name("redline-mic-hold".into())
        .spawn(move || {
            let mut mic = None;
            watch(
                &watched,
                || {
                    if mic.is_none() {
                        mic = PinnedMic::open(wireless).ok();
                    }
                    let state = mic.as_ref().and_then(|mic| mic.muted().ok());
                    if state.is_none() {
                        mic = None;
                    }
                    state
                },
                |readable| std::thread::sleep(Duration::from_millis(if readable { 250 } else { 2_000 })),
            );
        })
        .is_ok();
    *slot = started.then_some(hold);
    started
}

pub(super) fn claim(wireless: bool) -> bool {
    HOLDS.lock().unwrap_or_else(|e| e.into_inner())[usize::from(wireless)]
        .take()
        .is_some_and(|hold| hold.end())
}

#[test]
fn a_safety_mute_is_forgotten_once_anyone_unmutes() {
    for (states, intact) in [
        (vec![Some(true), None, Some(true)], true),
        (vec![Some(true), Some(false), Some(true)], false),
        (vec![None, Some(false)], false),
    ] {
        let hold = Hold(AtomicBool::new(false));
        let mut reads = states.into_iter();
        let mut finished = false;
        watch(
            &hold,
            || reads.next().unwrap_or_else(|| {
                finished = hold.end();
                None
            }),
            |_| {},
        );
        assert_eq!(finished, intact);
        assert!(!hold.end());
    }
}
