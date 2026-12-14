# 04_FEATURE_BEHAVIOR.md

Feature-by-feature behavior reference for the spec areas. File:line evidence as of baseline
commit `236204b` plus in-progress working tree. Behavior descriptions are the contract: a
change that alters any listed behavior without a recorded decision (06) is a regression.

## Cooling (`src/window/cooling.rs`, `cooling/sensors`, `sensors/drive`)

- Device selector: REMOVED per DEC-001 (COOL-001, 2026-12-14). The cooling source is
  auto-selected by `source_index()` (`cooling.rs:466`: remembered key, else first detected
  cooler) used by `start_monitor()`, `toggle_control()`, the SAVE apply path, and
  `show_source()`. Do not re-add the combobox without a new user decision.
- Multi-cooler rule: `detect_pump_lighting()` (`cooling.rs:234`) still raises an error when
  more than one cooler is connected — safety guard only; never triggers on this machine.
- Sensors are polled (see 03); drive controls write through the selected cooler's backend.

## Keyboard (`src/window/panels.rs`, `panels/macros.rs`, `led_pages/`)

- "Keyboard lighting" entry: REMOVED per user decision (KB-002, 2026-12-14) — button id 174
  and the `KEYBOARD_LIGHTING` page are gone; per-key editing stays on the keyboard page.
- Key color picker: `PICK_KEY_COLOR` = 412, canonical 140×46 at `[27,109,140,46]`
  (`panels.rs:951`); KB-001 geometry defect fixed (header stack shifted up 12px, key-grid
  card top unchanged at 166). Empty-state chip consistency per UI-STD-002 (spec: 01 §7).
- Macros: record/replay in `panels/macros.rs` (entry :835); repeat-flag validation :1150;
  backward compatibility pinned by test `repeat_flag_preserves_backward_compatibility`
  (MAC-001).

## Headset / audio (`src/window/headset.rs`, `headset/{audio,spatial,eq}`)

- Windows Sonic toggle: `WINDOWS_SONIC` = 594 (~787); state handling 1070–1074 (AUD-001).
- EQ and spatial sub-pages hang off `headset::AUDIO/LIGHTING/EQ` command IDs.

## Tray (`src/window/background.rs`)

- Context menu is exactly two items: "Open Redline" (:159) and "Exit Redline" (:163) —
  TRAY-002 satisfied. Window close hides to tray; only QUIT exits.

## Hardware backends (`hardware/`)

- `hardware/{aura,firefly,keyboard,ram}` + `hardware/backend.rs` (in-progress split). Loaded
  on demand by absolute path; missing DLL must degrade the page gracefully, never crash.