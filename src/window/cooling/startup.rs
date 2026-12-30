use super::{begin_session, load_plans, sensors};
use crate::hardware::Device;
use std::{
    cell::{Cell, RefCell},
    sync::mpsc::{self, Receiver},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub(in crate::window) const READY: u32 = WM_APP + 21;
type Discovery = Result<Option<(String, sensors::Controller)>, String>;

struct Pending {
    receive: Receiver<Discovery>,
    _cancel: mpsc::Sender<()>,
}

thread_local! {
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    static ENABLED_FOR_RUN: Cell<bool> = const { Cell::new(true) };
    static VERIFY_FIRST_UPDATE: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn cancel() {
    PENDING.with(|slot| slot.replace(None));
    VERIFY_FIRST_UPDATE.set(false);
}

pub(super) fn prefer_firmware() {
    ENABLED_FOR_RUN.set(false);
    cancel();
}

pub(super) fn prefer_redline() {
    ENABLED_FOR_RUN.set(true);
}

pub(super) fn session_stopped() {
    prefer_firmware();
}

fn matching_plan(
    sources: Vec<sensors::Source>,
    saved_keys: &[String],
) -> Discovery {
    let mut supported = sources.into_iter().filter_map(|source| {
        source.controller.filter(|controller| controller.pump).map(|controller| (source.key, controller))
    });
    let Some(candidate) = supported.next() else { return Ok(None) };
    if supported.next().is_some() {
        return Err("Multiple eligible cooling controllers were detected. Apply a plan from Cooling.".into());
    }
    Ok(saved_keys.contains(&candidate.0).then_some(candidate))
}

fn discover(
    keys: &[String],
    mut scan: impl FnMut() -> Result<Vec<sensors::Source>, String>,
    mut wait: impl FnMut() -> bool,
) -> Discovery {
    for pass in 0..5 {
        if pass != 0 && !wait() { return Ok(None); }
        match scan() {
            Ok(sources) => match matching_plan(sources, keys)? {
                Some(found) => return Ok(Some(found)),
                None => continue,
            },
            Err(error) if pass == 4 => return Err(error),
            Err(_) => continue,
        }
    }
    Ok(None)
}

pub(in crate::window) fn request(window: HWND) {
    if !ENABLED_FOR_RUN.get() || sensors::active() || super::waiting() || !Device::Cooling.enabled()
        || PENDING.with_borrow(Option::is_some)
    {
        return;
    }
    let saved_keys: Vec<_> = load_plans().into_keys().collect();
    if saved_keys.is_empty() {
        return;
    }

    let (send, receive) = mpsc::channel();
    let (cancel, cancelled) = mpsc::channel();
    let owner = window as usize;
    let worker = std::thread::Builder::new().name("redline-cooling-startup".into()).spawn(move || {
        let result = discover(
            &saved_keys,
            || sensors::detect(Device::Cooling).map_err(|error| error.to_string()),
            || matches!(cancelled.recv_timeout(Duration::from_millis(1200)), Err(mpsc::RecvTimeoutError::Timeout)),
        );
        if send.send(result).is_ok() {
            unsafe { PostMessageW(owner as HWND, READY, 0, 0) };
        }
    });
    if let Err(error) = worker {
        crate::settings::log("cooling-startup", &error.to_string());
    } else {
        PENDING.with(|slot| slot.replace(Some(Pending { receive, _cancel: cancel })));
    }
}

pub(in crate::window) fn complete(window: HWND) {
    let result = PENDING.with_borrow_mut(|slot| {
        let result = match slot.as_ref()?.receive.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => Err("Cooling discovery stopped.".into()),
        };
        slot.take();
        Some(result)
    });
    if !ENABLED_FOR_RUN.get() || sensors::active() || super::waiting() {
        return;
    }
    match result {
        Some(Ok(Some((key, controller)))) => {
            if let Some(plan) = load_plans().get(&key) {
                match begin_session(window, &controller, *plan) {
                    Ok(()) => VERIFY_FIRST_UPDATE.set(true),
                    Err(error) => crate::settings::log("cooling-startup", &error.to_string()),
                }
            }
        }
        Some(Ok(None)) => crate::settings::log("cooling-startup", "No connected controller matched the saved plan."),
        Some(Err(error)) => crate::settings::log("cooling-startup", &error),
        None => (),
    }
}

pub(super) fn observe() {
    if VERIFY_FIRST_UPDATE.replace(false) {
        crate::settings::log("cooling-startup", "Saved plan applied. Commander acknowledged the first fan update.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    fn source(key: &str, pump: bool) -> sensors::Source {
        sensors::Source {
            key: key.into(),
            controller: Some(sensors::Controller { path: CString::new(key).unwrap(), pump }),
        }
    }

    #[test]
    fn startup_retries_delayed_discovery_and_stops_on_ambiguity() {
        let keys = ["A".to_string()];
        let mut replies = [Err("busy".into()), Ok(vec![]), Ok(vec![source("A", true)])].into_iter();
        let mut delays = 0;
        let result = discover(&keys, || replies.next().unwrap(), || { delays += 1; true });
        assert_eq!(result.unwrap().unwrap().0, "A");
        assert_eq!(delays, 2);
        let mut attempts = 0;
        assert!(discover(&keys, || { attempts += 1; Ok(vec![]) }, || true).unwrap().is_none());
        assert_eq!(attempts, 5);
        assert!(discover(&keys, || Ok(vec![source("A", true), source("B", true)]), || panic!()).is_err());
        assert!(discover(&keys, || Err("offline".into()), || true).is_err());
    }

    #[test]
    fn cancelled_discovery_does_not_rescan_for_fans() {
        let mut scans = 0;
        let result = discover(&["A".into()], || {
            scans += 1;
            Ok(vec![])
        }, || false);
        assert!(result.unwrap().is_none());
        assert_eq!(scans, 1);
    }

    #[test]
    fn startup_requires_one_supported_controller_with_its_own_saved_plan() {
        let keys = ["0C32-1".to_string()];
        assert!(matching_plan(vec![], &keys).unwrap().is_none());
        assert!(matching_plan(vec![source("0C1C-1", true)], &keys).unwrap().is_none());
        assert!(matching_plan(vec![source("0C32-1", false)], &keys).unwrap().is_none());
        assert!(matching_plan(vec![source("0C32-1", true), source("0C32-2", true)], &keys).is_err());
        assert_eq!(matching_plan(vec![source("0C32-1", true)], &keys).unwrap().unwrap().0, keys[0]);
    }
}
