# START.md — modular workstream (read this first)

One page: current state, next steps, rules, gotchas. Detail lives in
`docs/modular/PROGRESS.md` (task board + decision log) and `docs/modular/CONTRACT.md`
(the ABI contract — it wins on conflicts). `qwen-test` context lives in
`docs/handoffs/00_MASTER_HANDOFF.md`.

For step-by-step replacement instructions and Qwen prompts, see [the hardware module guide](MODULE_GUIDE.md).

## Startup requirement

Every installed module must apply its saved profile on normal launch and Windows sign-in without creating editor controls. Verify actual hardware response and check the omitted-module and missing-profile paths.

## Current state

Work on `qwen-modular` in the active E: checkout. Start with the
[hardware module guide](MODULE_GUIDE.md) for replacement instructions and local Qwen prompts.

- **AIO RGB.** `RedlineAio.dll` is independently selectable. It supplies model ID, LED addresses and zones, legacy preset eligibility, and RGB topology validation. The shared editor renders those shapes. Commander-only installs retain pump and coolant safety inputs. The current AIO uses the shared Commander transport. A future direct USB AIO needs a new binding.
- **Commander attachments.** `RedlineCommander.dll` owns the PWM outputs, six fan RPM channels, pump RPM and coolant, and reported RGB port counts. Its RGB transport guard still allows confirmed pump-only frames. The live sample reported a dedicated 29-channel pump and no fan RGB LEDs, so per-fan RGB writes remain unimplemented.
- **Cooling with iCUE closed.** Firmware ownership prevents background reads on this controller. The visible Cooling page automatically takes bounded sensor readings about every six seconds with iCUE closed. Each reading verifies firmware return and leaves fan settings alone. **Save and apply** can start a continuously monitored Redline fan session. **Use firmware** ends that session. The resize preview preserves the DLL's edit text.
- Verified the AIO release build, all four simulated feature selections, and the standard installer's embedded MSI component links. The final build passed 109 enabled workspace tests (6 ignored), both software diagnostics, and a live iCUE-off sensor snapshot. See [PROGRESS](PROGRESS.md#validation-log).

## Next steps

1. Finish the Commander and AIO validation before starting the next module. The hidden sign-in test applied the saved Cooling plan and the Commander acknowledged the first fan write. Confirm the saved 35% plan applies automatically after both Windows Restart and a full shutdown followed by power-on. Individual pump LED mapping is deferred. The user deferred firmware writes. Retain Redline’s software Cooling plan at launch. Revisit onboard curve execution, recovery, and cold-power retention only when firmware work resumes.
2. Verify installed-feature choices in a controlled install. When the new AIO model is known, follow [the replacement guide](MODULE_GUIDE.md#worked-example-replace-the-aio-rgb-module).
3. Keep the mouse and headset splits queued until the current module passes its checks. The private audio installation, repair, uninstall, wireless EQ, Windows Sonic, and physical mic mute checks remain open.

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