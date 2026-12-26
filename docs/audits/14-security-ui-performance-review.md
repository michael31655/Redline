# Audit 14 — Security, UI, and performance

This review covers the current Windows Rust source, including the
single-process RAM changes. The findings below describe code paths and
verification limits. This is the merged baseline. Track fixes and outstanding checks in [Astra](15-astra.md).

## Security

1. **Prioritize isolation for native EQ and microphone boost state.**
   The Redline editor and audio engine share control files under Public
   Documents. Creation inherits the parent directory permissions, and the
   reader checks file size without verifying the writer's identity or the
   file's owner. The checked Windows parent grants inherited modification
   rights to interactive users, services, and batch processes. A deployment
   that inherits those permissions can allow another local account to
   interfere with active audio settings. This review verified the source
   and the parent's access rules. It did not exercise a deployed effect or
   demonstrate code execution. Scope the state to the intended user and
   audio engine, enforce ownership and permissions, and test two local
   accounts. [Shared state](../../src/eq_shared.rs#L91) ·
   [Audio engine reader](../../src/eq_apo.rs#L512) ·
   [Windows file security](https://learn.microsoft.com/en-us/windows/win32/fileio/file-security-and-access-rights)
2. **Validate legacy profiles before restoring active settings.** The
   legacy path checks size before a separate read, decodes the outer
   structure, and restores entries without the setting-specific
   validation used for current presets. File changes between the size
   check and read can also defeat the intended read bound. Use a bounded
   read on the open handle and validate all present entries before
   committing a restore. Cover legacy startup seeding and Load Profile
   with isolated fixtures. [Legacy reader](../../src/window/profile_backup.rs#L149) ·
   [Setting validation](../../src/window/profile_backup.rs#L276) ·
   [Restore](../../src/window/profile_backup.rs#L477)
3. **Tighten the native audio elevation entry point.** Native headset
   binding can request administrator approval for the current
   executable, which may be a portable copy. Use a verified installed
   entry point for privileged audio registration and preserve explicit
   approval for the machine change. The separate hardware DLL loader
   restricts dependency search to defined locations and trusts the
   binaries beside the portable app. The review found no demonstrated
   elevation exploit. [Audio binding](../../src/window/headset/eq.rs#L274) ·
   [Module loading](../../src/hardware.rs#L165) ·
   [Windows DLL loading](https://learn.microsoft.com/en-us/windows/win32/api/libloaderapi/nf-libloaderapi-loadlibraryexw)
4. **Review when imported automation activates.** Importing a preset can
   reload saved macro and hotkey registrations. A binding can later emit
   input when triggered. Show changes to automation before activation,
   including the new triggers, and test preset imports without executing
   an imported macro. [Import](../../src/window/background.rs#L472) ·
   [Reload](../../src/window.rs#L1171) ·
   [Registration](../../src/window/panels/macros.rs#L374)

The optional private EQ installer explicitly lets the user enable the
machine-wide DisableProtectedAudioDG setting. Treat this as an installer
security decision and verify consent, pre-existing policy, upgrade and
removal separately. The single-process RAM changes retain the signed module
pin and normal Windows driver permission check. [Private EQ installer](../../installer/private-audio.wxi#L55) ·
[Microsoft APO guidance](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/implementing-audio-processing-objects) ·
[RAM driver check](../../hardware/ram/src/protocol.rs#L99)

## UI

1. **Save Profile can export stale RAM and Pump colors.** The global save
   flushes several open editors and exports the settings on disk. The
   RAM and Pump draft edits are written by their page-level Save and
   apply. Write those drafts locally as part of Save Profile, keeping
   hardware application a page-level action. Check both export and
   import with a changed draft. [Global save](../../src/window.rs#L1148) ·
   [RAM save](../../src/window/ram_bridge.rs#L214) ·
   [Pump save](../../src/window/led_pages.rs#L677)
2. **A missing or incompatible RAM DLL can leave a blank editor and an
   active Save button.** Feature selection allows the page to open.
   When bridge creation fails, painting and saving have no RAM bridge.
   Surface the load failure in the page and disable its Save action
   until the module is usable. Check the missing-DLL and omitted-feature
   cases separately. [Page creation](../../src/window.rs#L1501) ·
   [Save routing](../../src/window.rs#L716) ·
   [Bridge construction](../../src/window/ram_bridge.rs#L55)
3. **Opening the RAM picker during Apply can suppress hardware preview
   for the lifetime of that picker.** The picker captures the absence
   of a preview sender while Apply is busy. Apply completion does not
   reconnect that picker. Preserve operation ordering while allowing
   preview to resume or show why it is temporarily unavailable.
   Physical verification requires a working standard-session driver
   path. [Open picker](../../src/window/ram_bridge.rs#L259) ·
   [Apply completion](../../src/window/ram_bridge.rs#L372)
4. **Add keyboard and accessible controls where custom painting hides
   them.** The tray popup handles Escape, and Open and Exit activate
   through the mouse. The RAM LED buttons have empty captions and use
   the same border for selected and focused states. Add keyboard menu
   activation, accessible LED names and a distinct focus indicator.
   Verify Windows keyboard and screen reader behavior. The existing
   resize bounds test omits RAM, Pump and Game Profiles. Extend coverage
   to actual controls and interaction at representative sizes.
   [Tray commands](../../src/window/background.rs#L353) ·
   [RAM LED creation](../../hardware/ram/src/ui.rs#L638) ·
   [RAM focus paint](../../hardware/ram/src/ui.rs#L954) ·
   [Resize tests](../../src/window/panels.rs#L568)

## Performance

1. **Move repeat hardware and storage work off the UI thread.** Game
   profile switches and background refresh can perform HID lighting and
   DPI work on the window thread. System and Mouse Lighting saves wait
   for the shared color preview and then perform file and HID work inline.
   Profile Save, Load and Import also write or restore multiple files
   synchronously. Capture the draft on the UI thread, serialize the
   storage and hardware work on workers, and publish results back to
   the UI. Preserve the latest profile when focus changes rapidly.
   [Profile switching](../../src/window/game_profiles.rs#L173) ·
   [Lighting save](../../src/window.rs#L1612) ·
   [Preview queue](../../src/window/color_picker.rs#L47) ·
   [Profile commands](../../src/window/background.rs#L437)
2. **Keep cooling ownership operations responsive.** Starting a plan may
   wait for a pending sensor snapshot. Returning to firmware and quitting
   can wait for the active controller worker to finish. Perform the wait
   off the UI thread while retaining explicit stop, firmware confirmation,
   and start ordering. Check slow and disconnected controllers before
   changing that ordering. [Start session](../../src/window/cooling.rs#L135) ·
   [Snapshot join](../../src/window/cooling/sensors.rs#L249) ·
   [Controller stop](../../hardware/commander/src/session.rs#L131)
3. **Avoid redundant HID enumeration.** The main lighting apply creates
   a HID context before filtering requested routes. Several Windows
   modules enumerate separately. Initialize the main HID context only
   for routes that need it. This is a source observation and still needs
   measurement with representative devices. [Host apply](../../src/main.rs#L231) ·
   [Aura backend](../../hardware/aura/src/protocol.rs#L9)
4. **Bound RAM preview work.** The worker coalesces when it drains an
   unbounded channel. Successful writes to all four DIMMs include at least
   one second of configured settling sleeps before bus and enumeration
   overhead. This is a code-derived lower bound for the write pass, not
   a measured response time. Keep one pending preview frame, preserve
   Cancel and final Apply ordering, and measure on supported hardware
   before changing identity, CRC or settling checks.
   [Preview worker](../../src/window/led_pages/ram_hardware/preview.rs#L21) ·
   [Frame checks](../../hardware/ram/src/protocol.rs#L298) ·
   [Bus apply](../../hardware/ram/src/protocol.rs#L403)

## Verification

- The single-process RAM build passed 137 enabled Rust workspace tests,
  with six ignored, using one test thread. The Windows module UI and AIO
  manifest diagnostics passed with matching built modules.
- The normal-session RAM driver diagnostic verified the signed SMBus file
  and received Access denied before any bus commands. The editor still
  saves presets locally. Live lighting, brightness preview, Cancel on the
  hardware, and full Apply remain blocked in that session.
- UI and performance findings come from source and existing harness
  coverage. This review did not collect fresh visual, input, timing,
  memory or CPU measurements. Security review covered source and
  read-only Windows permissions. Installer and audio behavior were
  not exercised on the desktop. See the
  [hardware acceptance checklist](../../PROJECT_HANDOFF.md#official-test-checklist).
