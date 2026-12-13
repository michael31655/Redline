use super::{control, set_text, text, wide, Result, HWND};
use crate::{devices, format_color, load_profile, parse_color, profile_path, Color};
use std::{cell::RefCell, collections::BTreeMap, fs, io};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const PAGE: usize = 199;
pub const LIST: usize = 201;
const EXE: usize = 202;
const DPI: usize = 203;
const COLOR: usize = 204;
const MOUSE: usize = 205;
pub const SAVE: usize = 206;
pub const REMOVE: usize = 207;
pub const NEW: usize = 208;
pub const STATUS: usize = 209;
pub const BACK: usize = 210;
pub const TIMER: usize = 0x4741;
const FILE: &str = "game-profiles.txt";

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Rule {
    dpi: Option<u16>,
    color: Option<Color>,
    mouse: Option<usize>,
}

#[derive(Default)]
struct Runtime {
    rules: BTreeMap<String, Rule>,
    desired: Option<Rule>,
    applied: Option<Rule>,
    desktop_dpi: Option<[u16; 2]>,
}

thread_local! {
    static STATE: RefCell<Runtime> = RefCell::new(Runtime::default());
}

fn executable(name: &str) -> Result<String> {
    let name = name.trim().to_ascii_lowercase();
    if name.len() <= 4
        || name.len() > 260
        || !name.ends_with(".exe")
        || name.chars().any(|ch| {
            ch.is_control() || matches!(ch, '\\' | '/' | ':' | '"' | '<' | '>' | '|' | '?' | '*')
        })
    {
        return Err("Enter the executable name, such as game.exe.".into());
    }
    Ok(name)
}

fn parse_rule(dpi: &str, color: &str, mouse: &str) -> Result<Rule> {
    let dpi = (!dpi.is_empty())
        .then(|| devices::parse_dpi(dpi))
        .transpose()?;
    let color = (!color.is_empty())
        .then(|| parse_color(color))
        .transpose()?;
    let mouse = if mouse.is_empty() {
        None
    } else {
        let slot = mouse.parse::<usize>()?;
        if !(1..=super::panels::naga::APP_PROFILES).contains(&slot) {
            return Err("Select a valid mouse profile.".into());
        }
        Some(slot - 1)
    };
    let rule = Rule { dpi, color, mouse };
    if rule == Rule::default() {
        return Err("Choose a DPI, lighting color, or mouse profile.".into());
    }
    Ok(rule)
}

fn decode(file: &str) -> Result<BTreeMap<String, Rule>> {
    let mut rules = BTreeMap::new();
    for line in file.lines() {
        let parts: Vec<_> = line.split('\t').collect();
        let [name, dpi, color, mouse] = parts.as_slice() else {
            return Err("Invalid game profile.".into());
        };
        if rules
            .insert(executable(name)?, parse_rule(dpi, color, mouse)?)
            .is_some()
        {
            return Err("Only one profile can be saved per executable.".into());
        }
    }
    Ok(rules)
}

pub(super) fn validate(file: &str) -> Result<()> {
    decode(file).map(|_| ())
}

fn encode(rules: &BTreeMap<String, Rule>) -> String {
    use std::fmt::Write;
    let mut data = String::new();
    for (name, rule) in rules {
        writeln!(
            data,
            "{name}\t{}\t{}\t{}",
            rule.dpi.map_or_else(String::new, |dpi| dpi.to_string()),
            format_color(rule.color),
            rule.mouse
                .map_or_else(String::new, |slot| (slot + 1).to_string())
        )
        .expect("writing game profiles");
    }
    data
}

pub(super) fn reload() {
    let result =
        profile_path().and_then(|path| match fs::read_to_string(path.with_file_name(FILE)) {
            Ok(file) => decode(&file),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(error) => Err(error.into()),
        });
    match result {
        Ok(rules) => STATE.with(|state| state.borrow_mut().rules = rules),
        Err(error) => crate::settings::log("game-profiles", &error.to_string()),
    }
}

pub(super) fn enabled() -> bool {
    STATE.with(|state| !state.borrow().rules.is_empty())
}

pub(super) fn changed(window: HWND, foreground: &str) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let desired = state.rules.get(foreground).copied();
        if state.desired != desired {
            state.desired = desired;
            unsafe {
                SetTimer(window, TIMER, 200, None);
            }
        }
    });
}

fn report(result: Result<()>) {
    if let Err(error) = result {
        crate::settings::log("game-profile", &error.to_string());
    }
}

fn apply_lighting(color: Color) -> Result<()> {
    let (mut profile, counts) = load_profile()?;
    let key_override = fs::read_to_string(profile_path()?.with_file_name("keyboard-mode.txt"))
        .is_ok_and(|mode| mode == "keys")
        && devices::load_keys(0).is_ok();
    if key_override {
        profile[1] = Some(color);
    }
    for entry in profile.iter_mut().flatten() {
        *entry = color;
    }
    crate::apply(profile, counts)
        .map(|_| ())
        .map_err(|error| error.into())
}

fn apply_profile(window: HWND, recovery: bool, sign_in: bool) {
    let (previous, desired, desktop_dpi) = STATE.with(|state| {
        let state = state.borrow();
        (state.applied, state.desired, state.desktop_dpi)
    });
    let before = previous.unwrap_or_default();
    let after = desired.unwrap_or_default();
    if !recovery && previous == desired {
        return;
    }
    report(super::panels::naga::select_game_slot(window, after.mouse));
    if recovery || before.color != after.color {
        super::cooling::refresh_color(after.color);
        if let Some(color) = after.color {
            report(apply_lighting(color));
        } else if let Ok((colors, counts)) = load_profile() {
            let result = crate::apply_saved_lighting(colors, counts);
            crate::settings::log(
                if sign_in {
                    "sign-in-lighting"
                } else {
                    "lighting"
                },
                result.as_ref().unwrap_or_else(|error| error),
            );
        }
    }
    let mut baseline = desktop_dpi;
    if recovery || before.dpi != after.dpi {
        if let Some(dpi) = after.dpi {
            if baseline.is_none() {
                baseline = devices::DpiProfiles::read()
                    .ok()
                    .flatten()
                    .and_then(|profiles| profiles.current().ok())
                    .map(|dpi| [dpi; 2])
                    .or_else(|| devices::read_dpi().ok());
            }
            if baseline.is_some() {
                report(super::dpi_toast::apply([dpi; 2]));
            } else {
                crate::settings::log("game-profile", "Desktop DPI unavailable; game DPI skipped.");
            }
        } else if baseline.is_some() || recovery {
            let result = (|| -> Result<_> {
                if let Some(profiles) = devices::DpiProfiles::read()? {
                    if !sign_in || profiles.startup {
                        super::dpi_toast::apply([profiles.current()?; 2])?;
                    }
                } else if let Some(dpi) = baseline {
                    super::dpi_toast::apply(dpi)?;
                } else if sign_in {
                    if let Some(dpi) = crate::optional_setting(devices::load_dpi())? {
                        super::dpi_toast::apply(dpi)?;
                    }
                }
                Ok(())
            })();
            if result.is_ok() {
                baseline = None;
            }
            report(result);
        }
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.applied = desired;
        state.desktop_dpi = baseline;
    });
}

pub(super) fn apply_pending(window: HWND) {
    unsafe {
        KillTimer(window, TIMER);
    }
    apply_profile(window, false, false);
}

pub(super) fn recover(window: HWND, sign_in: bool) {
    apply_profile(window, true, sign_in);
}

pub(super) fn restore_on_exit(window: HWND) {
    if STATE.with(|state| state.borrow().applied.is_some()) {
        STATE.with(|state| state.borrow_mut().desired = None);
        apply_pending(window);
    }
}

pub(super) fn controls(window: HWND) -> Vec<HWND> {
    use super::appearance::{LABEL_CARD_HEADING, LABEL_CARD_MUTED};
    let mut widgets = vec![
        control(
            window,
            "STATIC",
            "Linked games and apps",
            0,
            [269, 176, 247, 25],
            LABEL_CARD_HEADING,
        ),
        control(
            window,
            "LISTBOX",
            "",
            WS_TABSTOP | LBS_NOTIFY as u32,
            [269, 209, 241, 219],
            LIST,
        ),
        control(
            window,
            "STATIC",
            "Executable name",
            0,
            [533, 176, 386, 24],
            LABEL_CARD_MUTED,
        ),
        control(
            window,
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            [533, 205, 393, 27],
            EXE,
        ),
        control(
            window,
            "STATIC",
            "DPI (optional)",
            0,
            [533, 250, 132, 24],
            LABEL_CARD_MUTED,
        ),
        control(
            window,
            "EDIT",
            "",
            WS_TABSTOP | ES_NUMBER as u32,
            [533, 278, 114, 27],
            DPI,
        ),
        control(
            window,
            "STATIC",
            "Hex color (optional)",
            0,
            [668, 250, 247, 24],
            LABEL_CARD_MUTED,
        ),
        control(
            window,
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            [668, 278, 258, 27],
            COLOR,
        ),
        control(
            window,
            "STATIC",
            "Mouse hot keys",
            0,
            [533, 320, 240, 24],
            LABEL_CARD_MUTED,
        ),
        control(window, "STATIC", "", 0, [270, 478, 657, 36], STATUS),
    ];
    let mouse = control(
        window,
        "COMBOBOX",
        "",
        WS_TABSTOP | CBS_DROPDOWNLIST as u32,
        [533, 348, 393, 144],
        MOUSE,
    );
    unsafe {
        for option in [
            "Use desktop profile",
            "Mouse profile 1",
            "Mouse profile 2",
            "Mouse profile 3",
            "Mouse profile 4",
        ] {
            SendMessageW(mouse, CB_ADDSTRING, 0, wide(option).as_ptr() as isize);
        }
        SendMessageW(mouse, CB_SETCURSEL, 0, 0);
    }
    widgets.push(mouse);
    for (label, x, width, id) in [
        ("New", 269, 107, NEW),
        ("Remove", 403, 107, REMOVE),
        ("Save game profile", 741, 185, SAVE),
    ] {
        widgets.push(control(
            window,
            "BUTTON",
            label,
            WS_TABSTOP,
            [x, 436, width, 33],
            id,
        ));
    }
    widgets
}

fn item(window: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(window, id as i32) }
}

fn selected(window: HWND) -> Option<String> {
    let index = unsafe { SendMessageW(item(window, LIST), LB_GETCURSEL, 0, 0) };
    let index = usize::try_from(index).ok()?;
    STATE.with(|state| state.borrow().rules.keys().nth(index).cloned())
}

fn fill(window: HWND, name: Option<&str>) {
    let name = name.unwrap_or_default();
    let rule = STATE
        .with(|state| state.borrow().rules.get(name).copied())
        .unwrap_or_default();
    set_text(item(window, EXE), name);
    set_text(
        item(window, DPI),
        &rule.dpi.map_or_else(String::new, |dpi| dpi.to_string()),
    );
    set_text(item(window, COLOR), &format_color(rule.color));
    unsafe {
        SendMessageW(
            item(window, MOUSE),
            CB_SETCURSEL,
            rule.mouse.map_or(0, |slot| slot + 1),
            0,
        );
    }
}

pub(super) fn refresh(window: HWND, name: Option<&str>) {
    let list = item(window, LIST);
    unsafe {
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
    }
    STATE.with(|state| {
        for (index, game) in state.borrow().rules.keys().enumerate() {
            unsafe {
                SendMessageW(list, LB_ADDSTRING, 0, wide(game).as_ptr() as isize);
                if name == Some(game) {
                    SendMessageW(list, LB_SETCURSEL, index, 0);
                }
            }
        }
    });
    fill(window, name);
}

pub(super) fn handle(window: HWND, command: usize) {
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    let result = (|| -> Result<_> {
        let selected = selected(window);
        match command {
            LIST => {
                fill(window, selected.as_deref());
                return Ok("");
            }
            NEW => {
                refresh(window, None);
                return Ok("");
            }
            _ => {}
        }
        let mut rules = STATE.with(|state| state.borrow().rules.clone());
        let name = if command == SAVE {
            let exe = executable(&text(item(window, EXE)))?;
            let slot = unsafe { SendMessageW(item(window, MOUSE), CB_GETCURSEL, 0, 0) };
            let rule = parse_rule(
                &text(item(window, DPI)),
                &text(item(window, COLOR)),
                &if slot > 0 {
                    slot.to_string()
                } else {
                    String::new()
                },
            )?;
            if rule.color.is_some() && load_profile().is_err() {
                return Err("Save your desktop lighting before linking a game color.".into());
            }
            if rules.contains_key(&exe) && selected.as_deref() != Some(exe.as_str()) {
                return Err("Select the existing profile to change this executable.".into());
            }
            if let Some(old) = selected {
                rules.remove(&old);
            }
            rules.insert(exe.clone(), rule);
            Some(exe)
        } else {
            rules.remove(&selected.ok_or("Select a game profile first.")?);
            None
        };
        devices::put_file(FILE, &encode(&rules))?;
        STATE.with(|state| state.borrow_mut().rules = rules);
        super::panels::install_saved_macros(root);
        refresh(window, name.as_deref());
        Ok(if command == SAVE {
            "Game profile saved."
        } else {
            "Game profile removed."
        })
    })();
    set_text(
        item(window, STATUS),
        &result.map_or_else(|error| error.to_string(), str::to_owned),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_profiles_round_trip_with_independent_overrides() {
        let file = "Shooter.EXE\t1600\t#FF1020\t2\nBuilder.exe\t\t\t4\n";
        let rules = decode(file).unwrap();
        assert_eq!(
            rules["shooter.exe"],
            Rule {
                dpi: Some(1600),
                color: Some([255, 16, 32]),
                mouse: Some(1)
            }
        );
        assert_eq!(
            rules["builder.exe"],
            Rule {
                mouse: Some(3),
                ..Rule::default()
            }
        );
        assert_eq!(decode(&encode(&rules)).unwrap(), rules);
    }

    #[test]
    fn game_profiles_reject_paths_duplicates_and_invalid_settings() {
        for file in [
            "C:\\game.exe\t800\t\t",
            "GAME.exe\t800\t\t\ngame.exe\t1600\t\t",
            "game.exe\t\t\t5",
            "game.exe\t9\t#ff0000\t",
            "game.exe\t\t\t",
        ] {
            assert!(decode(file).is_err(), "{file}");
        }
    }
}
