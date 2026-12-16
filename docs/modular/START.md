# START.md — modular workstream (read this first)

One page: current state, next steps, rules, gotchas. Detail lives in
`docs/modular/PROGRESS.md` (task board + decision log) and `docs/modular/CONTRACT.md`
(the ABI contract — it wins on conflicts). `qwen-test` context lives in
`docs/handoffs/00_MASTER_HANDOFF.md`.

## Current state

Active worktree: `E:\Local AI Projects\RGB Tool - qwen modular` on `qwen-modular`. Audit baseline: `f767487`.

- The Cooling editor loads from `RedlineCommander.dll` on first entry. It uses the real control ID and action for owner drawing and yields if Win32 asks for paint while the module is changing its child controls. The legacy Cooling page remains the fallback when the DLL cannot load or initialize.
- The host still owns the single physical controller session used by Cooling and Pump Lighting. It passes cached readings into the DLL and handles Save and apply, the live-plan update, and Use firmware through the existing native backend. The DLL's backend operations exist. Moving production transport ownership into that DLL is the next migration.
- Both Setup variants build. The packaging script waits for the audio export process and verifies that its DLL exists. In the finished standard Setup, the embedded MSI contains one Commander DLL linked only to Pump and Cooling. Both feature opt-out conditions are present. The Commander DLL extracted from both Setup variants and the portable ZIP matches the release DLL by SHA-256.
- The GNU release build, 108 automated tests (6 ignored), and the extended `Redline.exe check-module-ui` check passed. The check covers the isolated ABI and a hardware-free dashboard with real Win32 command, paint, and resize routing. No installer was run and no live controller write was performed.

## Next steps

1. Verify the Cooling dashboard visually with a connected controller. Check live RPM and coolant readings, saved-plan reload, fan control, firmware recovery, and Pump Lighting while the same session is active. Verify the fallback without the DLL and measure tray and open-window use.
2. Move production detection, polling, fan control, and Pump Lighting onto the one serialized Commander module session. Keep firmware safety and lifecycle cleanup intact, then verify installed selection with Pump only, Cooling only, both, and neither.
3. Split the mouse and headset only after that transport is stable. Finish the private Setup clean install, repair, uninstall, wireless EQ, Windows Sonic, and physical mute checklist independently.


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