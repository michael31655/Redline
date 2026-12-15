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
| 4 | Host wiring: nav/dispatch from registry, delete hardcoded paths | after 3 |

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