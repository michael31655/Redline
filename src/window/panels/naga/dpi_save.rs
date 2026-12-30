use super::{
    active_tab, profiles, refresh_dpi_view, set_text, text, DpiProfiles, DPI_TAB, DPI_VIEW,
    INPUT_STATE,
};
use crate::window::{
    active_page, confirm_saved, dpi_toast, profile_backup, save_revision, work, HWND, MOUSE,
};
use crate::{devices, Result};
use std::cell::Cell;

pub(super) const SAVING: &str = "Saving DPI…";

#[derive(Clone, Copy)]
struct Pending {
    draft: DpiProfiles,
    shifts: i32,
}

thread_local! {
    static PENDING: Cell<Option<Pending>> = const { Cell::new(None) };
}

pub(in crate::window) fn pending() -> bool {
    PENDING.get().is_some()
}

pub(super) fn editor_draft() -> Result<DpiProfiles> {
    PENDING.get().map_or_else(profiles, |save| Ok(save.draft))
}

pub(super) fn defer_shift(forward: bool) -> bool {
    let Some(mut save) = PENDING.get() else {
        return false;
    };
    save.shifts = save.shifts.saturating_add(if forward { 1 } else { -1 });
    PENDING.set(Some(save));
    true
}

pub(super) fn check_disk(opened: DpiProfiles, disk: Option<DpiProfiles>) -> Result<()> {
    if disk.is_some_and(|d| {
        d.slots != opened.slots || d.count != opened.count || d.startup != opened.startup
    }) {
        return Err("DPI settings changed outside the editor. Reload them before saving.".into());
    }
    Ok(())
}

enum Outcome {
    Applied(u16),
    Partial(String),
}

fn commit(
    draft: DpiProfiles,
    save: impl FnOnce() -> Result<()>,
    preset: impl FnOnce() -> Result<()>,
    apply: impl FnOnce() -> Result<()>,
) -> Result<Outcome> {
    let dpi = draft.current()?;
    save()?;
    if let Err(error) = preset() {
        return Ok(Outcome::Partial(format!(
            "DPI profile saved. Preset failed: {error}"
        )));
    }
    if let Err(error) = apply() {
        return Ok(Outcome::Partial(format!(
            "DPI saved. Apply failed: {error}"
        )));
    }
    Ok(Outcome::Applied(dpi))
}

pub(super) fn begin(root: HWND, opened: DpiProfiles, draft: DpiProfiles) -> Result<()> {
    let revision = save_revision();
    work::interactive(
        root,
        move || {
            let result = DpiProfiles::read()
                .and_then(|disk| check_disk(opened, disk))
                .and_then(|_| {
                    commit(
                        draft,
                        || draft.save(),
                        || profile_backup::save_section(profile_backup::Section::Dpi),
                        || devices::apply_saved_naga_dpi(draft),
                    )
                });
            match &result {
                Ok(Outcome::Partial(note)) => crate::settings::log("dpi-save", note),
                Err(error) => crate::settings::log("dpi-save", &error.to_string()),
                Ok(Outcome::Applied(_)) => {}
            }
            result
        },
        move |window, result| finish(window, revision, draft, result, dpi_toast::show),
    )?;
    PENDING.set(Some(Pending { draft, shifts: 0 }));
    dpi_toast::begin_manual_change();
    Ok(())
}

fn finish(
    window: HWND,
    revision: u64,
    draft: DpiProfiles,
    result: Result<Outcome>,
    notify: impl FnOnce([u16; 2]),
) {
    let shifts = PENDING.take().map_or(0, |save| save.shifts);
    let current = active_page() == MOUSE && active_tab() == DPI_TAB && revision == save_revision();
    if result.is_ok() {
        INPUT_STATE.with_borrow_mut(|state| state.profiles = Some(draft));
    }
    let (success, note) = match result {
        Ok(Outcome::Applied(dpi)) => {
            dpi_toast::record_applied([dpi; 2]);
            notify([dpi; 2]);
            refresh_dpi_view(None);
            if current {
                confirm_saved(window, MOUSE);
            }
            (true, format!("DPI saved and applied · {dpi} DPI"))
        }
        Ok(Outcome::Partial(note)) => (false, note),
        Err(error) => (false, format!("DPI save failed: {error}")),
    };
    if !success {
        if current {
            refresh_dpi_view(None);
        }
        dpi_toast::resample();
    }
    if let Some((_, status)) = DPI_VIEW.with_borrow(|view| *view) {
        if current {
            set_text(status, &note);
        } else if text(status) == SAVING {
            set_text(
                status,
                if success {
                    "Previous DPI settings saved."
                } else {
                    &note
                },
            );
        }
    }
    if success {
        apply_deferred(window, draft, shifts, revision);
    }
}

fn shifted(mut draft: DpiProfiles, shifts: i32) -> DpiProfiles {
    let count = draft
        .slots
        .iter()
        .take(draft.count)
        .flatten()
        .count()
        .max(1);
    for _ in 0..(shifts.unsigned_abs() as usize % count) {
        draft = draft.shifted(shifts > 0);
    }
    draft
}

fn apply_deferred(window: HWND, current: DpiProfiles, shifts: i32, revision: u64) {
    if shifts == 0 {
        return;
    }
    let draft = shifted(current, shifts);
    if draft.active == current.active {
        return;
    }
    let queued = work::interactive(
        window,
        move || {
            check_disk(current, DpiProfiles::read()?)?;
            let axes = [draft.current()?; 2];
            devices::apply_dpi(axes)?;
            Ok((axes, draft.save().err().map(|e| e.to_string())))
        },
        move |root, result| {
            let steps = PENDING.take().map_or(0, |save| save.shifts);
            match result {
                Ok((axes, save_error)) => {
                    INPUT_STATE.with_borrow_mut(|state| state.profiles = Some(draft));
                    dpi_toast::record_applied(axes);
                    dpi_toast::show(axes);
                    refresh_dpi_view((revision == save_revision()).then_some(draft.active));
                    if let Some(error) = save_error {
                        crate::settings::log("dpi-switch", &error);
                    }
                    apply_deferred(root, draft, steps, revision);
                }
                Err(error) => {
                    dpi_toast::resample();
                    crate::settings::log("dpi-switch", &error.to_string());
                }
            }
        },
    );
    match queued {
        Ok(()) => {
            PENDING.set(Some(Pending { draft, shifts: 0 }));
            dpi_toast::begin_manual_change();
        }
        Err(error) => crate::settings::log("dpi-switch", &error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_storage_never_reaches_hardware_and_partial_saves_do_not_confirm() {
        let draft = DpiProfiles::defaults(800, false);
        assert!(commit(draft, || Err("disk".into()), || panic!(), || panic!()).is_err());
        let preset = commit(draft, || Ok(()), || Err("preset".into()), || panic!()).unwrap();
        assert!(matches!(preset, Outcome::Partial(s) if s.contains("Preset failed")));
        let apply = commit(draft, || Ok(()), || Ok(()), || Err("USB".into())).unwrap();
        assert!(matches!(apply, Outcome::Partial(s) if s.contains("USB")));
        assert!(matches!(
            commit(draft, || Ok(()), || Ok(()), || Ok(())).unwrap(),
            Outcome::Applied(800)
        ));
    }

    #[test]
    fn dpi_completion_confirms_only_the_unchanged_editor() {
        use crate::window::{self, panels};
        use std::ptr::null_mut;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let draft = DpiProfiles::defaults(1234, false);
        let old = DpiProfiles::defaults(800, false);
        INPUT_STATE.with_borrow_mut(|state| {
            state.profiles = Some(old);
            state.listening = true;
        });
        window::ACTIVE_PAGE.set(MOUSE);
        PENDING.set(Some(Pending { draft, shifts: 0 }));
        unsafe {
            let root = CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                null_mut(),
                WS_POPUP,
                0,
                0,
                1204,
                772,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            assert!(!root.is_null());
            panels::show(root, MOUSE, [0; 3]).unwrap();
            panels::layout(root, MOUSE);
            let panel = GetDlgItem(panels::VIEWPORT.get(), MOUSE as i32);
            let field = GetDlgItem(panel, (super::super::DPI_FIELD + draft.active) as i32);
            let footer = GetDlgItem(root, window::SAVE_APPLY as i32);
            assert_eq!(text(field), "1234");
            assert_eq!(profiles().unwrap().current().unwrap(), 800);
            let rev = save_revision();
            set_text(field, "1432");
            assert_ne!(rev, save_revision());
            finish(root, rev, draft, Ok(Outcome::Applied(1234)), |axes| {
                assert_eq!(axes, [1234; 2])
            });
            assert_eq!(text(footer), window::SAVE_APPLY_LABEL);
            assert_eq!(text(field), "1432");
            assert_eq!(profiles().unwrap().current().unwrap(), 1234);
            assert!(!pending());
            set_text(field, "1234");
            finish(
                root,
                save_revision(),
                draft,
                Ok(Outcome::Applied(1234)),
                |_| {},
            );
            assert_eq!(text(footer), window::SAVED_LABEL);
            SendMessageW(panel, WM_COMMAND, super::super::DPI_STARTUP, 0);
            assert_eq!(text(footer), window::SAVE_APPLY_LABEL);
            let before_tab = save_revision();
            panels::select_mouse_tab(root, super::super::BUTTONS_TAB);
            panels::select_mouse_tab(root, super::super::DPI_TAB);
            finish(root, before_tab, draft, Ok(Outcome::Applied(1234)), |_| {});
            assert_eq!(text(footer), window::SAVE_APPLY_LABEL);
            let (_, status) = DPI_VIEW.with_borrow(|v| v.unwrap());
            finish(
                root,
                save_revision(),
                draft,
                Ok(Outcome::Partial("Apply failed".into())),
                |_| panic!("unexpected toast"),
            );
            assert_eq!(text(footer), window::SAVE_APPLY_LABEL);
            assert_eq!(text(status), "Apply failed");
            panels::release_view();
            dpi_toast::stop_monitor();
            DestroyWindow(root);
        }
    }

    #[test]
    fn external_edits_conflict_but_switches_do_not() {
        let start = DpiProfiles::defaults(800, false);
        assert!(check_disk(start, Some(start.shifted(true))).is_ok());
        let mut changed = start;
        changed.slots[1] = Some(1234);
        assert!(check_disk(start, Some(changed)).is_err());
    }

    #[test]
    fn deferred_dpi_skips_every_disabled_slot_and_never_visits_hidden_profiles() {
        for count in 1..=5 {
            for mask in 1..(1usize << count) {
                let mut draft = DpiProfiles::defaults(800, false);
                draft.count = count;
                let mut visible = Vec::new();
                for (index, slot) in draft.slots.iter_mut().take(count).enumerate() {
                    if mask & (1 << index) == 0 {
                        *slot = None;
                    } else {
                        *slot = Some(800 + index as u16 * 100);
                        visible.push(index);
                    }
                }
                for (pos, &active) in visible.iter().enumerate() {
                    draft.active = active;
                    for delta in -12..=12 {
                        let index = (pos as i32 + delta).rem_euclid(visible.len() as i32) as usize;
                        assert_eq!(shifted(draft, delta).active, visible[index]);
                    }
                }
            }
        }
    }

    #[test]
    fn queued_shifts_wrap_skip_empty_and_cancel() {
        let mut draft = DpiProfiles::defaults(800, false);
        draft.slots[1] = None;
        draft.count = 4;
        assert!(!defer_shift(true));
        PENDING.set(Some(Pending { draft, shifts: 0 }));
        for forward in [true, false, false] {
            assert!(defer_shift(forward));
        }
        assert_eq!(shifted(draft, PENDING.take().unwrap().shifts).active, 3);
        assert_eq!(shifted(draft, 7).active, 2);
        assert_eq!(shifted(draft, 3).active, 0);
    }
}
