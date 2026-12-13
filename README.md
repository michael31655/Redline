# Redline

A native Windows editor written in Rust. Open `target\release\Redline.exe`.
Choose a device page or **System > Lighting**, then enter hex colors or
use the color picker. **Save and apply** sends the colors for that page.
Blank fields are skipped.

Turn on **Launch at startup** in **Settings** to start Redline at Windows
sign-in and apply saved lighting. **Close to Tray** lets Redline start
in the notification area and keeps it running when you close the editor.
Keep the executable at a stable path.

Redline stores settings under **Documents > Redline** and imports earlier
settings on first use. If Windows blocks file creation or replacement,
Redline uses `%LOCALAPPDATA%\Redline` for this account across launches.
Run `Redline.exe check-storage` to see the active folder.

**Save Settings** on each customization page saves that page and writes a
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

- Select **Keyboard** in the sidebar, click or drag to select the keys to change, then enter a hex color and select **Paint selection**. Hold Ctrl to extend the selection. Save and load up to
  three local profiles. **Use profile** sends the current edits and saves
  them as the keyboard override for subsequent Redline runs. **Return to
  hardware playback** clears that per-key override and gives the keyboard
  back control of its presets. The main editor's hex field remains the
  fallback for uniform keyboard lighting.
- Keyboard profiles are stored locally. Use the vendor's utility for
  onboard keyboard memory.
- **Mouse > Mousepad** controls mousepad lighting. **Mouse > Lighting** controls the mouse itself.
- **Mouse > DPI** stores up to five DPI profiles (100–16000 DPI), with the same value on both axes.
  Choose the active profile and save. Leave a DPI field blank to skip a
  slot when cycling. The saved active profile can be reapplied at sign-in.
- **Mouse > Hot Keys** has a clickable map and four Redline app profiles.
  Select a button on the map, or use **Detected inputs** and **Identify** to
  find the Windows input a side button emits. Assign
  **Previous DPI profile** to one button and **Next DPI profile** to another,
  or assign a shortcut such as Ctrl+Shift+M. Save each button individually.
  Assignments run while Redline is open, minimized, or in the tray. The underlying
  button input also reaches Windows, and firmware-only buttons that emit no
  Windows input cannot be assigned here.
  **Apply DPI-only** stores the selected physical buttons and the saved DPI
  stages directly in supported mouse memory. The two buttons switch stages without
  emitting their old Windows inputs. Use **Restore** to recover the
  original verified onboard settings. Redline checks the mouse identity
  before applying or restoring a memory profile, reads the changes back,
  and attempts rollback if verification fails. To change the stage list, save the new DPI
  profiles and apply DPI-only again.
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
- **Settings > Game Profiles** links an executable to a DPI value, a color for
  saved lighting zones, or one of the four mouse button profiles. Redline
  restores your desktop settings when the game loses focus. Macros can use
  the same executable name on the Macros page. Cooling stays on its own plan.
## System lighting and cooling

The editor scans for the target HID interfaces and queries Aura for its available channels. A header shows Connected when the controller reports a Gen 2 device or you confirm a response using Check. Headers without confirmation show Unknown. Check sends a test color to one header and reapplies its saved color if available.
For a solid color it sends a 120-pixel frame per selected header by default.
**Shared lighting** applies one color to the supported devices. **Set
brightness** scales your saved colors, including per-key keyboard lighting.
The page also reports detected vendor apps that may be applying their own
settings. Redline reapplies its current settings after a device reconnect
or wake while it is running.

**System > Cooling** lists detected USB fan controllers. Select a fan,
pump or coolant sensor to inspect up to a minute of readings. A dash
means the reading is unavailable. Passive monitoring stops when the
page closes.

**Save Settings** keeps the preset selections, fixed targets and curve locally.
**Run fans** starts experimental software control on supported liquid
coolers. Exit iCUE before taking control. The plan runs until you choose
**Use firmware**, suspend Windows, or exit Redline. Control continues
while Redline is in the tray.
To use an edited plan, return control to firmware and run the new plan.
The controller's software mode can affect lighting. Fan commands omit
the pump channel. Hardware speed changes still need physical validation.
The optional **Sync cooler LEDs** setting sends shared lighting to detected
LEDs on a compatible Commander controller during Redline's fan-control
session. Cooler lighting also needs physical validation.

Fixed RPM uses measured fan speeds to adjust duty. Fixed duty starts at
30%. Zero RPM allows a stop at or below 30 °C coolant. All modes reach
full duty by 45 °C. Invalid sensor readings or sustained fan stalls stop
control and trigger an attempt to return to firmware.

Redline can reapply lighting when Windows starts it, and on supported wake
or reconnect events while it runs in the tray. On supported Aura USB
firmware, **Save logo to firmware** sends a static logo color to the
controller's startup and shutdown settings. Verify the result after a
full shutdown and power-on. ARGB headers use Windows sign-in lighting.
Their behavior before sign-in and when powered off depends on the board
and available power.

## Build and CLI

Run `.\build.cmd --windows-gnu` for a Windows GNU build. It uses the installed Rust GNU
toolchain and MSYS2 MinGW binutils. With the Visual C++ build tools and
Rust's MSVC toolchain, run `.\build.cmd`.

The script publishes each successful build to the same location,
`target\release\Redline.exe`. Close the running editor before replacing
the executable. This fixed path also keeps any Windows sign-in entry valid.

Use `& '.\target\release\Redline.exe' list` for HID diagnostics or
`& '.\target\release\Redline.exe' --help` for the CLI.
`check-storage` checks whether Redline can create and replace files in
its Documents folder without sending device commands.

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
