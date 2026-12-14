# 00_MASTER_HANDOFF.md

**All future AI agents and developers must read this file first.**

Reading order after this file:

1. `01_UI_DESIGN_SYSTEM.md` — visual system, tokens, shared component rules
2. `02_IMPLEMENTATION_PLAN.md` — requirement IDs, traceability matrix, statuses
3. `03_PERFORMANCE_AND_LIFECYCLE.md` — measurements, bottlenecks, lifecycle policy
4. `04_FEATURE_BEHAVIOR.md` — cooling, keyboard, macros, audio, tray behavior
5. `05_TEST_AND_VALIDATION.md` — regression checklist with actual recorded results
6. `06_DECISIONS_AND_CHANGELOG.md` — every user decision and code change
7. Root `PROJECT_HANDOFF.md` — pre-existing milestones and official test checklist

## Application summary

- Redline v0.1.4: native Windows RGB/peripheral utility in Rust. Replaces vendor controllers
  for lighting, keyboard profiles, mouse DPI/remaps, macros, cooling, headset settings.
- **UI framework: none.** Raw Win32 via `windows-sys` 0.61: `HWND` + `WM_COMMAND` + custom
  GDI painting. Page tabs are integer command IDs (e.g. `KEYBOARD = 103`, `LIGHTING = 106`,
  plus `COOLING` and `headset::AUDIO/LIGHTING/EQ` sub-pages).
  No stylesheets/templates exist; every visual is drawn in code, so the design system must
  be introduced as tokens + shared GDI drawing helpers, not a component library.
- Workspace layout: root crate (`src/`, UI in `src/window.rs` ~62 KB plus `src/window/*`
  modules: `panels`, `led_pages`, `cooling` (+`cooling/sensors` +`sensors/drive`),
  `headset` (+`audio`, `spatial`, `eq`), `color_picker`, `appearance`, `background`
  (tray via `Shell_NotifyIconW`), `game_profiles`, `profile_backup`, `dpi_toast`,
  `fields`) and hardware DLL backends in `hardware/{aura,firefly,keyboard,ram}` loaded
  on demand by absolute path.
- Persistence: profiles under `%USERPROFILE%\Documents\Redline`, shareable presets under
  `Presets`; storage logic in `src/settings.rs`. Keep profiles and machine details out of Git.
- Tray: `src/window/background.rs` — `Shell_NotifyIconW` with `TPM_RETURNCMD | TPM_NONOTIFY`
  context menu; items `OPEN "Open Redline"` and `QUIT "Exit Redline"` (already exactly two).
- **Build / test / visual-verify on this machine — the ONLY working recipe (memorize this):**
  the default MSVC toolchain has **no linker installed** on this machine (`cl.exe`/`link.exe`
  absent, nothing in `C:\msys64` either), so plain `cargo build`/`cargo check` fails with
  `linker 'link.exe' not found`. Always use the GNU toolchain:
  - Release EXE: from repo root run `build.cmd --windows-gnu`. It sets
    `PATH=C:\msys64\mingw64\bin;<rustup gnu toolchain>\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained`
    and `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=<...>\self-contained\x86_64-w64-mingw32-gcc.exe`
    (rustup ships a self-contained mingw gcc — no external compiler needed), builds into
    `target\build-cache`, publishes `target\release\Redline.exe` + `target\release\Hardware\*.dll`.
  - Tests / `cargo check` (build scripts also link!): set the same two env vars, then
    `cargo +stable-x86_64-pc-windows-gnu test -p redline --locked --target-dir target\build-cache`.
  - Visual UI review without asking the user for screenshots:
    `scripts\capture_window.ps1 -NavId <page-id> -Out <png>` (BM_CLICKs a nav button, then
    PrintWindow-captures the window). Nav ids: `KEYBOARD=103`, `LIGHTING=106`, `-NavId 0` = current page.
  - Tests named `read_connected_*` are opt-in read-only hardware probes (ignored by default).

## Environment & workspace notes (2026-12-14)

- Project lives at `E:\Local AI Projects\RGB Tool - qwen test` (moved out of OneDrive at user
  request; avoids sync locks and Mark-of-the-Web issues). The original repo in
  `Documents\ChatGPT\RGB Tool` is untouched.
- Execution policy was `Restricted` (LocalMachine + CurrentUser), which silently blocked VS
  Code's `shellIntegration.ps1` so AI agents could not observe command completion. Fixed with
  `Set-ExecutionPolicy -ExecutionPolicy RemoteSigned -Scope CurrentUser`. Do not set it back.
- A PSReadLine 2.4.5 install into the OneDrive Documents module path was removed; the built-in
  PSReadLine 2.0.0 is active again.
- Git: branch `qwen-test`, baseline commit `236204b` (= `origin/main`, `main`). Working tree
  carries uncommitted in-progress spec work (`hardware/` backend split, `docs/`). Baseline is
  green: `build.cmd --windows-gnu` exit 0; `cargo +stable-x86_64-pc-windows-gnu test
  --workspace --locked` → redline 59 pass/0 fail/5 ignored, redline-aura 2/0/1,
  redline-keyboard 1/0/0, redline-ram 1/0/0.

## Code audit evidence (spec-named controls)

- **COOL-001 — DONE (2026-12-14):** the cooling device `COMBOBOX` `SELECT` = 510
  (`src/window/cooling.rs`) was **removed** per DEC-001 (single-cooler system). Cooling
  sources are now auto-selected via `source_index()`. The multi-cooler guard in
  `detect_pump_lighting()` (~line 234) remains as a safety error.
- **KB-001** — `src/window/panels.rs:898`: "Choose color" button `PICK_KEY_COLOR` = 412, rect
  `[601,95,130,61]`, overlaps neighbors `[719,104,144,35]` and `[873,104,123,35]`; hidden
  swatch `EDIT` `PAINT_VALUE` at :896.
- **KB-002** — `panels.rs:884–889` posts to `KEYBOARD_LIGHTING` = 174; handler at :795.
- **MAC-001** — `src/window/panels/macros.rs:835`; validation :1150; test
  `repeat_flag_preserves_backward_compatibility`.
- **AUD-001** — `src/window/headset.rs` ~787 `WINDOWS_SONIC` = 594; states 1070–1074.
- **TRAY-002** — already satisfied: `src/window/background.rs:159,163` menu is exactly
  Open/Exit.

## Open decisions

- **DEC-001 — RESOLVED (2026-12-14):** user confirmed this is personal software for a
  single-cooler system; the cooling device selector is removed (COOL-001 done). The
  multi-cooler guard at `cooling.rs` `detect_pump_lighting()` (line ~234) stays as a
  safety error; it never triggers on this machine.
- **Phase 4 design tokens — RESOLVED (2026-12-14, derived from code evidence):** cut-corner
  source of truth is `appearance::bevel_points` (role-based cut scale 4–12); token values
  derived from the Macros Save/Apply reference and existing state colors (full table in
  `01_UI_DESIGN_SYSTEM.md`); palette scope is **dark-only** (DWM dark forced, no light
  paths exist). DS-001 token consolidation implemented in `appearance.rs` — values
  identical, zero visual change, build + tests green (see 05).

## Do-not-change list

- Command-ID values (tab/handler wiring, e.g. `PICK_KEY_COLOR` 412,
  `KEYBOARD_LIGHTING` 174, `WINDOWS_SONIC` 594) must not change without updating every
  reference.
- The cooling `SELECT` combobox (510) was removed per DEC-001 (single-cooler system);
  do not re-add it without a new user decision.
- Profiles and machine details stay out of Git (`%USERPROFILE%\Documents\Redline`).
- Do not touch the original repo; all work happens on branch `qwen-test`.
- Do not move the project back into OneDrive.

## Entry points & next safe action

- Entry points: `src/main.rs` → `src/window.rs`; pages in `src/window/panels.rs`,
  `src/window/led_pages/`, `cooling.rs`, `headset.rs`; hardware DLL backends in `hardware/`.
- Next safe action: apply the KB-001 geometry fix in
  `panels.rs:896–898`, then re-run `build.cmd --windows-gnu` and the workspace tests after
  each change (see 05). After that, Phase D page migration per `01_UI_DESIGN_SYSTEM.md` §10
  (representative page = Macros, the Save/Apply reference — user review after each page).