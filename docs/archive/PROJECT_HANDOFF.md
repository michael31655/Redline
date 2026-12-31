> Historical snapshot of `PROJECT_HANDOFF.md` at `f325adf`. Commands, priorities and approvals are historical. [Current routing](../../AGENTS.md).

# Redline project handoff

**Project status requests.** Read [the living checklist](../../PROJECT_STATUS.md) and report it directly in chat. Update it with each milestone, including test evidence and any changes to the daily, beta or development builds.

**Development headset changes.** The shared static logo preview and optional
logo control are newer than the held beta. Verify both lighting choices,
the physical button and connection handoff separately before promotion.

**Interrupted saves.** If startup reports `.redline-pending`, close other instances, back up the whole profile directory including Presets and retry. Never discard an unresolved record or transfer a mixed snapshot. See decision 24. Only the development source has this recovery path.

**Tray and reconnect.** Static battery readings skip bitmap creation and shell updates. Repeated device notifications during a headset operation schedule a single follow-up. Test Explorer restart, disconnect during save and USB to radio in the next approved hardware session.

**Headset layout.** The hidden four-tab resize regression passed with strict lint. Retain 860 by 540 in manual review as well as minimum, wide and tall sizes. See UI design system.

**Settings integrity.** Check `headset-preferences.txt` on a failed headset save. Back up the folder before restoring a known good profile. Missing or bad module DLLs require a matching package. Do not substitute libraries or change driver permissions.

**Module packaging.** Stage `hardware/read-catalog.ps1` with `hardware/catalog.txt`. The eight-module workspace passed 394 normal tests, strict lint, 297 isolated module cases and the separate editor lifetime check. See the module guide before adding a ninth choice.

**Lighting replay.** The dispatch loop passed late-device simulation. Test the actual Windows arrival event separately with saved and game-specific colors. The offline test explicitly invokes the second pass.

**Installer evidence.** The regular installer and ZIP for `4b08c62` passed file checks. No Setup, device tests or deployment ran. Development verification is separate from the held seven-DLL EQ package. Continue with owner-approved wireless playback and mute testing first.

**Offline milestones.** See decisions 31 onward and the current checklist under Offline readiness. Keep owner builds and hardware isolated. Only verified source belongs on astra.

**Boot colors.** All ten offline steps are recorded in PROJECT_STATUS.md. Development retires automatic Off writes. See the static motherboard boot trial in 05_TEST_AND_VALIDATION.md. No preview, memory commit or power test has run. Keep wireless EQ first for live work.

**Current source.** The latest [offline release checks](../audits/16-offline-hardening.md#10-offline-readiness-and-boot-trial)
cover cooling, RAM, native audio, macros and the regular installer.
See the [current totals](../../PROJECT_STATUS.md#5-automated-testing) and
[decisions](../handoffs/06_DECISIONS_AND_CHANGELOG.md).
The daily release is unchanged. The previous wireless EQ beta is preserved separately.

**Wired microphone light.** Astra development follows the saved Hide active
mic LED choice on USB as well as wireless. [USB button and LED behavior](../handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led)
passed on an isolated test of `93165cd`. Verify automatic reconnect and
speech or silence separately. Neither the daily build nor the staged EQ
package includes the USB change.

**First task next session — wireless EQ and physical mute.** The owner
deferred the live test during a call. Wait for the owner to be ready and
outside a call. Setup has not run. Use the [test sequence](../handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first)
with regular Setup from the staged `d2d6b3f` package. Leave the daily
release in place. Do not launch another interactive copy alongside it.

**Source convention.** Keep application code, scripts and installer templates
free of comments. Record design rationale, hardware limits, sources and
regression cases in the [handoff index](../handoffs/00_MASTER_HANDOFF.md#maintenance-notes)
with each change. Use file and symbol names to find the code. Older line
numbers refer to previous revisions. The [hardware safety contract](../handoffs/08_MODULE_SAFETY.md)
also supplies the Rust documentation for the module exports.

**Current Astra daily build.** The owner tested and approved `7c11489`.
Hide active mic LED persists after Save and apply and resumes on wireless
reconnect. Copied the approved beta unchanged to `target/astra/release`.
All nine files and the previous daily backup in
`target/astra/backup-20261228-112535` were verified. See the
[release record](../audits/15-astra.md#daily-astra-update). The LED persistence fix is accepted. Verify physical mute again during EQ testing.

**Current beta.** `target/astra/beta/Redline.exe` is the [wired mic LED build](../handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led)
from `ca5085a` (implementation `93165cd`). The owner reports the beta works.
**Hold promotion.** Keep the current daily release in place until the owner
completes the full test checklist with us and explicitly approves promotion.
The older [wireless EQ restore](../audits/15-astra.md#wireless-eq-restore-beta)
build and matching installer are preserved separately. Playback installation
and listening are still pending.

**Included in the wired beta.** [Modular cleanup](../modular/PROGRESS.md#modular-cleanup),
[RAM editor DLL](../modular/PROGRESS.md#ram-editor-dll),
[Headset model and endpoint matching](../modular/PROGRESS.md#headset-module),
[Mousepad identity and preview](../modular/PROGRESS.md#mousepad-editor),
[RAM Ctrl-drag](../handoffs/05_TEST_AND_VALIDATION.md#ram-editor-selection),
[Motherboard zones and status](../modular/PROGRESS.md#motherboard-editor),
[Mouse rules, recovery checks and artwork](../modular/PROGRESS.md#astra-mouse-checkpoint) and [keyboard layout and module checks](../modular/PROGRESS.md#keyboard-and-module-isolation)
passed offline under target/validation/astra/split. Keep EXE and DLLs together.
Keep the daily release, prior EQ package and current wired beta separate.

## Current work order

Follow [the prioritized checklist](../../PROJECT_STATUS.md#6-next-steps). Keep the order and progress there so this handoff and future status reports agree. The checklist does not grant approval for live work.

**Daily build.** The owner now uses target/astra/release. Verify Redline has
exited before replacing it. Work on astra and reserve main merges for major
milestones. The old target/release is no longer the daily copy. Keep the
previous Astra directory available for rollback. See the [latest changes and
owner checks](../audits/15-astra.md#daily-astra-update).

**Astra UI checkpoint.** Review [editor changes and outstanding desktop checks](../audits/15-astra.md#editor-pass).
The release path is unchanged. The editor now reuses scan results, releases its previews
on tray close and keeps separate Pump and RAM colors. Firmware owns mute by default.

**Astra module checkpoint.** The [mouse split](../modular/PROGRESS.md#astra-mouse-checkpoint) passed offline with the matching EXE and DLLs. A different mouse can supply its identity, limits, button rules, lighting and recovery packet handling through its module within the documented capacity. Existing installation checks predate this source change. Live startup, remaps, DPI, microphone mute, battery and wireless EQ still need acceptance. See [replacement steps](../modular/MODULE_GUIDE.md#mouse-and-headset).

**Astra beta** is built with `build-astra.ps1` into `target/astra/beta/Redline.exe`.
Leave `target/astra/release` and `target/release` untouched. Only after explicit
approval and a full tray Exit, `build-astra.ps1 -PublishDaily` promotes that
beta without rebuilding. The packaging scripts with `-Astra` read the daily folder.
Do not launch the editor or install the package until testing is approved.

[RAM driver core](../../drivers/redline-rgb/README.md) passed 13 offline simulations,
including loss of ownership during writes. The core is separate from the app.
The owner approved an optional [administrator startup path](../audits/19-admin-ram-startup.md)
using signed PawnIO. Full Setup may install it when absent and explicitly
selected via Enable RAM startup. No deployment or physical test
is authorized. Standard and portable sessions still edit presets only.

[Current Astra results and pending checks](../audits/15-astra.md#isolated-build)

Keep .no-startup-sync with the candidate. The owner has not requested
a live test. Do not open it, replace target/release or change the running copy.

[Astra cooling changes](../audits/15-astra.md#cooling-transitions) need a
matching Commander DLL. Deferred starts require verified sensor cleanup.
Keep the DLL loaded through stop confirmation. Hardware testing is pending.

See [Astra performance changes](../audits/15-astra.md#performance) for device scan reuse, background profile work and pending desktop tests.
Keep the active release intact.

Redline is a native Windows utility written in Rust. The goal is to replace the vendor controllers for lighting, keyboard profiles, mouse DPI and remaps, macros, cooling, and headset settings. Keep the startup and tray runtime small. The editor can use more memory while it is open and should release its UI resources when it closes to the tray.

## Starting a session

- Use the Redline checkout under `E:\Local AI Projects`. Confirm the root
  with `git rev-parse --show-toplevel`, the remote with `git remote get-url origin`
  (`michael31655/Redline`), and the branch with `git branch --show-current`
  (`astra`). Leave the older OneDrive copy untouched. Keep scratch files in `%TEMP%`.

- Check the current branch, commit, and working tree. A local build may include work that has yet to reach GitHub. Update this file when a milestone ships or a hardware test changes what we know.
- Agent working state lives in `docs/handoffs/` — start with `00_MASTER_HANDOFF.md` (reading order, build recipe, git state, do-not-change list). This file tracks product milestones and the official hardware checklist; the agent session log is at the bottom.
- On Astra, follow the [offline test and build recipe](../handoffs/05_TEST_AND_VALIDATION.md#offline-validation). Build with `build-astra.ps1`, package with `-Astra`, then run `verify-astra.ps1`. Keep the EXE, eight matching hardware DLLs for new source builds and startup guard together. Do not run build.cmd over the daily copy.
- Keep profiles and user machine details out of Git. Normal profiles live under Windows Documents in `Redline`, with separate shareable files under `Presets`. Read `README.md` and `src/settings.rs` for storage and fallback behavior.

## Current focus

**Single-process RAM.** The optional `Hardware/RedlineRam.dll` runs inside Redline.
The page keeps read-only slot detection, on-screen editing and local presets.
Only the protected installed sign-in task enables the v3 RAM transport.
Never change shared driver permissions, add a service or prompt at runtime.
[RAM evidence](../modular/RAM_MODULE_REPORT.md)

**Astra.** Main includes the earlier modular work at `28476f4`.
Work on astra only. Keep the working release and hardware untouched until
the owner requests testing. [Current fixes and checks](../audits/15-astra.md)

**Motherboard.** Runtime logo and header 3 independence was verified on earlier builds. The automatic Off release still showed rainbow at POST. Current development has a separate opt-in [static boot test](../handoffs/05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial). No automatic controller save, no live result yet. [Motherboard module guide](../modular/MODULE_GUIDE.md#motherboard-module)

**Cooling.** Windows Restart passed with the saved six-fan **35%** plan. Redline logged the first Commander acknowledgement about three seconds after launch, the saved plan matched the baseline, and the user confirmed prompt application. A separate full shutdown and power-on, individual pump LED mapping, and Commander firmware writes are deferred.

## Current milestones

- The lighting editor should use the same swatch and color picker for System, Keyboard, Mouse, and Mousepad. Preview color changes live. **Save and apply** uses one bottom-right button across editors. A successful save shows **Saved!** for two seconds, while page status reports validation and hardware results. Cooling numeric inputs use the native insertion caret and a focus outline. The user removed Shared lighting and named the System lighting tab **Mobo Lighting**. Legacy presets may still contain a brightness or cooler-lighting setting.
- Aura firmware can use different channel IDs for effect selection and direct RGB. Keep those IDs separate and select them using the controller firmware. A header with no reliable occupancy data should read **Unknown**. Validate that a physical ARGB header and the onboard logo can be controlled independently before calling this fixed on hardware. System lighting at Windows sign-in is separate from persistent firmware lighting. Leave broad boot and shutdown persistence until the rest of the application is stable. [Aura channel reference](https://github.com/CalcProgrammer1/OpenRGB/blob/master/Controllers/AsusAuraUSBController/AsusAuraUSBController/AsusAuraMainboardController.cpp)
- Treat vendor apps overwriting Redline as an ownership conflict. The user removed Synapse, Armoury Crate, and iCUE before the current Cooling tests. Leave vendor installations and startup settings as the user configured them. Test the Naga and mousepad colors without competing writers.
- Firmware owns the Virtuoso SE mic button by default. The owner approved saving the wireless LED choice in the headset profile. Only an enabled preference or a manual selection can start a fresh verified session. Do not serialize mute state or the crash receipt. External preset import keeps local consent. See the [mic test](../audits/15-astra.md#wireless-microphone). Both receiver and wired-headset identity queries passed with the two devices plugged in. `Redline.exe check-receiver` verifies the attached identities and checks for an existing wireless link. Prefer wireless audio for ordinary usage. The audio endpoint selector can disambiguate the headset when Windows exposes both transports. Before writing pairing credentials, validate the exact pairing transaction and prove recovery on both endpoints. Keyboard Bragi pairing is protocol research and cannot substitute for a headset capture. The mic boost uses a separate capture APO with gain that preserves silence. Test registration, recording-level gain, and the physical mute on a real headset. [Virtuoso USB research](https://github.com/AlejandroSocas/VirtuosoControl/blob/main/virtuoso_control.py)
- RAM Lighting edits four six-LED slots. Ordinary Save preset confirms local files only. Scheduled administrator mode queues a hardware frame after saving. check-ram-driver exits 1 without opening a device. Setup includes the RAM DLL only with RAM selected. Full RAM packages include the startup script and pinned SMBus module with source, plus signed PawnIO Setup 2.2.0 in the bundle only. Preserve existing registrations, including Flydigi. Install only when absent on supported AMD systems with both RAM and RAM startup selected. Full Setup offers an unchecked Enable RAM startup option using the installation approval. Settings remains a later opt-in. Verify one prompt and automatic transfer in a disposable session before rollout. Keep older packages out of deployment.
- Pump Lighting shows the full AIO layout. The default has 29 addresses including the center, inner eight, outer twelve and eight additional points. The module also supports a 24-point map. There is no extra-address switch. The reported 29-channel topology is verified read-only. Confirm LED position and frame writes visually with a supported cooling session during official testing. Frames remain restricted to pump-only RGB layouts until fan lighting can be preserved.
- The wireless headset tray gauge uses a charge-colored fill and a red outline and terminal. Hover shows the percentage and charging status. The regular Redline build has a Rust Windows playback EQ. The private build is intended to use the upstream Equalizer APO C++ playback engine. Verify wireless output and physical mute on a connected headset. Keep all playback EQ registration away from microphone capture.
- The regular Redline Setup can install Redline's native audio library and both of its Windows APO registrations when the headset is selected. Astra installs no RAM driver. In beta, Setup checks both identified Virtuoso SE playback outputs, receiver first. It preserves other vendors’ effect slots. For a headset connected later, Save and apply can request the Windows permission needed to connect its endpoint. The private installer and its C++ effect need their own setup, repair and uninstall validation. Playback EQ and microphone boost are separate effects. Keep firmware mute as the default.
- Mobo Lighting has a single Windows color editor. System presets retain the running logo and ARGB colors and header counts.
- Game Profiles discovers executables in the active Windows session only when the picker opens. Existing saved programs can be edited while closed. The System tabs run Mobo Lighting, Pump lighting, RAM lighting, then Cooling. Both LED maps support drag selection with Ctrl to add to the current selection.
- The headset EQ imports Equalizer APO peaking and center-frequency shelf presets with Q values. It includes RTINGS parametric and fixed-band AutoEq options and a gentler variation for the Virtuoso SE. Measure real playback after installing the selected audio engine.
- Cooling passed live Fixed % changes and firmware return. Preserve the coolant, RPM, and recovery safeguards when testing Fixed RPM and custom curves later. Motherboard fan-header control is out of scope.
- Validate onboard mouse changes with identity, backups, readback, and recovery. Keyboard onboard writes and other firmware-level persistence need separate verification. Finish by checking resize behavior, tray icon rendering, and idle memory in a release build.

## Module completion requirement

- Every installed module must automatically load and apply its last saved profile when Redline launches, including Windows sign-in with the editor hidden. Verify an actual applied setting after relaunch. A matching preset in the UI or a file on disk alone is insufficient.
- Validate the profile and match it to supported, connected hardware. Test startup with the module omitted, the device unavailable, and the profile absent or invalid. Keep the startup path independent of editor controls and vendor software.
- Explain which saved settings are applied by Redline and which can persist in device memory. Verify firmware readback, recovery, and operation after Redline exits before marking an onboard profile complete. Treat power-cycle persistence as a separate check.

## Pending implementation

Follow the [current work order](#current-work-order). Test the regular headset package first. Private installer validation is separate. Push source and handoff updates after each verified milestone. Keep private installer artifacts, third-party binaries, personal hardware inventory, and device recovery data out of GitHub. Leave iCUE, Synapse, Armoury Crate, and their startup settings alone.

### Private audio installer validation

- [x] Add a local private Setup build with the upstream Equalizer APO playback engine and its five dependency DLLs. The bundle excludes the upstream editors and Device Selector and registers the post-mix playback class and a separate Redline mic-boost class. The regular package retains its Rust playback and capture effects.
- [x] Add Virtuoso SE playback-only binding and a journal of slots Redline claims. Setup tries to bind when the output is present. **Save and apply** can connect it later and asks Windows permission before writing the protected engine configuration. The helper reparses the bounded EQ values and rechecks the playback endpoint.
- [ ] Test a clean install, repair, upgrade, and uninstall on isolated Windows first. Include an absent headset, an occupied effect slot, and a separate existing Equalizer APO registration. Verify that no other vendor effects, apps, or startup settings change.
- [ ] Verify the opt-in unsigned audio setting, including existing enabled and explicitly disabled states and removal if Setup introduced the setting. The option is unchecked by default. Enabling unsigned Windows effects may affect protected playback. The vendor apps and physical mute should stay in place. [Upstream installation requirements](https://sourceforge.net/p/equalizerapo/wiki/Developer%20documentation/) · [Microsoft APO implementation guidance](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/implementing-audio-processing-objects)
- [ ] Verify wireless EQ, Windows Sonic with stereo and an actively spatial game, and physical mic mute using the checklist below. Package inspection and automated tests do not demonstrate live audio processing.

Packaging investigation found the official 64-bit Equalizer APO 1.4.2 release, confirmed its published SHA-256, and extracted its runtime for offline inspection. The playback DLL imports `fftw3f.dll`, `sndfile.dll`, `msvcp140.dll`, `vcruntime140.dll`, and `vcruntime140_1.dll` in addition to Windows libraries. Local dependency files are cached under the ignored `target/private-audio/dependencies` folder. No installer was run. [Official Equalizer APO release files](https://sourceforge.net/projects/equalizerapo/files/1.4.2/)

Build locally with `build.cmd` and `package-installer.ps1 -PrivateAudio` plus the normal WiX arguments. The private file is `target/private-audio/setup/Redline-Private-Audio-Setup.exe`. `private-audio-assets.ps1` checks the download hashes and extracts the six DLLs without running the upstream installer. The public Rust bundle still builds without the switch. Keep both private dependencies and generated artifacts out of Git.

### Hardware modules second

Use the [hardware module guide](../modular/MODULE_GUIDE.md) for model replacement,
ABI and package checks, and example tasks.

The Commander DLL owns the current controller session. The AIO RGB editor is independently replaceable through its own module. Commander owns attached-fan control and telemetry and reports attachment RGB counts. Cooling refreshes sensors automatically while its page is visible, including with iCUE closed. Each temporary firmware-mode read verifies the return to firmware, and its live history continues as new samples arrive. See [modular START](../modular/START.md).

- [x] Verify Aura editor selection, missing or mismatched DLLs, partial board layouts and scoped saves offline. Use the [matching board module](../modular/CONTRACT.md#motherboard-editor).
- [ ] Finish Mobo Lighting verification on physical headers 1 and 2 and in an installation with Aura omitted. Logo and header 3 runtime isolation passed. Shutdown retention for the logo passed in the app. Custom pre-Windows color remains unsupported by the tested sequence.
- [ ] Verify each installer choice physically controls which module, driver, and audio payloads land on disk. Test a minimal installation, repair, upgrade, uninstall, and the complete portable folder. Use `list-modules` and inspect actual files. Measure installed size, tray memory, idle CPU, and memory after reopening and closing the editor.

### Queued headset UI and hardware work

- [ ] Verify both logo previews against the headset, the live picker and
  shared brightness. Check visible and hidden active mic states and mute.
  Use a disposable profile for the new optional fifth field. The held beta
  and daily build do not understand it.

- [ ] **Wireless first.** Owner reports EQ works only with USB plugged in. First verify playback over the receiver with the USB audio endpoint disabled. Treat charging over USB separately from wired operation. Detect genuine USB mode, use the same saved settings, and return to wireless automatically. EQ must never restore an unmute or enable software mute. Track both audio engines and test the connection matrix in the [Astra audit](../audits/15-astra.md#wireless-and-wired-headset-follow-up).

- [x] **Headset > Device.** Remove the minutes-of-inactivity field and label. Keep the Sleep mode switch and preserve the device's existing timeout when toggling it. Account for existing saved settings when simplifying the controls. (Done: field, label, id, and parse/validation removed; save writes `(checked, existing minutes)`; sleep minutes were never persisted, so no migration was needed.)
- [ ] **Headset > Device.** Test Choose color and Hide active mic LED per [Astra](../audits/15-astra.md#wireless-microphone). Firmware owns mute outside this session.
- [ ] Finish native receiver pairing after validating the exact transaction and a recovery path. Retain the current wireless pairing during read-only checks. Verify native mic boost on a recording and investigate device mic LED behavior and firmware voice prompts independently of Redline's own notifications.

### Remaining device and release checks

- [ ] Complete the official interface and profile checks below, including page alignment, responsive resizing, icon rendering, Close to Tray, sign-in, and shareable presets. Review the UI with the user before starting live tests.
- [ ] Test native mouse and mousepad lighting ownership, mouse DPI and remap recovery, and game-scoped macros. Finish any new keyboard onboard-memory writes only after a known-device backup, readback, and recovery path exists.
- [ ] Finish live RAM slot mapping and LED tests. Deferred Cooling work includes Fixed RPM, custom curves, additional recovery scenarios, and detailed pump LED mapping and shared-stream behavior.
- [x] Remove the separate motherboard shutdown profile. Keep runtime preview and save independent from the new optional static boot trial.
## Latest portable validation

- **Historical RAM comparison.** GitHub main was fast-forwarded to 677cca1. Binho's
  static RGB sequence restored DIMM 1's center lighting, and the user
  confirmed the regular editor applied red. The previous and merged main
  builds hit Windows access denied before sending any RAM commands.
  That older installer skipped its driver because PawnIO was already
  registered by another product. Current Setup includes no RAM driver. The single-process build passed 137 serial
  workspace tests and the Windows module UI and AIO diagnostics. Its
  normal-session driver check verified the signed module and failed before
  any SMBus commands. Standard-session hardware apply and preview remain
  blocked. [RAM module report](../modular/RAM_MODULE_REPORT.md)

- **Fresh settings.** After the user deletes Documents/Redline, the next
  launch creates a valid empty runtime lighting profile and all 17 starter
  presets in the Presets folder. On later launches, Redline recreates individual
  missing presets from current settings and preserves existing presets.
  For a legacy-only backup, the startup repair seeds from that backup. The
  runtime profile is internal and the Presets folder holds the shareable
  files. Release `8a843d3` passed 119 enabled tests and both module
  diagnostics. A temporary folder test verified creation and single-file repair.
  [Preset research](../audits/12-preset-creation.md)

- **Motherboard dark boot.** The user verified the logo and ARGB header 3
  stayed dark during shutdown and power-on with the normal-bank Off test.
  Redline restored their running colors at sign-in. The release removes the
  separate shutdown editor and accepts legacy backups and System presets
  while ignoring the old shutdown color. GNU release validation passed all
  116 enabled tests and both module diagnostics. The portable ZIP matched
  the release binaries. The controller accepted dark boot and Redline
  immediately reapplied the running colors in the live setup test. This
  release configures the policy automatically and records the completed setup
  per controller. Retest the full power cycle and verify headers 1 and 2 when
  in use.

- **Audit follow-up.** Cooling shows live history for Pump and Coolant even if
  a Preview command is queued. Lighting Save and apply stops on an unreadable
  shared profile and leaves it in place. The Windows GNU release, 114 workspace
  tests (6 ignored), and both module diagnostics passed. Cooling reconnect and
  Git worktree recovery remain separate follow-ups.

- **One-click Cooling in `0dc6803`.** Save and apply saves and starts or updates fan control directly. The GNU portable build, 111 enabled workspace tests, and the module UI probe passed. The later Windows Restart check used the existing startup executable with Cooling profile replay.

- The Commander now starts a saved Cooling plan at Redline launch or Windows sign-in, without opening the editor. The real hidden sign-in command tested with vendor software absent applied the saved Fixed % plan and the controller acknowledged its first fan write. The saved plan file stayed byte-for-byte unchanged. Automatic startup is scoped to one compatible controller with a matching saved entry. Use firmware pauses automatic control for the current run.
- **Cooling firmware decision.** Keep the saved plan under Redline control at launch. The user deferred Commander firmware writes. In the last read-only check, Commander ST 2.0.19 was in fixed-duty mode with 70% stored for the fans. The read-only probe restored firmware ownership. It found the expected curve response type at selector 0x62, with zeros in the returned curve data, and a different response type at 0x64. These reads establish what the controller reports. Firmware curve execution, recovery, and cold-power retention remain unverified. [Commander protocol](https://github.com/liquidctl/liquidctl/blob/main/docs/developer/protocol/commander_core.md) · [Commander ST firmware research](https://github.com/liquidctl/liquidctl/pull/886)

- With iCUE closed, Redline showed six fan RPMs, pump RPM, and coolant temperature automatically. Using **Save and apply**, Fan 1 rose from about 850 RPM at 40% to 1,631–1,638 RPM at 80%, then fell after restoring 40%. The Commander acknowledged a temporary blue pump frame while the other fans and pump continued reporting. **Use firmware** verified the handoff, ended Redline fan control, and resumed automatic readings. Physical pump color and LED positions still need an in-person check.
- Cooling was exercised on the desktop at 1,507 × 1,004 and maximized at 2,560 × 1,380. Returning from Pump Lighting exposed an editor overlay caused by saved-plan seeding running after the editor became visible. The fix restores consistent graph and editor states and removes the elapsed-time label. The final GNU release, 109 enabled tests, and the AIO and Cooling UI probes passed. The Cooling probe includes a compact 780 × 540 window, plan import, Fixed % editing and export, and Save and apply dispatch. The refreshed release is in `target/release`. The standard and private installers were not rebuilt in this pass.
- The GNU release build and 108 automated tests passed (6 ignored). The hardware-free Commander dashboard check passed. Extracted standard Setup and the portable archive and confirmed each Commander payload matched the release DLL by SHA-256. Both Setup variants built after fixing synchronous audio export. The installers were not run.

- The receiver check verified an existing wireless link without a wired audio session. A controlled Virtuoso SE pairing trace and a recovery test are still needed. Keep pairing data out of the repository.
- The old portable ZIP checked the signed module before failing the driver open. Standard Astra never opens PawnIO. Verify local presets with the matching RAM DLL. Test the optional privileged transport separately.

## Official test checklist

Use this checklist when the release candidate is ready for live testing. **Solo** means the user can run the check from Redline or normal Windows controls. **Together** means we should review the baseline and results together, especially before touching device memory or cooling. For each check, record pass, fail, blocked, or not applicable, plus the Redline build, Windows version, connection mode, and relevant log excerpt. Keep serial numbers, pairing data, and personal paths out of Git.

### Before the official session

- [x] **Offline build review for `0028fee`.** [Evidence](../audits/16-offline-hardening.md#6-installer-and-release). Repeat for any new candidate. Run the locked Rust tests, build the release EXE, and rebuild the setup and portable ZIP from that same EXE. For current builds check the [conditional RAM prerequisite](../audits/19-admin-ram-startup.md#packaging), both headset effect registrations, and the attach and cleanup actions. Record package inspection and live installation as separate results.
- [ ] **Together.** Save the current Redline profile and copy the Redline settings and presets folder to a private recovery location. Record any existing PawnIO installation, current vendor app startup states, current headset audio endpoints and mute behavior, and the cooling controller's idle readings.
- [ ] **Together.** Confirm the initial pass leaves iCUE, Synapse, and Armoury Crate installed with their startup settings intact. If a vendor app takes control of a device, record which setting gets overwritten. Only pause a specific competing app for an isolated check once the user agrees. Restore it afterward.

### One-run setup, repair, and uninstall

- [ ] **Together.** In a clean test environment select only RAM. Confirm
  `ram.module` and `RedlineRam.dll` are installed. Save and reopen a 24-color
  preset. Remove the feature, confirm the page and DLL are absent, then
  restore it and verify the preset survived. No driver or service should appear.

- [ ] **Together. Primary acceptance test.** With a supported AMD system and the wireless headset connected, run only `Redline-Setup.exe`. Complete any restart requested by setup and open Redline from Start. Verify Setup leaves any shared driver unchanged. The same setup run registers playback EQ and mic boost and links them to the active headset endpoints. Compare vendor apps and startup states before and after. Press the physical mic mute button and verify silence in a recording, then unmute and verify the signal returns.
- [ ] **Together.** From a normal Windows terminal run `& "$env:ProgramFiles\Redline\Redline.exe" check-ram-driver`. Expect a diagnostic explaining administrator sign-in without driver access. Run the same executable with `check-headset-audio` and verify both effects report registered and linked. These are read-only diagnostics. Complete the RAM and headset behavior checks below before marking the one-run test passed.
- [ ] **Together.** Verify a clean installation does not add any shared driver. Use a spare machine or isolated Windows test environment if the daily-use PC already has the driver. With the headset absent, setup should finish and register the effects. Connecting the headset later should let **Save and apply** connect the endpoint from within Redline.
- [ ] **Together.** Try upgrading and repairing on a test installation. Existing profiles and startup choices remain available, the Start shortcut launches the correct build, and the newer audio library registers. Confirm uninstall removes Redline's installed app and owned audio bindings while normal headset audio, the physical mute, vendor apps, saved profiles, and the shared PawnIO driver remain available.
- [ ] **Solo.** Extract the full portable ZIP into its own folder and open `Redline.exe`. Verify the UI and existing settings open. Confirm the setup and portable builds display the same feature set. If Windows or the driver blocks a feature, record the exact message.

### Interface, profiles, and background use

- [ ] **Solo.** Open every page and subpage, including Settings through the gear. Verify the selected tab is highlighted when entering a section. Check the title-bar, taskbar, tray, and headset gauge icons.
- [ ] **Solo.** Resize from compact to wide, maximize, and restore. Try both normal and increased Windows display scaling. Confirm text, dropdown arrows, checkboxes, tooltips, and buttons fit. Watch the keyboard, mouse image, and cooling graphs for flicker, sudden size changes, or displaced text.
- [ ] **Solo.** Try the color wheel, RGB and hex input, cancel and reopen, and live preview on compatible hardware. Check that **Save and apply** confirms the result and persists the selected page after reopening Redline.
- [ ] **Solo.** Use **Save Profile**, verify the confirmation and separate shareable files under Documents > Redline > Presets, change settings, then use **Load Profile**. Import one preset and verify only its intended category changes. On an isolated copy, test a legacy preset and a malformed preset. Use `check-storage` and verify the Logs folder and clear error messages if Windows blocks storage.
- [ ] **Solo.** Test Close to Tray both on and off. Reopen from the tray, exit from the tray, and toggle Launch at startup. Sign out and back in to confirm Windows starts Redline according to its setting and vendor startup entries stay as they were.
- [ ] **Together.** Measure RAM and CPU after opening the editor, after closing it to the tray, and after several reopen cycles. Verify hotkeys and macros still respond in the tray. Repeat after sleep and wake and watch for duplicate processes or persistent resource growth.

### Keyboard, mouse, mousepad, and automation

- [ ] **Solo.** On the keyboard, start a drag in the empty gutter from multiple corners. Select individual keys, drag over multiple keys, add to the selection with Ctrl, and check the Profile key and number pad stay readable at compact size. Try both uniform and per-key lighting. Save and reopen distinct local profiles.
- [ ] **Together.** Verify **Use onboard lighting** and the keyboard's physical Profile key restore or select its existing onboard settings. Treat new keyboard onboard writes as pending until backup, readback, and recovery are verified.
- [ ] **Solo.** On Mouse > DPI, try each profile count from one through five. Exactly that many rows and active choices appear. Verify hidden values return when the count increases, the active profile stays valid when the count shrinks, and previous and next wrap using only the enabled profiles. A single profile should stay put. Verify equal X and Y values.
- [ ] **Together.** Test both ordinary software DPI hotkeys and the verified DPI-only replacement pair. Use a harmless test window to check that replaced buttons switch DPI without sending their previous action. Confirm the primary-display DPI notification shows the correct number, updates rapidly, and disappears after a short time. Shrink the profile count with the onboard pair active, then verify firmware cycling and Restore recover the original mappings and stages.
- [ ] **Solo.** Test the physical button map, input identification, shortcut assignment, and switching among mouse profiles. Set different colors on Mouse and Mousepad, confirm each device responds independently, then unplug and reconnect one device to verify detection and recovery.
- [ ] **Solo.** Start with an empty macro list on a clean test profile. Add, edit, and delete multiple named macros. Record into a harmless editor, reorder steps, and verify key presses, releases, mouse inputs, text and millisecond delays. Trigger from a keyboard key and a mouse button. Test repeat while held, emergency stop, and release of held inputs when playback stops.
- [ ] **Solo.** Launch a test program and select it from the running-program picker. Save the game profile, close the program, then verify the saved profile remains editable. Scope a macro to the same program. Switch focus between it and the desktop. Confirm the correct bindings, macro, DPI, and lighting activate and the desktop settings return. Check that cooling stays on its current plan.

### Headset

- [ ] **Together.** Verify actual playback using an obvious EQ curve and bypass at a comfortable level. Load the built-in Virtuoso AutoEq preset and import a compatible text preset. Check that filter count, preamp and graph match and the preset survives a restart. Record the same phrase with mic boost at zero and a nonzero value. Check that Windows volume, default device selection, and other audio devices remain as expected.
- [ ] **Together.** Verify the physical mic button before and after EQ and mic boost, with Redline open, in the tray, and exited. The microphone stays silent when physically muted and resumes when unmuted. Test after a wireless reconnect and sleep or wake. Test wired audio only for a separate validation case if the user agrees.
- [ ] **Solo.** Confirm wireless battery readings, charging status, red terminal outline, percentage on hover, and low-battery alerts. Verify the gauge disappears when the wireless headset disconnects and returns when it reconnects. The queued Device-page update landed (minutes field removed); verify the Sleep mode switch keeps its existing timeout without displaying a minutes field. Check firmware-controlled logo brightness.
- [ ] **Together.** After a firmware-safe logo color path is verified, pick a logo color under the Device-page brightness slider. Check the visible color, brightness, saved setting, and physical mute and unmute after a wireless reconnect.
- [ ] **Together.** Run `check-receiver` to verify the existing wireless link. Native receiver re-pairing is a separate, pending recovery test. Keep the current pairing intact until the protocol and recovery procedure are validated and the user agrees to that test.

### System lighting and cooling

- [x] **Together.** On portable build `9785ae3`, verify reversible live fan duty, acknowledge a pump RGB frame while fan control remains active, and verify that the **Use firmware** backend returns the controller to firmware mode.
- [x] **Together.** With iCUE closed, verify automatic Cooling telemetry, a live Fixed % change from **Save and apply**, controller acknowledgement of the pump frame while fans run, and the **Use firmware** button.
- [ ] **Together.** Verify tray exit and installer module-selection combinations. Review live resize across display scaling settings. Individual pump LED mapping is deferred.

- [ ] **Together.** Test physical ARGB headers 1 and 2 using distinct colors. Header 3 and the motherboard logo already passed a two-way live isolation check. Verify **Connected** only when Aura positively reports occupancy. The active header 3 reported **Unknown**.
- [ ] **Together.** Confirm RAM lists four editable slots and shows physical occupancy correctly. Save and reload all 24 colors. After separate approval, run the [administrator startup and RAM checks](../audits/19-admin-ram-startup.md#offline-verification-and-remaining-gates).
- [ ] **Together.** Verify the center and rings against the physical pump. Identify which of the eight additional points are visible. Keep any unverified addresses labeled in the test notes. Verify changing pump lighting leaves pump speed alone. On a shared RGB stream, check that Redline preserves fan lighting and reports when it cannot safely apply the pump preset.
- [ ] **Deferred.** Verify Fixed RPM and custom curve behavior with a conservative plan. Live fan channels, pump RPM, coolant, and the Fixed % response already passed. Confirm the intended fan responds and pump output remains stable.
- [x] **Together.** Verify the saved 35% plan after Windows Restart. Confirmed a new boot, the sign-in Redline process, the first acknowledged Commander write, and the unchanged plan. The user confirmed prompt application.
- [ ] **Deferred.** Verify the same startup behavior after a separate full shutdown and power-on. **Use firmware** previously passed live. Onboard writes and sleep and wake checks are deferred.

### Motherboard boot and shutdown lighting

- [x] **Together.** Confirm both zones start rainbow before Windows using BIOS Setup. The BIOS setting that turns Aura off kept both zones dark even while Redline was running, so the user restored Aura On.
- [x] **Together.** Confirm the normal-bank Off test. The logo and header 3 stayed dark when off and during power-on. Redline restored both when it launched in Windows. An explicit shutdown logo color in the same commit still left the LEDs off at shutdown. The user chose dark shutdown instead of further shutdown-color tests.
- [x] **Together.** Check the automatic dark-boot release. The board stayed dark while off and cycled rainbow on both power-on and Restart.
- [ ] **Together, after approval.** Check temporary logo and header 3 static colors on Restart and cold power-on. Follow the trial protocol. Record off-state separately. Leave memory untouched unless specifically authorized. Headers 1 and 2 still need physical confirmation.

## Hardware modules and installer

See the [current replacement boundaries](../modular/PROGRESS.md#replacement-status) for what ships separately and what still requires a host change.

Keep common settings, tray, input, and editor code in the Rust executable. Give each hardware family its own discovery and protocol implementation. Preserve existing profile formats, device recovery files, and Windows endpoint IDs when changing a backend.

- `hardware/catalog.txt` is the list of supported installer choices. Each key matches `Device::id` in `src/hardware.rs`. Keep an existing key stable while supporting compatible replacements in the same module. Add a new key when two hardware models need to coexist as independent choices.
- `package-installer.ps1` generates the WiX checkboxes, MSI feature entries, and marker files from the catalog. The choices default to selected so a disconnected device can still be included. Setup writes `Hardware/catalog-v1` and a `Hardware/<id>.module` marker for each selected feature. An installed app uses those markers to gate hardware pages and access. Earlier portable builds with no catalog file use the all-enabled convention. The RAM selection installs `RedlineRam.dll` and gates its page. Redline's headset payload is selected separately.
- Firefly V2 and K70 each have a Rust DLL built by `build.cmd`. `src/hardware.rs` loads them by absolute path and unloads them after probing or writing. The installed package includes each DLL only when selected. Portable builds need the adjacent `Hardware` folder. The Firefly C ABI, `redline_firefly_v1`, takes a 32-bit operation, RGB in the three low little-endian bytes, and a caller-owned bounded UTF-8 error buffer. Operation 0 opens the matching interface and operation 1 sends a solid color. The K70 C ABI, `redline_keyboard_v1`, uses an input pointer and byte length. Operation 0 opens its lighting interface, operation 1 sends a 432-byte RGB frame, and operation 2 gives the existing firmware lighting control. Zero signals success. Change the exported version if the binary contract changes. The Windows host requires the matching Firefly DLL. The keyboard and mousepad editors each use op 32 of their own DLL for offline metadata. The Firefly adapter lives in `src/hardware/firefly.rs`.
- Commander, K70, Firefly, Aura, Naga, Headset, RAM and AIO ship as independent hardware DLLs. Commander ships as one file shared by the Pump and Cooling selections. Pump and fan writes share its single session. Naga owns HID, model data, stage packing, assignment rules and recovery packet validation. Redline coordinates backups, serial matching, rollback and Windows hotkeys. The headset DLL owns HID, model limits, audio device recognition and bundled correction presets. Windows audio, user consent, profile storage and EQ processing stay with the host and audio components. See the [module ABI](../modular/CONTRACT.md).
- Backend tests should start with identity matching and fixture-based protocol validation. Use read-only hardware probes before approving active writes. Compare the new build against `list-modules` and verify that every omitted module stays inactive with existing presets and with Redline in the tray. A future loader should retain the Firefly approach of loading only on demand.

### Replacement prompts

- **Motherboard.** “Add a backend for my new motherboard using its exact controller identity and documented zone map. Start in the `hardware/aura` DLL crate and its host wrapper `src/hardware/aura.rs`. Keep board-logo, addressable-header, and firmware writes independent. Report only verified header occupancy. Prove the new board and external LED headers are independently addressable.”
- **Pump lighting.** “Start in `hardware/aio/src/lib.rs` and the worked AIO example in the module guide. Verify the physical LED order, use a distinct model ID for incompatible presets, and preserve the shared Commander session for compatible devices.”
- **RAM.** “Add a backend for this exact DIMM kit. Use the [RAM replacement guide](../modular/MODULE_GUIDE.md#ram-module) and hardware/ram Rust crate. Keep the host bridge in src/window/ram_bridge.rs. Verify vendor, address, slot, LED identity, and the signed-driver requirements. Keep missing slots editable offline. Verify a single LED on each occupied slot and preserve read-only access for unsupported combinations.”
- **Cooling.** “Start in `hardware/commander` for Commander hardware and use the module ABI for host calls. Verify RPM, coolant, and pump channels, startup replay, and safe firmware return. Keep the AIO RGB model separate.”
- **Keyboard.** “Use `hardware/keyboard` as the backend DLL template and add the physical layout in `src/window/panels.rs`. Keep RGB IDs distinct from key order. Preserve marquee selection and local presets. Leave onboard-memory writes disabled until a device-specific backup, readback, and rollback path has been demonstrated.”
- **Mouse.** "Use the [Naga contract](../modular/CONTRACT.md#12-naga) and replacement guide. Implement the exact USB collection, descriptor, map, preview and profile plans in the mouse DLL. Keep raw input, serial-bound backups, rollback, file storage and shared controls in the host. Never reuse backups across models. Test a mouse-only install, omission, malformed descriptors, profile limits, remaps and recovery offline. Wait for permission before connecting to hardware."
- **Mousepad.** "Follow the [mousepad replacement guide](../modular/MODULE_GUIDE.md#mousepad-module). Replace the device identity, protocol, labels and preview layers inside `hardware/firefly`. Preserve the single-color preset slot, selection marker and both ABI exports. Verify the editor works without the mouse DLL, unavailable layouts block edits and unrelated profiles survive. Test offline first and wait for permission to touch hardware."
- **Headset.** “Follow the [headset contract](../modular/CONTRACT.md#offline-headset-operations). Implement model limits, transport identification, compatible presets and HID in the module. Keep Windows audio targeting in the host. Preserve firmware mute by default and explicit wireless LED consent. Test conflicting identities, missing modules, physical button recovery and startup replay separately.”

### Headset playback and Windows Sonic

- When Windows already has the upstream Equalizer APO C++ engine registered, `src/window/headset/eq/equalizer_apo.rs` checks the Virtuoso SE output's post-mix binding. It adds a marked, GUID-scoped block to the engine's existing configuration and bypasses Redline's backup playback effect. Windows needs the engine installed and linked first. The regular Redline package still includes Redline's Rust playback effect as a fallback. Keep third-party engine binaries out of the public repository. The same AutoEq measurement supplies the exact parametric and fixed-band versions. Gentle correction scales the gains and preamp to 65%.
- Windows Sonic lives at **Headset > Audio**. The native setter is limited to validated Windows builds. Other builds open the headset-specific Windows Settings page. The read-only probe on Windows build 26300 reported Sonic available and off. During official testing, switch Sonic on and off in Redline, verify Windows reports the same change on the Virtuoso SE output, and verify physical mic mute in a separate recording.
- [ ] **Together. EQ with Sonic.** Save the current preset first. With the headset in wireless mode, use a temporary preset with a clearly audible cut such as a −12 dB preamp. Check the change separately with stereo audio and a game that actively renders spatial audio. Repeat with Sonic off and on, then restore the preset. Record which paths retain the EQ. An open upstream report describes spatial content bypassing Equalizer APO while stereo EQ continued to work. [Equalizer APO issue #323](https://sourceforge.net/p/equalizerapo/tickets/323/)

## Session log

### AIO RGB and firmware-owned Cooling

- Added independent AIO packaging, model-aware presets, and a replacement guide. Added Commander attachment snapshots and a firmware-aware Cooling view. The live iCUE-off snapshot returned firmware ownership without changing fan duty or LEDs. The Commander-only selection keeps read-only pump and coolant inputs for safety. Fan RGB writes remain gated because the connected unit reported only a dedicated pump RGB stream.

### Live Commander validation

- The six fans responded to 55% → 80% → 55% duty, the 29-channel pump RGB frame was acknowledged during active fan control, and firmware mode was confirmed after both runs. No saved profiles or firmware presets were changed. See the current validation above for the later desktop UI and bounded firmware-mode telemetry checks. [Validation log](../modular/PROGRESS.md#validation-log)

### Shared Commander hardware transport

- The host uses the DLL for discovery, sensor reads, fan plan control, and pump RGB. The DLL stays loaded during a running fan session and joins its worker on stop. Existing plan keys and paired packaging are preserved. No vendor applications or startup settings changed. Follow the connected-controller checklist before marking live hardware behavior verified.


### Commander dashboard and Setup milestone

- Lazy Cooling DLL activation, reentrant paint handling, draft import, and live reading forwarding landed. Save and apply still uses the common host controller session. Standard and private Setup both package successfully. The standard Setup's embedded MSI has one Commander DLL shared only by the Pump and Cooling features. The attached-device control and physical installation checks remain pending.

### 2026-12-15 — Task 6 follow-ups: hub-presence hotfix, workspace-ownership docs, first-paint freeze WIP

- `099658f`: bridge-armed Cooling showed "No supported USB fan controller detected." forever — the hidden native page never ran detection, so op 16 always got hub flag 1. Host now kicks `cooling.detect_async()` on Cooling entry via the bridge; `cooling::SCAN_DONE` re-hides leaked native widgets, re-shows the module with the fresh flag and re-arms the native retry/drain timer; `detect_async` is `pub`. Op-17 sample forwarding still not wired.
- `be4b89a` recorded the separate checkout and `%TEMP%` scratch directory.
- `7af4668` (WIP checkpoint, pushed): first-paint freeze diagnosis in progress. Two defects fixed — missing `WS_CHILD` on all 30 module controls (`hardware/commander/src/ui.rs`, six creation sites) and a host-injected `page_id` in the op 21/22 framing (`src/window/commander_bridge.rs`) removed per CONTRACT §10. The app now reaches `ui::paint` but freezes on the first Cooling paint; temporary dbg probes are committed scaffolding to strip before the final commit. Diagnosis plan + decision table: `docs/modular/PROGRESS.md` validation log.


### 2026-12-15 — Host bridge: the Cooling page runs from `RedlineCommander.dll`

- New `src/window/commander_bridge.rs` on top of the task-5 module port: the
  host loads the Commander DLL (module bit 3, nav 173), creates the page
  (op 15, profile dir always NUL-terminated), arms one 250 ms `SetTimer`
  with the id from op 14 (the module never self-arms), and forwards
  WM_TIMER→17, WM_PAINT→21, WM_DRAWITEM→22 (module id block
  `0x1000..=0x103F` via `owns_command`), WM_COMMAND→18, WM_SIZE→19; nav
  show/hide (op 3), scan ticks, and session start/stop (ops 4/5) mirror the
  native page. The native cooling paint/handle/tick remain the fallback
  while the bridge is disarmed — nothing is committed yet.
- ABI reconciled against the module's op table (op 4 layout, ops 5/11 empty
  inputs, op 15 NUL-terminated dir, op 18 `u32` command id, op 22 raw
  `item_state`); `controls::notice` made `pub` in `src/window/cooling.rs`;
  one module test fixed. `window.rs` gained the `(w & 0xffff)` timer-id
  casts and `Bridge::new(window)`.
- Gate: `cargo +stable-x86_64-pc-windows-gnu check --workspace` clean (zero
  warnings); commander tests 31/31; `check-module-ui` exit 0 — must run with
  `CARGO_TARGET_DIR=target\build-cache` or the exe lands away from
  `Hardware\RedlineCommander.dll` (os error 126). Workspace tests and
  `build.cmd --windows-gnu` not re-run this session.
- Next: op-7 sensor samples into host detect/scan (`hub_present` still
  always false), on-screen verification pass, decide op 25 `ui_set_text`
  wiring for the status text, `panels::scale::percent` at module child
  creation/relayout, then the commit. Details: `docs/modular/PROGRESS.md`
  task 6.
### 2026-12-15 — Cooling plan editor in the module + ops 23–25 (step 5d complete)

- Completed the module side of the Cooling page port on top of `74529b5`
  (5d owner-draw cards/options): the planner's standard controls now exist in
  the DLL page — 6 point EDITs (`0x1029..=0x102E`), 2 fixed EDITs
  (`0x102F..=0x1030`), the RUN button (`0x1031`, owner-draw via op 22) and the
  five planner labels (`0x1032..=0x1036`), all created by op 15. `show`/
  `command`/`observe` mirror the host's `show_source`/`show_planner`/
  `apply_presence`/`show_editor`/`update_title`/tick visibility and status
  strings; EDIT fields seed from the plan once per page.
- New backend ops (CONTRACT §10, additive within v1): **23 `ui_export_plan`**
  (EDIT fields → draft plan bytes; validation failures return the host's exact
  `current_plan` messages), **24 `ui_import_plan`** (plan bytes → draft;
  source switch / saved-plan load), **25 `ui_set_text`** (host status text →
  detail/message label). The host's SAVE (write + op 6) and RUN (op 4) will
  consume these.
- Next: host forwarding of ops 16–22 so the ported page reaches the screen
  (on-screen verification), then the deferred fan-control rewiring.
- Gate: commander **31 passed / 0 failed** (+`read_plan_mirrors_host_current_plan`,
  RUN-button paint coverage, id-block assertions); workspace **107 passed /
  0 failed** (72 host + 2 aura + 31 commander + 1 keyboard + 1 ram, 6
  ignored); `build.cmd --windows-gnu` OK; `check-module-ui` passes (harness
  fixed by `4e33c27`).

### 2026-12-15 — Modular workstream: Commander DLL + host registry wiring + Cooling page port

- Started the modular work in a separate worktree, leaving the original build intact.
  Authoritative docs: `docs/modular/CONTRACT.md`
  + `docs/modular/PROGRESS.md` (task board, decisions D1–D11, validation log).
- Landed: `hardware/commander` DLL (backend ops 0–13; `ui_*` PoC ops 14–20;
  `Redline.exe check-module-ui` harness passes) and host wiring — nav/system pages/tab
  row/nav glyphs now read the `src/modules.rs` registry, zero behavior change.
  `build.cmd` now produces `RedlineCommander.dll`, but no production host path loads
  ops 0–13 yet.
- Full Cooling page port (task 5) module side is done across three commits:
  - **5a** (`8cca2e9`) — paint ABI ops 21–22 (`ui_paint`/`ui_paint_item`) + harness coverage.
  - **5b** (`20b0ba9`) — full Cooling page render: module-owned theme TTFs (Oxanium +
    Space Grotesk, `AddFontMemResourceEx`), ported `paint_page` (fan cards, preset/sensor
    panels, chart grid, live-history trace, planned-curve preview), owner-draw items.
  - **5c** (`53ff5c3`) — live sensor-session feed: `ui.rs::observe` (1:1 port of the host
    cooling tick) wired into the op-17 `ui_timer`; added `session::pump()`. The page paints
    from fed state but is **inert until the host forwards `WM_TIMER`/`WM_PAINT`** — zero
    behavior change by construction.
- Next: host forwarding of ops 17/21–22 so the ported Cooling page reaches the screen
  (needs on-screen verification), then the deferred fan-control rewiring (app calls the
  DLL session ops — held off; risky, needs hardware verification).
- Gate: commander **26 passed / 0 failed**; `build.cmd --windows-gnu` OK;
  `cargo build -p redline` clean (host compiles against the module `plan`/`wire` types).

### 2026-12-15 — Backend split merged (Aura + RAM DLLs) and Mobo pill repaint

- Merged the Aura/RAM backend split (merge commit `59f43d8`): `hardware/aura` and `hardware/ram` are independent workspace DLL crates (`RedlineAura.dll`, `RedlineRam.dll`) sharing the `redline_backend_v1` C ABI macro in `hardware/backend.rs`; host wrappers live in `src/hardware/aura.rs` and `src/hardware.rs`. `build.cmd`, `installer/redline.wxs`, `package-installer.ps1`, and `package-portable-test.ps1` carry both DLLs. Verified: `build.cmd --windows-gnu` builds all four DLLs and the executable; `cargo test --workspace --locked` passes with 0 failures.
- Fixed the Mobo Lighting status pill not repainting after a scan: `apply_scan` invalidates the field after `set_text` (`src/window.rs`), extended to the summary and availability rows. Verified with a pixel snapshot that the boot render matches the flipped state.
- Conflict note: the merge resolved `src/window.rs` by keeping the existing async `apply_scan`/`ScanOutcome` structure (PERF-002); the merged tree is byte-identical to `2f07659` for all split files.

### 2026-12-14 — Tray menu sizing and text clipping fix

- Symptom (user report, 125% DPI): tray menu box too tall with dead space around the first item and "Exit Redline" clipped at the bottom border.
- Root cause: `src/window/background.rs` menu paint built each item as `[left, top, right, bottom]`, but the codebase-wide `appearance::rect` / `draw_text` convention is `[x, y, width, height]` (see `appearance.rs:586` and callers in `cooling.rs`, `headset.rs`). The hover band used an explicit `RECT` so it looked right, while `draw_text` read item 1 as x=6, y=38, width=178, height=70: its vertical center landed at logical y=73 inside the 76-logical-tall window, clipping the text.
- Fix: the menu paint loop now builds `item` as `[MENU_PADDING, top, bounds.right - MENU_PADDING * 2, MENU_ITEM_HEIGHT]`, passes that array straight to `draw_text`, and uses `appearance::rect(item)` for the hover band. The temporary runtime-geometry debug log added to `show_menu` during diagnosis was removed. Committed as `91da7be` (the custom menu window itself was prior-session uncommitted work; the commit contains both).
- Verification: rebuilt with `build.cmd --windows-gnu` (`target\release\Redline.exe`), re-ran the capture harness (posts message `0x8008` to the `RgbToolSettings` window, screenshots the `RedlineTrayMenu` window), and inspected a 3x zoom crop: both items centered in their 32px slots, band aligned with item 0, no clipping. Window stays 230x95 physical (184x76 logical) at 125% DPI. A runtime debug log confirmed the app thread is DPI-unaware (`GetCursorPos` returns virtualized x), so all menu constants are logical pixels and DWM scales the window.
- Harness kept in `%TEMP%` for future menu-geometry regressions: `EnumWin2.cs`, `TrayWin2.cs`, `traymenu_test2.ps1`, `pxanalyze.ps1`, `pxanalyze3.ps1`, captures `traymenu2.png`, `traymenu3.png`, `traymenu_zoom.png`.
- Build notes: a running `Redline.exe` locks `target\release\Redline.exe`, so `build.cmd`'s publish step fails with "Could not publish Redline" — do not stop the running build. Use the Astra beta workflow above. Plain `cargo build --release` needs `C:\msys64\mingw64\bin` (windres) on PATH; always use `build.cmd --windows-gnu`. Builds must use `cargo +stable-x86_64-pc-windows-gnu` (the default MSVC toolchain lacks `link.exe`).
