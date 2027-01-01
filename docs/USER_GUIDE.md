# Redline user guide

Redline runs on Windows. See the [README](../README.md) for build and installer
commands and the [test checklist](../PROJECT_HANDOFF.md#official-test-checklist)
for hardware validation.

## Getting started

- Pick a lighting page, select **Choose color**, and use the wheel, hex field,
  or RGB fields. **Save and apply** writes the page's settings and attempts the
  hardware update. Preview and hardware output depend on device access.
- **Settings → Launch at startup** registers Redline for Windows sign-in.
  Keep the executable at a stable path. Sign-in reapplies the saved device
  lighting it supports and starts a compatible saved cooling plan. RAM and
  per-LED pump settings have their own editors.
- **Close to Tray** hides the window and releases the editor controls while
  Redline keeps monitoring devices and handling shortcuts and macros. Use
  the tray menu to reopen or exit. Closing the window exits when Close to
  Tray is off. If Windows cannot add the tray icon when closing, Redline
  keeps the editor open and shows an error. Retry or turn off Close to Tray to exit.
- **Save Profile** updates every shareable preset. **Load Profile** loads
  the categories it finds in the Presets folder. **Import Preset** reads
  one .redpreset category. Review changes in Settings, then choose
  **Load settings** or **Cancel**. Leaving the page cancels a pending review.
  Load and Import write a recovery copy before
  updating the active settings. Save open edits before loading or importing.
- The preset folder is **Documents → Redline → Presets**, or
  **Local AppData → Redline → Presets** when Redline uses local storage.
  Run **check-storage** to see the active location. Redline creates missing
  presets from active settings on launch and preserves preset files that
  already exist. An older whole-profile backup can seed the first set of
  presets. **Save and apply** updates the current category where it has a
  shareable preset.

## Keyboard, DPI and macros

- **Keyboard** supports clicking individual keys and dragging a selection
  rectangle. Hold Ctrl while dragging to extend the selection. **Save and
  apply** stores the per-key desktop override and sends it to the keyboard.
  Use the **Local profiles** controls to store or load three layouts.
  **Use onboard lighting** hands lighting back to the keyboard. Its physical
  Profile key selects the onboard slots.
- **Mouse → Lighting** and **Mouse → Mousepad** control each device's color.
- **Mouse → DPI** offers up to five stages from 100 to 16,000 DPI, with both
  axes set together. Click a number to replace it and type an exact DPI.
  Every slider shows the full 100–16,000 range. Drag the thumb to follow
  the pointer or hold Shift while dragging for 1 DPI per pixel. Arrow keys
  adjust by 1 DPI. Typing and dragging edit the draft until Save and apply.
  **Profile count** sets how many stages are visible and
  eligible for cycling. Skipping a blank stage keeps its stored number
  available for later. **Save and apply** also updates stages for an existing
  verified DPI-only button pair when supported. In Astra beta you can keep
  editing while the mouse responds. If the status says the profile saved
  but applying failed, the file is on disk. Check the connection before
  retrying. A new edit clears the confirmation for the previous draft.
- With that pair configured, press either button behind the wheel. The
  active profile name turns red and the selector follows the mouse. Hot Keys
  shows the live profile and DPI too. Give each enabled stage a different
  DPI so Redline can identify it. Switching leaves unsaved numbers intact.
- **Mouse → Hot Keys** has a clickable Naga button map and four software
  profiles. Use **Detected inputs** or **Identify** to match side buttons
  that emit Windows input. Ordinary assignments listen for that input and
  leave its original Windows action active.
- **Write DPI pair** programs the selected stage buttons on supported mouse
  memory so they change stages without also emitting the old action.
  **Replace input** programs a verified replacement on supported wheel or
  side buttons and stores a device-specific recovery file. Software actions
  on those replacement triggers require Redline to be running. Redline
  verifies identity and reads changes back. **Restore all** recovers the backed
  up mappings and DPI settings. These mouse actions run immediately.
- **Macros** combine keyboard and mouse actions, typed text, and delays in
  milliseconds. Assign a shortcut or use **Run saved macro** in Hot Keys.
  **Record** captures key and button changes plus delays in the first other
  window you use. Press Esc or **Stop** to finish. **Hold to repeat** uses a
  single keyboard key or an assigned mouse button. Ctrl+Shift+F12 stops
  playback when Windows lets Redline register the shortcut.
- **Settings → Game Profiles** can select a running program from a list.
  Focus can select a DPI, a color for the configured lighting zones, or one
  of four mouse button profiles. Redline restores desktop settings when
  the game loses focus. Macros can use the same executable name. Cooling
  continues to use its own plan.

## Headset (Virtuoso SE)

Choose **Device** and enable **Hide active mic LED** to turn off the
green light while speaking. Select **Save and apply** to remember it
when Redline starts or the headset reconnects. The approved daily build
supports this over wireless. The held beta also supports USB.

When Redline handles the button, pressing it should still toggle mute.
Red means muted. Check actual speech and silence outside a call before
relying on the light. Loss of control can trigger a protective mute.
Redline clears that mute when the headset reconnects. It never clears a mute
you chose. If Redline was closed in between, press the mute button once.
After an unexpected exit, reopen the matching build with the headset on.
If recovery cannot confirm the previous session, power the headset off
and on, then verify the Windows microphone state.

**New in development** — On **Lighting**, both earcup logos share one
static color and brightness. **Choose color** previews the selection.
Cancel restores the previous color. Brightness updates the preview
and is sent to the connected headset on **Save and apply**.
With **Control logos and mute button** enabled, Redline keeps logo
control even if the green mic light is left visible. Either checkbox
requests software control of the physical button. To return to firmware,
turn both off and save on each corresponding page. With both off, custom
logo color is a preset only. Test this new option with a separate profile.
The daily and beta builds ignore the separate logo permission. If using an earlier development profile, save Headset once in the new version before switching back.

- **Device** reports connection mode, battery and charging state, and
  polling rate where available. It exposes logo brightness and a **Sleep
  mode** switch that preserves the headset's current timeout. **Voice
  prompts** covers connection and low-battery alerts. The optional wireless
  battery gauge shows the percentage on hover and a bolt while charging.
- **Audio** sets playback and mic volume and mute on the Windows endpoints.
  You can enable up to +18 dB of mic boost. The capture effect preserves
  silence, and the physical mute button defaults to firmware control.
  **Windows Sonic** depends on the Windows build and selected endpoint.
- **EQ** has ten adjustable bands, a response graph, and bypass. Its AutoEq
  choices include RTINGS parametric, fixed bands, and gentle correction.
  **Import EQ** accepts supported Equalizer APO text presets with a preamp
  and up to ten active peaking or shelf filters. Normal Redline Setup
  installs the native playback and mic effects. The optional private
  Equalizer APO engine is a separate installer choice, and an existing
  Equalizer APO installation can also be used. Installing or attaching
  headset effects may require Windows approval.
  In Astra beta, one EQ preset covers both identified headset outputs.
  **Save and apply** reports wireless, USB or both. If it reports only USB,
  check that the receiver is connected and available for playback in Windows.
  If you first connect an output after installation, save EQ again with
  that output connected. The portable EXE alone cannot install the Windows
  audio effect. An older installed helper may need matching Setup.
  Check the line above the response graph. **Preset linked** means the
  saved EQ matches the effect configuration. **Reapply EQ** means the
  settings differ. **EQ not linked** means the output lacks the effect.
  **EQ off** indicates bypass. Check actual playback separately.
- **Windows Sonic** shows its current state below the button. **Sound settings**
  opens the Windows controls when switching directly is unavailable.
- **Receiver pairing** reports the
  detected link and receiver state. The **check-receiver** diagnostic reads
  those identities without pairing or changing firmware.

## System lighting and cooling

- **RAM Lighting** shows four DIMM slots with six selectable LEDs each.
  All 24 LEDs start selected. Click or drag to narrow the selection, or choose a DIMM. Ctrl adds to a
  selection. You can save colors for empty slots. The wheel and brightness
  preview colors on screen. **Save preset** saves all four slots locally.
  On supported AMD systems, full Setup offers **Enable RAM startup**.
  This installs the signed PawnIO driver if missing and runs Redline as
  administrator at sign-in. Setup copies your trusted settings and macros
  once. Restart if prompted, otherwise sign out and back in. Use Redline
  from the tray. If PawnIO is only partially installed, repair it first.
  Later opt-in through Settings requires PawnIO and a separate approval.
  Use **Disable RAM startup** before uninstalling. The shared driver stays
  installed. This flow still needs live testing.
  See the [RAM validation notes](modular/RAM_MODULE_REPORT.md).
- **Pump Lighting** initially selects every LED. All channels in the detected
  layout are visible. Use quick groups or drag to select a subset. It routes RGB
  through the Commander transport, sharing the live controller session if
  one is active. Pump lighting does not adjust pump speed.
- **Mobo Lighting** controls the Aura logo and ARGB headers. **Connected**
  means Aura reported an attachment. **Unknown** can also appear on a
  header with a strip attached. Each selected header uses the saved LED
  count, up to 120. The development build applies saved colors in Windows.
  It no longer automatically writes Off to the motherboard. Startup lighting
  before Windows depends on the board. A separate [static color trial](handoffs/05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial)
  is pending. Normal Save and apply never saves effects to controller memory.
- **Cooling** monitors a supported USB controller while the page is open.
  Graphs show up to a minute of sensor history, with a dash for unavailable
  readings. **Save and apply** starts or updates a compatible software plan.
  A matching saved plan can start automatically at launch or sign-in when
  one eligible controller is present. **Use firmware** returns control for
  the current run unless you apply another plan. A running plan can
  continue in the tray. This controls fan channels, with pump RPM and
  coolant temperature used as sensor inputs.
- **Fixed %** has a 30% floor, and **Fixed RPM** adjusts duty using the
  measured fan speed. **Zero RPM** can stop a cool fan at or below 30 °C
  coolant. The safety floor reaches full duty by 45 °C. Invalid readings,
  sustained stalls, or lost communication can end the software session
  and cause Redline to attempt a return to firmware.

### Recover a previous version

Redline keeps up to three prior valid versions per changed preset in `Backups` beside `Presets`. Choose Settings, Import Preset, then browse to Backups. The 1- file is newest. If a backup copy is locked, the preset is still saved and the problem is noted in the local log. Review the changes and save the restored page. The local logo permission is excluded. Macro backups may contain private text. Do not share the folder.

### Local diagnostics

Choose Settings > Export report to replace `Redline-report.txt` in the active settings folder. The result shows module selections and checks saved presets, without scanning devices. Nothing is uploaded. Review the file before sharing. It reveals which modules you selected. Leave the rest of the folder private.
