//! Short-lived jobs for lighting and settings. Only completion handlers
//! touch window state. A foreground edit can wait behind one game switch.
//! The game debounce timer retries the latest target while this lane is busy.
use super::{HWND, Result};
use std::{cell::RefCell, thread::{self, JoinHandle}};
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::EnableWindow,
    WindowsAndMessaging::{KillTimer, SetTimer},
};

pub(super) const TIMER: usize = 953;
type Finish = Box<dyn FnOnce(HWND) + Send>;
type Start = Box<dyn FnOnce() -> Result<JoinHandle<Finish>>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Game,
    Editor,
    Interactive,
}

struct Running {
    kind: Kind,
    task: JoinHandle<Finish>,
}

thread_local! {
    static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };
    static WAITING: RefCell<Option<Start>> = const { RefCell::new(None) };
}

pub(super) fn busy() -> bool {
    RUNNING.with_borrow(Option::is_some) || WAITING.with_borrow(Option::is_some)
}

fn start<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
    finish: impl FnOnce(HWND, Result<T>) + Send + 'static,
) -> Start {
    Box::new(move || {
        let task = thread::Builder::new().name("redline-profile".into()).spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                .map_err(|_| "The profile operation stopped unexpectedly.".to_owned())
                .and_then(|result| result.map_err(|error| error.to_string()));
            Box::new(move |window| finish(window, result.map_err(Into::into))) as Finish
        })?;
        Ok(task)
    })
}

fn launch(window: HWND, start: Start, kind: Kind) -> Result<()> {
    if unsafe { SetTimer(window, TIMER, 40, None) } == 0 {
        return Err("Could not schedule a profile update.".into());
    }
    match start() {
        Ok(task) => {
            RUNNING.replace(Some(Running { kind, task }));
            Ok(())
        }
        Err(error) => {
            unsafe { KillTimer(window, TIMER) };
            Err(error)
        }
    }
}

pub(super) fn game<T: Send + 'static>(
    window: HWND,
    job: impl FnOnce() -> Result<T> + Send + 'static,
    finish: impl FnOnce(HWND, Result<T>) + Send + 'static,
) -> Result<()> {
    if busy() { return Err("Profile update already pending.".into()); }
    launch(window, start(job, finish), Kind::Game)
}

// An immutable draft can commit while navigation and further edits remain
// available. Do not queue a second commit or disable the window on this path.
// The caller must reconcile completion against the current editor revision.
pub(super) fn interactive<T: Send + 'static>(
    window: HWND,
    job: impl FnOnce() -> Result<T> + Send + 'static,
    finish: impl FnOnce(HWND, Result<T>) + Send + 'static,
) -> Result<()> {
    if busy() { return Err("A profile update is in progress. Try again in a moment.".into()); }
    launch(window, start(job, finish), Kind::Interactive)
}

pub(super) fn editor<T: Send + 'static>(
    window: HWND,
    job: impl FnOnce() -> Result<T> + Send + 'static,
    finish: impl FnOnce(HWND, Result<T>) + Send + 'static,
) -> Result<()> {
    let next = start(job, finish);
    if busy() {
        if WAITING.with_borrow(Option::is_some)
            || RUNNING.with_borrow(|slot| slot.as_ref().is_some_and(|job| job.kind != Kind::Game))
        {
            return Err("A save or load is already in progress.".into());
        }
        WAITING.replace(Some(next));
    } else {
        launch(window, next, Kind::Editor)?;
    }
    // As for the color picker, freeze edits during a commit. Windows can
    // keep painting and processing timers, tray events and device messages.
    unsafe { EnableWindow(window, 0) };
    Ok(())
}

pub(super) fn poll(window: HWND, exiting: bool) {
    let current = RUNNING.with_borrow_mut(|slot| {
        if exiting || slot.as_ref().is_some_and(|job| job.task.is_finished()) {
            slot.take()
        } else { None }
    });
    let Some(current) = current else { return };
    unsafe { KillTimer(window, TIMER) };
    let result = current.task.join();
    if current.kind == Kind::Editor && !exiting {
        unsafe { EnableWindow(window, 1) };
    }
    match result {
        Ok(done) if current.kind == Kind::Game || !exiting => done(window),
        Err(_) => crate::settings::log("profile", "Profile worker terminated unexpectedly."),
        _ => {}
    }
    if let Some(next) = WAITING.take() {
        if exiting {
            // A dying window cannot own another timer. Finish any accepted save
            // without opening a dialog or starting an unconfirmed restore.
            if let Err(error) = next().and_then(|worker| {
                worker.join().map(|_| ()).map_err(|_| "Profile worker failed on exit.".into())
            }) {
                crate::settings::log("profile", &error.to_string());
            }
        } else if let Err(error) = launch(window, next, Kind::Editor) {
            crate::settings::log("profile", &error.to_string());
            unsafe { EnableWindow(window, 1) };
            super::report_job_error(window, &error.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn editor_waits_for_game_and_exit_drains_both_without_a_dialog() {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let window = unsafe { CreateWindowExW(0, windows_sys::core::w!("STATIC"),
            std::ptr::null(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(),
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null()) };
        assert!(!window.is_null());
        let (send, receive) = mpsc::channel();
        let editor_log = send.clone();
        game(window, || Ok(1), move |_, result| send.send(result.unwrap()).unwrap()).unwrap();
        editor(window, move || {
            editor_log.send(2).unwrap();
            Ok(())
        }, |_, _| panic!("no UI after exit")).unwrap();
        assert!(editor(window, || Ok(()), |_, _| {}).is_err());
        assert!(busy());
        poll(window, true);
        assert!(!busy());
        assert_eq!(receive.try_iter().collect::<Vec<_>>(), [1, 2]);
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn interactive_commit_keeps_input_enabled_and_rejects_overlapping_writers() {
        use windows_sys::Win32::UI::{Input::KeyboardAndMouse::IsWindowEnabled, WindowsAndMessaging::*};
        let window = unsafe { CreateWindowExW(0, windows_sys::core::w!("STATIC"),
            std::ptr::null(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(),
            std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null()) };
        assert!(!window.is_null());
        let (release, wait) = mpsc::channel();
        let (done, finished) = mpsc::channel();
        let caller = thread::current().id();
        interactive(window, move || {
            assert_ne!(thread::current().id(), caller);
            wait.recv_timeout(std::time::Duration::from_secs(5))?;
            Ok(42)
        }, move |_, result| {
            assert_eq!(thread::current().id(), caller);
            done.send(result.unwrap()).unwrap();
        }).unwrap();
        poll(window, false);
        assert_ne!(unsafe { IsWindowEnabled(window) }, 0);
        assert!(interactive(window, || Ok(()), |_, _| {}).is_err());
        assert!(editor(window, || Ok(()), |_, _| {}).is_err());
        assert!(game(window, || Ok(()), |_, _| {}).is_err());
        assert!(finished.try_recv().is_err());
        release.send(()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while busy() && std::time::Instant::now() < deadline {
            poll(window, false);
            thread::yield_now();
        }
        assert_eq!(finished.try_recv().unwrap(), 42);
        assert!(!busy());
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn completion_runs_on_caller_and_propagates_work_errors() {
        let caller = thread::current().id();
        let (send, receive) = mpsc::channel();
        let start = start(move || -> Result<()> {
            assert_ne!(caller, thread::current().id());
            Err("invalid draft".into())
        }, move |_, result| {
            assert_eq!(caller, thread::current().id());
            send.send(result.unwrap_err().to_string()).unwrap();
        });
        let done = start().unwrap().join().unwrap();
        assert!(receive.try_recv().is_err());
        done(std::ptr::null_mut());
        assert_eq!(receive.recv().unwrap(), "invalid draft");
    }
}
