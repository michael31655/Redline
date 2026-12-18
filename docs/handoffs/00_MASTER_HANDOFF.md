# 00_MASTER_HANDOFF.md

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

**All future AI agents and developers must read this file first.**

**Workspace ownership:** Codex is the only agent allowed to touch the ChatGPT/OneDrive
tree (`c:\Users\micha\OneDrive\Documents\ChatGPT\RGB Tool`). qwen4/qwen-model LLM
sessions work only in `E:\Local AI Projects\RGB Tool - qwen modular` (branch
`qwen-modular`); if the IDE shell starts in the ChatGPT folder, that is Codex's tree —
never write there, keep scratch in `%TEMP%`.

Reading order after this file:

1. `01_UI_DESIGN_SYSTEM.md` — visual system, tokens, shared component rules
2. `02_IMPLEMENTATION_PLAN.md` — requirement IDs, traceability matrix, statuses
3. `03_PERFORMANCE_AND_LIFECYCLE.md` — measurements, bottlenecks, lifecycle policy
4. `04_FEATURE_BEHAVIOR.md` — cooling, keyboard, macros, audio, tray behavior
5. `05_TEST_AND_VALIDATION.md` — regression checklist with actual recorded results
6. `06_DECISIONS_AND_CHANGELOG.md` — every user decision and code change
7. Root `PROJECT_HANDOFF.md` — product milestones, official hardware checklist, agent session log
8. `07_MODULE_SPLIT_STRATEGY.md` — hardware module ABI contract, dependency rules, and per-device
   split plan for drop-in replaceable modules (Codex task brief). Superseded in §3 by
   `docs/modular/CONTRACT.md` (modular workstream, branch `qwen-modular`).
   For modular (`qwen-modular`) work, start at `docs/modular/START.md` instead.

## Active workstream (2026-12-17)

The active checkout is on `qwen-modular`. The earlier Git link was repaired.
The **RAM Lighting page port (D16) is in progress, uncommitted**: `RedlineRam.dll`
now owns the page UI (4 DIMM × 6 LEDs, marquee drag), the SMBIOS scan (op 3) and
the SMBus write (op 1); host bridge `src/window/ram_bridge.rs` keeps the picker,
apply worker, `ram-leds.txt` (format unchanged) and the SAVE_APPLY remap;
`led_pages.rs` is pump-only. No native fallback. Gate was green at port time
(workspace 133 passed / 0 failed / 6 ignored). Live DIMM validation is in
progress: selection/picker/frame/scan are log-proven; SMBus writes need an
elevated session, and the newest fourth DIMM fails with `os error 433` (per-address
bus diagnostics staged in `protocol.rs`). Audit + status: `RAM_MODULE_REPORT.md`.
The latest verified code and portable build are from `8a843d3`. The settings
initializer fills missing presets on launch and keeps the existing files.
The isolated test created all 17 presets, then rebuilt one missing preset
with the others unchanged. Keep future verification out of the user's
Documents folder. [Preset research](../audits/12-preset-creation.md)

Motherboard lighting stays dark while powered off. Rainbow returned on
restart and power-on with the automatic dark-boot build. The temporary
Off handoff without a controller-memory commit is prepared. Physical testing
is deferred until the user resumes and has visible Windows test colors saved.
Leave Armoury Crate uninstalled. [Motherboard checklist](../../PROJECT_HANDOFF.md#motherboard-boot-and-shutdown-lighting)

Local Qwen reviewed the preset code and drafted the research note. Its helper
worked through the documented PowerShell invocation with access to localhost
on port 8080. Direct invocation hit the script-signing rule. Verify Qwen's
technical claims against the source before saving its output.

## Historical qwen-test baseline (2026-12-14 to 2026-12-15)

- On `qwen-test`: last code commit `91da7be` (custom tray menu window + geometry fix), then
  qwen-test has since moved on: HEAD `8c20ec2`, in sync with `origin/qwen-test`, tree clean.
- The phase-D fixes once listed as uncommitted were swept into later commits (e.g. `01e8697`
  Phase D capture sweep); full chain since `91da7be`: `git log 91da7be..8c20ec2` (19 commits).
- Phase D started: all top-level pages capture-verified inside the 1044×688 viewport
  (Mobo/Pump/RAM/Cooling, Keyboard, Mouse sub-tabs, Headset, Macros); any future page work
  per `01_UI_DESIGN_SYSTEM.md` §10.
- PERF-001 baseline + TRAY-003 reopen/exit + MEM-001 lifecycle measured and recorded
  (05; 03 table — tray WS 1.9 MB flat over 5 cycles, no leak).
- Capture harness rewritten: use `%TEMP%\cap.ps1` (EnumWindows + CopyFromScreen), NOT the
  old `FindWindowW("R","R")` recipe (see 05).
- Build green (`build.cmd --windows-gnu`, zero exit code and release publish); workspace
  tests re-run post-fix: redline 60/0/5, aura 2/0/1, keyboard 1/0/0, ram 1/0/0 (host is 66/0/5 at `8c20ec2` — PROGRESS.md baseline).
- Display scaling is **125%**. The app is per-monitor DPI-unaware: `GetCursorPos` /
  `SetWindowPos` work in virtualized logical pixels and DWM scales the finished window
  (tray menu 129×52 logical). Never "fix" geometry by scaling constants;
  verify with the capture harness (05).
- Pending user review: tray menu on the real desktop at 125% DPI (capture-verified only);
  COOL-001/COOL-002 manual hardware tests; UI-001/UI-002 visual review.
- Pending user input: MAC-001 feature list; DEC-002 question restatement (06 register).
- The active modular branch uses [modular START](../modular/START.md) for current status, [PROGRESS](../modular/PROGRESS.md) for evidence, and [CONTRACT](../modular/CONTRACT.md) for the DLL ABI. The entries above describe the frozen qwen-test baseline.

## Application summary

- Redline v0.1.4: native Windows RGB/peripheral utility in Rust. Replaces vendor controllers
  for lighting, keyboard profiles, mouse DPI/remaps, macros, cooling, headset settings.
- **UI framework: none.** Raw Win32 via `windows-sys` 0.61: `HWND` + `WM_COMMAND` + custom
  GDI painting. Page tabs are integer command IDs (e.g. `KEYBOARD = 103`, `LIGHTING = 106`,
  plus `COOLING` and `headset::AUDIO/LIGHTING/EQ` sub-pages).
  No stylesheets/templates exist; every visual is drawn in code, so the design system must
  be introduced as tokens + shared GDI drawing helpers, not a component library.
- Workspace layout: root crate (`src/`, UI in `src/window.rs` ~62 KB plus `src/window/*`
  modules: `panels`, `led_pages`, `cooling` (and `cooling/sensors` and `cooling/startup`),
  `headset` (+`audio`, `spatial`, `eq`), `color_picker`, `appearance`, `background`
  (tray via `Shell_NotifyIconW`), `game_profiles`, `profile_backup`, `dpi_toast`,
  `fields`, module bridges `ram_bridge` + `commander_bridge`) and hardware DLLs in
  `hardware/{aio,aura,commander,firefly,keyboard,ram}` loaded on demand by absolute path.
- Persistence: profiles under `%USERPROFILE%\Documents\Redline`, shareable presets under
  `Presets`; storage logic in `src/settings.rs`. Keep profiles and machine details out of Git.
- Tray: `src/window/background.rs` — `Shell_NotifyIconW` icon (left/double-click shows the
  window). Right-click opens a **custom owner-drawn popup menu window** (class `RedlineTrayMenu`,
  `WS_POPUP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`), NOT the system context menu: 129×52 logical
  px (pad 6, two 32px items `OPEN "Open Redline"` / `QUIT "Exit Redline"` — exactly two,
  TRAY-001/002), embedded Space Grotesk font, hover band, ESC/kill-focus dismiss, work-area
  edge flipping. Geometry contract: 04; capture recipe: 05.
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
  - Check the build exit code and the published EXE and DLLs. A successful compilation can still be followed by a failed publish.
  - If the startup executable is running, stage the new EXE and matching DLLs
    under `target/`. Use the normal tray exit when it is time to replace the running
    build so control can return to firmware.
  - `git` is NOT on PATH in agent shells here — invoke `C:\Program Files\Git\cmd\git.exe`
    by full path (and pass `--no-pager`/`| Out-String` so the log pager cannot hang).
  - Visual UI review without asking the user for screenshots:
    `scripts\capture_window.ps1 -NavId <page-id> -Out <png>` (BM_CLICKs a nav button, then
    PrintWindow-captures the window). Nav ids: `KEYBOARD=103`, `MOUSE=104`, `MACROS=105`,
    `LIGHTING=106`, headset `DEVICE=107`, `-NavId 0` = current page.
    Page panels are created lazily: for the Mouse page always run `-NavId 104` first so the
    page exists before capturing sub-tabs. Sub-tab buttons come in two sets (a hidden
    duplicate) — enumerate child controls filtering on `IsWindowVisible`; mouse tab ids
    420=DPI, 421=Hot Keys. `scripts\tab_cap.ps1` / `scripts\tab_diag.ps1` automate
    sub-tab clicks and visible-child enumeration (see 05).
    `-Out` must be an absolute path (save under `$env:TEMP`; repo-relative paths fail GDI+ Save);
    nav/tab controls live in a child container — `GetDlgItem` returns null for tabs, walk
    `GW_CHILD`/`GW_HWNDNEXT` recursively.
  - Tests named `read_connected_*` are opt-in read-only hardware probes (ignored by default).
  - `appearance::rect` / `appearance::draw_text` take `[x, y, width, height]` — never LTRB.
    The 2026-12-14 tray-menu clipping bug was an LTRB array passed to `draw_text` (`91da7be`).
  - Tray-menu captures: the menu is its own top-level window (class `RedlineTrayMenu`); open
    it by posting `TRAY_CALLBACK` (`0x8008`) with `WM_RBUTTONUP` in `lParam` to
    `RgbToolSettings`, then PrintWindow-capture by class name. Recipe + harness: 05.

## Environment & workspace notes (2026-12-14)

- Project lives at `E:\Local AI Projects\RGB Tool - qwen test` (moved out of OneDrive at user
  request; avoids sync locks and Mark-of-the-Web issues). The original repo in
  `Documents\ChatGPT\RGB Tool` is untouched.
- Execution policy was `Restricted` (LocalMachine + CurrentUser), which silently blocked VS
  Code's `shellIntegration.ps1` so AI agents could not observe command completion. Fixed with
  `Set-ExecutionPolicy -ExecutionPolicy RemoteSigned -Scope CurrentUser`. Do not set it back.
- A PSReadLine 2.4.5 install into the OneDrive Documents module path was removed; the built-in
  PSReadLine 2.0.0 is active again.
- Git: branch `qwen-test`, baseline commit `236204b` (= `origin/main`, `main`). Pushed to
  GitHub (`origin` = `github.com/michael31655/Redline`) as the new remote branch `qwen-test`
  at `9d9d2e7` with upstream tracking; `origin/main` untouched, so merging later is a
  fast-forward. Working tree clean and in sync at `8c20ec2` (2026-12-15); the chain below is
  historical (ends at `91da7be`). On top of the headset-device
  simplification `00ab558` (minutes-of-inactivity field removed) and the tray-menu fix `91da7be`;
  code before that at `4be77e4` (App profile combo removed from
  the Mouse page, APP-001). Commits on top of baseline: `e3f44be` (design tokens, defect
  fixes, UI-STD-001), `34c5558` (KB-001 gutter), `b8b853b` (UI-STD-002), `5dac0b2` (docs
  audit), `18e1aad` (UI-STD-003), `1904a17` (UI-STD-004), `5989a46`+`18184d5` (docs),
  `7ea6f34` (UI-STD-004 follow-up), `c20c8b2` (mouse photo top), `4be77e4` (App profile
  combo removal), `fc7244e` (docs), `b7d9f9c` (docs sweep), `b9a9baa` (capture helpers),
  `9d9d2e7` (git-state pin), `aa4a686` (push record), `00ab558` (headset device
  simplification), `91da7be` (tray menu window + geometry fix); after it: 19 commits through `8c20ec2` (DS/tray sweeps, PERF-002/003, `59f43d8` split merge, `36b3268` startup hardening, README/docs — `git log 91da7be..8c20ec2`).
  Green: `build.cmd --windows-gnu`
  ("Finished `release` profile"); `cargo +stable-x86_64-pc-windows-gnu test` → redline 60
  pass/0 fail/5 ignored, redline-aura 2/0/1, redline-keyboard 1/0/0, redline-ram 1/0/0.

## Code audit evidence (spec-named controls)

- **COOL-001 — DONE (2026-12-14):** the cooling device `COMBOBOX` `SELECT` = 510
  (`src/window/cooling.rs`) was **removed** per DEC-001 (single-cooler system). Cooling
  sources are now auto-selected via `source_index()`. The multi-cooler guard in
  `detect_pump_lighting()` (~line 234) remains as a safety error.
- **KB-001 — FIXED (commits `e3f44be`, `34c5558`, `b8b853b`):** `PICK_KEY_COLOR` = 412 is the
  canonical 140×46 button at `[27,117,140,46]` (`panels.rs`, action row at `TAB_ROW_Y`);
  the header stack sits 12px higher so the button clears the key-grid card
  (`KEY_GRID.top` 187 since UI-STD-004). Every Choose
  color button in the app is owner-drawn by `appearance::color_button` — spec in
  `01_UI_DESIGN_SYSTEM.md` §7.
- **KB-002 — RESOLVED (2026-12-14):** the keyboard "Lighting" button (id 174) and the
  `KEYBOARD_LIGHTING` page are removed; per-key editing stays on the keyboard page.
  No id 174 reference remains in the tree.
- **MAC-001** — `src/window/panels/macros.rs:835`; validation :1150; test
  `repeat_flag_preserves_backward_compatibility`.
- **AUD-001** — `src/window/headset.rs` ~787 `WINDOWS_SONIC` = 594; states 1070–1074.
- **TRAY-002** — satisfied: `MENU_ITEMS` in `src/window/background.rs` is exactly Open/Exit.
- **TRAY-004 — FIXED (2026-12-14, `91da7be`):** menu paint passed LTRB rects to
  `appearance::draw_text` (xywh convention) → item 2's text center landed at logical y≈73 in
  the 76px window, clipped at 125% DPI. Paint loop now builds `[x, y, w, h]` arrays;
  capture-verified at 3× zoom; user desktop review pending.

## Open decisions

- **DEC-001 — RESOLVED (2026-12-14):** user confirmed this is personal software for a
  single-cooler system; the cooling device selector is removed (COOL-001 done). The
  multi-cooler guard at `cooling.rs` `detect_pump_lighting()` (line ~234) stays as a
  safety error; it never triggers on this machine.
- **APP-001 — RESOLVED (2026-12-14):** user: the App profile combo on the Mouse page is
  "causing more of a headache than its worth" → removed entirely (commit `4be77e4`);
  binding-profile switching remains available via game profiles. Do not re-add a manual
  selector (see do-not-change list).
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
- The Mouse-page App profile combobox (id 461) was removed per APP-001; do not re-add it.
  The content viewport is 710 px wide (`panels::CONTENT_WIDTHS`, panels.rs:291) — controls
  past x≈707 clip; that constraint plus the tab-row collision killed two placement attempts
  before the removal decision.
- Profiles and machine details stay out of Git (`%USERPROFILE%\Documents\Redline`).
- Do not touch the original repo's `main`/`origin` or the `qwen-test` branch; modular work
  happens on branch `qwen-modular` in the `RGB Tool - qwen modular` worktree.
- Do not move the project back into OneDrive.

## Entry points & next safe action

- Entry points: `src/main.rs` → `src/window.rs`; pages in `src/window/panels.rs`,
  `src/window/led_pages/`, `cooling.rs`, `headset.rs`; hardware DLL backends in `hardware/`.
- Next safe actions (priority order): 0) finish live DIMM validation of the RAM port (D16):
  run Redline elevated, Save and apply on the RAM Lighting page, read `redline.log` (the
  staged per-address SMBus diagnostics name the failing bus step), then strip all TEMP
  DIAGNOSTIC blocks (`ram_bridge.rs`, `ram_hardware.rs`, `protocol.rs`), re-run the gate and
  commit; 1) MAC-001 — get the Redline-feature port list from the user; 2) DEC-002 — the
  pending question must be restated (06 register); 3) confirm the tray menu with the user on
  the real desktop at 125% DPI; 4) PERF-001 + MEM-001 per `03_PERFORMANCE_AND_LIFECYCLE.md`.
  Re-run `build.cmd --windows-gnu` + workspace tests after every change (see 05).
