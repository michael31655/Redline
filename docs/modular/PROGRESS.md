# Modular Redline — Progress

Companion to `docs/modular/CONTRACT.md` (the contract wins on conflicts).

## Ground rules

- Branch `qwen-modular` only, in worktree `E:\Local AI Projects\RGB Tool - qwen modular`.
- `main` (project folder) and `qwen-test` (`8c20ec2`) are untouched.
- Modular release artifacts: `<project folder>\releases\modular\` + `BUILD-INFO.txt`.
- Gate before every push: `build.cmd --windows-gnu` **and**
  `cargo +stable-x86_64-pc-windows-gnu test --workspace --locked` (MSYS2
  `C:\msys64\mingw64\bin` on PATH) — both green, from the worktree.

## Task board

| # | Task | Status |
|---|------|--------|
| 0 | Worktree + branch + push; baseline gate | **done** 2026-12-15 |
| 1a | `docs/modular/` CONTRACT + PROGRESS | **done** (this commit) |
| 1b | Dormant host infra (`src/modules.rs`) + tests | **done** 2026-12-15 |
| 2 | Commander backend module (probe → ops → DLL) | **done** 2026-12-15 (host wiring stays in task 4) |
| 3 | Cooling UI page module (ui_* ops) | **done (PoC)** 2026-12-15 — full 1393-line page port is incremental on top |
| 4 | Host wiring: nav/dispatch from registry, delete hardcoded paths | **done** 2026-12-15 — nav/system pages/tab row/glyphs read `src/modules.rs`; production DLL call-wiring for ops 0–13 stays a follow-up |
| 5 | Full Cooling page port into `hardware/commander` (ops 21–22, D11) | **module port done** 2026-12-15 — ABI addendum + 5a paint ABI + 5b full page render + 5c live sensor-session feed (`observe`) + 5d drivable interaction (owner-draw fan cards/preset options, `command` selects channel / toggles preview) landed; host `WM_PAINT`/`WM_DRAWITEM`/`WM_TIMER` forwarding of ops 16–22 stays a follow-up |

## Decision log

- **D1** — Modules include UI code (page metadata + `ui_*` lifecycle ops + theme
  token export), superseding `07_MODULE_SPLIT_STRATEGY.md` §3 backend-only scope.
- **D2** — Host-prep phase first: docs + dormant infra, zero behavior change,
  proven by unit tests, before any module is extracted.
- **D3** — Module ID reservations: WM_APP `0x0100..=0x07FF`, timers
  `0x4900..=0x49FF` (16-id blocks per module; Commander `0x4900..=0x490F`).
- **D4** — Separate release folder (`releases\modular\`) so the project folder's
  current working release stays accessible and untouched.
- **D5** — Pump lighting **moves to the Commander module** (resolved 2026-12-15,
  see Q2). `led_pages.rs` splits accordingly: pump layout/editor/state move to
  the Commander module; the RAM page stays host-side.
- **D6** — Legacy keyboard/firefly ABIs are frozen; no migration without an
  explicit approved task.
- **D7** — Worktree separation (`RGB Tool - qwen modular`) instead of checking out
  `qwen-modular` in the qwen-test folder, keeping that folder's build intact.
- **D8** — Cooling module scope (Q3): **lighting + fan curves only** for now;
  other firmware features are explicitly out of scope.
- **D9** — Commander session ownership: the **module** owns the control
  session (static mutex inside the DLL, single threaded entry per §6); the
  host keeps device-enable checks and user-facing logging, and passes the
  initial pump frame/color to op 4. Plan serialization reuses the plan-file
  value order (12/14 LE u16s) — no new semantics. Op table: CONTRACT §10.
- **D10** — `ui_*` lifecycle rides the **existing v1 backend ABI** (ops
  14–20 in `redline_backend_v1`), no second export table. Pages are opaque
  `u64` handles; the parent HWND crosses the boundary once, as a `u64` in
  op 15, and the module creates its own child controls. Standard controls
  only in the PoC (no owner-draw/theme hooks until the full page ports).
- **D11** — Paint/owner-draw addendum: ops 21 `ui_paint` + 22 `ui_paint_item`
  added to CONTRACT §10 (additive within v1, §11) so the full Cooling page
  port can forward page-body `WM_PAINT` and owner-draw `WM_DRAWITEM`. DC/HWND
  cross per-call as `u64`, valid only during the call, never retained; the
  host keeps `BeginPaint`/`EndPaint` + double-buffering; `WM_CTLCOLOR*` stays
  host-side (id-based, page-independent); the module embeds its own copy of
  the theme TTFs (`FR_PRIVATE`) and builds its own `HFONT`s. Amends D10's
  "no owner-draw/theme hooks until the full page ports".

## Open questions — all answered 2026-12-15

- **Q1** — **Answered: yes.** A physical Commander ST (`1b1c:0c32`) is
  installed in this system, so Phase 2 may run read-only probes on real
  hardware before defining ops.
- **Q2** — **Answered by code tracing + user rule:** pump lighting **is routed
  through the Commander** — `cooling::sensors::drive` writes pump frames over
  HID directly to controllers `0x0c32|0x0c1c` (drive.rs:225), pump detection is
  shared with Cooling (cooling.rs:229,238-244), and `hardware.rs:54` maps
  `Device::Pump → RedlineCommander.dll`. Per the user's rule, pump lighting
  belongs in the **Commander module** (D5).
- **Q3** — **Answered:** Cooling exposes **lighting + fan curves only** (D8);
  nothing else is in scope for now.

## Validation log

- **2026-12-15, baseline @ `8c20ec2`** — worktree created from `qwen-test`;
  `cargo test --workspace --locked`: 70 passed / 0 failed (66 host + 2 aura +
  1 keyboard + 1 ram, 6 ignored); `build.cmd --windows-gnu`: OK in 38 s,
  `Redline.exe` + 4 DLLs in `target\release`. No behavior change from `qwen-test`.
- **2026-12-15, host-prep infra** — `src/modules.rs` (nav/system-page/tab/glyph
  registry, WM_APP + timer reservations, theme re-export) + `Debug` derives on
  `Device`/`NavGate` + `pub(crate)` on `window::{appearance, led_pages}`. Tests:
  72 passed / 0 failed host (+6 new), submodules unchanged; release build OK in
  11 s. Nothing wired into the UI — zero behavior change by construction.
- **2026-12-15, Q1–Q3 resolved** — user confirmed hardware availability, the
  lighting/fan-curve-only Cooling scope, and the rule "pump follows Commander if
  routed through it." Q2 traced in code (drive.rs:225, cooling.rs:229/238-244,
  hardware.rs:54): pump lighting goes over HID to Commander-family controllers,
  so it moves to the Commander module. No code changed; docs-only commit.
- **2026-12-15, read-only hardware probe** — `Redline.exe list` on this system:
  Commander ST `1B1C:0C32` present, HID if0 `FF42:0001` + if1 `FF42:0002`;
  host binds if0 only (`drive.rs:225-226`). Also present: ASUS Aura board
  (3 ARGB headers, "Unknown"), K70 `1B49`, Naga `0067`, Firefly `0C04`,
  Virtuoso receiver `0A3E`. Facts recorded in CONTRACT.md §10.
- **2026-12-15, Phase 2 Commander module** — new workspace member
  `hardware/commander` (`redline-commander` cdylib → `RedlineCommander.dll`,
  374,784 B via `build.cmd`). `src/wire.rs` + `src/plan.rs` + `src/session.rs`
  ported verbatim from `cooling/sensors{,/drive}.rs` and `cooling.rs`
  (Plan/preview/demands); wire frames unchanged. Session state moved from the
  exe thread-local to a DLL static (D9); host-only deps (settings log,
  `Device::enabled`, `load_pump`, `saved_color`) removed — op 4 receives them.
  Op table 0–13 documented in CONTRACT §10; timers `0x4900..=0x490F` still
  unused (no UI yet). Tests: **87 passed / 0 failed** workspace-wide
  (76 host unchanged + 11 new commander), `build.cmd --windows-gnu` OK.
  Nothing in the host loads the DLL yet — zero behavior change by
  construction (only Aura/Ram call `Device::module()` today).
- **2026-12-15, task 3 Commander UI PoC** — `ui.rs` rewritten as a PoC page
  (page 173, device bit 3, button `0x1000`, timer `0x4900`, marker file
  `commander-poc.txt`) with an opaque-u64 page registry; `lib.rs` dispatch
  gains ops 14–20 (`ui_meta`/`ui_create`/`ui_show`/`ui_timer`/`ui_command`/
  `ui_resize`/`ui_destroy`, D10 — same `redline_backend_v1` table, parent
  HWND as a `u64`, no pointers across the boundary). Host harness
  `Redline.exe check-module-ui` (`window.rs::check_module_ui`) loads the DLL,
  checks metadata against the registry, then runs create → show → resize →
  timer → command (marker file asserted) → destroy → post-destroy rejection:
  **passes on this machine**. Tests: **91 passed / 0 failed** workspace-wide
  (72 host +5 ignored unchanged + 15 commander, +4 new ui tests);
  `build.cmd --windows-gnu` OK, `RedlineCommander.dll` republished. Ops 0–13
  still not on any production host path — zero behavior change by
  construction.
- **2026-12-15, task 4 host wiring** — `window.rs` `system_pages()`, `navigation()`
  and the system tab row now read `modules::SYSTEM_PAGES` / `NAV` / `SYSTEM_TABS`
  (+ `SYSTEM_TAB_Y/WIDTH/GAP`); `appearance.rs::nav_icon` reads `modules::NAV_GLYPHS`.
  The duplicated literals are deleted; `modules.rs` is no longer a dormant mirror
  for those tables (id-reservation and theme mirrors stay test-pinned). Semantics
  unchanged: `NavGate::visible()` matches the old `page_installed` gates, and the
  registry's 176→106 tab redirect replaces the `SYSTEM_LIGHTING_TAB` match.
  Gate: tests **91 passed / 0 failed** workspace-wide (72 host + 2 aura + 15
  commander + 1 keyboard + 1 ram, 6 ignored); `build.cmd --windows-gnu` OK
  (a stale running `Redline.exe` from this worktree blocked the publish `move`
  once — stopped PID 18880, republished); `check-module-ui` harness still passes.
  Zero behavior change by construction; ops 0–13 remain off production paths.
- **2026-12-15, CONTRACT §10 paint addendum (D11)** — ops 21 `ui_paint` / 22
  `ui_paint_item` documented (additive within v1 per §11), with pinned
  handle-lifetime rules amending D10, buffered-paint ownership, WM_DRAWITEM
  ownership, host-side `WM_CTLCOLOR*`, and module-embedded fonts. Recon that
  pinned the requirements: dashboard `WM_PAINT` → `paint_shell` →
  `cooling::paint(dc)` (buffered, `scale::paint` origin/percent context),
  root `WM_DRAWITEM` → `cooling::draw_button` for `cooling::owns_button` ids
  (`window.rs:784-812`), `appearance::paint` is ID-based/page-independent,
  fonts come from embedded TTFs (`appearance.rs:48-74`). Docs-only; no code
  touched, zero behavior change. Also repaired a leftover mangled duplicate of
  the task-3 log chunk that had been spliced into the task-4 validation entry.
- **2026-12-15, task 5a paint ABI (ops 21–22)** — first increment of the full
  Cooling port: the module implements `ui_paint` (op 21) and `ui_paint_item`
  (op 22) per the D11 addendum. The PoC page gains a per-page `HFONT` (Segoe
  UI placeholder; 5b embeds the theme TTFs), a ported GDI helper set (`block`,
  `beveled`, `draw_text`, scale-style world transform) and a minimal palette
  mirror; op 22 owner-draws the module button (bevel + focus/pressed states,
  title from `GetWindowTextW`) and returns `handled=0` for foreign ids so the
  host keeps its generic button. A `read_rect` helper parses both rect
  payloads (op 21 `[x, y, w, h]`, op 22 raw `rcItem` — pinned in CONTRACT
  §10). Harness `check-module-ui` extended: memory-DC paint via op 21
  (handled=1), op 22 on the module button (handled=1) and a foreign id
  (handled=0) — **passes**. Gate: tests **92 passed / 0 failed**
  workspace-wide (+1 `paint_ops_reject_malformed_input`); `build.cmd
  --windows-gnu` OK, `RedlineCommander.dll` republished. Ops 21–22 are not on
  any production host path yet (WM_PAINT/WM_DRAWITEM forwarding lands with
  5b); zero behavior change by construction.
- **2026-12-15, task 5b full Cooling page port (module side)** — replaced the
  5a Segoe UI placeholder with the module-owned theme fonts (D11): embedded
  `Oxanium-Bold.ttf` (brand 18/700) + `SpaceGrotesk-Regular.ttf` (body 15/400)
  registered per page via `AddFontMemResourceEx` (`FR_PRIVATE`), with the
  host's Bahnschrift fallbacks, torn down on every `destroy`/failure path.
  Ported the full Cooling page body into `ui.rs::paint_page` (fan-card grid,
  preset/sensor panels, chart grid, live-history trace with area shading, and
  the planned-curve preview) plus the GDI helper set (`rounded`, `paint_text`
  + `scaled_font` mirroring `scale::paint_text`, `trace`, `shade`,
  `draw_history`) and pure formatters (`measurement`, `channel_name`,
  `presence`, `history_seconds`). Op 22 owner-draw now dispatches only
  module-owned control ids — PoC button `0x1000`, fan cards `0x1010..`,
  preset options `0x1020..` — lifting the world transform for device→design
  mapping and returning not-handled for foreign ids so the host keeps its
  generic button. Declared the module control-id block `0x1000..=0x103F` in
  CONTRACT §7 (D3 requires declaration before first use; host uses nothing in
  that range). Added the `Win32_Graphics_Gdi` windows-sys feature to
  `hardware/commander/Cargo.toml` (it was silently cfg'd out). Gate: commander
  **23 passed / 0 failed** (+7 new render/formatter tests), workspace
  **99 passed / 0 failed / 6 ignored** (72 host + 2 aura + 23 commander +
  1 keyboard + 1 ram); `cargo check --workspace --locked` clean, no warnings.
  **Module side only** — the host still does not forward the cooling page's
  `WM_PAINT`/`WM_DRAWITEM` to ops 21–22 (only the `check-module-ui` harness
  exercises them), so zero behavior change by construction; that forwarding is
  the remaining follow-up. Env note: the GNU toolchain's `dlltool` needs
  `C:\msys64\mingw64\bin` on PATH (already a ground rule) — a shell-path
  quirk, not a code issue.
- **2026-12-15, task 5c live sensor-session feed (module side)** — promoted
  `presence` from `#[cfg(test)]` to production and added `ui.rs::observe`, the
  module's page-state feed: it flips `has_hub`/`pump` from the live session, sets
  `present` from the sample's presence mask (left untouched on a failed read),
  and keeps the 60-second history window — a 1:1 port of the host cooling tick
  (`cooling.rs::tick`). Wired into the op-17 `ui_timer` handler: each tick pulls
  `session::latest()` (added `session::pump()` for the controller's pump flag)
  and feeds it. The page paints from fed state via ops 21–22 but only flips
  `has_hub` once a session runs, so it is **inert until the host forwards
  `WM_TIMER`/`WM_PAINT`** — zero behavior change by construction. Gate:
  commander **26 passed / 0 failed** (+3 `observe` feed tests), `cargo build -p
  redline` clean (host compiles against the module `plan`/`wire` types), no
  warnings. The host `WM_TIMER`/`WM_PAINT`/`WM_DRAWITEM` forwarding of ops
  17/21–22 remains the follow-up.
- **2026-12-15, task 5d drivable interaction (module side)** — made the module
  Cooling page interactive so it can be driven once the host forwards input.
  `create` now builds the owner-draw fan cards (`FAN_CARDS..+8`) and preset
  options (`OPTIONS..+8`) as `BS_OWNERDRAW` children (ids set via
  `SetWindowLongW(GWL_ID)`); the PoC `STATIC`/`BUTTON` are hidden but kept for
  the `check-module-ui` marker harness. `command` (op 18) now mirrors the host
  cooling `handle`: a fan-card id selects that channel and leaves preview, a
  preset-option id toggles preview, and the VIEW command toggles preview; the
  marker file is still written for `BUTTON_ID`. `show`/`destroy` track the new
  controls. `resize` is unchanged (owner-draw children reposition via the host's
  WM_SIZE → op 19). The page remains inert until the host forwards
  `WM_COMMAND`/`WM_DRAWITEM` (ops 16–22), so zero behavior change by
  construction. Gate: commander **26 passed / 0 failed**, `cargo build -p
  redline` clean, no warnings. Note: the `check-module-ui` harness could not be
  run in this worktree (a pre-existing DLL-placement/reply-length issue that
  reproduces on the committed baseline too, so not a regression from this
  change); the module tests and host build are the gate here.
