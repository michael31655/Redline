# Astra review and test plan

## Modular cleanup verification

Source only. The [offline checks](../handoffs/05_TEST_AND_VALIDATION.md#modular-cleanup-checks)
covered the actual Commander editor and all 17 installation simulations.
The optimized build, 306 enabled tests and strict target lint passed.
No installer, device checks or daily or beta deployment were performed.
Keep the wireless EQ test deferred until the owner is ready.

Astra starts at main 28476f4, which includes the former qwen-modular branch.
Keep the existing running release intact. Use target/validation/astra for
offline builds and an isolated LOCALAPPDATA marker. The owner authorized
the wireless headset test below. Keep all other devices and setup out of
scope. Do not repeat live tests without authorization.

## RAM DLL source verification

Based on `d08cb3e`. The locked offline Windows release and 304 workspace
tests passed. Clippy passed for all targets with warnings denied. The
separate 17-case selection check loaded the real release DLLs, including
a RAM-only hidden page and an otherwise complete set missing RAM. See
[selection and lifecycle coverage](../handoffs/05_TEST_AND_VALIDATION.md#ram-editor-selection).
Both real SMBIOS tests stayed ignored. The slot scan import and editor
status string appeared only in the RAM library when comparing the EXE and
DLL. Neither binary contained the old PawnIO or SmbusPIIX4 names.

A disposable copy of the release under `target/validation/astra` passed
regular Setup and portable package inspection with cached WiX 6.0.2.
The verifier checked eight override choices, 19 MSI files, 30 registry
rows, feature ownership, action ordering, the attached payload and all
11 ZIP entries. The RAM feature owns its marker and DLL. Packaging used
the validation EXE's file-only audio export. No Setup launch, hardware
query, audio registration, app launch in editor mode or daily/beta update.

| Validation artifact | SHA-256 |
|---|---|
| Redline.exe | `5FED133DC08E41929D91047A9FD6B46A5A41C5408A2DDE2A549253A78946F3EA` |
| RedlineRam.dll | `FA735AC2DC30669219DB5299875BBB9BCB32069CEE38DA14BE7C7F859341B3D0` |
| Portable ZIP | `2E037C396EA776FEAD8CF99440EA9F102006D5406813AA7DB72BF4767134BFF3` |
| Regular Setup | `EDA831AFE685C9F25EF7BE2D53AADCB3466A117631CAA35141768BD7D63C1ECB` |

These hashes apply only to the isolated validation run. Physical lighting,
real slot labels, installation and uninstall, private audio packaging and
live headset testing remain outside this check.

## Headset source verification

The [headset split](../modular/PROGRESS.md#headset-module) builds on
`4122675`. The isolated release passed 303 offline workspace tests, the
16-case DLL selection test and all-target Clippy with warnings denied.
Both AutoEq source files were found in the headset DLL and neither in the
EXE. See [test details](../handoffs/05_TEST_AND_VALIDATION.md#headset-module-offline-checks).
No daily or beta files changed. No live headset, setup or audio checks ran.

## Mouse source verification

The [Naga source checkpoint](../modular/PROGRESS.md#astra-mouse-checkpoint)
builds on `93e6bf5`. The isolated locked release passed with 297 offline
tests, the separate 16-case DLL check and all-target Clippy with warnings
denied. See [coverage and pending hardware checks](../handoffs/05_TEST_AND_VALIDATION.md#mouse-module-offline-checks).
No Setup, hardware session, audio changes, beta staging or daily update.

## Mousepad source verification

The [mousepad split](../modular/PROGRESS.md#mousepad-editor) builds on
`cd5134e`. Under `target/validation/astra/split` the locked offline release,
290 tests and the independent 16-case module check passed. All-target
Windows GNU Clippy passed with warnings denied. The editor and packet
checks used fixtures only. No USB validation, Setup, package publication,
daily replacement or wireless audio testing took place.

## Motherboard source verification

The [editor checkpoint](../modular/PROGRESS.md#motherboard-editor) builds on
`f48152b` under `target/validation/astra/split`. Locked offline release build
passed. The workspace suite passed 282 tests with no failures.
Nine tests were ignored and one RAM inventory test was filtered out. The separate `hardware::isolation::astra_selection` test
passed all 16 configurations with newly built DLLs. Clippy passed with
warnings denied. Use the [offline procedure](../handoffs/05_TEST_AND_VALIDATION.md#motherboard-offline-checks).
The test covered simulated status and actual DLL metadata. No physical
device, daily release, staged wireless EQ beta or audio settings were changed.

## Daily Astra update

### Wireless EQ restore beta

Staged after `0eb70c4`. The approved read-only diagnostic found a wireless
Virtuoso SE playback output. The wired output was absent. The saved preset
was enabled and parametric. Neither the native nor private or external
playback engine was registered. The beta reported “Wireless · Install audio
via Redline Setup” and exited 1 as expected. The earlier USB listening report
remains unexplained. No installation, sound playback, audio setting change,
microphone test or daily promotion took place.

- Native playback restores an existing saved preset on launch, profile reload
  and device changes. It checks registration, library bytes, shared settings
  and a verified active link before writing. No startup binding or elevation.
  Manual saves take priority. A shared sequence number protects both curves.
  The EQ page distinguishes missing Setup from disabled Windows effects.
- Setup now requires `PrepareAudio` after registry writes for the selected
  headset. It validates the installed helper and engine and provisions the
  protected settings files. Device binding remains best effort at commit.
  The private engine starts bypassed on a fresh install and needs an explicit
  Save and apply. Do not change system audio policy without separate approval.
- 259 offline tests passed, nine ignored and the live RAM round-trip filtered
  out. The separate module selection test and all-target GNU Clippy checks
  passed. Used the installed matching Clippy driver for target crates and
  the GNU compiler for host build scripts. The mapped-file test simulated
  an interrupted publish with temporary files. All nine daily hashes matched.
- Beta EXE SHA-256 `3E89797A4CD102761C9A630800D1E731A4C30840755B0355AC38626C68AE883F`.
  The isolated package root is `target/validation/astra/eq-restore-0eb70c4/target/astra`.
  Keep binaries local. Regular Setup verified eight choices, 18 MSI files,
  action ordering, the embedded payload and ten portable ZIP entries.
  SHA-256 `5331C2FE35943C1EDEE9AFC4928C2D18D860FAB338A767DAE1A745A49D92BDD8`.
- Private Setup verified 25 MSI files, nine private components confined to
  the headset feature, four actions, the helper hash, MSI and attached
  container. SHA-256 `EFB00AD6A1E3AB0F568EC80AAB3DDCA88B3AB4F5066A9DCD648F65DD3BE760BF`.
  Package inspection cannot prove Windows loaded the effect. Follow the
  [live checklist](../handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first)
  after approval.

### Wireless EQ status beta

Built after `c27debd`. The EQ tab and `check-headset-eq` report playback
configuration independently of capture, physical mute and the HID receiver
session. The read-only check honors the current settings location without
initializing presets or probing write permissions. Compare native shared
settings or the single managed Equalizer APO block against the saved EQ.
Check both the device list and the filter values. A matching preset alone
does not establish that Windows is processing the current stream.

- Beta EXE SHA-256 `3B46C097EF0CBB0C3001B5A9CF4EC857B13A6D7B65F9FEC60282B898EC1B6FA6`.
  All nine daily files and the headset DLL were unchanged.
- 254 offline tests passed with the live RAM round-trip excluded. Clippy
  passed with warnings denied. The separate module selection check passed.
  Tests include mismatched filters, native parametric precedence, independent
  wireless and USB status, repeated checks, disposal and minimum-window fit.
- Scratch package root `target/validation/astra/eq-status-c27debd/target/astra`.
  The beta was copied into isolated packaging inputs. Daily, production
  installer outputs and hardware settings were left intact.
- Regular Setup verified eight feature choices, 18 MSI files, upgrade
  ordering, audio actions, embedded MSI and ten portable ZIP entries.
  SHA-256 `470A257C48614707D4A1643036A8684E7A7B5F7020A8824963281BE680E792F1`.
- Private Setup verified 25 MSI files, nine private components confined to
  the headset feature, three audio actions, the helper hash and bundle.
  SHA-256 `5CF6A1A6F2E7285DCB557ADAEDAD3D5B713878A6AD6720CE018C89945DA0DF23`.
  No installer ran. Keep the packages local. Obtain approval for the
  [live signal check](../handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first).

### Wireless EQ beta

First priority after `4493e49`. Staged in `target/astra/beta`. The owner
reported hearing EQ only on USB. The old paths could bind one output and
keep an Equalizer APO filter on USB alone. This earlier build had no live installation
or signal verification. Keep this issue open until the
[wireless check](../handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first).

- EXE SHA-256 `C63FF16E1E45074EF45B73FC3651DF6A23AB0A9FB50044573223AE0EBD454F5C`.
  All nine daily files were unchanged. The headset DLL is unchanged.
- 251 offline tests passed, excluding the live RAM round-trip. Workspace
  Clippy passed with warnings denied and the separate module selection
  test passed. Native in-memory tests recreate stereo streams at 48, 96
  and 48 kHz using saved graphic and AutoEq presets. Measured 1 kHz gain
  matched within 0.05 dB, the silent channel stayed silent and bypass
  returned the input unchanged. No system playback or recording.
- Isolated package root under
  `target/validation/astra/wireless-eq-4493e49/target/astra`.
  Used the staged beta as input in a scratch copy. The normal packaging
  scripts still target daily. Regular Setup, portable ZIP and private Setup
  reference this beta. Neither installer was run. Both target the normal
  Windows installation and require separate approval.
- Regular package inspection passed all eight choices, 18 MSI files, audio
  actions, upgrade order, manifest and ten ZIP entries. Setup SHA-256
  `57508C5E5B0EB825943E4D97ACD60C4E8188744902E3F4AB499862AE691C19AC`.
- Private package inspection verified 25 MSI files, nine private components
  under the headset feature, three audio actions, helper hash, embedded MSI
  and attached container. Private Setup SHA-256
  `565D74B9DCB95D52F59E9231C34EEB67C27574FA3E4EE105E4F98C15D1574E5E`.
  Keep private binaries local. C++ runtime playback remains unverified.

### Background DPI save

Staged after `2ad0bce` in `target/astra/beta`. The daily release is still
`7c11489`. All nine daily files matched their hashes before and after staging.

- Beta EXE SHA-256 `122F29A9D967341FF2C03530E19F0AB1BAE2E00DBEAFB18C7A75CD70A870C3EB`
- Unchanged Naga DLL SHA-256 `D03522626AF8DA03F41241F12C99C8B50FDB66BDA16B1C09156DF7F02E562823`
- 245 offline tests passed with the RAM hardware round-trip excluded.
  Workspace Clippy passed with warnings denied. The separate Astra module
  selection check passed against the staged files.
- The DPI page saves an immutable draft on the shared profile worker.
  It checks for external edits, saves the primary file and preset, then
  applies the settings. Partial failures advance the saved file baseline
  without a success caption. Only a verified result can flash Saved!
  on the original, unchanged editor.
- A configured DPI pair uses one verified mouse and report lock through
  stage changes and activation. Equal snapshots skip the stage write.
  Failure after a changed stage write triggers a restore attempt. Errors
  from both the write and recovery are retained if recovery fails.
- Simulated failures and hidden Windows controls cover worker overlap,
  stale edits, pending drafts, tab changes, feedback and rollback. No
  physical mouse, headset or RAM test was run. Real typing, USB latency,
  hotkeys and readback still need [desktop checks](../handoffs/05_TEST_AND_VALIDATION.md#dpi-typing-regression).

### Reviewed beta after 427e6a5

Independent static review found that a failed battery or status read
could clear the pause after four failed mic starts. The beta now treats
an unreadable link as unknown. A fresh, verified USB transport or confirmed
receiver removal can reset the pause. A pre-suspend worker must drain
before a fresh read. It cannot authorize a session after resume.
The headset DLL is unchanged. No new live headset or mouse tests ran.

- Beta EXE SHA-256 `3189A0D219188D7E211168431FCE30297D407A82780983D74E5AC8A261968AE4`
- Naga DLL SHA-256 `D03522626AF8DA03F41241F12C99C8B50FDB66BDA16B1C09156DF7F02E562823`
- 238 offline tests passed with the RAM hardware round-trip excluded.
  Clippy and the separate module selection check passed. All nine daily
  files matched the approved release before and after staging.
- Next verify actual keyboard typing and shortcut restoration on a desktop.
  The intermittent report remains open. Keep onboard writes out of that check.

### DPI follow-up after 7c11489

The independent review found shortcut conflicts on shifted number layouts,
silent hotkey restore failures and avoidable registration churn between
fields. The new code handles those cases and checks queued hotkey chords.
The hidden-window tests exercise Ctrl+A through dialog translation,
all counts and four sizes. Simulated registration covers a denied restore.
The owner’s intermittent DPI report remains open for a desktop check.
The original blocking Save finding is addressed in the
[background DPI save beta](#background-dpi-save). Real-device timing remains open.

### Approved daily build 7c11489 with the saved wireless mic LED preference

The owner requested persistence after approving the session-only release.
The current daily EXE SHA-256 is
`CA10B287214C56CFE542BC0A35B10472F9F43DE0F2FF5B6C2B64387B81E196F8`.
The headset DLL matches the approved build. All changes run in the host.
231 offline tests, warnings-as-errors checks and the separate Astra module
selection test passed. New coverage includes opt-in and opt-out, old files,
lighting saves, profile load, external import, USB fallback, late wireless
reads, suspended sessions and bounded retries. The owner reported success and
approved the beta for daily use. No individual acoustic results were reported.
All nine files were verified after copying into the inactive daily folder.
The running beta was left alone. The verified previous daily build is in
`target/astra/backup-20261228-112535`. See [regression checks](../handoffs/05_TEST_AND_VALIDATION.md#headset-regression-checks).

### Approved daily build efd0270

The owner tested the headset fix, reported success and requested promotion.
With Redline closed, the exact beta was staged and promoted without a rebuild.
All nine files matched by SHA-256, including the seven hardware DLLs and
`.no-startup-sync`. The prior daily directory was retained and verified at
`target/astra/backup-20261228-111009`. The hashes below identify the
previous EXE and headset DLL. No settings changes or app launch were needed.

Close the reported headset issue. The owner gave an overall result, without
individual acoustic or LED observations. Keep those checks for regression
testing. Wireless EQ remains a separate task.

### Wireless session recovery after 4bc59f1

The owner reported a forced exit or crash. The beta then showed paired
but failed the firmware prerequisite. The receiver and vendor matched.
Read-only checks showed mode 2 after interruption and mode 1 after the
owner power-cycled the headset. The previous build had no crash receipt.

The new beta records only verified Redline ownership in a locked local
file. A recovery can only return mode 2 to 1. A second live test exposed
a separate failure opening the lighting buffer, opcode 0x0D status 0x03.
A zero-count release did not free the buffer. Use the [Bragi CloseHandle
format](https://github.com/Delido/signalrgb-plugins/blob/main/Corsair_Bragi_Device.js)
with count 1, handle 0. Retry opening once only on this exact rejection.
Do not release any other handle, retry a timeout, or ignore a negative reply.

Two consecutive controlled child exits passed with the corrected module,
including the exact beta DLL. The host test checked a real wireless
takeover and lighting initialization, interrupted exit, recovery file
cleanup, firmware mode readback and unchanged Windows mute. No audio
was recorded. An early fixture wrote one entry to the ordinary Redline
log. Subsequent fixtures require their own local storage marker.
The full app launch path, visible LED behavior and acoustic mute in both
directions remain separate checks. This supersedes earlier beta evidence.

- 228 offline tests passed. Clippy and the isolated module selection test passed.
- EXE SHA-256 `038B8369A406E8297957BF29DAFDAD53FCF10E12CA2D84773DFB1949D73BEFD1`
- Headset DLL SHA-256 `25A2A929EA51A31687D50C5EABDD6AD2656C4DAA57AAD4426950DF46C6EA688E`
- The previous daily EXE hash began F7583805. It remained unchanged until promotion.

### Status follow-up after 24cdfe7

The owner reported that the physical mute button now works in the beta.
The screenshot showed “Connecting…” under the enabled switch. Two later
read-only checks of the running beta found the native label already said
“Redline • active (LED off)” and the receiver reported paired. Timing and
a stale paint are both possible. Do not assume the wireless link failed.
Independent confirmation of actual speech, LED colors and firmware return
remains open.

The follow-up says “Starting mic control…” during the handoff and repaints
the label on updates, returning to Device and the existing four-second
Device timer. This reads cached state only. It preserves pending edits,
errors and save feedback. The offline suite passed 224 tests with Clippy
warnings denied. A release was compiled into the build cache while the
owner ran 24cdfe7. This display fix is included in the recovery build above.

### Historical beta after 887da0f

At the latest check the daily EXE and headset DLL matched the earlier
887da0f Hot Keys build (SHA-256 prefixes F7583805 and 3DC1274F).
The beta build step left these intact. Older release hashes below are historical.
There is no approval to promote the beta. Stay on `astra`. The beta is
`target/astra/beta/Redline.exe` with seven matching DLLs and the startup
guard. Setup and ZIP inspection below apply to the older daily release.

Offline verification for this candidate passed 224 workspace tests, Clippy
with warnings denied, and the separate Astra DLL selection check. The RAM
hardware test was excluded. The beta contains all seven DLLs and
`.no-startup-sync`. Hardware, sound and desktop acceptance are still open.

| Beta file | SHA-256 |
| --- | --- |
| Redline.exe | `E4AD51CB877F88864E142CF69F8BFB2B24B06489F639DCE2480D9D45E3A54910` |
| Hardware/RedlineHeadset.dll | `5178AC54BD2DB8CD2B53434B5CF5BBCABBAD75B7BFABCE058CB811C586D736BF` |

- [ ] Physical mic mute is a release gate. The owner saw green remain on and
  could not unmute until turning the option off. The beta preserves mute on
  a normal handover and retains receiver events during LED initialization.
  Test [both initial states](#wireless-microphone).
- [ ] The owner reported recurring DPI edit failure on 2810bba. The earlier
  successful check does not close it. Beta handles inset hit testing and
  Ctrl+A. Follow the [desktop test](../handoffs/05_TEST_AND_VALIDATION.md#dpi-typing-regression).
- [ ] Verify identical 140×46 logical pickers on all pages, the motherboard
  icon and labels while shrinking, and every side plate with Assignment
  open and closed. Hot Keys → Top controls shares the Lighting preview
  bitmap and draft color. Verify all nine callouts. Some outer markings
  are intentionally occluded. The right rest retains the original image
  pixels. Check the wheel and palm logo as well.
- [ ] After the complete module split and higher priorities, revisit both
  Corsair earcup logos. Independent addressing is unverified.

The keycap illumination mask was sampled from a [Trinity side reference](https://www.topmarket.co.il/images/detailed/43/Razer_Naga_Trinity_10.jpg).
The logo mask uses [Simple Icons 13](https://github.com/simple-icons/simple-icons/blob/13.0.0/icons/razer.svg).
Only small local masks are embedded. Review artwork rights before external distribution.

### Earlier daily results

The owner confirmed that the physical Naga DPI buttons and notification work.
Simulated readings now exercise both directions, actual active badge rendering,
no match, preserving a typed draft, and switching with the editor unloaded.
- [ ] On Mouse → DPI, use both physical buttons. Verify the filled profile
  label, active selector and popup agree. Switch in the tray and reopen.
  Check the live profile on Hot Keys before changing any assignments.

Earlier testing confirmed switching and typing at the time. The slider now uses a fixed
100–16,000 scale with direct dragging and Shift for fine movement. Offline tests covered typing, bounds, keyboard footer layout,
initial LED selections, inline profile review cancellation, wireless receiver
identification, pending mic clicks, icon frame sizes and battery rendering.
The separate offline module-selection fixture passed with the new DLLs.
Package inspection also checked the Start menu and Installed Apps icon references.

- [ ] Check the thumb position after typing and Shift-drag at desktop scale. Verify both
  wheel buttons still work with the editor open and in the tray.
- [ ] Inspect the title bar, tray and keyboard footer at small and large sizes.
  Verify the profile and status areas do not overlap. Check the charge gauge.
- [ ] Open Pump and RAM with all addresses selected. Test a subset and Cancel.
  Verify every mapped pump address is visible without a switch. RAM remains local.
- [ ] Test the wireless mic sequence below. Windows may label the SE receiver
  as a Slipstream Multi-Device Receiver. The generic name alone is insufficient.
- [ ] Save a spare profile, cancel an inline import by leaving Settings and
  check that a new review is required. No blocking confirmation boxes.

## Isolated build

The earlier daily build is in target/astra/release. New builds go to target/astra/beta. The validation tree is for scratch tests only. It is a local build,
not a GitHub binary release. Keep .no-startup-sync beside redline.exe.
It suppresses automatic Run-entry repair. The explicit startup checkbox
still works. A second copy now checks for an existing window before any
automatic repair. This is not a hardware sandbox. A normal launch can
use real settings, contact devices and apply the saved cooling profile.
Do not open it alongside the owner's running build.

- 209 offline tests passed, seven opt-in tests stayed ignored in that run and the SMBIOS
  inventory test was explicitly filtered. This replaces the interim totals
  below. A fixture LOCALAPPDATA and Redline/.local-storage marker isolated
  test settings. Use one test thread.
- All-target Rust lint check passed without warnings using the matching
  MSVC Clippy driver and the explicit Windows GNU target. The compiler and
  optimized build used Windows GNU. No packages were downloaded.
- The earlier build verified six hardware DLLs and the old signed RAM
  payload. Those checks are historical. That build linked the RAM page statically. Its diagnostic ran with just the new EXE and the startup guard,
  then with RAM omitted and selected. The two enabled configurations
  reported preset-only mode. The omitted one reported omission. The EXE
  scan found no references to PawnIO, SmbusPIIX4 or the RAM DLL.
- Before the change a verified signed module still met access denied at
  driver open in the normal Windows session. No bus traffic was issued.
  The RAM driver is no longer accessed. No installer ran, and no device
  policy, service or startup setting changed. That historical package omitted the
  old driver and RAM DLL. Existing installations remain untouched.
- Built a separate regular Setup and portable ZIP from isolated release files.
  The manifest contains a single Redline MSI whose SHA-512 matched the file.
  Read-only MSI inspection found seven hardware DLLs, the RAM feature marker,
  no RAM driver files, and just the existing audio attach and detach actions.
  All ten ZIP entries matched the expected list and its binaries matched the
  isolated build. No installer launch or private audio package test.
- Future acceptance needs a planned switch from the working build, a settings
  backup and explicit approval for live testing. Check the mic with a recording
  outside any call. Keep a matching Commander DLL, and verify firmware return
  on exit. Test automatic startup path repair separately from this candidate.

### Naga extraction

The staged DLL passed identity, raw-input ID, short output rejection and unknown
operation checks without opening a device. MSI maps NagaBackend to Device_mouse.
Its recovery workflow, telemetry and RGB still need live testing.

### Headset extraction and module selection

The regular installer maps HeadsetBackend and existing audio components to
Device_headset. Hardware/headset owns HID including the temporary LED mode.
The battery refresh now uses the same whole-percent conversion as initial
status. Tests simulate ambiguous takeover, failed restoration, interrupted
initialization and property rollback. The compiled module passed identity
and error checks. Firmware ownership remains the default.

One opt-in **offline** integration test also passed after the main suite.
Seven isolated fixtures exercised the host loader with portable, both,
mouse only, headset only, neither, absent and swapped DLLs. No editor,
device, installer, audio registration or startup action ran. Actual button
behavior, wireless EQ, mute recording and install/upgrade still need approval.

### Editor pass

The Astra editor has a near-black rail, crimson current destination, cut-corner
controls and a shared header. The headset button and viewport used to share ID
107. The viewport now owns 1451. Keyboard selection count, DPI row positions,
the focused Enter action and mouse hover use native messages. No animation or
hover worker runs in the tray. The picker compares Current and New. The
mouse and mousepad draw a draft preview without a connected device.

The latest serial offline suite covers selection, commit and cancel, clipped
paints, page transitions, EQ plot cache invalidation and draft preservation.
The release's isolated `check-module-ui` passed with the real Commander DLL
and synthetic controls, including the Fixed % caret and two-second feedback.
The module selection fixture also passed separately. No live controller, normal
launch or installer was used.

One diagnostic run timed 21 transitions among the motherboard, mouse lighting,
mousepad and headset EQ at 704×510, 1204×772 and 1396×850. Median 0.508 ms,
maximum 5.902 ms for transition, layout, assertions and dashboard **body**
painting with a memory DC. This is a local debug fixture. It excludes startup,
hardware discovery, child compositing and display latency. Do not compare it
with older screenshot stability timings or infer working-set savings.

Before desktop sign-off, with the owner's permission

- [ ] Compare cold and repeat tab changes with all modules, then with optional devices absent.
- [ ] Check OLED contrast, button hover, keyboard focus and Enter at 100%, 125% and 150% scaling. Check the compact sidebar and expanded Settings.
- [ ] Change DPI count from five to one and back. Resize on Hot Keys, return to DPI and inspect the active row. Verify keyboard drag and Ctrl selection.
- [ ] Check Current, New, invalid input, Use color and Cancel across every picker. Confirm the swatch after returning to the page. Verify mixed selections and disconnected status.
- [ ] Ensure a Lighting-only headset save preserves Device toggles. Keep mute in firmware unless explicitly starting the wireless test. Check wireless EQ separately.
- [ ] Measure private bytes, working set, GDI handles and CPU at launch and after repeated open/close cycles. Check hotkeys and cooling are uninterrupted. No physical RAM writes.

### Local candidate fingerprints

The isolated optimized build following the UI pass produced
these SHA-256 hashes. They identify this local candidate only. Rebuilds can
change them. No executable or personal configuration was published to Git.

| File beneath target/astra | SHA-256 |
| --- | --- |
| release/Redline.exe | `AD6AC09BCD39B52A6F07A20E9CA332E724A3DD88A904305B92DE46F5B102CC9F` |
| portable-test/Redline-portable-test.zip | `526DCF5DD21A3580BF4E19C302E1A25815C2A07BA394944B3B111FEA6D4A9615` |
| setup/Redline-Setup.exe | `B5003FB1202E987E15E05B16ACAD9E738A561F7F844CC7C9DBF74AE546131C2B` |

## Astra release layout

Run build-astra.ps1 to build the GNU beta offline. The script verifies all
copies before switching directories. After explicit approval and a full Exit,
build-astra.ps1 -PublishDaily copies the reviewed beta into the daily directory
without recompiling. Both packaging scripts read the daily files and take
-Astra to select target/astra as their input and output root. The Astra ZIP
includes .no-startup-sync in addition to the nine normal entries. The EXE
and the seven DLLs were checked against the ZIP. The regular installer was
built and inspected without running it. Installing it still targets the
standard installation path and audio registration. It is not a side-by-side
install. Never install it over the daily driver during offline work.

## Installer choices and upgrade safety

The regular package passed verify-astra.ps1 for all eight hardware choices,
18 MSI files, the helper hash, both audio actions, feature mapping, WiX
manifest, upgrade ordering and all ten ZIP entries. The script reads
local build outputs and does not run Setup or check the final EXE signature.
The MSI passes module choices through SecureCustomProperties. Audio actions
use the headset feature state. Existing products are removed immediately
after InstallInitialize so Windows Installer can roll back removal. Migration
of old MSI feature states is disabled to respect current setup choices.

Installation, upgrade, repair, rollback and private audio remain untested.
Do not assume MSI rollback restores custom audio bindings. Older uninstallers
may leave bindings on upgrade. Recheck them on a disposable test machine.

## Module selection and package integrity

Missing catalogs with remaining markers, invalid catalog versions and
unreadable selections no longer enable all modules. A genuinely marker-free
portable directory keeps its normal behavior. A missing managed directory
with no surviving markers is indistinguishable from a portable layout.
Headset diagnostics and explicit configuration honor the selected module.
The package check now compares the published unsigned Setup container with
the WiX manifest and checks helper modes, feature conditions and DLL mappings.
Two deliberately mismatched test copies were rejected. The container check
is not a signature check. Update it for a signed distribution.

## Dedicated RAM RGB core

Six simulated tests cover frame shape, all slot masks, binding changes, controller checks, timeouts, partial results, and packet order. See the [driver scope](../../drivers/redline-rgb/README.md). No Windows adapter or hardware writes exist.

## Profile recovery

Save Profile and starter creation validate all included files before writing. A corrupt active file cannot replace a good preset. Full sets of lighting presets can repair a corrupt runtime profile and retain the original bytes for recovery. Partial lighting restores require the remaining settings to be readable. Two new isolated filesystem tests passed.

### Save and restore safeguards

A full editor save checks existing runtime files before committing open panels.
Lighting saves refuse conflicting same-page edits and retain the newest header
counts. DPI drafts reject an unreadable original. Repeated restores leave
the recovery copy intact. A cooling save stops on unreadable, duplicate or
invalid controller entries. Deleting a macro refreshes the Macros preset.
Fixture coverage includes damaged or missing files, external lighting edits,
two controllers and repeated restore. Check actual UI sequencing and
hotkey removal on a test desktop. Multi-editor writes are not one atomic
transaction if a later editor fails.

## Input editor reliability

Macro Text always emits literal UTF-16. Explicit Key steps, legacy keys: entries and mouse shortcuts retain chord semantics. Passive mouse discovery preserves the current draft by item code. Identify requires the foreground editor. Tests inspect generated events without sending input. Verify the editor behavior on Windows during user testing.

## Automation consistency

Mouse bindings share one decoder for startup, validation and editing. Duplicate assignments and unsupported buttons are rejected. Macro imports also reject duplicate names or shortcuts in the same game and the dedicated stop chord. Registration reuses free IDs in a single pass. Long playback yields to the UI and rechecks focus before sending another input group. No synthesized inputs were sent during tests.

## Navigation, layout and focus

The initial page now honors installed devices after reopening from the tray.
A fixture covers all 256 module masks. Macro and mouse controls react to
selection changes and clicks only. Focus and dropdown notifications no longer
reload drafts. Missing child windows are skipped during redraw and placement.
The keyboard editor uses its shared save action without positioning a second
button. Cooling cards and presets now have tab stops, names and focus cues.

Desktop checks remain pending. Tab through every visible card and preset,
verify focus survives resizing, open the tray with only RAM or Cooling
installed, and verify editing a macro survives list focus changes.

## Tray recovery

Astra handles Explorer recreation and positions its popup on the clicked
monitor. A failed initial icon registration keeps the editor and any active
session running. Test this separately from an Explorer restart after hiding.
The offline geometry test covers taskbars, negative coordinates
and very small work areas. On a test desktop, verify icon recovery with the
editor visible and hidden, a battery gauge enabled and disabled, and a
secondary display to the left. Check for duplicate icons and focus theft.

## Headset edits

Offline tests cover accepting rounded values after a save, keeping later
changes and unrelated drafts, and resetting unavailable readings. The
reported values stay separate from the displayed edits. Changes during a
pending save suppress stale success feedback. The latest wireless session
mute supersedes a late endpoint reading. Gauge and voice choices initialize
once per editor, even while device detection is pending. Still to verify on
the desktop with the user's approval: change volume, save brightness,
return to volume, check mute status, and repeat across a reconnect. Never
test a microphone in a call. No audio endpoint was changed by these tests.

## Security

- The legacy backup reader bounds the open handle and validates lighting and
  settings before seeding or restoring. Imports and full loads preview changed
  triggers with No selected by default. Only reviewed bytes are committed.
  The summary limits long lists to ten entries and excludes macro payloads.
  Only accept presets from trusted sources. Reject changes to active settings
  between review and commit. Concurrent processes can still race the final update.
- New native audio state lives under Program Files/Redline/Components.
  Setup records the installing user's SID and helper SHA-256 under HKLM.
  The attach action creates fixed-size files with explicit access for that
  account, Local Service (read), administrators and SYSTEM. Both reader and
  writer check file ownership, ACL, type and size. Old public state is ignored.
  The installed helper is checked against the package hash before elevation.
  Existing headset installs need matching Setup. No RAM elevation or service.
- Added guards for oversized internal SMBus arguments and a panicking headset
  worker. Astra subsequently retired that RAM transport.

### Deferred acceptance

- [ ] Test standard-user setup and elevated setup. Confirm WriterSid matches
  the intended desktop user, Local Service can read, another account cannot
  change state, and the loaded APO bypasses missing or unsafe state.
- [ ] Verify repair, upgrade, different-user install, uninstall, private audio
  opt-in, existing policy, and mismatched helper rejection in a test environment.
  Setup currently treats automatic audio attachment as best effort.
- [ ] Review imported hot keys and a full restore, decline both, then accept a
  harmless preset. Verify no activation before consent and no partial writes.

## Wireless and wired headset follow-up

The owner reports EQ only works when plugged in. This is pending, with no
live diagnosis. Device::open_with now tries the receiver first and requires a
valid headset battery reply. A missing or unresponsive receiver allows USB
fallback. An ambiguous receiver stops probing. The same decision selects
between two active Windows audio endpoints. A pinned mic never falls back.
Offline fixtures cover both enumeration orders and disconnect/reconnect.
The beta independently resolves active render endpoints for playback EQ.
Setup attempts the receiver and USB separately. A busy slot on one does
not prevent the other attempt. An explicit save verifies all the active
outputs before confirming. Private and external engines use a single
[Device filter](https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/)
with validated output IDs. A previous wired-only filter is replaced on save.
Disconnected history is optional and must match a single already-bound
output on the other transport. Newly seen outputs may need explicit Save
and apply with current Setup. Never auto-elevate on reconnect.

- [ ] Verify active Virtuoso SE identity per connection. Prefer a responding
  wireless link, detect real USB mode and distinguish it from charging.
  Never switch the system default or use a different model as fallback.
- [ ] Exercise receiver alone, USB audio disabled, charging, USB mode, both
  endpoints active, reconnects, duplicate names and occupied effect slots.
  Test native and private playback separately. Confirm actual signal changes.
  A successful save or matching device name alone is insufficient.
- [x] Use one shared playback profile across both connections. Keep mute,
  software LED takeover and endpoint IDs out of EQ presets. No automatic
  elevation or external configuration changes during startup or reconnect.
- [x] Check graphic and AutoEq dual-output filters, bypass, duplicate targets
  and stale helper requests offline. Verify acoustic results separately.

## Wireless microphone

Headset → Device → Hide active mic LED was session-only in the approved
daily build. Since 7c11489, Save and apply records the wireless opt-in
after gauge, prompts and logo RGB in headset-preferences.txt. One to three
fields default to firmware. Opt-out writes three fields for rollback.
Independent lighting saves preserve the on-disk choice. Import Preset keeps
the local choice. Load Profile discloses a new opt-in before commit.

At startup and reconnect, verify a fresh wireless status, unique capture
endpoint, receiver and physical button stream. Check competing controllers.
If a crash receipt exists, attempt firmware recovery before a fresh session.
The receipt and Windows mute state stay out of profiles. After failure wait
at least 4, 10 and 30 seconds between attempts, then pause. The reviewed beta
keeps that pause across read failures. A verified receiver removal, USB
connection, manual retry, profile reload, resume or relaunch can rearm it. No automatic unmute. Suspend stops ownership
and blocks pending replies. Resume allows discovery again.

Battery and logo share the LED packet.
Sleep and brightness changes are routed through the same worker while active.

On the earlier build the owner saw immediate reversion. Repeated
`mic-light` log entries confirm a device rejection (0x03). That build
did not identify which of three commands failed. Do not claim a proven
root cause. The candidate follows OpenLinkHub's direct open on takeover,
omits the pre-emptive buffer release (0x05), and allows 20 ms before open
and 40 ms before first color. It still requires matching acknowledgments.
Rejections and timeouts now identify open (0x0D) or write (0x06). After a
failure check Windows mute before further use. Only one attempt is needed
to capture the result. The new beta permits only the one RGB reopen described above. Startup requires the saved opt-in.

Windows cached HID descriptors for the SE receiver on interface 3 showed
64-byte input report 1 on FF42:1 (also accepts output) and 64-byte input
report 3 on FF42:2 (input only). The previous reader waited on FF42:1 for
both. The beta opens the unique matching event collection before takeover
and discards stale presses once, before asking for software ownership.
LED and battery replies cannot consume new button events. The descriptors
confirm the [collection split](https://learn.microsoft.com/windows-hardware/drivers/hid/top-level-collections).
The [button payload](https://github.com/AlejandroSocas/VirtuosoControl/blob/main/virtuoso_protocol.py)
and resulting capture behavior still need a live check on this unit.

The [Virtuoso SE implementation](https://github.com/jurkovic-nikola/OpenLinkHub/blob/main/src/devices/virtuosoSEW/virtuosoSEW.go)
and [protocol reference](https://github.com/AlejandroSocas/VirtuosoControl/blob/main/virtuoso_control.py)
use software mode and planar logo, battery and mic data. This Rust candidate
targets the wireless capture endpoint and receiver only. Normal beta entry
preserves Windows mute. The session compares the previous and current
endpoint states to avoid double toggles, ignores held repeats, and treats
ambiguous batches conservatively. Failure recovery may request mute.
Endpoint state alone cannot verify acoustic privacy. The LED
is a requested display, not independent confirmation of silence. There is
no receiver re-pairing, firmware flashing or service. A crash, lost link
or rejected command can require a power cycle. Never silently unmute on exit.

- [ ] Outside calls, check firmware mute first. The switch itself is the opt-in. There is no confirmation dialog.
- [ ] Start unmuted. Opt in and verify active speech with the green LED off.
  Press the physical button once and confirm red and silence in a local
  recording. Press again and confirm active speech with no green light.
- [ ] Repeat starting muted. Opting in must never unmute. Verify the button
  with the UI visible and closed to tray. Confirm one toggle per press.
  Check a held button, external mute, reconnect, Cancel on logo edit and
  battery status.
- [ ] Turn the option off and verify firmware mode, then repeat with Exit.
  Verify Windows mute separately. If control fails, power-cycle the headset
  and verify mute manually before using it. With the choice saved off, verify no automatic re-entry on launch.
- [ ] Confirm the SE acknowledges each buffer command. A missing or rejected
  reply aborts and attempts firmware return. Do not relax this without evidence.

## UI

- Save Profile flushes confirmed RAM and Pump color edits without invoking
  either page's Apply. Untouched defaults do not overwrite a preset.
- RAM creation failure disables the shared footer. On RAM the footer
  says Save preset and confirms local files only. Other pages retain
  Save and apply. Both swatches track the selection.
- Tray arrow keys wrap. Enter or Space activates a choice. Escape dismisses.
  RAM buttons have DIMM and LED names. White keyboard focus is distinct from
  red selection on RAM and Pump. The scale denominator has a minimum of one.
- 146 tests passed, six ignored. Coverage includes draft preset round-trips,
  stale restore rejection, footer state, names, tray selection, page bounds,
  pump marquee at five sizes and a small-window headset text check.
- [ ] Manually review screen-reader names, focus, live picker behavior and
  missing versus unselected module. Try Save Profile after editing both devices
  and reload each preset independently. Test with a spare profile folder.

## Performance

- The former bounded RAM hardware preview queue and apply poll were retired
  with the driver transport. In-editor preview remains synchronous and local.
- Host lighting creates the shared HID context only for a legacy route.
  The headset report reuses an inventory and avoids a second receiver
  connection for endpoint selection while the mic worker owns the receiver.
  Logo changes no longer overwrite an unsaved mute selection.
- A temporary worker serializes game lighting and DPI changes, page lighting
  saves including keyboard, full preset export, read and commit. Editor
  actions temporarily disable edits. The picker, inline review display,
  editor draft collection and mouse bindings stay on the window thread.
  A timer checks for completion only while busy. No permanent worker.
  A later manual DPI command takes priority. Saving or deleting a game
  rule now updates its shareable preset as well as the active rules.
- [ ] During a slow save, verify repaint, two-second Saved! feedback,
  error recovery, focus and tray behavior. Check keyboard and mousepad.
  Exercise game A → B → desktop, a manual DPI change during the switch,
  and Exit while a switch is in progress. Confirm desktop settings return.
- [ ] Compare CPU, working set and UI latency with the prior release. No
  live performance numbers or hardware validation in this audit.

## Cooling transitions

The root timer owns pending starts and stops even in the tray. Saving a
plan during a sensor snapshot defers startup until the read confirms
firmware return. A failed or unverified read cancels that start. A live
session takes precedence over a stale passive monitor. The first sample
confirms the first fan write. A later plan change is reported as queued,
without claiming the hardware acknowledged it.

Use firmware signals Commander op 30. The DLL stays loaded until op 11
reports completion and op 5 joins the worker. A different owner during
cleanup is an error. Older modules fall back to the blocking stop. Exit,
suspend and Windows session end still join synchronously for safe cleanup.
No fan duty algorithm or firmware storage changes.

- [ ] With a matching isolated build, check a delayed sensor read, rapidly
  save two plans, switch pages and verify the last plan and first RPM.
- [ ] Verify Use firmware during startup, a second click, a slow disconnect,
  reopening from tray and pump edits during the handoff. An unconfirmed
  return must show an error. Check live RPM after desktop sign-in.
