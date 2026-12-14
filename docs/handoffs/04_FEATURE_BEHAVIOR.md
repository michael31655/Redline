# 04_FEATURE_BEHAVIOR.md

Feature-by-feature behavior reference for the spec areas. File:line evidence as of baseline
commit `236204b` plus in-progress working tree. Behavior descriptions are the contract: a
change that alters any listed behavior without a recorded decision (06) is a regression.

## Cooling (`src/window/cooling.rs`, `cooling/sensors`, `sensors/drive`)

- Device selector: `COMBOBOX` `SELECT` = 510. Created ~307; visibility via `show_source()`
  ~288; `WM_COMMAND` handler 657; options populated 714–728; value read at 489/621/671/735.
- Multi-cooler rule: line 235 raises an error when more than one cooler is connected — the
  selector is the multi-controller pump-lighting switch. **DEC-001 open: do not remove.**
- Sensors are polled (see 03); drive controls write through the selected cooler's backend.

## Keyboard (`src/window/panels.rs`, `panels/macros.rs`, `led_pages/`)

- "Keyboard lighting" entry: `panels.rs:884–889` posts `KEYBOARD_LIGHTING` = 174; handler
  :795 (KB-002).
- Key color picker: `PICK_KEY_COLOR` = 412 button at :898 with hidden swatch `EDIT`
  `PAINT_VALUE` at :896. Known geometry defect (KB-001): button rect `[601,95,130,61]`
  overlaps neighbors `[719,104,144,35]` / `[873,104,123,35]`.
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