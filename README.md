# Redline

A native Windows editor written in Rust. Open `target\release\Redline.exe`
and enter a six-digit RGB hex color for each device or motherboard zone you
want to change. Blank fields are skipped. Use **Save and apply** to store the
profile and send the colors to the selected hardware.

Check **Apply saved colors at Windows sign-in** before saving to enable the
startup run. At sign-in the executable applies the saved profile once and
exits unless **Run in tray** is enabled. Profiles and the latest startup
report remain under `%LOCALAPPDATA%\RGB Tool` so existing settings carry
over. If you enabled sign-in under the previous executable name, save once
in Redline with the sign-in checkbox checked to update the registered path.

Minimizing leaves the editor on the taskbar and asks Windows to trim its
working set. The editor releases its USB handles after each scan or apply.
Closing the editor exits by default. With **Run in tray** enabled, closing the
editor releases the UI and keeps lighting, hotkeys, and macros available.

## Keyboard, DPI and macros

- Select **Keyboard** in the sidebar, click or drag to select the keys to change, then enter a hex color and select **Paint selection**. Hold Ctrl to extend the selection. The grid uses the K70 RGB MK.2 ANSI layout. Save and load up to
  three local profiles. **Use profile** sends the current edits and saves
  them as the keyboard override for subsequent Redline runs. **Return to
  hardware playback** clears that per-key override and gives the keyboard
  back control of its presets. The main editor's hex field remains the
  fallback for uniform keyboard lighting.
- The K70 MK.2 uses file-based onboard memory profiles. The available
  legacy slot query timed out on the connected keyboard, so this build
  leaves onboard file editing to Corsair iCUE Device Memory Mode.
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
  stages directly in the Naga. The two buttons switch stages without
  emitting their old Windows inputs. Use **Restore** to recover the
  original onboard settings. To change the stage list, save the new DPI
  profiles and apply DPI-only again.

- **Macros** starts empty. Add named macros with an ordered list of keyboard,
  mouse, text, and delay steps. Delays are in milliseconds. Enter an
  optional keyboard shortcut, or choose **Run saved macro** in **Mouse >
  Hot Keys** and enter its name. Enter a game executable name to scope a
  macro to that game while it is in the foreground.
## Hardware found

| Hardware | ID | Implementation |
| --- | --- | --- |
| ASUS ROG Strix B850-F Gaming WiFi | 0B05:19AF | Aura logo and three 5 V, 3-pin ADD_GEN2 headers |
| Corsair K70 RGB MK.2 | 1B1C:1B49 | Per-key and uniform lighting over vendor HID |
| Razer Naga Trinity | 1532:0067 | Static effect and X/Y DPI |
| Razer Firefly V2 | 1532:0C04 | Static effect |
| Corsair Commander ST / Core | 1B1C:0C32 | Inventory only |
| Corsair Virtuoso SE | 1B1C:0A3D / 0A3E | Inventory only |
| Three 8 GB Corsair Vengeance RGB DDR5 modules | CMG16GX5M2E6000Z36 | Inventory only |
| Gigabyte GeForce RTX 5070 Ti | PCI subsystem 1458:4183 | Inventory only, exact RGB variant unverified |

The editor scans for the target HID interfaces and queries Aura for its available channels. A header shows Connected when the controller reports a Gen 2 device or you confirm a response using Check. Headers without confirmation show Unknown. Check sends a test color to one header and reapplies its saved color if available.
For a solid color it sends a 120-pixel frame per selected header by default.
Fans wired to the Corsair USB controller need their own driver.

## Build and CLI

Run `.\build.cmd --windows-gnu` on this PC. It uses the installed Rust GNU
toolchain and MSYS2 MinGW binutils. With the Visual C++ build tools and
Rust's MSVC toolchain, run `.\build.cmd`.

The script publishes each successful build to the same location,
`target\release\Redline.exe`. Close the running editor before replacing
the executable. This fixed path also keeps any Windows sign-in entry valid.

Use `& '.\target\release\Redline.exe' list` for HID diagnostics or
`& '.\target\release\Redline.exe' --help` for the CLI.

## Open-source references

- [Oxanium](https://github.com/sevmeyer/oxanium) and [Space Grotesk](https://github.com/floriankarsten/space-grotesk)
  are embedded editor fonts. Their SIL Open Font licenses are included in `assets`.

- [Hypercolor](https://github.com/hyperb1iss/hypercolor) documents the ASUS
  Aura and Corsair CUE packet formats and HID interfaces in Rust.
- [ckb-next](https://github.com/ckb-next/ckb-next) documents K70 key LED addresses and older Corsair onboard profile commands.
- [OpenRazer](https://github.com/openrazer/openrazer) documents the Razer
  static-effect commands and response format.
- [OpenRGB](https://github.com/CalcProgrammer1/OpenRGB) covers a broader
  range of lighting devices and protocols.
- [hidapi-rs](https://github.com/ruabmbua/hidapi-rs) provides the Rust-native
  Windows HID transport.
- [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub) and
  [liquidctl](https://github.com/liquidctl/liquidctl/blob/main/docs/developer/protocol/commander_core.md)
  document the Commander device family.
- [VirtuosoControl](https://github.com/AlejandroSocas/VirtuosoControl)
  documents wired and wireless Virtuoso headset lighting.
- [ASUS board manual](https://dlcdnets.asus.com/pub/ASUS/mb/SocketAM5/ROG_STRIX_B850-F_GAMING_WIFI/E24372_ROG_STRIX_B850-F_GAMING_WIFI_EM_WEB.pdf)
  shows the physical header locations and pinout.
