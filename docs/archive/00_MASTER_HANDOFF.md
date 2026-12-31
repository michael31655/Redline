> Historical snapshot of `docs/handoffs/00_MASTER_HANDOFF.md` at `f325adf`. Commands, priorities and approvals are historical. [Current routing](../../AGENTS.md).

# 00_MASTER_HANDOFF.md

**Status and priorities.** Use [PROJECT_STATUS.md](../../PROJECT_STATUS.md) for the current checklist. Update it in the same milestone as these handoffs. When asked for project status, present the list directly in chat and distinguish offline checks from owner-tested builds.

**Development headset changes.** The shared static logo preview and optional
logo control are newer than the held beta. Verify both lighting choices,
the physical button and connection handoff separately before promotion.

**Interrupted saves.** If startup reports `.redline-pending`, close other instances, back up the whole profile directory including Presets and retry. Never discard an unresolved record or transfer a mixed snapshot. See decision 24. Only the development source has this recovery path.

**Tray and reconnect.** Static battery readings skip bitmap creation and shell updates. Repeated device notifications during a headset operation schedule a single follow-up. Test Explorer restart, disconnect during save and USB to radio in the next approved hardware session.

**Headset layout.** The hidden four-tab resize regression passed with strict lint. Retain 860 by 540 in manual review as well as minimum, wide and tall sizes. See UI design system.

**Settings integrity.** Check `headset-preferences.txt` on a failed headset save. Back up the folder before restoring a known good profile. Missing or bad module DLLs require a matching package. Do not substitute libraries or change driver permissions.

**Module packaging.** Stage `hardware/read-catalog.ps1` with `hardware/catalog.txt`. The eight-module workspace passed 394 normal tests, strict lint, 297 isolated module cases and the separate editor lifetime check. See the module guide before adding a ninth choice.

**Lighting replay.** The dispatch loop passed late-device simulation. Test the actual Windows arrival event separately with saved and game-specific colors. The offline test explicitly invokes the second pass.

**Installer evidence.** The regular installer and ZIP for `4b08c62` passed file checks. No Setup, device tests or deployment ran. Development verification is separate from the held seven-DLL EQ package. Continue with owner-approved wireless playback and mute testing first.

**Offline milestones.** See decisions 31 onward and the current checklist under Offline readiness. Keep owner builds and hardware isolated. Only verified source belongs on astra.

**Boot colors.** All ten offline steps are recorded in PROJECT_STATUS.md. Development retires automatic Off writes. See the static motherboard boot trial in 05_TEST_AND_VALIDATION.md. No preview, memory commit or power test has run. Keep wireless EQ first for live work.

**Current RAM decision.** Read the [administrator RAM handoff](../audits/19-admin-ram-startup.md) first.
Only the installed task may enable the shared-bus transport. No live test,
registration, installation or promotion has occurred. Keep the [dedicated
core](../audits/16-offline-hardening.md#7-ram-driver-isolation) separate.

**Offline development checks.** [Latest release evidence](../audits/16-offline-hardening.md#10-offline-readiness-and-boot-trial)
covers cooling confirmation, RAM failures, EQ restore, macro cancellation
and embedded audio verification. Eight hardware DLLs passed 297 isolated
configurations. Check [the latest totals](../../PROJECT_STATUS.md#5-automated-testing)
before reporting results. The staged EQ package still has seven DLLs. Use the explicit
[hash check](../handoffs/05_TEST_AND_VALIDATION.md#offline-installer-verification) for that artifact.
Read the [offline hardening log](../audits/16-offline-hardening.md) before resuming. No live acceptance or promotion is implied.

## Current scope on astra

The owner uses Astra daily. Only update the launch directory after Redline
exits. Keep astra as the working branch and merge into main only at an agreed
major milestone. See [daily build notes](../audits/15-astra.md#daily-astra-update).

**Release hold.** The owner reports the wired mic beta works. Keep it in
beta until joint testing is complete and the owner approves promotion.
Leave the daily release unchanged.

**Wired microphone light.** `target/astra/beta` now contains the eight-DLL
build from `ca5085a`. It follows the saved Hide active
mic LED choice on USB as well as wireless. [USB button and LED behavior](../handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led)
passed on an isolated test of `93165cd`. Verify automatic reconnect and
speech or silence separately. Neither the daily build nor the staged EQ
package includes the USB change.

**Owner acceptance.** The owner approved the saved wireless LED setting
in `7c11489`. This is now the daily release. Keep future changes in beta
until separately approved. [Wireless EQ](../audits/15-astra.md#wireless-eq-restore-beta)
is first. The wireless output was detected with no installed playback engine.
The owner deferred installation and live testing to the next session while
on a call. Resume only when the owner is ready. Start with the
[headset-only installation and physical mute check](../handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first).
Do not replace the daily release or change startup. Follow the
[work order](../../PROJECT_HANDOFF.md#current-work-order). DPI typing and
[save timing](../audits/15-astra.md#background-dpi-save) come next.
Recheck desktop alignment while shrinking the window. The [release record](../audits/15-astra.md#daily-astra-update)
supersedes previous successful checks. Earcup logo work waits for the full
module split and higher-priority acceptance work.

**Isolation follow-up.** The current [offline checks](../handoffs/05_TEST_AND_VALIDATION.md#modular-cleanup-checks)
cover every selection mask and individual corrupted files. Use the
[standalone example](../modular/MODULE_GUIDE.md#offline-module-template)
for a new backend. Keep it out of the shipping payload.

**Module cleanup.** The eight-module source passed [offline validation](../handoffs/05_TEST_AND_VALIDATION.md#modular-cleanup-checks).
Cooling uses only Commander for its editor and selected modules provide
USB model information. The older fallback and marker tests are retired.
See [per-device limits](../modular/PROGRESS.md#replacement-status).
The eight-module beta is staged for the owner. No daily promotion or install.

**RAM source checkpoint.** The [eighth hardware DLL](../modular/PROGRESS.md#ram-editor-dll)
separates the preset editor and read-only inventory. The [offline checks](../handoffs/05_TEST_AND_VALIDATION.md#ram-editor-selection)
use a hidden window and synthetic slots. The [package audit](../audits/15-astra.md#ram-dll-source-verification)
passed for the regular installer and ZIP. Keep the older daily and EQ beta
with their own seven DLLs. No live RAM writes, driver install or service.

**Headset source checkpoint.** The [module](../modular/PROGRESS.md#headset-module)
owns model data, USB identities, audio matching and bundled AutoEq presets.
The [offline suite](../handoffs/05_TEST_AND_VALIDATION.md#headset-module-offline-checks)
passed. This build is separate from both the staged wireless EQ test and
the daily release. Keep each EXE with its own DLLs. Acceptance on the
earlier beta does not establish acceptance for this source revision.

**Mousepad source checkpoint.** Firefly owns the Windows mousepad model,
preview and device commands. The [offline checks](../handoffs/05_TEST_AND_VALIDATION.md#mousepad-offline-checks)
passed without publishing a new package. Follow the [replacement guide](../modular/MODULE_GUIDE.md#mousepad-module).
Wireless EQ and physical mute remain first next session.

## Maintenance notes

Keep explanatory text in these handoffs. When behavior changes, update the
relevant entry and its regression test in the same milestone. Use symbols
for lookup. Line numbers in historical reports predate source cleanup.

| Working on | Read before editing |
|---|---|
| Page geometry, native fields, icon sizes or mouse art | [Drawing and input](../handoffs/01_UI_DESIGN_SYSTEM.md#drawing-and-input) |
| RAM selection and Ctrl-drag | [Verified fix](../handoffs/02_IMPLEMENTATION_PLAN.md#ram-selection-follow-up) and [regression test](../handoffs/05_TEST_AND_VALIDATION.md#ram-editor-selection) |
| Tray, workers, refresh or audio settings | [Lifecycle rules](../handoffs/03_PERFORMANCE_AND_LIFECYCLE.md#lifecycle-rules) |
| Profile safety, hotkeys, physical mute or wireless EQ | [State and recovery](../handoffs/04_FEATURE_BEHAVIOR.md#state-and-recovery) |
| Validation and installer packaging | [Release safeguards](../handoffs/05_TEST_AND_VALIDATION.md#release-safeguards) |
| Decision history and verification | [Changelog](../handoffs/06_DECISIONS_AND_CHANGELOG.md) |
| Module ownership and hardware boundaries | [Replacement rules](../handoffs/07_MODULE_SPLIT_STRATEGY.md#replacement-rules), [ABI safety](../handoffs/08_MODULE_SAFETY.md), [operation tables](../modular/CONTRACT.md) |

## Source ahead of the daily build

The [motherboard editor](../modular/PROGRESS.md#motherboard-editor) now
gets zone definitions and per-zone detection from Aura. This is source-only work
after the staged beta. Use a matching EXE and DLL. No changes to boot behavior.

The [mouse module checkpoint](../modular/PROGRESS.md#astra-mouse-checkpoint) passed
[offline validation](../handoffs/05_TEST_AND_VALIDATION.md#mouse-module-offline-checks) after
the mousepad split. Model rules, assignment packets and recovery checks now
ship with the mouse DLL. The matching source build
is newer than the staged EQ candidate. Never mix its EXE or DLLs into the
owner-approved build. No live commands or installation were part of this check.

The latest [editor pass](../audits/15-astra.md#editor-pass) is ready for owner review.
Keep desktop appearance, real input latency, tray memory and hardware acceptance open.
Use [the UI guide](../handoffs/01_UI_DESIGN_SYSTEM.md) for the current colors, dimensions and interaction rules.

Use the [Astra audit](../audits/15-astra.md) for the latest results, open
checks and package evidence. Use [offline validation](../handoffs/05_TEST_AND_VALIDATION.md#offline-validation)
for the reproducible test recipe. Record the exact revision tested.

- Run `build-astra.ps1` for `target/astra/beta/Redline.exe`. Daily remains at
  `target/astra/release/Redline.exe`. Only promote a reviewed beta with
  owner approval and after full Exit. See [validation](../handoffs/05_TEST_AND_VALIDATION.md).
  Keep all eight matching DLLs for new builds under Hardware and the .no-startup-sync marker beside the EXE.
- Keep target/release, the running program, Flydigi, other vendor software,
  drivers, user settings and startup entries untouched. The marker only
  suppresses automatic startup repair. A normal launch can still apply real
  settings. Wait for the owner's go-ahead before opening any UI, probing a
  device, deploying software or trying a hardware change.
- The [RGB core](../../drivers/redline-rgb/README.md) is an offline Rust
  library. It has no Windows adapter. A candidate adapter must prove exclusive
  access to the selected RAM RGB resources before any transaction. Unknown
  ownership, unsupported hardware or ambiguous mapping must leave LEDs alone.

[Astra cooling changes](../audits/15-astra.md#cooling-transitions) need a
matching Commander DLL. Deferred starts require verified sensor cleanup.
Keep the DLL loaded through stop confirmation. Hardware testing is pending.

See [Astra performance changes](../audits/15-astra.md#performance) for device scan reuse, background profile work and pending desktop tests.
Keep the active release intact.

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

**All future AI agents and developers must read this file first.**

**Workspace.** Use the `astra` checkout of `michael31655/Redline` under
`E:\Local AI Projects`. [Check the root, remote and branch](../../PROJECT_HANDOFF.md#starting-a-session)
before editing. Leave the older OneDrive copy untouched and keep scratch files in `%TEMP%`.

Reading order after this file:

1. `01_UI_DESIGN_SYSTEM.md` — visual system, tokens, shared component rules
2. `02_IMPLEMENTATION_PLAN.md` — requirement IDs, traceability matrix, statuses
3. `03_PERFORMANCE_AND_LIFECYCLE.md` — measurements, bottlenecks, lifecycle policy
4. `04_FEATURE_BEHAVIOR.md` — cooling, keyboard, macros, audio, tray behavior
5. `05_TEST_AND_VALIDATION.md` — regression checklist with actual recorded results
6. `06_DECISIONS_AND_CHANGELOG.md` — decision records and milestone history
7. Root `PROJECT_HANDOFF.md` — product milestones, official hardware checklist, agent session log
8. `07_MODULE_SPLIT_STRATEGY.md` — hardware module ABI contract, dependency rules, and per-device
   split plan for drop-in replaceable modules (Codex task brief). Superseded in §3 by
   `docs/modular/CONTRACT.md` (modular workstream, branch `astra`).
   For modular (`astra`) work, start at `docs/modular/START.md` instead.

## Active workstream

Main includes the retired modular branch at 28476f4. Use astra for the
[current fixes and acceptance tests](../audits/15-astra.md).
Avoid build.cmd, deployment and hardware probes during the isolated audit.

The RAM editor runs from `RedlineRam.dll` in the same process. Four editable DIMMs, read-only
inventory and local presets remain. The new v3 DLL adds op 31 for the installed
administrator session. It uses a protected profile and a pinned component.
Full Setup includes the signed module, matching source, notice and setup
script only for RAM. The bundle can install signed PawnIO 2.2.0 if RAM
startup is selected on AMD and no driver registration exists. Preserve
existing drivers on upgrade and uninstall. The ZIP contains no driver.
Full Setup offers an unchecked **Enable RAM startup** option that reuses
installation approval and transfers trusted settings and presets once.
Settings remains available for later enrollment. No copying by hand. See the administrator RAM
handoff for acceptance steps. Do not change shared driver settings.
[RAM evidence](../modular/RAM_MODULE_REPORT.md)

Startup creates missing presets and preserves existing preset files.
Tests covered an empty folder, all 17 individual repairs, unrelated
oversized settings and legacy backup seeding. [Preset research](../audits/12-preset-creation.md)

The automatic motherboard build stayed dark while powered off. Rainbow
returned on power-on and Restart before Windows. See the
[motherboard verification history](../modular/MODULE_GUIDE.md#motherboard-module).

## Historical baseline (2026-12-14 to 2026-12-15)

- The custom tray menu and geometry fix landed in `91da7be`. The test branch
  later reached `8c20ec2` with a clean working tree and matching upstream.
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
- The active modular branch uses [modular START](../modular/START.md) for current status, [PROGRESS](../modular/PROGRESS.md) for evidence, and [CONTRACT](../modular/CONTRACT.md) for the DLL ABI. The entries above describe the frozen `8c20ec2` baseline.

## Application overview

- Redline v0.1.4: native Windows RGB/peripheral utility in Rust. Replaces vendor controllers
  for lighting, keyboard profiles, mouse DPI/remaps, macros, cooling, headset settings.
- **UI framework: none.** Raw Win32 via `windows-sys` 0.61: `HWND` + `WM_COMMAND` + custom
  GDI painting. Page tabs are integer command IDs (e.g. `KEYBOARD = 103`, `LIGHTING = 106`,
  plus `COOLING` and `headset::AUDIO/LIGHTING/EQ` sub-pages).
  No stylesheets/templates exist; every visual is drawn in code, so the design system must
  be introduced as tokens + shared GDI drawing helpers, not a component library.
- Workspace layout: root crate (`src/`, UI in `src/window.rs` plus `src/window/*`
  modules: `panels`, `led_pages`, `cooling` (and `cooling/sensors` and `cooling/startup`),
  `headset` (+`audio`, `spatial`, `eq`), `color_picker`, `appearance`, `background`
  (tray via `Shell_NotifyIconW`), `game_profiles`, `profile_backup`, `dpi_toast`,
  `fields`, module bridges `ram_bridge` + `commander_bridge`) and hardware DLLs in
  `hardware/{aio,aura,commander,firefly,keyboard,naga,headset,ram}` loaded on demand by absolute path.
  The RAM DLL owns its editor. Naga owns mouse HID, device rules and packet validation. The headset DLL owns HID, model rules, audio device recognition and bundled presets.
  The host owns backups, Windows input, audio endpoints and user consent.
  Check [the ABI](../modular/CONTRACT.md#13-headset) before replacing a DLL.
- Storage uses the Windows Documents known folder or a marked Local AppData
  fallback. Both keep shareable files in Redline/Presets. Never commit personal
  settings or machine details. See src/settings.rs and src/window/profile_backup.rs.
- Tray: `src/window/background.rs` — `Shell_NotifyIconW` icon (left/double-click shows the
  window). Right-click opens a **custom owner-drawn popup menu window** (class `RedlineTrayMenu`,
  `WS_POPUP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`), NOT the system context menu: 129×52 logical
  px (pad 4, two 22px items `OPEN "Open Redline"` / `QUIT "Exit Redline"`,
  TRAY-001/002), embedded Oxanium with a Bahnschrift fallback, hover band, ESC/kill-focus dismiss, work-area
  edge flipping. Geometry contract: 04; capture recipe: 05.
## Archived development environment

The following build, capture and user-session instructions document older
checkpoints. They can overwrite the daily release or interact with real
hardware. Do not run them for Astra. Use the current offline recipe above.

- **Previous build and capture recipe**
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

- The project moved out of OneDrive at the user's request to avoid sync locks
  and Mark-of-the-Web issues. The original `Documents\ChatGPT\RGB Tool` copy was untouched.
- Execution policy was `Restricted` (LocalMachine + CurrentUser), which silently blocked VS
  Code's `shellIntegration.ps1` so AI agents could not observe command completion. Fixed with
  `Set-ExecutionPolicy -ExecutionPolicy RemoteSigned -Scope CurrentUser`. Do not set it back.
- A PSReadLine 2.4.5 install into the OneDrive Documents module path was removed; the built-in
  PSReadLine 2.0.0 is active again.
- The test branch started at `236204b`, then the tip of `main`. Its first push
  to `github.com/michael31655/Redline` at `9d9d2e7` left `origin/main` untouched.
  The working tree was clean and in sync at `8c20ec2` (2026-12-15). The chain below is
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
  sources are now auto-selected via `select_source()`. The multi-cooler guard in
  `detect_pump_lighting()` remains as a safety error.
- **KB-001 — FIXED (commits `e3f44be`, `34c5558`, `b8b853b`):** `PICK_KEY_COLOR` = 412 is the
  canonical 140×46 button at `[27,117,140,46]` (`panels.rs`, action row at `TAB_ROW_Y`);
  the header stack sits 12px higher so the button clears the key-grid card
  (`KEY_GRID.top` 187 since UI-STD-004). Every Choose
  color button in the app is owner-drawn by `appearance::color_button` — spec in
  `01_UI_DESIGN_SYSTEM.md` §7.
- **KB-002 — RESOLVED (2026-12-14):** the keyboard "Lighting" button (id 174) and the
  `KEYBOARD_LIGHTING` page are removed; per-key editing stays on the keyboard page.
  No id 174 reference remains in the tree.
- **MAC-001** uses **Hold to repeat** in `panels/macros.rs`. Check `configure_repeat`
  and interrupted shortcut cleanup. Physical key and mouse hold tests remain open.
- **AUD-001** uses `update_spatial` in `headset.rs`. The action and current state
  are separate. All five display states passed offline. Listening is pending.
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
  retired `KEYBOARD_LIGHTING` 174, `WINDOWS_SONIC` 594) must not change without updating every
  reference.
- The cooling `SELECT` combobox (510) was removed per DEC-001 (single-cooler system);
  do not re-add it without a new user decision.
- The Mouse-page App profile combobox (id 461) was removed per APP-001; do not re-add it.
  The content viewport is 710 px wide (`panels::CONTENT_WIDTHS`, panels.rs:291) — controls
  past x≈707 clip; that constraint plus the tab-row collision killed two placement attempts
  before the removal decision.
- Profiles and machine details stay out of Git (`%USERPROFILE%\Documents\Redline`).
- Keep routine work on astra. Merge to main on explicit user request.
- Do not move the project back into OneDrive.

## Entry points & next safe action

- Entry points: `src/main.rs` → `src/window.rs`; pages in `src/window/panels.rs`,
  `src/window/led_pages/`, `cooling.rs`, `headset.rs`; hardware DLL backends in `hardware/`.
- Reproduce defects with fixtures first. Check partial profile recovery,
  malformed input, stale asynchronous completion and disabled modules.
  Keep RAM hardware tests blocked pending explicit owner approval. Record simulated, desktop and physical test outcomes separately.
- For other devices, use the [official test checklist](../../PROJECT_HANDOFF.md#official-test-checklist).
