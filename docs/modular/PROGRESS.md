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
| 2 | Commander backend module (probe → ops → DLL) | blocked on Q1/Q3 |
| 3 | Cooling UI page module (ui_* ops) | after 2 |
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
- **D5** — Pump-lighting tab scope is **open** (Q2); led_pages.rs is shared with
  the RAM page, so moving it is not a pure Cooling-module change.
- **D6** — Legacy keyboard/firefly ABIs are frozen; no migration without an
  explicit approved task.
- **D7** — Worktree separation (`RGB Tool - qwen modular`) instead of checking out
  `qwen-modular` in the qwen-test folder, keeping that folder's build intact.

## Open questions

- **Q1** — Is physical Commander ST hardware (`1b1c:0c32`) available for
  read-only probes? (No probing without it; ops stay undefined.)
- **Q2** — Does the Pump lighting tab move into the Commander module, or stay
  host-side? (Affects `led_pages.rs` split; D5.)
- **Q3** — Which Coolance/Commander firmware features must Cooling expose beyond
  fan curves + lighting? (Scope for Phase 2 ops.)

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