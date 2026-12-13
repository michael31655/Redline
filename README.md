# Redline

A native Windows editor written in Rust. Install with `Redline-Setup.exe` and
open Redline from Start. For portable use, extract the full test ZIP and
keep its `Hardware` folder next to `Redline.exe`.
Setup lets you select which hardware Redline controls. It installs the supported
RAM driver and registers Redline’s headset audio effects when you select those
devices. Run `Redline.exe list-modules` to see the active choices.
Choose a device page or **System > Mobo Lighting**, then select **Choose color**.
The picker accepts hex and RGB and previews changes on supported devices.
**Save and apply** keeps the colors for that page across launches.

Turn on **Launch at startup** in **Settings** to start Redline at Windows
sign-in and apply saved lighting. **Close to Tray** lets Redline start
in the notification area and keeps it running when you close the editor.
Keep the executable at a stable path when using the portable build.

Redline stores settings under **Documents > Redline** and imports earlier
settings on first use. If Windows blocks file creation or replacement,
Redline uses `%LOCALAPPDATA%\Redline` for this account across launches.
Run `Redline.exe check-storage` to see the active folder.

**Save and apply** on a customization page saves that page and writes a
shareable `.redpreset` file. **Save Profile** in Settings writes all preset
files under **Documents > Redline > Presets**, or under the active storage
folder if Redline uses its fallback. Keyboard lighting, mouse lighting,
mousepad lighting, system lighting, DPI, hot keys, macros, cooling, and
preferences have their own files, together with shared brightness, game
profiles, and cooler lighting.

**Import Preset** loads one file and replaces settings in its category.
Save any open edits first. **Load Profile** loads the preset files in the
Presets folder and can still open a legacy `Saved Profile.redline` when there
are no new preset files. Both operations keep a recovery copy. Redline reads
the working settings at launch. Use the page's apply controls to send a saved
lighting, DPI, or cooling change to hardware immediately.
Windows sign-in registration, device recovery files and active control
sessions are separate. The **Logs** subfolder holds a rotating diagnostic
log and one previous file, each about 256 KiB.

Minimizing leaves the editor on the taskbar and asks Windows to trim its
working set. Passive monitoring releases its USB handle after each sample.
Closing the editor exits by default. With **Close to Tray** enabled, closing the
editor releases the UI and keeps lighting, hotkeys, and macros available.
Pages fit the window as it resizes. Long lists use the mouse wheel or arrow keys.
Hover over the Settings buttons for a description. Save Profile confirms
the folder it wrote to. The tray menu can reapply saved settings or return an
active cooling session to firmware.

## Keyboard, DPI and macros

- Select **Keyboard** in the sidebar, click keys or drag from the space around
  the keyboard to select them, then choose a color. Hold Ctrl to extend the selection. Save and load up to
  three local profiles. **Save and apply** sends the current edits and saves
  them as the keyboard override for subsequent Redline runs. **Return to
  hardware playback** clears that per-key override and gives the keyboard
  back control of its presets. The **Lighting** tab sets a uniform color.
- Keyboard edits are stored locally. The physical Profile key selects the existing onboard slots.
- **Mouse > Mousepad** controls mousepad lighting. **Mouse > Lighting** controls the mouse itself.
- **Mouse > DPI** stores up to five DPI profiles (100–16000 DPI), with the same value on both axes.
  Set **Profile count** to show one to five profiles and limit previous and next
  hotkeys to those profiles. Redline keeps the hidden values for later. Leave a
  visible DPI field blank to skip that slot when cycling. **Save and apply**
  updates any verified DPI-only pair already saved to the mouse. The active
  profile can be reapplied at sign-in.
- **Mouse > Hot Keys** has a clickable map and four Redline app profiles.
  Select a button on the map, or use **Detected inputs** and **Identify** to
  find the Windows input a side button emits. Assign
  **Previous DPI profile** to one button and **Next DPI profile** to another,
  or assign a shortcut such as Ctrl+Shift+M. Select **Save and apply** to activate an assignment.
  Assignments run while Redline is open, minimized, or in the tray. The underlying
  button input also reaches Windows, and firmware-only buttons that emit no
  Windows input cannot be assigned here.
  **Apply DPI-only** stores the selected physical buttons and the saved DPI
  stages directly in supported mouse memory. The two buttons switch stages without
  emitting their old Windows inputs. Use **Restore** to recover the
  original verified onboard settings. Redline checks the mouse identity
  before applying or restoring a memory profile, reads the changes back,
  and attempts rollback if verification fails. To change the stage list, save the new DPI
  profiles under **Mouse > DPI**.
- For supported wheel and side buttons, select the physical button on the map,
  identify its input if prompted, choose an action, and click **Replace input**.
  This installs a verified onboard trigger in place of the original input and
  saves a serial-specific recovery file. Redline reserves one function key
  from F13–F24 per replacement while the mouse is connected. Software
  actions require Redline to be running. **Restore** restores the original
  onboard mappings and DPI settings.

- **Macros** starts empty. Add named macros with an ordered list of keyboard,
  mouse, text, and delay steps. Delays are in milliseconds. Enter an
  optional keyboard shortcut, or choose **Run saved macro** in **Mouse >
  Hot Keys** and enter its name. Enter a game executable name to scope a
  macro to that game while it is in the foreground.
- **Record** captures keyboard and mouse button edges and their delays in the
  first other window you use. Press **Esc** or click **Stop** to add those
  actions to the editable sequence, then save it. **While held** repeats a
  sequence using a single-key shortcut or an assigned mouse button. Use
  **Ctrl+Shift+F12** to stop playback when that shortcut is available.
- **Settings > Game Profiles** lists running programs when you open the picker.
  Choose a program to link a DPI value, a color for saved lighting zones, or
  one of the four mouse button profiles. Existing profiles can be edited when
  their program is closed. Redline
  restores your desktop settings when the game loses focus. Macros can use
  the same executable name on the Macros page. Cooling stays on its own plan.
## Headset

The Virtuoso SE **Headset > Device** page automatically reads battery and charging state,
receiver polling rate, logo brightness, and the sleep timer. Use **Save and
apply** to keep the device settings. Enable voice prompts for wireless connection
and low-battery alerts through the default Windows audio output. Enable the optional Windows
notification-area battery gauge to check the level while Redline runs in
the tray. It appears for a connected wireless headset, changes color
with charge level and shows the exact percentage on hover. The gauge
preference is included in **Save Profile**.

**Headset > Audio** changes playback and microphone volume and mute on
the Virtuoso SE Windows endpoints. **Save and apply** saves an optional
boost from 0 to +18 dB. The capture effect amplifies the signal Windows receives
and keeps silent buffers silent. The physical mute button remains under headset
firmware control. The **Windows Sonic** control applies to the active
Virtuoso SE output on supported Windows builds. **Headset > EQ** has ten
adjustable playback bands, a response graph, and a bypass switch.
**AutoEq presets** includes the RTINGS parametric and fixed-band versions
and a gentler variation for the Corsair Virtuoso RGB Wireless SE.
**Import EQ** loads `Preamp` and peaking, low-shelf, or
high-shelf filters with explicit Q from an Equalizer APO parametric `.txt`
preset. Up to ten active filters are supported. Redline uses the upstream
Equalizer APO engine if it is registered and connected to the headset’s
playback output. The standard Redline installer includes Redline’s Rust
playback effect for systems without Equalizer APO.
[AutoEq Virtuoso SE presets](https://github.com/jaakkopasanen/AutoEq/tree/master/results/Rtings/HMS%20II.3%20over-ear/Corsair%20Virtuoso%20RGB%20Wireless%20SE)

Setup registers both effects and tries to
connect them to the available Virtuoso SE endpoints. If a headset is connected
later or changes between wireless and USB, **Save and apply** connects its new
endpoint when you first use the effect. Windows may ask for administrator
approval for that connection. Choose a preset or
adjust the bands, then select **Save and apply**. Redline saves the curve under
Documents > Redline and shares its active values with Windows Audio.
**Save Profile** includes a shareable Headset EQ preset. After loading a
preset, select **Save and apply**.

**Headset > Lighting** adjusts logo brightness. The Virtuoso SE has no
onboard color presets. Streaming a custom color requires software mode,
which hands off the physical mute button to the PC. Firmware lighting
keeps the headset responsible for its mute button. See the project handoff
for the remaining headset features and validation.

`Redline.exe check-receiver` verifies the headset and receiver identities and
checks for a live wireless link using read-only queries. Receiver pairing
itself still requires protocol validation.

## System lighting and cooling

**System > RAM lighting** edits six LEDs per DIMM across four slots. Click an
LED or drag across a group. Hold Ctrl while dragging to keep the current selection. You can
save colors for an empty slot. On supported AMD systems, live RAM output uses
the signed PawnIO driver and the signed `SmbusPIIX4.bin` module. Redline Setup
includes the official driver installer and runs it on AMD PCs when PawnIO is
absent. Existing PawnIO installations are kept, and uninstalling Redline
keeps the shared driver available. Redline verifies the module from
`Program Files\Redline\Components` or the portable bundle's `Ram Driver`
folder. Live RAM control uses PawnIO's default administrator access.
After building Redline, run `.\package-portable-test.ps1` to create the
portable ZIP. See the [portable test instructions](PORTABLE-TEST.md). Hardware
writes still need live verification.

**System > Pump lighting** shows a selectable map with drag selection and quick groups. The
controller may expose extra addresses beyond the visible map. **Show extra
channels** makes them available for verification. Output uses Redline's
active cooling session on compatible Commander firmware and does not change
the pump speed. If the same stream has fan LEDs attached, Redline saves the
pump preset and leaves the stream alone until it can preserve fan colors.

The editor scans for the target HID interfaces and queries Aura for its available channels.
A header shows **Connected** when the controller reports an attached device or
**Unknown** when occupancy data is unavailable.
For a solid color it sends a 120-pixel frame per selected header by default.
The page also reports detected vendor apps that may be applying their own
settings. Redline reapplies its current settings after a device reconnect
or wake while it is running.

**System > Cooling** lists detected USB fan controllers. Select a fan,
pump or coolant sensor to inspect up to a minute of readings. A dash
means the reading is unavailable. Passive monitoring stops when the
page closes.

**Save and apply** keeps the preset selections, fixed targets, and curve locally
and activates the plan. Starting experimental software control on a supported
liquid cooler asks for confirmation. Exit competing cooling software first. The plan runs until you choose
**Use firmware**, suspend Windows, or exit Redline. Control continues
while Redline is in the tray.
The controller's software mode can affect lighting. Fan commands omit
the pump channel. Hardware speed changes still need physical validation.
Previously saved cooler colors remain available to compatible controllers during
Redline control. Cooler lighting also needs physical validation.

Fixed RPM uses measured fan speeds to adjust duty. Fixed duty starts at
30%. Zero RPM allows a stop at or below 30 °C coolant. All modes reach
full duty by 45 °C. Invalid sensor readings or sustained fan stalls stop
control and trigger an attempt to return to firmware.

**While Redline is running** controls the motherboard logo during normal
use. **Startup & shutdown** has a separate color for the firmware-controlled
logo before Redline starts and after the PC shuts down. Select **Save firmware
color** to send it to a supported Aura controller. The effect after shutdown
requires standby power. Verify it after a full shutdown and power-on. ARGB
header colors still use Windows sign-in lighting. System presets carry both
colors. Loading a preset fills the firmware swatch and leaves the hardware
setting in place until you select **Save firmware color**.

## Build and CLI

Run `.\build.cmd --windows-gnu` for a Windows GNU build. It uses the installed Rust GNU
toolchain and MSYS2 MinGW binutils. With the Visual C++ build tools and
Rust's MSVC toolchain, run `.\build.cmd`.

The script publishes each successful build to the same location,
`target\release\Redline.exe`. Close the running editor before replacing
the executable. This fixed path also keeps any Windows sign-in entry valid.

After building the executable, run `.\package-installer.ps1` to create
`target\setup\Redline-Setup.exe`. Packaging uses WiX 6.0.2. WiX is only needed
on the build machine.

```powershell
dotnet tool install --global wix --version 6.0.2
wix extension add -g WixToolset.Bal.wixext/6.0.2
wix extension add -g WixToolset.Util.wixext/6.0.2
.\package-installer.ps1
```

Use `& '.\target\release\Redline.exe' list` for HID diagnostics or
`& '.\target\release\Redline.exe' --help` for the CLI.
`check-storage` checks whether Redline can create and replace files in
its Documents folder without sending device commands.
`check-headset-audio` verifies the installed audio library, both Windows audio
effect registrations, and links to the active headset endpoints.

See the [official test checklist](PROJECT_HANDOFF.md#official-test-checklist)
for the release-candidate checks.

## Open-source references

- [Oxanium](https://github.com/sevmeyer/oxanium) and [Space Grotesk](https://github.com/floriankarsten/space-grotesk)
  are embedded editor fonts. Their SIL Open Font licenses are included in `assets`.

- [Hypercolor](https://github.com/hyperb1iss/hypercolor) documents the ASUS
  Aura and Corsair CUE packet formats and HID interfaces in Rust.
- [ckb-next](https://github.com/ckb-next/ckb-next) documents keyboard lighting protocols.
- [OpenRazer](https://github.com/openrazer/openrazer) documents the Razer
  static-effect commands and response format.
- [Razer Naga Trinity MACOS](https://github.com/cepheiden/Razer-Naga-Trinity-MACOS)
  documents the Naga Trinity button mapping reports used for replacement triggers.
- [OpenRGB](https://github.com/CalcProgrammer1/OpenRGB) covers a broader
  range of lighting devices and protocols.
- [hidapi-rs](https://github.com/ruabmbua/hidapi-rs) provides the Rust-native
  Windows HID transport.
- [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub) and
  [liquidctl](https://github.com/liquidctl/liquidctl/blob/main/docs/developer/protocol/commander_core.md)
  document the Commander device family.
- [FanControl.CorsairLink](https://github.com/EvanMulawski/FanControl.CorsairLink)
  documents the software fan control protocol.
