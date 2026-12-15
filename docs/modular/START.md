# START.md — modular workstream (read this first)

One page: current state, next steps, rules, gotchas. Detail lives in
`docs/modular/PROGRESS.md` (task board + decision log) and `docs/modular/CONTRACT.md`
(the ABI contract — it wins on conflicts). `qwen-test` context lives in
`docs/handoffs/00_MASTER_HANDOFF.md`.

## STATE AS OF 2026-12-15  ← overwrite this block every session

- Branch `qwen-modular`, worktree `E:\Local AI Projects\RGB Tool - qwen modular`,
  based on frozen `qwen-test` @ `8c20ec2`. **Tasks 0–6 committed and pushed**;
  plus a hub-presence fix (`099658f`), workspace-ownership docs (`be4b89a`) and the WIP checkpoint (`7af4668`). The open item is the **first-paint freeze on the DLL-rendered Cooling page** (diagnosis plan: PROGRESS.md validation log).
- Done (code): tasks 0–6 per PROGRESS task board. The Cooling page is ported into
  `hardware/commander` (backend ops 0–13, UI ops 14–25) and the host bridge
  `src/window/commander_bridge.rs` renders it (module bit 3, nav 173, one 250 ms
  timer armed by the host with the op-14 id). The native cooling page is the
  fallback while the bridge is disarmed.
- **WIP checkpoint (`7af4668`, pushed):** two defects fixed since `099658f` — (1) `WS_CHILD` added at all six module control-creation sites in `hardware/commander/src/ui.rs` (the 30 controls were top-level popups, so the page body was empty); (2) the host-injected `page_id` removed from the op 21/22 framing in `src/window/commander_bridge.rs` (it misaligned every later field; the module bailed INVALID before `ui::paint`). Remaining defect: the app **freezes on the first Cooling paint** (module logs `paint:` entry then silence; no panic, empty stderr, no WER record). Temporary dbg probes (`ui.rs`, `commander_bridge.rs`, `window.rs`) are committed scaffolding — **remove before the final commit**; gates intentionally not re-run for this checkpoint per user instruction. Diagnosis plan + decision table: PROGRESS.md validation log.
- **Hotfix (`099658f`):** with the bridge armed the module page showed
  "No supported USB fan controller detected." forever — the hidden native page
  never ran detection, so `hub_present()` stayed false and op 16 always got
  flag 1. Fixed host-side: `set_page` kicks `cooling.detect_async()` when
  entering Cooling via the bridge; `cooling::SCAN_DONE` re-hides any leaked
  native widgets, re-shows the module with the fresh hub flag, and re-arms the
  native timer (2 s detection retry / 400 ms chart drain). `detect_async` is
  now `pub`. Op-17 sample forwarding is still not wired (step 1 below).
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

0. **Classify + fix the first-paint freeze** — done = one instrumented build (stage markers in `ui::paint`/`paint_item`/`paint_page`; counting probes at host `paint_dashboard` and the WM_DRAWITEM→22 call) + one repro cycle pin the cause via the PROGRESS.md decision table; the pinpointed fix lands and the Cooling page paints without freezing. Strip every temporary dbg probe before the final commit.

1. **Wire op-7/op-17 sensor samples into the bridge** — done = host tick forwards
   real sensor samples to the module (op 17) so the chart/detail lines go live;
   `hub_present` already flows from native detection (hotfix above). Unit test
   covering the sample framing.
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

- Do not write to the Codex tree `c:\Users\micha\OneDrive\Documents\ChatGPT\RGB Tool` —
  that folder belongs to Codex only. qwen4/qwen-model sessions live in
  `E:\Local AI Projects\RGB Tool - qwen modular` (branch `qwen-modular`); the IDE
  shell starting in the ChatGPT folder is not an invitation — always use absolute
  paths into this worktree, and keep scratch files (capture scripts, PNGs) in
  `%TEMP%`, never in the ChatGPT folder.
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