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

thread_local! {
    static PENDING: RefCell<Option<Receiver<Discovery>>> = const { RefCell::new(None) };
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
    // A sensor or hardware failure shouldn't cause repeated automatic takeover.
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

pub(in crate::window) fn request(window: HWND) {
    if !ENABLED_FOR_RUN.get() || sensors::active() || super::waiting() || !Device::Cooling.enabled()
        || PENDING.with_borrow(Option::is_some)
    {
        return;
    }
    // Avoid loading the DLL and starting a discovery worker when no plan exists.
    let saved_keys: Vec<_> = load_plans().into_keys().collect();
    if saved_keys.is_empty() {
        return;
    }

    let (send, receive) = mpsc::channel();
    let owner = window as usize;
    let worker = std::thread::Builder::new().name("redline-cooling-startup".into()).spawn(move || {
        let mut result = Ok(None);
        for pass in 0..5 {
            if pass != 0 {
                std::thread::sleep(Duration::from_millis(1200));
            }
            result = match sensors::detect(Device::Cooling) {
                Ok(sources) => matching_plan(sources, &saved_keys),
                Err(_) if pass < 4 => continue,
                Err(error) => Err(error.to_string()),
            };
            if !matches!(result, Ok(None)) {
                break;
            }
        }
        if send.send(result).is_ok() {
            unsafe { PostMessageW(owner as HWND, READY, 0, 0) };
        }
    });
    if let Err(error) = worker {
        crate::settings::log("cooling-startup", &error.to_string());
    } else {
        PENDING.with(|slot| slot.replace(Some(receive)));
    }
}

pub(in crate::window) fn complete(window: HWND) {
    let result = PENDING.with_borrow_mut(|slot| {
        let result = slot.as_ref()?.try_recv().ok()?;
        slot.take();
        Some(result)
    });
    if !ENABLED_FOR_RUN.get() || sensors::active() || super::waiting() {
        return;
    }
    match result {
        Some(Ok(Some((key, controller)))) => {
            // An editor or preset import may have changed this while USB was enumerating.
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
    // The worker publishes telemetry only after a successful fan write.
    if VERIFY_FIRST_UPDATE.get() && sensors::latest().is_some_and(|reading| reading.is_ok()) {
        VERIFY_FIRST_UPDATE.set(false);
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
    fn startup_requires_one_supported_controller_with_its_own_saved_plan() {
        let keys = ["0C32-1".to_string()];
        assert!(matching_plan(vec![], &keys).unwrap().is_none());
        assert!(matching_plan(vec![source("0C1C-1", true)], &keys).unwrap().is_none());
        assert!(matching_plan(vec![source("0C32-1", false)], &keys).unwrap().is_none());
        assert!(matching_plan(vec![source("0C32-1", true), source("0C32-2", true)], &keys).is_err());
        assert_eq!(matching_plan(vec![source("0C32-1", true)], &keys).unwrap().unwrap().0, keys[0]);
    }
}
