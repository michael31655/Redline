# Astra review and test plan

Astra starts at main 28476f4, which includes the former qwen-modular branch.
Keep the existing running release intact. Use target/validation/astra for
offline builds and an isolated LOCALAPPDATA marker. No live probes, device
writes, setup, registration, startup changes or restarts during this pass.

## Isolated build

The candidate is in target/validation/astra/release. It is a local build,
not a GitHub binary release. Keep .no-startup-sync beside redline.exe.
It suppresses automatic Run-entry repair. The explicit startup checkbox
still works. A second copy now checks for an existing window before any
automatic repair. This is not a hardware sandbox. A normal launch can
use real settings, contact devices and apply the saved cooling profile.
Do not open it alongside the owner's running build.

- 155 offline tests passed, six opt-in tests stayed ignored and the SMBIOS
  inventory test was explicitly filtered. This replaces the interim totals
  below. A fixture LOCALAPPDATA and Redline/.local-storage marker isolated
  test settings. Use one test thread.
- All-target Rust lint check passed without warnings using the matching
  MSVC Clippy driver and the explicit Windows GNU target. The compiler and
  optimized build used Windows GNU. No packages were downloaded.
- Static export and file-copy checks passed for AIO, Aura, Commander, Firefly,
  Keyboard and RAM. The staged SMBus module matched the pinned size and SHA-256.
  No installer or driver was executed. The packaging PowerShell and six XML
  files parsed. MSI actions, real deployment and hardware are unverified.
- RAM is still one process. Normal-session access to PawnIO previously failed
  before bus traffic. No elevation, new service or permission change was added.
- Future acceptance needs a planned switch from the working build, a settings
  backup and explicit approval for live testing. Check the mic with a recording
  outside any call. Keep a matching Commander DLL, and verify firmware return
  on exit. Test automatic startup path repair separately from this candidate.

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
  worker. RAM transport, controller firmware and driver policy remain unchanged.

### Deferred acceptance

- [ ] Test standard-user setup and elevated setup. Confirm WriterSid matches
  the intended desktop user, Local Service can read, another account cannot
  change state, and the loaded APO bypasses missing or unsafe state.
- [ ] Verify repair, upgrade, different-user install, uninstall, private audio
  opt-in, existing policy, and mismatched helper rejection in a test environment.
  Setup currently treats automatic audio attachment as best effort.
- [ ] Review imported hot keys and a full restore, decline both, then accept a
  harmless preset. Verify no activation before consent and no partial writes.

## Wireless microphone

Headset → Device → Hide active mic LED is an experimental, wireless-only
session. The owner explicitly approved optional software ownership. The
choice is never persisted. Logo RGB is the optional third field of headset
preferences. Existing one- and two-field files are accepted. The color is
used only during software sessions. Battery and logo share the LED packet.
Sleep and brightness changes are routed through the same worker while active.

The [Virtuoso SE implementation](https://github.com/jurkovic-nikola/OpenLinkHub/blob/main/src/devices/virtuosoSEW/virtuosoSEW.go)
and [protocol reference](https://github.com/AlejandroSocas/VirtuosoControl/blob/main/virtuoso_control.py)
use software mode and planar logo, battery and mic data. This Rust candidate
targets the wireless capture endpoint and receiver only. It starts muted
and uses Windows endpoint mute, not a hardware privacy guarantee. The LED
is a requested display, not independent confirmation of silence. There is
no receiver re-pairing, firmware flashing or service. A crash, lost link
or rejected command can require a power cycle. Never silently unmute on exit.

- [ ] Outside calls, check the firmware button before opt-in. Decline once.
- [ ] Confirm opt-in starts muted. Check a local test recording and Windows
  input meter. Press once for active/dark and again for muted/red. Check a
  held button, external mute, reconnect, Cancel on logo edit and battery status.
- [ ] Turn the option off and verify firmware mode, then repeat with Exit.
  Verify Windows mute separately. If control fails, power-cycle the headset
  and verify mute manually before using it. No automatic re-entry on launch.
- [ ] Confirm the SE acknowledges each buffer command. A missing or rejected
  reply aborts and attempts firmware return. Do not relax this without evidence.

## UI

- Save Profile flushes confirmed RAM and Pump color edits without invoking
  either page's Apply. Untouched defaults do not overwrite a preset.
- Missing or incompatible RAM editor shows repair guidance and disables the
  shared footer. Opening the picker during an apply now explains when to retry.
  Pump and RAM no longer share a timer. Both swatches track the selection.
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

- RAM preview retains one pending frame. The test replaces it 10,000 times
  and closes with a restore frame. The worker applies that last frame before
  ending. Slot replies require exactly four known states and at least one
  supported DIMM. No change to timings, driver access or process count.
- Host lighting creates the shared HID context only for a legacy route.
  The headset report reuses an inventory and avoids a second receiver
  connection for endpoint selection while the mic worker owns the receiver.
  Logo changes no longer overwrite an unsaved mute selection.
- A temporary worker serializes game lighting and DPI changes, page lighting
  saves including keyboard, full preset export, read and commit. Editor
  actions temporarily disable edits. The picker, review, confirmation,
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
