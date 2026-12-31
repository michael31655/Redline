# 05_TEST_AND_VALIDATION.md

**Administrator RAM verification.** See the [administrator RAM handoff](../audits/19-admin-ram-startup.md) for the simulated scheduler checks and pending isolated install and hardware checklist. Never enable a real task or call valid RAM op 31 in the offline suite.

- [ ] With explicit live approval, count Windows prompts on a clean full
  Setup with RAM and **Enable RAM startup** selected. Expect one approval,
  one settings transfer and one tray process after sign-in. Test unchecked,
  deselected RAM and repair paths separately. Follow the linked checklist
  for account mismatch, existing tasks, failed setup and removal.
- [ ] In a disposable AMD test environment, compare absent PawnIO, an
  existing shared driver and uninstall-only records. Check install only
  when missing, no change to existing drivers, handling of requested
  reboots and no driver removal on uninstall. No live permission yet.


## Wireless EQ first

Offline coverage includes disposable mapped files for a stale revision,
an interrupted update, an active writer, a newer publication and sequence
wrap. Stereo buffers at 44.1, 48 and 96 kHz exercise transitions back to
bypass. This is newer source than the staged wireless EQ beta. Validate
the updated engine separately before promoting it.

**Top priority next session.** The owner requested installation and testing
and then deferred both during a call. Confirm readiness before any live step.
The read-only baseline saw wireless playback and microphone endpoints, an
enabled parametric preset and no installed engine. No Setup, audio playback
or button test ran. Keep the daily build and startup entries unchanged.

- Use the [regular Setup and beta hashes](../audits/15-astra.md#wireless-eq-restore-beta)
  for `d2d6b3f`. The matching installer is
  `target/validation/astra/eq-restore-0eb70c4/target/astra/setup/Redline-Setup.exe`.
  The directory suffix is the earlier staging checkpoint. Never substitute a
  daily, private or newly rebuilt package without validating its identity.
- Before installation, note the current playback route, levels, mute state,
  saved curve and LED preference. With the owner outside calls, ask for two
  physical button presses spaced a few seconds apart. Verify the Windows
  wireless mic mute flag toggles and returns to its original value. Do not
  record audio or force mute. Repeat after setup and after the EQ comparison.
- Select **only the Virtuoso SE headset**. The other seven hardware choices
  default to selected. Use regular Setup, avoid restart and automatic launch,
  and leave Windows audio protection, default devices and startup alone.
  The headset feature also registers the microphone boost effect. Keep boost
  at zero. Verify installed files, feature selection and binding separately.
- Keep the daily process running unless the owner agrees to exit it. Never
  start a second interactive instance. Use only the standalone diagnostic
  while the daily app is open. Defer interactive beta checks until a clean
  tray exit. Verify automatic restore before the first manual save.
- Stop if the physical button stops working. Restore the original settings
  and report what changed before attempting repairs. Do not restart audio
  services or change Windows enhancements to force a pass. Test unavailable
  hardware, broken registration, permissions and uninstall in isolation.

1. Start with USB unplugged and the receiver connected. Record the current
   output and EQ. Run `check-headset-eq` on the approved test build.
   This mode reads playback only. Reserve `check-headset-audio` for a
   separately approved check that includes the microphone. Compare both
   route labels on the EQ tab when both are available. A missing effect or
   an older installed helper may need the matching Setup. Do not switch
   Windows defaults or turn on a disabled endpoint.
2. Play the same audio at a comfortable level. Compare bypass with a clear
   midrange cut. Save and apply and check the reported connection. Compare
   the actual sound again after reconnecting and after reopening. A success
   caption, registration or rendered graph alone cannot prove filtering.
3. Repeat with USB charging, then true USB playback when available. Verify
   both active outputs, then return to wireless. If USB audio is disabled,
   keep it disabled and record the wired-only test as pending.
4. Check physical mute before and after, with the owner's LED preference
   unchanged. Restore the original EQ. Test the native and private packages
   separately in a test environment. No software installation is implied by
   approval for playback testing.

### Offline installer verification

For new full packages use `verify-astra.ps1 -PackageRoot <isolated root> -RequireRamStartup`.
The verifier checks the exact conditions first, then evaluates the generated
choices with 96 rows in a local data table. Check the success and failure
messages and normal launch visibility against actual enrollment.
Run `.\admin-startup.ps1 -Action VerifyOffline` for interrupted switch and
conflicting startup entry cases. Both checks use synthetic inputs.
Do not use the full-package switch on the older wireless EQ build.

Run from the repository root. This only inspects existing files. Check the
package and beta hashes against the release record before any live test.

```powershell
$package = 'target/validation/astra/eq-restore-0eb70c4/target/astra'
$approved = '5331C2FE35943C1EDEE9AFC4928C2D18D860FAB338A767DAE1A745A49D92BDD8'
.\verify-astra.ps1 -PackageRoot $package -ExpectedSetupHash $approved
```

The explicit approved Setup hash above selects the original seven-DLL manifest.
The verifier checks the Setup and host hashes and the archived Read Me digest.
Omitting the hash must reject this package. Keep the staged files unchanged.

For a new package, use the current eight-module manifest. Expect all
23 MSI file comparisons in a full build and 19 in each preset-only
fallback. The verifier compares the MSI audio size and Windows Installer
hash against the embedded DLL in the host without running the host.
Pass `-AudioComponent` with the matching isolated Cargo output
`RedlineHeadsetEq.dll` for an independent comparison. Confirm the device
catalog contains version 1 and each marker contains its own role.
MSI file hashes check build consistency. Record SHA-256 separately for release
identity. A future signed bundle may require changes to container inspection.

The verifier checks the eight opt-outs, component paths, audio registration, helper identity,
action order, cleanup rows, bundle and portable ZIP. It cannot establish
which features a live installation actually selected or how Windows sounds.

## Modular cleanup checks

Run `.\verify-offline.ps1` from the checkout to verify source without publishing. It requires cached GNU Rust dependencies and runs both isolated tests below, with process environment restored afterward. Future `build-astra.ps1` beta staging runs this first and copies the checked release artifacts. Daily promotion still copies only the approved beta. Lint, package verification and owner acceptance remain separate.

Use the [latest test totals](../../PROJECT_STATUS.md#5-automated-testing).
Run only `hardware::isolation::astra_selection` separately with
`--ignored --exact`, `REDLINE_TEST_SPLIT=1` and eight fresh DLLs staged
under `target/validation/astra/split/modules`. Point LOCALAPPDATA at
`split/fixtures` with `Redline/.local-storage` present. Expect all 297
configurations, including 256 role combinations. Run strict target lint
with warnings denied. Do not run all ignored tests.

- Compare reported USB model names and IDs with each selection. Exercise
  pump-only, cooling-only, missing, swapped and omitted modules. Test
  truncated inventory, invalid names, duplicates and extra bytes.
- The Cooling-only fixture exercises 12 creation and disposal cycles, then creates a hidden DLL page, feeds synthetic RPM
  and coolant data, checks the Fixed % command/export and stale handles,
  then checks a 35 percent draft at 740x558, 1460x900 and 896x622.
  The resize snapshot retains the numeric field. Check missing-module Save
  and re-enabling on the next available page.
- Cover discarded scan results, failed worker retry, changed keys,
  duplicate source entries, unsafe plan values and legacy import.
- Later with approval, check the installed selection, startup, real RPM
  and reconnect, pump lighting during active cooling and verified firmware
  return. The normal `list` command accesses hardware. Skip it offline.
  Keep wireless playback and physical mute first when live work resumes.

### Editor resource check

The offline gate runs `window::editor_resource_plateau` by exact name. For a focused rerun use `cargo test --offline --locked -p redline --bin redline -- --ignored --exact window::editor_resource_plateau --test-threads=1 --nocapture` only inside the isolated validation fixture. Never run all ignored tests. Windows object counts after close do not measure process RAM.

## Mouse preview checks

Check Mouse → Lighting, then Hot Keys → Top controls with and without the
assignment drawer. Match the wheel, thumb digits and logo color before
saving, after Cancel, and after reopening. Verify the nine callouts still
target their controls.

## Headset regression checks

The owner accepted `7c11489` for daily use. Keep these steps for future
authorized regression tests outside calls. Run only one copy at a time.

1. With gauge and voice prompts off, enable Hide active mic LED and use
   Save and apply. Save a logo color separately. Exit and reopen Redline.
   Verify the checkbox and the active status, including with the mic muted
   before launch. The saved choice must never issue an unmute.
2. Repeat with the headset off at launch. Close to tray, power on the
   headset and confirm automatic control. Test an off/on cycle with the
   receiver still attached. A failed handback can leave Windows muted.
   Confirm the physical button still toggles once per press and the red
   light matches mute. Confirm silence and speech separately.
3. Uncheck and save while disconnected. Reconnect and restart. Verify
   firmware owns the button. A lighting-only save and an imported headset
   preset must not opt in. Full profile restore must disclose a new opt-in.
4. The earlier build `efd0270` predates the fourth field. Before rolling
   back to it, uncheck and save in the current build to write the compatible three-field form.

Verify the mic row leaves “Starting mic control…” on the first confirmed state. Check
the physical button both ways, then revisit Device. The label should recover
within the existing four-second refresh if a UI message is missed.

Check the [mic handoff](../audits/15-astra.md#wireless-microphone)
outside calls. If the switch reverts, stop after one attempt. Record the
`mic-light` step and status, verify Windows mute and check firmware return.

Offline regression gates include four failed starts followed by an
unreadable battery, a failed status read and a later wireless response.
The pause must survive until positive disconnect evidence or explicit
rearming. Also drain pre-suspend replies without applying their state.

## USB mic LED

**Current portable beta.** Built `ca5085a` (code `93165cd`) with
`build-astra.ps1` in `target/astra/beta`. All eight DLLs and the startup
guard are present. Passed 72 offline headset tests and 297 simulated
module selections using the staged libraries. The nine daily files and
nine prior EQ beta files matched their pre-build hashes. The EQ backup
is `target/astra/build-cache/prior-3e16975a-5e53-4a5f-af2a-ff17daf69ad2`.
The EQ installer remains separate. Do not pair it with this beta.

- EXE SHA-256 `EDB641CA54A29F132C1E36E03F029C247938B713D0F251A5B3FCBA19264727E7`
- Headset DLL SHA-256 `CA4588A72C83A86C7C2F341C76E7956E1A06797CC34EC44DD930A8A778AD00DD`
- The owner reports the beta works. Individual checks remain for joint
  verification before promotion. Keep the daily release unchanged.
- Exit any other copy first. The beta uses the normal
  profile. Save the LED choice once, switch wireless to USB and back,
  then exit from the tray and reopen. Verify active status, button, LED
  and mute on each route. The seven-second test timer is absent.

**Passed on an isolated test of `93165cd` with the receiver attached.**
In firmware mode the owner saw green, red, green. Passive monitoring of all
five wired HID collections showed only recurring status traffic. Software
control produced `03 00 02 01` on press and `03 00 02 00` on release on
FF42:2. The final run started muted. Two presses 3.13 seconds apart changed
the Windows USB mute flag from true to false and back to true. The owner
confirmed red, dark, red. The test verified return to firmware, no pending
session receipt and a muted Windows USB input. No audio was recorded.

The first timed attempt captured one press of two reported. The isolated
test muted the input again after seven seconds without a second detected
press. That timer belongs only to the test harness. Investigate any separate
unexpected muting in ordinary use. The successful run exercised the worker
and module. Automatic profile replay, cable transitions, actual speech
and silence, and interrupted wired recovery remain unverified.

The daily build and staged EQ beta still handle this setting over wireless
only. For further tests, wait for explicit approval outside a call. Keep
Redline exited while using a separate fixture.

1. Leave the receiver attached. Use a data cable and switch to USB. Only
   run the ignored `device::session::tests::inspect_usb_button` test in
   `redline-headset` with `--exact --nocapture`. It reads the event descriptor
   and listens for 15 seconds without sending control reports or recording
   audio. Press the physical button twice when prompted. Check actual mute
   afterward. The expected report is `03 00 02 01` then `03 00 02 00` twice.
   This pattern was seen only during software control. A passive check
   in firmware mode cannot establish button handling by the app.
2. With a matching development host and headset DLL, check that a disabled
   USB microphone leaves firmware in control. Do not change Windows defaults.
   With the USB mic available, start muted and verify no automatic unmute.
   With the saved option on, check red while muted and dark while active.
   Verify one toggle per press and actual speech or silence independently.
3. Repeat wireless to USB to wireless with the receiver present and with
   Redline in the tray. A charging cable alone should leave wireless active.
   Verify the inactive endpoint was never used to handle a button. Failed
   handback may leave the previous input muted. Check both before a call.
4. Uncheck the option, exit cleanly and verify firmware control. Test
   interrupted sessions separately using isolated profiles. Never reuse
   one connection's receipt to recover the other.

## Live interrupted-session test

Only with owner approval outside calls, after Exit from Redline. Never
kill the owner's running copy. Copy the host test executable to a fresh
validation folder with only the matching beta Hardware/RedlineHeadset.dll.
Set LOCALAPPDATA for that child to the absolute path of the sibling
`isolated` folder. Create `isolated/Redline/.local-storage` first. Set
`REDLINE_LIVE_MIC_TEST=recovery` only for that test and run
`--ignored --exact window::headset::device::mic_light::interrupted_wireless_session_returns_to_firmware --nocapture`.
Wait for the parent exit code and check the isolated log and receipt
removal. The child exits abruptly by design. Check firmware control and
Windows mute after any failure. The explicitly ignored read-only
`device::session::tests::inspect_wireless_mic_readiness` in redline-headset
can verify the mode outside any active session. Never run all ignored tests.

## Astra UI review

Use the [daily build checklist](../audits/15-astra.md#daily-astra-update).
Include the isolated inline review, DPI edit, icon frame and battery tests.
Two isolated [live recovery checks](../audits/15-astra.md#wireless-session-recovery-after-4bc59f1)
passed. The earlier daily build failed the physical microphone and DPI
tests. DPI entry still needs separate confirmation. See [mic checks](../audits/15-astra.md#wireless-microphone).

## DPI typing regression

Hidden Windows controls passed first-focus selection, rail endpoint and
midpoint checks and Shift drag checks at two sizes. The geometry tests
exercise color controls, motherboard cards, keyboard toolbar spacing and
mouse side maps across 51 scales. Desktop typing and visual acceptance
remain open.

1. On the approved test desktop, open Mouse → DPI. Try the first field,
   the painted border and another enabled row. Press Ctrl+A and type 1234.
   Check selection, caret, first digit and final value. Do this before saving.
2. Wait through a profile refresh. Switch pages, reopen from tray, resize
   and repeat. Record the affected row, display scale, window size and
   whether the field never focused, swallowed input or reverted later.
3. Confirm the slider reflects 1234 on the fixed 100–16,000 scale. Check
   pointer drag, Shift fine movement and both physical DPI buttons. With an
   approved spare profile, verify Save and apply and reopen. Do not write
   onboard memory as a side effect of debugging.
4. Check `focus_dpi_border`, `dpi_field_proc`, `sync_dpi_editor` and
   `refresh_dpi_view` in `src/window/panels/naga.rs`. Log only focus, IDs
   and character counts. The hidden panel test now sends numeric keydown
   through dialog translation at two sizes. It simulates Ctrl+A using
   thread-local Ctrl key state. A separate test clicks every visible row
   across all counts at four sizes, changes tabs, simulates DPI reports
   during a partial edit and resizes before completing it. No system input.
5. On an approved desktop with a harmless shortcut, check digit and Ctrl+A
   macros outside Redline, then confirm the focused DPI field gets those keys
   and they resume as macros on blur. Only the policy and simulated registration
   have been tested offline. No physical keyboard reproduction yet.

6. Separately, only with approval for a live save, record the original
   stages and check for an existing DPI-only pair. Save a known draft.
   Verify the editor responds during the save and that the mouse reports
   the requested DPI. Confirm Saved! lasts two seconds for an unchanged
   draft. Repeat while typing a different value or switching tabs. The
   new draft must survive and must not receive the old success caption.
   Reopen from the tray and check both DPI buttons. Restore the agreed
   settings. Keep disconnects and rollback failures in simulated tests.

## Visual checks

- Shrink and expand Mobo Lighting. Inspect icon, header status, text and
  picker alignment at each size. Check the two headset pickers against
  Keyboard, RAM, Pump, Mouse and Mousepad at the same window size.
- Cycle through 2, 7 and 12 buttons with Assignment open and closed. Confirm
  all targets, labels, dropdowns and the common footer stay separate.
- Change one mouse color and cancel. All photographed engravings, logo and
  wheel should follow the draft together, with no separate keypad.

Run `warm_navigation_preserves_drafts_and_releases_stage` with isolated settings
and `--nocapture` for diagnostic timing. This uses a hidden test host with no
device scanner. Never run all ignored tests. The [desktop checklist](../audits/15-astra.md#editor-pass)
still requires owner approval.

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

## RAM editor selection

Run the exact `hardware::isolation::astra_selection` test from the
[offline recipe](#offline-validation). Its RAM-only case now runs
`window::ram_bridge::check_ram_only` against the isolated release DLL.
The hidden page uses actual LED button bounds
and the real bridge for ops 26, 27 and 28. It skips loading a profile and
never requests real slot inventory or sends system input. Verify default
selection, synthetic slot text arriving after edits, an unavailable scan,
a preview without a commit, short-buffer rejection, an expired callback,
unload after the final reference and correct labels after reopening. The
missing-RAM case leaves the other seven DLLs present and usable.

At 100%, 67% and 125% scale, plain-drag two LEDs on DIMM 1. Ctrl-drag four
on DIMM 4 in reverse. The exported selection must contain all six LEDs.
Shrink the drag to two and release. Both original LEDs must remain. Also
check Ctrl-click, cancellation followed by a late release, and a replacement
drag with Shift alone. Before the fix the first Ctrl-drag lost both DIMM 1
LEDs. Real pointer capture and physical lighting are outside this test.

## Headset module offline checks

Follow the [offline validation recipe](#offline-validation) using the split
directory. The isolated release passed 303 workspace tests and all-target
Clippy with warnings denied. The separate 16-case selection test used the
fresh DLLs. Ordinary unit tests use local metadata fixtures. Do not run
the live recovery test, receiver probe or audio setup in this pass.

- Load the headset alone, omit it, remove its DLL and substitute another
  role. Check op 0 and [ops 6 through 8](../modular/CONTRACT.md#offline-headset-operations).
  Reject invalid sizes, truncated labels, unknown versions, bad UTF-8,
  duplicate IDs and a changed model after the first successful load.
- Test USB and wireless names, generic receiver labels, wrong interfaces,
  both ID list orders, conflicting VID entries and duplicate outputs.
  Test pinned USB and wireless capture separately from general endpoint selection.
- Check both bundled source files byte for byte in the release DLL and
  confirm neither appears in the EXE. Check full, fixed and gentle gains,
  preamp, filter shape and rejection of an unknown preset index.
- Leave the [staged wireless EQ test](#wireless-eq-first) first next
  session when the owner is ready outside a call. On a matched build of
  this revision also test physical mute and unmute, saved LED preference,
  startup replay, reconnect, clean firmware return and USB fallback.
  Verify actual audio and device behavior before marking acceptance.

## Mouse module offline checks

The source-only release, all 297 offline workspace tests and all-target
Clippy with warnings denied passed. The separate 16-case selection test
used freshly built Windows DLLs under `target/validation/astra/split`.
Use the [source-only instructions](#offline-validation) and skip publishing.
The test process uses the DLL for the isolated mouse plans. Ordinary unit
tests use compiled fixtures. No HID session is required.

- Check a mouse-only directory with no other device DLL, pad-only,
  missing, omitted and swapped modules. Compare raw identity, model,
  map, artwork, stage bytes and serial-bound backup fixtures. Reject
  invalid model lengths, ranges, slots, sources and assignment records.
- Check every possible one-byte source and each trigger index including
  the first invalid one. Exercise empty slots, mirrored DPI, changed
  readback, damaged recovery files, unchanged stages and rollback failure.
- Run the hidden panel tests with the five-stage model and a simulated
  200 to 6000 DPI model with three stages. Verify row visibility, typing,
  slider position, range, Ctrl+A, active row and Shift-drag.
- Pending with permission only. Package the matching EXE and DLLs. Verify
  sign-in and device reconnect with saved colors and enabled DPI, then
  physical switching, notification, remaps, button suppression and restore.
  Check serial and backups before any onboard write. Verify omission
  in a disposable install. Do not replace the staged wireless EQ package.

## Mousepad offline checks

The isolated Windows GNU release and strict all-target Clippy passed.
The workspace ran 290 tests successfully with real device probes excluded.
The separate 16-case `hardware::isolation::astra_selection` passed against
the newly built DLLs. Follow the [source-only path](#offline-validation)
below. Never call Firefly HID operation 0 for this check. It opens hardware.

- The Firefly-only fixture contains no other DLL. It checks navigation,
  the slot mask and the exported descriptor. Missing, omitted and swapped
  DLLs must not supply a layout. Bad arguments and short outputs fail.
- Test alternate labels and artwork, truncated or malformed metadata,
  preview tint, unavailable Save, per-page merge and preservation of other
  lighting slots. Test exact interface selection, ambiguous and absent
  matches, probe versus write and solid RGB report bytes including black.
- Pending with permission only. Give Mouse and Mousepad different colors,
  check preview and Cancel, save and relaunch, then reconnect only the pad.
  Verify its saved color returns and the mouse stays unchanged. Check setup
  selection and omission in a disposable install. No live checks this run.

## Motherboard offline checks

- In the workspace suite, keep the real controller probe ignored. Simulate
  short replies, missing onboard LEDs, each header and ambiguous Gen 2
  counts. Verify effect and direct channels separately using synthetic data.
- Exercise missing, reordered and partial layouts in the host. Confirm Save
  is disabled without a valid board layout, mouse and pad remain usable,
  and hidden colors and counts survive an unrelated edit.
- In the isolated DLL check, test only op 8 against the built board DLL.
  Never use a valid op 9 request or the CLI list command as an offline test.
  Keep [physical acceptance](#deferred-desktop-and-hardware-acceptance) separate.

## Offline validation

**Preferred entry.** Run `.\verify-offline.ps1` from the repo root with cached Windows GNU dependencies. It runs the workspace plus the two [isolated tests](#modular-cleanup-checks). It does not stage a release. The manual workspace recipe below is a subset. Never pass a broad ignored-test flag.

Use the [offline hardening log](../audits/16-offline-hardening.md) for current test totals and known
limitations. Run these commands from the Astra repository root in a dedicated
PowerShell session. The redirected fixture folder keeps tests away from personal
profiles. The guard rejects an existing unmarked fixture location. Leave ignored
hardware probes disabled. Both SMBIOS probes are ignored by default.

```powershell
$ErrorActionPreference = 'Stop'
if ((git branch --show-current) -ne 'astra') { throw 'Expected astra' }
$gnu = Join-Path $env:USERPROFILE '.rustup/toolchains/stable-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained'
$env:PATH = "C:\msys64\mingw64\bin;$gnu;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = Join-Path $gnu 'x86_64-w64-mingw32-gcc.exe'
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target/validation/astra/split'
$env:LOCALAPPDATA = Join-Path $env:CARGO_TARGET_DIR 'fixtures'
$store = Join-Path $env:LOCALAPPDATA 'Redline'
$marker = Join-Path $store '.local-storage'
if (!(Test-Path -LiteralPath $store)) {
    $null = New-Item -ItemType Directory -Path $store
    $null = New-Item -ItemType File -Path $marker
}
if (!(Test-Path -LiteralPath $marker -PathType Leaf)) { throw 'Check fixture isolation' }
cargo +stable-x86_64-pc-windows-gnu test --workspace --locked --offline -- --test-threads=1
if ($LASTEXITCODE) { throw 'Offline tests failed' }
git diff --check
if ($LASTEXITCODE) { throw 'Review whitespace changes' }
cargo +stable-x86_64-pc-windows-gnu build --workspace --release --locked --offline
if ($LASTEXITCODE) { throw 'Offline build failed' }
$dir = Join-Path $env:CARGO_TARGET_DIR 'modules'
$null = New-Item -ItemType Directory -Path $dir -Force
foreach ($role in (& .\hardware\read-catalog.ps1).Backend) {
    Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR/release/redline_$role.dll" -Destination "$dir/Redline$role.dll"
}
$env:REDLINE_TEST_SPLIT = '1'
cargo +stable-x86_64-pc-windows-gnu test --offline --locked -p redline --bin redline -- --ignored --exact hardware::isolation::astra_selection
if ($LASTEXITCODE) { throw 'Module isolation checks failed' }
```

This procedure leaves both `target/astra/beta` and `target/astra/release`
unchanged. The startup guard alone does not isolate hardware or storage.
Do not launch the editor or run every ignored test.

The selection test copies the Rust test harness and eight reviewed DLLs into
temporary fixtures. It now runs 297 child processes. The 17 original cases
include single selections, portable mode and missing dependencies. Another
256 cover every installation mask with only its required files, including
the shared Commander DLL for pump-only installs. The last 24 inject a
damaged marker, an empty DLL or a wrong-role DLL for each device while
the other seven are installed. Checks cover roles, symbols, metadata,
preview pixels and mouse recovery plans. Use only reviewed binaries.
The [standalone example](../modular/MODULE_GUIDE.md#offline-module-template)
has two additional tests outside the workspace.
Only for a separately approved new beta, use `build-astra.ps1` after
reviewing the publish destination. Clear `REDLINE_TEST_SPLIT` in a fresh
session before checking that beta. Never substitute external files.

### Packaging and release checks

- Only after explicit owner approval and tray Exit, run
  `./build-astra.ps1 -PublishDaily` to copy the reviewed beta to
  `target/astra/release`. Verify the EXE and all eight DLL hashes for new candidates match
  the approved beta. Retain the previous folder for rollback. Packaging
  with `-Astra` reads the daily release. Never claim it tested a newer beta.

- Use `package-portable-test.ps1 -Astra` and `package-installer.ps1 -Astra`
  with verified local tools. Inspect payloads without launching Setup. The
  installer still targets the ordinary installation path. Its audio actions
  require separate installation tests.
- Run `./verify-astra.ps1` after packaging the regular Astra installer and
  ZIP. It opens the MSI read-only, inspects its WiX build manifest and
  compares all ZIP entries. Archive the reported hashes with test results.
- In a clean VM, install without the headset and check that no audio helper
  runs. Upgrade with the headset checked, then uncheck it for the next
  upgrade. Verify endpoint cleanup, repair and a forced rollback. Confirm
  all eight current choices survive elevation. Check private audio separately.
- Compare ZIP binary hashes with the staged EXE and eight DLLs. Require the
  Astra marker, Read Me and no additional payloads. Inspect the MSI feature
  map and action list. Require `Device_ram` to own `Marker_ram` and `RamBackend`.
  For full Setup use `-RequireRamStartup` to require the four optional
  RAM components and the pinned module and source hashes. Verify the
  no-cache build still works as a preset editor.
  The ZIP needs `Hardware/RedlineRam.dll`. Exclude any RAM driver, helper
  process or driver installer. Keep older seven-DLL builds as matched sets.
- For profile changes, exercise a fresh store, missing preset, corrupt input,
  cancelled import, stale confirmation and full recovery in fixtures. Preserve
  unrelated preset bytes. Remove each of the 18 preset categories in turn.
  An oversized unrelated input must leave recovery functional. A bad
  required input must block publication of the pending batch. Truncation,
  a category mismatch and invalid DPI data must identify the preset in
  both Load Profile and setup transfer without changing the original.
  For input changes, inspect emitted event plans only.
- For RAM, run [core simulations](../../drivers/redline-rgb/README.md) in
  the workspace suite. Never infer hardware support from passing fixtures.

## Offline RAM driver isolation

Keep this distinct from the installed administrator startup option and its tests.

With the [isolated toolchain](#offline-validation), run

```powershell
cargo +stable-x86_64-pc-windows-gnu test --locked --offline -p redline-rgb-core
cargo +stable-x86_64-pc-windows-gnu tree --locked --offline --workspace --invert redline-rgb-core
```

- Expect 13 core tests. The reverse dependency tree contains only the core.
  Check that no hardware DLL, host or package has gained a dependency on the simulated core.
- Exercise all 15 nonempty slot masks and interrupt after each transfer.
  Completed and uncertain masks must be disjoint and stay within the request.
  No later slot may start after failure. A second frame on an invalidated
  session must stop before any transfer.
- Change the acquisition generation under the same resource ID and alias
  a slot outside the requested set. Metadata changes must stop work without
  probe traffic to the unselected sticks. Verify that a rejected request
  before dispatch permits a subsequent valid frame.
- With a future adapter, separately verify OS ownership, exclusive access,
  authorization, per-transfer cancellation, surprise removal, cleanup and
  real timing in an approved isolated lab. Do not run on the daily PC.

## Deferred desktop and hardware acceptance

Everything below involving a GUI, device, audio endpoint or installer requires
an approved session. Confirm the target executable before interacting with
any window. Prior test evidence belongs to the revision named.

- **Cooling:** `0dc6803` passed 111 enabled workspace tests (6 ignored) and
  `Redline.exe check-module-ui`. Live history, Fixed % response, the shared pump
  transport acknowledgment, and **Use firmware** passed in earlier desktop checks.
  The existing 35% plan applied after Windows Restart. Full shutdown and power-on
  and individual pump LED mapping are deferred. [Evidence](../modular/PROGRESS.md#validation-log)
- **Motherboard:** after the user's UI feedback, check live preview and saved
  runtime colors against the logo and each physical ARGB header. Verify the
  topology labels and clean behavior with Aura omitted or its DLL absent.
  The firmware-logo editor was removed. The automatic build stayed dark
  after shutdown, but rainbow returned at power-on and Restart. [Checklist](../../PROJECT_HANDOFF.md#official-test-checklist)
- **Packaging:** Setup and portable payloads were inspected in earlier milestones.
  Physically install with each relevant feature selection and check the DLLs against
  the catalog before marking installation behavior verified.

## Shared Save and apply and Cooling focus

- On each page that uses **Save and apply**, confirm there is one red footer button.
  A valid save shows **Saved!** for two seconds. A validation or storage error
  leaves the default caption visible and puts the error in the page status.
- Simulate an unavailable tray on a test desktop. Closing should preserve the
  editor and cooling session. Restore the taskbar and retry. Test both monitors.
- During a delayed headset read, edit the gauge and voice choices and change
  tabs. During a save, move volume again. The newer edit must remain visible
  without stale success feedback. With opt-in mic control outside calls, verify
  a mute press during a save wins over the earlier endpoint reading.
- Switch tabs during the two-second **Saved!** caption and while a headset save is pending.
  The new page starts with its own caption. Ordinary RAM mode uses **Save preset**. A successful local preset
  save can show **Saved!** while the existing status reports the hardware result.
- On Cooling, mouse-click and keyboard-tab into **Fixed %**. The native caret and
  accent outline show focus. Replace the value with Ctrl+A and type digits, then
  check that resize and switching between Preview and Live history keep the input
  and graph aligned.

## Visual verification (UI changes)

`scripts\capture_window.ps1 -NavId <page-id> -Out <png>` clicks a nav button
(`BM_CLICK` via `GetDlgItem`), waits, then `PrintWindow(hwnd, hdc, PW_RENDERFULLCONTENT)`
captures the whole window to PNG — agents can review UI changes hands-free instead of asking
the user for screenshots. Nav ids (src/window.rs): `KEYBOARD=103`, `LIGHTING=106`; `-NavId 0`
captures whatever page is current. Zoom into suspect regions by cropping the PNG before review.
`-Out` must be an absolute path (save under `$env:TEMP`; repo-relative paths fail GDI+ Save);
nav/tab controls live in a child container — `GetDlgItem` returns null for tabs, walk
`GW_CHILD`/`GW_HWNDNEXT` recursively.

Gotchas that cost real debugging time (2026-12-14):

- Page panels are created lazily — the Mouse page does not exist until it is navigated to.
  Always run `scripts\capture_window.ps1 -NavId 104` before capturing its sub-tabs.
- Sub-tab buttons exist in two sets (a hidden duplicate). Child enumeration must filter on
  `IsWindowVisible` or you will click/capture the wrong control.
- Exit Redline from its tray menu before replacing the executable so cooling
  can return to firmware. Verify the build exit code and staged EXE and DLLs.
- `git` is not on PATH in agent shells; use `C:\Program Files\Git\cmd\git.exe` with
  `--no-pager` so the log pager cannot hang the terminal.
- Sub-tab capture helpers are in-repo: `scripts\tab_cap.ps1` clicks a Mouse sub-tab by id
  and captures the window; `scripts\tab_diag.ps1` enumerates visible child controls with
  ids/rects. Run `scripts\capture_window.ps1 -NavId 104` first (lazy page creation).
- Tray menu has no clickable system menu: open it by posting `TRAY_CALLBACK` (`0x8008`)
  with `WM_RBUTTONUP` in `lParam` to the `RgbToolSettings` window, then PrintWindow-capture
  the top-level window of class `RedlineTrayMenu`. Harness kept in `%TEMP%` per user request
  (2026-12-14; `%TEMP%` is volatile — recreate from this recipe if lost): `traymenu_test2.ps1`
  (open menu, capture a 500×400 region around it), `pxanalyze3.ps1` (row scan for
  text/band pixels), `EnumWin2.cs` / `TrayWin2.cs` (window/rect helpers), captures
  `traymenu2.png`, `traymenu3.png`, `traymenu_zoom.png` (3× zoom = review crop),
  `traymenu_click.ps1` (2026-12-15): real-cursor click verification — opens the menu via
  `0x8008`, clicks item centres with `SetCursorPos`+`mouse_event`, includes a
  coordinate-space discriminator click.
- `appearance::rect` / `appearance::draw_text` arrays are `[x, y, width, height]`, never
  LTRB — passing LTRB silently mis-sizes/mis-positions (root cause of TRAY-004).
- At 125% scaling the app is DPI-unaware: `GetCursorPos` / `SetWindowPos` are virtualized
  logical pixels; compare physical capture sizes against logical constants × 1.25.

## Historical results from earlier builds
- See the [modular validation log](../modular/PROGRESS.md#validation-log).
  Run Redline.exe check-module-ui next to the matching Hardware DLLs in the
  staged release. This checks the Commander and host UI without live writes.

### Baseline (commit 236204b, 2026-12-13/14, log `redline-test4.log`)

| Crate | Pass | Fail | Ignored |
|---|---|---|---|
| redline | 59 | 0 | 5 |
| redline-aura | 2 | 0 | 1 |
| redline-keyboard | 1 | 0 | 0 |
| redline-ram | 1 | 0 | 0 |

`build.cmd --windows-gnu` exit 0. All green.

### KB-001 / KB-002 / UI-003 (committed `e3f44be` + `34c5558`, 2026-12-14)

`build.cmd --windows-gnu` exit 0; `cargo +stable-x86_64-pc-windows-gnu test -p redline
--locked` → redline 60 pass / 0 fail / 5 ignored. Visual check via
`scripts\capture_window.ps1 -NavId 103` and `-NavId 106`: Lighting button gone from the
keyboard page, Choose-color row aligned, no "Per-key editor" tab on the Lighting page.

### After each change

| Change | Build | redline | aura | keyboard | ram | Date |
|---|---|---|---|---|---|---|
| COOL-001: removed cooling device selector (`SELECT`=510) from `cooling.rs`; auto-select via `source_index()`; updated COOLING subtitle in `window.rs` | exit 0 | 59/0/5 | 2/0/1 | 1/0/0 | 1/0/0 | 2026-12-14 |
| DS-001: Phase B design spec finalized in `01_UI_DESIGN_SYSTEM.md`; token consolidation in `appearance.rs` (named constants replace identical literals; no visual change) | exit 0 | 59/0/5 | 2/0/1 | 1/0/0 | 1/0/0 | 2026-12-14 |
| UI-STD-001 + KB-002 (`e3f44be`): canonical 140×46 stacked Choose color buttons; keyboard Lighting page removed | exit 0 | 60/0/5 | n/r | n/r | n/r | 2026-12-14 |
| KB-001 gutter (`34c5558`): header stack up 12px above the 46px pick button | exit 0 | 60/0/5 | n/r | n/r | n/r | 2026-12-14 |
| UI-STD-002 (`b8b853b`): empty chip slot matches assigned chips; firmware save top-flush | exit 0 | 60/0/5 | n/r | n/r | n/r | 2026-12-14 |
| UI-STD-003 (`18e1aad`): tab rows → 140×46 (system/mouse/headset); save firmware 159×46 | exit 0 | 60/0/5 | n/r | n/r | n/r | 2026-12-14 |
| UI-STD-004 (`1904a17`): 24px tab-row→content gutter via `TAB_ROW_Y`/`TAB_CONTENT_GAP`; keyboard resize-test design rects re-based, compact case uses real min window height 552 | exit 0 | 60/0/5 | n/r | n/r | n/r | 2026-12-14 |
| UI-STD-004 follow-up (`7ea6f34`): mouse DPI/Hot Keys cards back to x=25 (viewport coords, no `SIDEBAR_WIDTH` double-offset); Hot Keys callout band base 274 | exit 0* | 60/0/5 | n/r | n/r | n/r | 2026-12-14 |
| Mouse photo top (`c20c8b2`): `MOUSE_TOP` 241→269, restores 10px gap under the shifted control row | exit 0* | 60/0/5 | n/r | n/r | n/r | 2026-12-14 |
| APP-001 (`4be77e4`): App profile combo, handler and routing removed; capture-verified DPI + Hot Keys clean | exit 0* | 60/0/5 | n/r | n/r | n/r | 2026-12-14 |
| TRAY-004 (`91da7be`): custom tray menu window (prior-session uncommitted work) + xywh paint-array fix; tests re-run post-fix | Finished release profile | 60/0/5 | 2/0/1 | 1/0/0 | 1/0/0 | 2026-12-14 |
| Phase D visual verification (uncommitted `0c4d715` + `236204b`): RAM DIMM cards centered in 1044×688 viewport; empty `SWATCH_EMPTY` chip; Macros subtitle fixed | Finished release profile | 60/0/5 | n/r | n/r | n/r | 2026-12-14 |

### Phase D visual verification (2026-12-14, uncommitted tree)

- `build.cmd --windows-gnu` → "Finished `release` profile"; `cargo test` redline 60 pass /
  0 fail / 5 ignored.
- Capture harness **rewritten** (`%TEMP%\cap.ps1`, plus `EnumWin2.cs` / `SweepWin.cs`): the
  old `capture_window.ps1` `FindWindowW("R","R")` recipe silently returns NULL on a fresh
  release instance (visible main window class is `"RgbToolSettings"` — the `R` single-letter
  class at startup is an unmapped window class name, class-atom truncation) and `ShowWindow`
  left PrintWindow captures black. New recipe = `EnumWindows` + `GetClassNameW` + DPI-aware
  `CopyFromScreen` of the window rect (window stays physical, 1525×1013 @125%). Verified on
  RAM (`178`), Macros (`105`), Mousepad (`108`): clean.
- RAM: four 168×392 DIMM cards centered in the 1044×688 viewport; empty DIMM 1 slot shows
  the standard `SWATCH_EMPTY` chip; "0 LEDs selected" + Save and apply intact.
- Macros: all rows/boxes inside the 1044×688 panel with even gutters; subtitle renders.
- Mousepad: "Razer Firefly V2" + "No color" chip in one aligned row.
- Follow-up sweep (same harness): Keyboard (`103`), Headset Device (`107`), Mobo Lighting
  (`106`), Pump (`179`) all capture-verified clean inside the viewport — no further Phase D
  page work outstanding; user review of the captures remains.

### TRAY-003 + PERF-001 baseline harness (2026-12-14, `%TEMP%\perf.ps1`)

- Cold start → HWND 270–283 ms; HWND → first visible paint ~2.0 s.
- Page switch (stability-poll protocol, floor included): 123–195 ms across 8 pages;
  first device page (~150 ms) includes the synchronous DLL load (bottleneck 2).
- Tray: WM_CLOSE → hidden in 0 ms; REOPEN → visible ~2.5 s; menu item 1 (Open) restores;
  menu item 2 (Exit) → process terminated in 68 ms. **TRAY-003 reopen/exit verified.**
- Menu interaction recipe: post `0x8008`/lParam `WM_RBUTTONUP` to `RgbToolSettings`, find
  `RedlineTrayMenu` by class, `WM_MOUSEMOVE` y≈15 (item 1) or y≈37 (item 2), then
  `WM_LBUTTONUP` (y = HIWORD of lParam; LOWORD is x — word-order bug fixed 2026-12-15).
  Posted messages bypass DPI virtualization; the real-cursor path uses `SetCursorPos`
  (physical, harness DPI-aware) + `mouse_event` (`%TEMP%\traymenu_click.ps1`). `WM_COMMAND`
  does nothing (menu proc has no command arm).

`n/r` = not re-run; aura/keyboard/ram crates unchanged since baseline.
`*` = `build.cmd --windows-gnu` exited 1 on stderr noise while the build actually succeeded;
these historical entries record compilation only. Release staging needs its own successful check.

## Per-change checklist

1. Run the [offline recipe](#offline-validation). Record the revision, scope,
   passed, failed, skipped and ignored tests in the Astra audit. Explain any
   coverage change. Record build and package outcomes independently.
2. Check the behavior contract in 04. Link the decision and evidence in 06.
3. Leave UI review, hardware operation and installation explicitly pending
   until the owner requests testing. Include failure and recovery scenarios.
4. Keep changes on astra. Merge to main only when requested.

## Historical environment notes (2026-12-14)

- Shell integration for AI-agent command observation was broken by `ExecutionPolicy =
  Restricted`; fixed via `RemoteSigned` (CurrentUser). If "completion could not be observed"
  reappears, check `Get-ExecutionPolicy -List` first.
- [Check the workspace](../../PROJECT_HANDOFF.md#starting-a-session) on `astra`. Keep the checkout outside
  OneDrive (sync locks corrupt `target/` deletes; MOTW triggers publisher prompts).

## Release safeguards

- Build complete sets in isolation. Keep the old candidate outside the launch
  folder during a switch. Promote the exact reviewed beta files only after
  approval and a full tray exit. Never rebuild during promotion.
- `package-installer.ps1` requires exactly one `<?RedlineDevices?>` insertion
  point in `installer/device-theme.xml`. Check the eight device controls
  and the private variant's separate unsigned-audio choice. Generated output
  must contain the controls and no remaining marker.
- `PrepareAudio` must fail Setup for damaged registration or control files.
  It never imports a user preset while elevated. `AttachAudio` runs at commit
  after registration. An absent headset or occupied slot can be handled
  later. Have an elevated helper resolve current endpoints itself. A caller
  cannot supply arbitrary paths or choose a different target.
- `verify-astra.ps1` reads installer and ZIP contents. Inspect MSI rows
  without querying or changing live policy. Follow each opt-out from bundle
  variable to MSI property and feature. The regular installer must leave
  startup, private EQ registration and protected audio policy alone. The
  current unsigned bundle ends at the attached container. A future signed
  bundle needs certificate-table handling and signature verification.
- For offline tests, start a fresh process per module selection. Leave DLLs
  present in deselected cases to test marker precedence. Avoid the production
  window procedure, `show_page`, raw input registration, device discovery
  and real audio enumeration. Supply a real default Win32 procedure for
  creation messages. Exercise edits through normal dialog translation and
  private thread state. Render to a memory DC.
- `scripts/capture_window.ps1` is a live desktop tool. With permission,
  `-NavId 0` captures the current page, 103 selects Keyboard and 106 selects
  Lighting. The script clicks the requested control and uses PrintWindow
  with full-content rendering. Provide `-Out` for the PNG. Keep it out of
  offline validation.
- The interrupted mic test intentionally exits a child after takeover.
  Run only with explicit live approval, the correct headset DLL and an
  isolated empty local settings folder. Never run diagnostics beside an
  active LED session. Verify audible wireless EQ and physical mute separately
  from software-only curve measurements.

## Static earcup development checks

The held beta predates these changes. Use an isolated profile for the new
Lighting checkbox. Confirm a color-only save cannot claim mute. Test logo
control alone, hidden mic alone, both and neither. Verify green when active
and visible, dark when hidden and red on mute. Try switching back to radio
while USB remains plugged in. Check Windows mute on both inputs. A clean
transition must preserve mute, with no automatic unmute. Verify the real
colors, brightness, preview cancellation and sound separately.

### Interrupted profile saves

`window::profile_backup` passed 24/24 plus strict workspace lint. Synthetic interruptions before, between and after three changes covered settings and presets, including creation, replacement, removal, recovery retry, conflicts, truncated and busy records, incomplete rollback and transfer refusal. This tests process interruption on a filesystem retaining the record. It does not guarantee storage durability during power loss or group independent editor writes into one transaction.

### Headset tray and reconnect regression

31 module, 49 host headset and one import test passed plus strict workspace lint. 10,000 repeated sample checks required no icon refresh after the initial success. 128 notifications during a synthetic pending read set one rescan flag. The old reading was discarded and no new worker ran after opting out. These are operation counts, not measurements of resident memory or real reconnect latency.

### Failure messages and damaged preferences

107 selected tests and strict lint passed. Includes headset device and lighting merge rules, invalid UTF-8, oversized and malformed settings, missing folders and DLLs, and simulated PawnIO errors. Hardware tests remain deferred. Check the new recovery messages in the installed UI before promotion.

### Packaging catalog

Copy `hardware/read-catalog.ps1` alongside `hardware/catalog.txt` in disposable packaging roots. The parser accepted eight production records and rejected seven synthetic errors including duplicates, invalid stems, blank labels and missing columns. PowerShell parsed all four scripts. Keep the independent MSI and ZIP expectations in `verify-astra.ps1`. Use `catalog_matches_runtime_crates_and_packaging` to check host order, labels, Cargo membership, DLL names, legacy copy list and WiX sources.

### Late lighting devices

`lighting_survives_late_devices_and_replays_only_enabled_zones` supplies one failure at a time to the shared production dispatcher across all 16 selection masks. The simulated second pass succeeds. Header 3 alone routes to Aura when installed. Empty selections cause no callbacks. The sender is fake and no real reconnect is triggered. Check Windows arrival timing and actual light output later.

## Eight-module installer checkpoint

See [current hashes and coverage](../audits/16-offline-hardening.md#10-offline-readiness-and-boot-trial). All validation copies used a fresh `target/validation/astra/package-*` root containing the packaging scripts, both catalog files, installer sources, icon, notices, manifest and a nested Astra release populated only from the isolated build. Never point a development validation run at the real daily release. Check both metadata paths and enforce `-RequireRamStartup` for the full build. Preserve the existing owner testing plan and held builds.

### Offline EQ limits

Tested 128 consecutive edits at each of 8, 44.1, 48, 96, 192 and 384 kHz with stacked high gain, invalid samples and a silent right channel. Verified final bypass, low-level linearity and monotonic overload behavior. The soft knee affects processed peaks and transitions only. Sustained overload can still distort. Use sensible preamp levels. No headset audio, installed APO, Sonic or private C++ playback test was performed.

See [the isolated resource test](#editor-resource-check).

## Static motherboard boot trial

Status is **offline only**. No owner build includes this experiment. A Windows process cannot run during POST. The board must retain or select its own effect. A normal-bank Off trial once survived power-on when left active. The automatic build immediately resumed direct RGB and rainbow returned on subsequent starts. The BIOS may still override the controller. Keep Aura On and separate observations of shutdown, POST, BIOS, startup and sign-in.

For a future owner-approved session only, use an isolated candidate with its matching DLLs. Never run the commands during offline verification. Do not start an automatic driver setup, change BIOS settings, stop the daily build yourself or combine this with wireless audio testing.

1. Confirm the owner is ready for a restart, has saved work and has exited every Redline instance. Record the existing lighting choices. Verify the regular local settings folder contains both saved logo and header 3 colors and a nonzero strip count. The tool reads this profile with saved brightness. It will not guess colors, elevate to use protected settings or import someone else's trial.
2. Run `preview-aura-boot` only with permission for a live color change. Check exit status. It leaves static colors active without issuing a save. Check the correct logo and strip colors, other headers unchanged, then leave direct RGB off. Have the owner perform Restart and separately repeat the preview before full shutdown and cold power-on. Observe the board before Windows. Confirm the runtime profile returns at sign-in. Stop on failures. Do not assume a successful report means the lighting persisted.
3. If the trial works, `enable-aura-handoff --confirmed-preview` enables just a local choice. It requires an identical preview on that controller. This candidate tries the same temporary colors on confirmed normal Windows shutdown or restart if still running. It skips sign-out, canceled shutdown, busy hardware and omitted modules. No controller commit on exit. The window waits up to 350 ms for the worker. Windows may end it early. This cannot help after abrupt loss of power. Repeat both tests using the opted-in candidate and normal runtime colors.
4. Only if needed and separately approved for controller memory, `save-aura-boot --confirmed-preview` stages the previewed normal-bank colors and issues one settings commit, then records the local handoff. No shutdown-bank command is sent. The commit is controller-wide and firmware may also retain other staged state. This is not a firmware update. There is no readback or guaranteed undo. Never retry automatically after an interrupted save. The last attempted frame is recorded before writing. Inspect before considering any repeat.
5. The frozen handoff colors are independent of future live edits. Repeat preview and enable to change them. With the app closed, removing just `.aura-boot-handoff-v1` disables future handoffs. It does not undo controller memory. Keep `.aura-boot-preview-v1`, `.aura-boot-commit-v1` and the lock file private. These records are outside profile import/export. Older builds still use `.aura-dark-boot-v1` and may attempt Off if that record is absent. Never delete that marker for this experiment.

Check success by process exit code, for example Start-Process with -Wait and -PassThru. The GUI executable may have no console. The command does not reboot or shut down Windows.
