# Official test checklist

Use only the matching subsection after the owner approves live testing. [Active order and builds](PROJECT_STATUS.md#6-next-steps) override old examples. The [latest protocol](docs/handoffs/05_TEST_AND_VALIDATION.md) supplies detailed steps. A checked box records evidence on that build only.

Use this checklist when the release candidate is ready for live testing. **Solo** means the user can run the check from Redline or normal Windows controls. **Together** means we should review the baseline and results together, especially before touching device memory or cooling. For each check, record pass, fail, blocked, or not applicable, plus the Redline build, Windows version, connection mode, and relevant log excerpt. Keep serial numbers, pairing data, and personal paths out of Git.

## Before the official session

- [x] **Offline build review for `0028fee`.** [Evidence](docs/audits/16-offline-hardening.md#6-installer-and-release). Repeat for any new candidate. Run the locked Rust tests, build the release EXE, and rebuild the setup and portable ZIP from that same EXE. For current builds check the [conditional RAM prerequisite](docs/audits/19-admin-ram-startup.md#packaging), both headset effect registrations, and the attach and cleanup actions. Record package inspection and live installation as separate results.
- [ ] **Together.** Save the current Redline profile and copy the Redline settings and presets folder to a private recovery location. Record any existing PawnIO installation, current vendor app startup states, current headset audio endpoints and mute behavior, and the cooling controller's idle readings.
- [ ] **Together.** The owner reported removing iCUE, Synapse and Armoury Crate. Preserve the current installation and startup state. Never reinstall them for a test. If a vendor app takes control of a device, record which setting gets overwritten. Only pause a specific competing app for an isolated check once the user agrees. Restore it afterward.

## One-run setup, repair, and uninstall

- [ ] **Together.** Confirm minimal, complete, omitted and repaired feature sets by comparing installed DLLs and markers to actual device choices. Verify Pump alone includes Commander transport, Cooling alone works without AIO and omitting Aura leaves other pages usable. Measure installed size. Keep the portable folder separate.
- [ ] **Together.** Only in a separately approved isolated full Setup run, check Enable RAM startup. Follow [administrator acceptance](docs/audits/19-admin-ram-startup.md#offline-verification-and-remaining-gates). Compare missing and preinstalled driver states and count prompts.

- [ ] **Together.** In a clean test environment select only RAM with Enable RAM startup unchecked. Confirm
  `ram.module` and `RedlineRam.dll` are installed. Save and reopen a 24-color
  preset. Remove the feature, confirm the page and DLL are absent, then
  restore it and verify the preset survived. No driver or service should appear.

- [ ] **Together. Primary acceptance test.** With a supported AMD system and the wireless headset connected, run only `Redline-Setup.exe`. Complete any restart requested by setup and open Redline from Start. Verify Setup leaves any shared driver unchanged. The same setup run registers playback EQ and mic boost and links them to the active headset endpoints. Compare vendor apps and startup states before and after. Press the physical mic mute button and verify silence in a recording, then unmute and verify the signal returns.
- [ ] **Together.** From a normal Windows terminal run `& "$env:ProgramFiles\Redline\Redline.exe" check-ram-driver`. Expect a diagnostic explaining administrator sign-in without driver access. Run the same executable with `check-headset-audio` and verify both effects report registered and linked. These are read-only diagnostics. Complete the RAM and headset behavior checks below before marking the one-run test passed.
- [ ] **Together.** With Enable RAM startup unchecked, verify a clean installation does not add any shared driver. Use a spare machine or isolated Windows test environment if the daily-use PC already has the driver. With the headset absent, setup should finish and register the effects. Connecting the headset later should let **Save and apply** connect the endpoint from within Redline.
- [ ] **Together.** Try upgrading and repairing on a test installation. Existing profiles and startup choices remain available, the Start shortcut launches the correct build, and the newer audio library registers. Confirm uninstall removes Redline's installed app and owned audio bindings while normal headset audio, the physical mute and saved profiles still work. Leave existing shared drivers and vendor applications unchanged.
- [ ] **Solo.** Extract the full portable ZIP into its own folder and open `Redline.exe`. Verify the UI and existing settings open. Confirm the setup and portable builds display the same feature set. If Windows or the driver blocks a feature, record the exact message.

## Interface, profiles, and background use

- [ ] **Solo.** Review UI with the owner before device writes. In a disposable profile make four distinct saves. Verify three previous versions, Import Preset review, cancel and recovery. Check that Export report contains no private content.

- [ ] **Solo.** Open every page and subpage, including Settings through the gear. Verify the selected tab is highlighted when entering a section. Check the title-bar, taskbar, tray, and headset gauge icons.
- [ ] **Solo.** Resize from compact to wide, maximize, and restore. Try both normal and increased Windows display scaling. Confirm text, dropdown arrows, checkboxes, tooltips, and buttons fit. Watch the keyboard, mouse image, and cooling graphs for flicker, sudden size changes, or displaced text.
- [ ] **Solo.** Try the color wheel, RGB and hex input, cancel and reopen, and live preview on compatible hardware. Check that **Save and apply** confirms the result and persists the selected page after reopening Redline.
- [ ] **Solo.** Use **Save Profile**, verify the confirmation and separate shareable files under Documents > Redline > Presets, change settings, then use **Load Profile**. Import one preset and verify only its intended category changes. On an isolated copy, test a legacy preset and a malformed preset. Use `check-storage` and verify the Logs folder and clear error messages if Windows blocks storage.
- [ ] **Solo.** Test Close to Tray both on and off. Reopen from the tray, exit from the tray, and toggle Launch at startup. Sign out and back in to confirm Windows starts Redline according to its setting and vendor startup entries stay as they were.
- [ ] **Together.** Measure RAM and CPU after opening the editor, after closing it to the tray, and after several reopen cycles. Verify hotkeys and macros still respond in the tray. Watch for duplicate processes or persistent resource growth. Sleep and wake are deferred.

## Keyboard, mouse, mousepad, and automation

- [ ] **Solo.** On the keyboard, start a drag in the empty gutter from multiple corners. Select individual keys, drag over multiple keys, add to the selection with Ctrl, and check the Profile key and number pad stay readable at compact size. Try both uniform and per-key lighting. Save and reopen distinct local profiles.
- [ ] **Together.** Verify **Use onboard lighting** and the keyboard's physical Profile key restore or select its existing onboard settings. Treat new keyboard onboard writes as pending until backup, readback, and recovery are verified.
- [ ] **Solo.** On Mouse > DPI, try each profile count from one through five. Exactly that many rows and active choices appear. Verify hidden values return when the count increases, the active profile stays valid when the count shrinks, and previous and next wrap using only the enabled profiles. A single profile should stay put. Verify equal X and Y values.
- [ ] **Together.** Test both ordinary software DPI hotkeys and the verified DPI-only replacement pair. Use a harmless test window to check that replaced buttons switch DPI without sending their previous action. Confirm the primary-display DPI notification shows the correct number, updates rapidly, and disappears after a short time. Shrink the profile count with the onboard pair active, then verify firmware cycling and Restore recover the original mappings and stages.
- [ ] **Solo.** Test the physical button map, input identification, shortcut assignment, and switching among mouse profiles. Set different colors on Mouse and Mousepad, confirm each device responds independently, then unplug and reconnect one device to verify detection and recovery.
- [ ] **Solo.** Start with an empty macro list on a clean test profile. Add, edit, and delete multiple named macros. Record into a harmless editor, reorder steps, and verify key presses, releases, mouse inputs, text and millisecond delays. Trigger from a keyboard key and a mouse button. Test repeat while held, emergency stop, and release of held inputs when playback stops.
- [ ] **Solo.** Launch a test program and select it from the running-program picker. Save the game profile, close the program, then verify the saved profile remains editable. Scope a macro to the same program. Switch focus between it and the desktop. Confirm the correct bindings, macro, DPI, and lighting activate and the desktop settings return. Check that cooling stays on its current plan.

## Headset

- [ ] **Together.** Start with [wireless playback and physical mute](docs/handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first). Distinguish charging from USB audio. Test receiver-only playback, USB fallback and return without changing default endpoints or enabling mute control through EQ. Record each build separately.
- [ ] **Together.** Verify [EQ with Windows Sonic](docs/archive/PROJECT_HANDOFF.md#headset-playback-and-windows-sonic) for stereo and an active spatial title. Use the same saved preset and preserve the original settings. Keep boost, LED, physical mute and device voice prompts separate from app notifications.

- [ ] **Together.** Verify actual playback using an obvious EQ curve and bypass at a comfortable level. Load the built-in Virtuoso AutoEq preset and import a compatible text preset. Check that filter count, preamp and graph match and the preset survives a restart. Record the same phrase with mic boost at zero and a nonzero value. Check that Windows volume, default device selection, and other audio devices remain as expected.
- [ ] **Together.** Verify the physical mic button before and after EQ and mic boost, with Redline open, in the tray, and exited. The microphone stays silent when physically muted and resumes when unmuted. Test after a wireless reconnect. Sleep and wake are deferred. Test wired audio only for a separate validation case if the user agrees.
- [ ] **Solo.** Confirm wireless battery readings, charging status, red terminal outline, percentage on hover, and low-battery alerts. Verify the gauge disappears when the wireless headset disconnects and returns when it reconnects. The queued Device-page update landed (minutes field removed); verify the Sleep mode switch keeps its existing timeout without displaying a minutes field. Check firmware-controlled logo brightness.
- [ ] **Together.** Use a disposable profile. Check the shared logo draft on Device and Lighting, both earcups, Cancel, saved brightness and the separate logo permission. Repeat with Hide active mic LED on and off. With both switches off verify firmware handback. Check physical mute and unmute after a wireless reconnect.
- [ ] **Together.** Run `check-receiver` to verify the existing wireless link. Native receiver re-pairing is a separate, pending recovery test. Keep the current pairing intact until the protocol and recovery procedure are validated and the user agrees to that test.

## Private audio follow-up

Do the regular package first. No approval to change Windows policy is implied.

- [ ] **Together.** Only in an approved disposable Windows environment test the [private engine](docs/archive/PROJECT_HANDOFF.md#private-audio-installer-validation) separately. Cover installation, upgrade, repair, removal, absent headset, occupied slots and existing Equalizer APO. Verify unrelated effects and startup settings remain unchanged.
- [ ] **Together.** Verify unchecked unsigned-effects defaults, pre-existing enabled or disabled policy and cleanup only of installer-owned settings. Keep private binaries out of Git. Repeat playback, spatial and mute checks for that exact engine.

## System lighting and cooling

- [x] **Together.** On portable build `9785ae3`, verify reversible live fan duty, acknowledge a pump RGB frame while fan control remains active, and verify that the **Use firmware** backend returns the controller to firmware mode.
- [x] **Together.** With iCUE closed, verify automatic Cooling telemetry, a live Fixed % change from **Save and apply**, controller acknowledgement of the pump frame while fans run, and the **Use firmware** button.
- [ ] **Together.** Verify tray exit and installer module-selection combinations. Review live resize across display scaling settings. Individual pump LED mapping is deferred.

- [ ] **Together.** Test physical ARGB headers 1 and 2 using distinct colors. Header 3 and the motherboard logo already passed a two-way live isolation check. Verify **Connected** only when Aura positively reports occupancy. The active header 3 reported **Unknown**.
- [ ] **Together.** Confirm RAM lists four editable slots and shows physical occupancy correctly. Save and reload all 24 colors. After separate approval, run the [administrator startup and RAM checks](docs/audits/19-admin-ram-startup.md#offline-verification-and-remaining-gates).
- [ ] **Together.** Verify the center and rings against the physical pump. Identify which of the eight additional points are visible. Keep any unverified addresses labeled in the test notes. Verify changing pump lighting leaves pump speed alone. On a shared RGB stream, check that Redline preserves fan lighting and reports when it cannot safely apply the pump preset.
- [ ] **Deferred.** Verify Fixed RPM and custom curve behavior with a conservative plan. Live fan channels, pump RPM, coolant, and the Fixed % response already passed. Confirm the intended fan responds and pump output remains stable.
- [x] **Together.** Verify the saved 35% plan after Windows Restart. Confirmed a new boot, the sign-in Redline process, the first acknowledged Commander write, and the unchanged plan. The user confirmed prompt application.
- [ ] **Deferred.** Verify the same startup behavior after a separate full shutdown and power-on. **Use firmware** previously passed live. Onboard writes and sleep and wake checks are deferred.

## Motherboard boot and shutdown lighting

- [x] **Together.** Confirm both zones start rainbow before Windows using BIOS Setup. The BIOS setting that turns Aura off kept both zones dark even while Redline was running, so the user restored Aura On.
- [x] **Together.** Confirm the normal-bank Off test. The logo and header 3 stayed dark when off and during power-on. Redline restored both when it launched in Windows. An explicit shutdown logo color in the same commit still left the LEDs off at shutdown. The user chose dark shutdown instead of further shutdown-color tests.
- [x] **Together.** Check the automatic dark-boot release. The board stayed dark while off and cycled rainbow on both power-on and Restart.
- [ ] **Together, after approval.** Check temporary logo and header 3 static colors on Restart and cold power-on. Follow the trial protocol. Record off-state separately. Leave memory untouched unless specifically authorized. Headers 1 and 2 still need physical confirmation.
