# START.md — modular workstream (read this first)

One page: current state, next steps, rules, gotchas. Detail lives in
`docs/modular/PROGRESS.md` (task board + decision log) and `docs/modular/CONTRACT.md`
(the ABI contract — it wins on conflicts). `qwen-test` context lives in
`docs/handoffs/00_MASTER_HANDOFF.md`.

For step-by-step replacement instructions and Qwen prompts, see [the hardware module guide](MODULE_GUIDE.md).

## Current state

The AIO RGB module and its lazy editor layout are implemented as an independent
`RedlineAio.dll` sharing the current Commander's physical transport. Replacements
can define new geometry and preset IDs. The Commander continues to own fan control
and read-only pump RPM and coolant used by its safety checks.

Active worktree: `E:\Local AI Projects\RGB Tool - qwen modular` on `qwen-modular`. The previous packaging checkpoint is `cba1ade`.

- `RedlineCommander.dll` now owns production controller discovery, passive sensor reads, fan control, and pump RGB. The host keeps the UI and profiles and passes existing plan keys and saved lighting over the module ABI. There is one device access lock and one active session for fan and pump writes. There is no second native hardware driver.
- The host retains the DLL while the session is active, including in the tray. Use firmware, suspend, and exit stop and join the worker. A hidden-window timer collects an ended session. An omitted or unavailable DLL leaves hardware untouched. Installing Pump without Cooling allows topology detection and editing saved colors. Sending pump colors still requires an active Cooling session and a supported pump-only RGB layout.
- Standard and private Setup and the portable ZIP were verified at the packaging checkpoint. The optional Pump and Cooling choices share a single installed DLL. The portable ZIP was rebuilt and verified with a matching EXE and Commander DLL for this milestone. Update both together because the host now uses the additive enumeration op 26.
- The live test of portable build `9785ae3` verified reversible fan duty, pump RGB acknowledgement during fan control, and firmware return. See [PROGRESS](PROGRESS.md#validation-log) for measurements and the extent of verification. The controller rejects passive fan telemetry in firmware mode.

## Next steps

1. Give the AIO its own selectable, replaceable module. Move its model-specific capabilities, pump and coolant telemetry, LED layout, and preset adaptation to that module. The current AIO uses the shared Commander transport for hardware access. A future AIO may have its own transport. Keep the pump and temperature telemetry required for safe fan control even if the optional AIO editor is omitted.
2. Finish the Commander-attached-device example alongside the AIO example. Keep attached PWM fans, available sensor inputs, and connected RGB channels behind the Commander module and retain a single firmware ownership session. Define how supported attachments are detected and addressed. The current verified pump-only stream guard must stay in place until attached fan RGB can be preserved safely. Test AIO-only, Commander-only, both, and neither with their installer selections. Add a replacement example for each module.
3. After those two examples, fix the reported Cooling page problems. Reproduce the visual problems in the current build, including resizing and page transitions. Show firmware ownership explicitly when this controller cannot supply passive RPM, and verify the live dashboard and the actual Use firmware button.
4. Then split the Naga and headset. The private audio install, repair, uninstall, wireless EQ, Windows Sonic, and physical mute checks remain open.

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