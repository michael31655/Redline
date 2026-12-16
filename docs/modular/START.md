# START.md — modular workstream (read this first)

One page: current state, next steps, rules, gotchas. Detail lives in
`docs/modular/PROGRESS.md` (task board + decision log) and `docs/modular/CONTRACT.md`
(the ABI contract — it wins on conflicts). `qwen-test` context lives in
`docs/handoffs/00_MASTER_HANDOFF.md`.

## Current state

The active worktree is `E:\Local AI Projects\RGB Tool - qwen modular` on `qwen-modular`. Audit baseline `6472016` built in release mode and passed 107 workspace tests (6 ignored) plus the isolated `check-module-ui` probe. The probe uses a test window and synthetic messages, so it does not validate dashboard callbacks or hardware control.

- The Commander DLL and Cooling host bridge exist. The first dashboard paint froze in the previous live run. The audit found a possible reentrant lock of module page state through synchronous Win32 owner-draw callbacks. The live cause is unconfirmed.
- The bridge sends the wrong owner-draw control identifier and a controller path without its required NUL terminator. The Run button hides while control is inactive. Save writes the profile without applying it to a running session.
- `build.cmd` publishes the DLL locally. Setup and the portable ZIP omit it. A missing DLL uses native Cooling. A loaded bridge has no tested runtime fallback.
- The bridge opens the module and starts its timer during dashboard construction. Native idle samples do not reach the module. Pump Lighting still writes through the native controller path. Mouse and headset still compile into the executable.
- Private audio Setup exists. Its clean install and repair, wireless EQ, Windows Sonic, and physical mute remain to be verified on the real headset.

## Next steps

1. Make the Commander dashboard path usable. Exercise real dashboard drawing and navigation, fix UI reentry and the Run/Save contract, and remove temporary diagnostics. Validate the no-DLL fallback separately.
2. Add the Commander DLL to Setup and the portable ZIP. Verify payload and ownership, then test with a connected device before certifying control.
3. Move detection, idle telemetry, and Pump Lighting onto a single Commander session. Keep Pump and Cooling operations serialized. Finish the layout and status integration and check open/tray memory before splitting the mouse or headset.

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