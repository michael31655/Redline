# START.md — modular workstream (read this first)

One page: current state, next steps, rules, gotchas. Detail lives in
`docs/modular/PROGRESS.md` (task board + decision log) and `docs/modular/CONTRACT.md`
(the ABI contract — it wins on conflicts). `qwen-test` context lives in
`docs/handoffs/00_MASTER_HANDOFF.md`.

For step-by-step replacement instructions and Qwen prompts, see [the hardware module guide](MODULE_GUIDE.md).

## Startup requirement

Every installed module must apply its saved profile on normal launch and Windows sign-in without creating editor controls. Verify actual hardware response and check the omitted-module and missing-profile paths.

## Current state

- **Audit follow-up.** Discovery workers clear their busy flags on caught panics.
  Pump and Coolant cannot open fan-curve Preview. Saving one lighting page
  preserves the shared profile if it cannot be read. The GNU release, 114
  enabled tests, and both module diagnostics passed. [Audit reports](../audits)
- **Preset recovery.** Redline fills individual missing presets on launch.
  Isolated checks passed for an empty folder, a single deleted preset, and an
  existing legacy backup. Portable build `8a843d3` passed 119 enabled workspace
  tests and the release diagnostics. [Research note](../audits/12-preset-creation.md)
- **Motherboard dark boot.** The normal-bank Off diagnostic kept the logo and
  header 3 dark while powered off and during power-on. In the automatic build,
  power-off stayed dark and rainbow returned at boot. The temporary handoff
  test without a controller-memory commit remains pending. The user reset
  settings, so first verify both Windows test colors are saved. [Validation log](PROGRESS.md#validation-log)

Work on `qwen-modular` in the active E: checkout. Start with the
[hardware module guide](MODULE_GUIDE.md) for replacement instructions and local Qwen prompts.

- **AIO RGB.** `RedlineAio.dll` is independently selectable. It supplies model ID, LED addresses and zones, legacy preset eligibility, and RGB topology validation. The shared editor renders those shapes. Commander-only installs retain pump and coolant safety inputs. The current AIO uses the shared Commander transport. A future direct USB AIO needs a new binding.
- **Commander attachments.** `RedlineCommander.dll` owns the PWM outputs, six fan RPM channels, pump RPM and coolant, and reported RGB port counts. Its RGB transport guard still allows confirmed pump-only frames. The live sample reported a dedicated 29-channel pump and no fan RGB LEDs, so per-fan RGB writes remain unimplemented.
- **Cooling with iCUE closed.** Firmware ownership prevents background reads on this controller. The visible Cooling page automatically takes bounded sensor readings about every six seconds with iCUE closed. Each reading verifies firmware return and leaves fan settings alone. **Save and apply** can start a continuously monitored Redline fan session. **Use firmware** ends that session. The resize preview preserves the DLL's edit text.
- **Latest Cooling milestone.** `0dc6803` removed the confirmation from **Save and apply**. The GNU portable build passed 111 enabled workspace tests and the module UI probe. Windows Restart passed on the existing startup build with the saved 35% plan and a Commander acknowledgement about three seconds after Redline launched.
- **Motherboard.** The optional Aura DLL owns hardware operations. The host owns the editor and save routing. The corrected route passed live logo and header 3 isolation, including the normal static-logo packets before commit. Dark boot passed for the logo and header 3, and physical verification of headers 1 and 2 remains open. [Module guide](MODULE_GUIDE.md#motherboard-module)
- Simulated AIO/Commander feature selections and the embedded MSI component links passed. Physical installs remain open. [Validation log](PROGRESS.md#validation-log)

## Next steps

1. Continue the **System → Mobo Lighting** review. The latest fix isolates the logo and header 3. Use the [module guide](MODULE_GUIDE.md#motherboard-module) for the verified shutdown behavior and pending header checks.
2. Retain the software Cooling plan at sign-in. A full shutdown and power-on, individual pump LED mapping, and Commander firmware writes are deferred. Use the [AIO replacement guide](MODULE_GUIDE.md#worked-example-replace-the-aio-rgb-module) when the new model is known.
3. Keep the Naga and headset DLLs, physical installer selections, private audio, wireless EQ, Windows Sonic, and mic mute validation in the backlog.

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