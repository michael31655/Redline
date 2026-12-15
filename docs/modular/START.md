# START.md — modular workstream (read this first)

One page: current state, next steps, rules, gotchas. Detail lives in
`docs/modular/PROGRESS.md` (task board + decision log) and `docs/modular/CONTRACT.md`
(the ABI contract — it wins on conflicts). `qwen-test` context lives in
`docs/handoffs/00_MASTER_HANDOFF.md`.

## STATE AS OF 2026-12-15  ← overwrite this block every session

- Branch `qwen-modular`, worktree `E:\Local AI Projects\RGB Tool - qwen modular`,
  based on frozen `qwen-test` @ `8c20ec2`. **Tasks 0–6 are committed and pushed**
  (2026-12-15); on-screen verification of the bridge is the next open item.
- Done (code): tasks 0–6 per PROGRESS task board. The Cooling page is ported into
  `hardware/commander` (backend ops 0–13, UI ops 14–25) and the host bridge
  `src/window/commander_bridge.rs` renders it (module bit 3, nav 173, one 250 ms
  timer armed by the host with the op-14 id). The native cooling page is the
  fallback while the bridge is disarmed.
- Code in the commit: `src/window.rs`, `src/window/commander_bridge.rs` (new),
  `src/window/cooling.rs`, `src/window/panels/scale.rs`,
  `hardware/commander/src/{lib,plan,ui}.rs`. Docs updated across `docs/` +
  `PROJECT_HANDOFF.md`.
- Gates green at commit (2026-12-15): workspace tests
  107 passed / 0 failed / 6 ignored; `build.cmd --windows-gnu` OK (release
  finished + publish). Earlier in-session: `cargo check --workspace` clean,
  commander 31/31, `check-module-ui` exit 0 (`CARGO_TARGET_DIR=target\build-cache`).
- Stray build cache `hardware/commander/target/` from local test runs
  (ignored via `.gitignore` since 2026-12-15); never commit it.

## Next steps (in order; each has its own done-criteria)

1. **Wire op-7 sensor samples into host detect/scan** — done = `hub_present` is
   derived from real op-7 probe results (no longer hardcoded `false`), with a unit
   test covering the parse.
2. **Decide op-25 `ui_set_text` wiring for the status text** — done = decision
   recorded in the PROGRESS decision log; if wired, the status text updates on screen.
3. **Apply `panels::scale::percent` at module child creation/relayout** — done =
   module children lay out correctly at the host's DPI/scale, verified on screen.
4. **On-screen verification pass with the bridge armed** — done = paint / clicks /
   250 ms ticks all confirmed on the DLL-rendered page (capture or recording kept
   per `scripts/capture_window.ps1` conventions).
5. **Finish: re-run gates + push** (after steps 1–4) — done = workspace tests and
   `build.cmd --windows-gnu` green from the worktree (MSYS2 `C:\msys64\mingw64\bin`
   on PATH), follow-up commit on `qwen-modular` pushed, tree clean.

## Do NOT

- Do not touch the `RGB Tool - qwen test` folder or the `qwen-test` / `main`
  branches — modular work happens only in this worktree on `qwen-modular`.
- Do not rewrite changelog history (`06_DECISIONS_AND_CHANGELOG.md` is
  append-only, newest entry first).
- Do not commit build cache (`target/`, `hardware/commander/target/`).
- Do not let the module self-arm timers — the host owns `SetTimer` (op-14 id).
- Do not change the ABI without a CONTRACT.md edit + decision-log entry.

## Gotchas (learned the hard way)

- Docs are CRLF: multi-line search/replace fails; use single-line fragments or
  line insertion.
- PowerShell resets cwd between commands — always use absolute paths.
- `check-module-ui` must run with `CARGO_TARGET_DIR=target\build-cache`, or the exe
  lands in `target\debug` away from `Hardware\RedlineCommander.dll` (os error 126).
- ABI details that bit us: op 4 takes no base/prefix; ops 5 and 11 take empty input
  (op 5 empty output too); op 15's profile dir is always NUL-terminated (len 1 when
  empty); op 18's command id is `u32`; op 22 passes raw `item_state` (module checks
  `ODS_SELECTED`/`ODS_FOCUS` itself).
- Timer ids: Commander's declared block is `0x4900..=0x490F`; the host arms exactly
  one 250 ms timer with the id returned by op 14 (`meta[9..13]`).