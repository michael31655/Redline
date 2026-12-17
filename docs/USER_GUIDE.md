# Redline user guide

How each page behaves. For install, build, and CLI details see
[README.md](../README.md).

## Getting started

- Pick a device page or **System > Mobo Lighting**, select **Choose color**
  (hex or RGB, with preview), then **Save and apply** — colors persist
  across launches.
- **Settings** offers **Launch at startup** (registers at Windows sign-in
  and reapplies saved lighting) and **Close to Tray**. With Close to Tray
  on, closing the window hides Redline while lighting, hotkeys, and macros
  keep running; the tray menu can reapply saved settings or return an
  active cooling session to firmware. Keep the executable at a stable path
  so the sign-in entry stays valid.
- Redline creates missing shareable presets on launch under **Documents >
  Redline > Presets**. A missing preset uses current settings or factory
  defaults. Existing preset files keep their saved values. **Save and apply**
  updates the current page's preset.
  **Save Profile** writes every preset file to **Documents > Redline >
  Presets**. **Import Preset** replaces one category; **Load Profile**
  loads the folder (a legacy `Saved Profile.redline` still works when no
  preset files exist). Both keep a recovery copy — save open edits first.
- Pages fit the window as it resizes; long lists scroll with the wheel or
  arrow keys. Minimizing trims Redline's working set, and passive
  monitoring releases its USB handle after each sample.

## Keyboard, DPI and macros

- **Keyboard**: click keys or drag to select; hold Ctrl to extend.
  **Save and apply** sends per-key colors and stores them as a local
  override. **Return to hardware playback** clears the override so the
  keyboard uses its own presets. The **Lighting** tab sets a uniform color.
  Up to three local profiles save and load; the physical Profile key still
  selects onboard slots.
- **Mouse > Mousepad** and **Mouse > Lighting** control mousepad and mouse
  lighting.
- **Mouse > DPI**: up to five profiles (100–16000, both axes equal).
  **Profile count** limits which profiles the previous/next hotkeys cycle;
  leaving a field blank skips that slot and keeps the hidden value.
  **Save and apply** updates any verified DPI-only pair already saved to
  the mouse.
- **Mouse > Hot Keys**: clickable button map plus four Redline app
  profiles. Use **Detected inputs** / **Identify** to find what a side
  button emits, then assign a previous/next DPI profile or a shortcut such
  as Ctrl+Shift+M. Assignments run while Redline is open, minimized, or in
  the tray, and the original button input still reaches Windows.
  Firmware-only buttons that emit no Windows input cannot be assigned.
- **Apply DPI-only** stores the selected buttons and saved DPI stages
  directly in supported mouse memory; the two buttons then switch stages
  without emitting their old inputs. Redline verifies the mouse identity,
  reads the changes back, and rolls back if verification fails. **Restore**
  recovers the original settings.
- **Replace input** (supported wheel/side buttons) installs a verified
  onboard trigger in place of the original input and saves a serial-specific
  recovery file. Redline reserves one F13–F24 key per replacement while the
  mouse is connected; software actions need Redline running. **Restore**
  reverts the mappings and DPI settings.
- **Macros**: named macros of keyboard, mouse, text, and delay steps
  (delays in milliseconds), optionally scoped to a game executable.
  Trigger with a shortcut or **Run saved macro** on the Hot Keys page.
  **Record** captures key and button edges and their delays in the first
  other window you use — press Esc or click **Stop** to finish. **While
  held** repeats a sequence with a single-key shortcut or an assigned mouse
  button; Ctrl+Shift+F12 stops playback when available.
- **Settings > Game Profiles**: link a running program to a DPI value, zone
  colors, or one of the four mouse button profiles. Desktop settings are
  restored when the game loses focus. Macros can share the same executable
  name; cooling stays on its own plan.

## Headset (Virtuoso SE)

- **Device** reads battery and charging state, receiver polling rate, logo
  brightness, and sleep timer. Voice prompts for wireless connection and
  low battery, plus an optional tray battery gauge (colors with charge,
  exact percentage on hover), are included in **Save Profile**.
- **Audio** sets playback and microphone volume and mute on the Windows
  endpoints, with an optional 0–+18 dB boost and a capture effect that keeps
  silent buffers silent. **Windows Sonic** applies on supported builds. The
  physical mute button stays under firmware control.
- **EQ**: ten adjustable bands with a response graph and bypass. Bundled
  AutoEq presets include the RTINGS parametric and fixed-band versions plus
  a gentler variation. **Import EQ** loads Equalizer APO parametric `.txt`
  filters (Preamp plus peaking, low-shelf, or high-shelf with explicit Q, up
  to ten active). Redline uses the upstream Equalizer APO engine when it is
  registered and connected to the headset output, otherwise its own Rust
  playback effect; the installer registers both and connects them on first
  use, and Windows may ask for administrator approval.
- **Lighting** adjusts logo brightness. There are no onboard color presets:
  streaming a custom color needs software mode, which hands the physical
  mute button to the PC.
- `check-receiver` verifies headset and receiver identities and the live
  wireless link with read-only queries. Receiver pairing itself still
  requires protocol validation.

## System lighting and cooling

- **RAM lighting**: six LEDs per DIMM across four slots — click or drag,
  Ctrl keeps the selection; colors can be saved for empty slots. On
  supported AMD systems, live output uses the signed PawnIO driver and the
  signed `SmbusPIIX4.bin` module (see [PAWNIO-NOTICE.md](../PAWNIO-NOTICE.md)).
  Setup runs the official PawnIO installer when PawnIO is absent, keeps
  existing installations, and uninstalling Redline keeps the shared driver.
  Hardware writes still need live verification.
- **Pump lighting**: selectable map with drag selection and quick groups;
  **Show extra channels** exposes addresses beyond the visible map. Output
  uses Redline's active cooling session and does not change pump speed.
- **Aura headers**: the page scans HID interfaces, queries available
  channels, and reports **Connected**/**Unknown** occupancy plus detected
  vendor apps that may apply their own settings. Solid colors send
  120-pixel frames per selected header. Redline reapplies its settings after
  a device reconnect or wake while it is running.
- **Cooling**: lists detected USB fan controllers with up to a minute of
  sensor readings (a dash means unavailable); passive monitoring stops when
  the page closes. **Save and apply** saves the plan and offers to run it. Redline
  applies a compatible saved plan automatically on its next launch, including
  at Windows sign-in with the window closed. **Use firmware** pauses automatic
  control for the rest of the current Redline session. Experimental
  software control on supported liquid coolers asks for confirmation — exit
  competing cooling software first. The plan runs until you choose **Use
  firmware**, suspend Windows, or exit Redline, and continues in the tray.
  Fan commands omit the pump channel, and hardware speed and cooler-lighting
  changes still need physical validation.
- Fan modes: **Fixed RPM** adjusts duty from measured fan speeds, **Fixed
  duty** starts at 30%, and **Zero RPM** allows a stop at or below 30 °C
  coolant. All modes reach full duty by 45 °C. Invalid readings or sustained
  stalls stop control and try to return to firmware.
- **Mobo Lighting** sets the logo and ARGB header colors that Redline applies
  in Windows. On supported Aura firmware, Redline sets up dark boot
  automatically the first time it sees the motherboard controller. The
  motherboard stays dark while off and while booting, and Redline applies
  saved colors at sign-in.
