# START.md — modular workstream (read this first)

One page: current state, next steps, rules, gotchas. Detail lives in
`docs/modular/PROGRESS.md` (task board + decision log) and `docs/modular/CONTRACT.md`
(the ABI contract — it wins on conflicts). `qwen-test` context lives in
`docs/handoffs/00_MASTER_HANDOFF.md`.

## Current state

Active worktree: `E:\Local AI Projects\RGB Tool - qwen modular` on `qwen-modular`. The previous packaging checkpoint is `cba1ade`.

- `RedlineCommander.dll` now owns production controller discovery, passive sensor reads, fan control, and pump RGB. The host keeps the UI and profiles and passes existing plan keys and saved lighting over the module ABI. There is one device access lock and one active session for fan and pump writes. There is no second native hardware driver.
- The host retains the DLL while the session is active, including in the tray. Use firmware, suspend, and exit stop and join the worker. A hidden-window timer collects an ended session. An omitted or unavailable DLL leaves hardware untouched. Installing Pump without Cooling allows topology detection and editing saved colors. Sending pump colors still requires an active Cooling session and a supported pump-only RGB layout.
- Standard and private Setup and the portable ZIP were verified at the packaging checkpoint. The optional Pump and Cooling choices share a single installed DLL. The portable ZIP was rebuilt and verified with a matching EXE and Commander DLL for this milestone. Update both together because the host now uses the additive enumeration op 26.
- This migration retains cooler identity checks, ownership checks against iCUE, sensor and fan health guards, and firmware recovery. Hardware-free tests do not confirm behavior on the connected controller.

## Next steps

1. Run the live Commander checklist with the user. Check RPM and coolant against the known baseline, save a plan, change active fan targets, send a pump frame during that same session, and exercise Use firmware, tray, suspend, and exit. Confirm no command is issued to the pump speed channel. Keep vendor apps installed and their startup settings unchanged.
2. Verify installs with Pump only, Cooling only, both, and neither. Check the native UI fallback when the module can open hardware but its UI cannot initialize. Check missing-DLL messaging and measure the new passive polling cost and tray memory.
3. Split the mouse and headset after live Commander verification. The separate private audio checklist remains open for installation, repair, uninstall, wireless EQ, Windows Sonic, and physical mic mute.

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
- Run `target\release\Redline.exe check-module-ui` with the fresh DLL in
  `target\release\Hardware`. The diagnostic starts in command mode and sends no hardware writes.
- ABI details that bit us: op 4 takes no base/prefix; ops 5 and 11 take empty input
  (op 5 empty output too); op 15's profile dir is always NUL-terminated (len 1 when
  empty); op 18's command id is `u32`; op 22 passes raw `item_state` (module checks
  `ODS_SELECTED`/`ODS_FOCUS` itself).
- Timer ids: Commander's declared block is `0x4900..=0x490F`; the host arms exactly
  one 250 ms timer with the id returned by op 14 (`meta[9..13]`).