# Redline

Native Windows lighting and peripheral editor written in Rust — motherboard
RGB, keyboard, mouse, mousepad, headset, and fan control in one window.

## Supported hardware

- ASUS Aura motherboards: RGB headers, RAM LEDs (AMD, via PawnIO), logo
- Corsair K70 RGB MK.2 keyboard, Commander ST fan/pump controller, Virtuoso SE headset
- Razer Naga Trinity mouse, Firefly V2 mousepad

## Install

Run `Redline-Setup.exe` and choose which hardware modules to install (RAM
driver, headset audio effects). Portable builds: extract the full test ZIP
and keep its `Hardware` folder next to `Redline.exe` at a stable path.
`Redline.exe list-modules` shows the active choices.

## Quick start

- Pick a device page or **System > Mobo Lighting**, choose a color, **Save
  and apply**. Colors persist across launches.
- **Settings** covers launch at startup, close to tray, and game profiles
  (per-program lighting, DPI, and macro linking).
- Settings and profiles live in **Documents > Redline**; `check-storage`
  shows the active folder.

Page-by-page behavior: [User guide](docs/USER_GUIDE.md).

## Build

- `.\build.cmd --windows-gnu` (Rust GNU toolchain + MSYS2 MinGW binutils) or
  `.\build.cmd` (MSVC) → fixed path `target\release\Redline.exe`, which keeps
  sign-in startup entries valid. Close the running editor before rebuilding.
- `.\package-installer.ps1` → `target\setup\Redline-Setup.exe` (WiX 6.0.2 +
  Bal/Util extensions); `.\package-portable-test.ps1` → portable ZIP, see
  [PORTABLE-TEST.md](PORTABLE-TEST.md).
- CLI: `list`, `list-modules`, `apply <color>`, `enable-startup` /
  `disable-startup`, `check-storage`, `check-receiver`, `check-headset-audio`,
  `check-ram-driver`.
- Release checks: [official test checklist](PROJECT_HANDOFF.md#official-test-checklist).

## Credits

Fonts [Oxanium](https://github.com/sevmeyer/oxanium) /
[Space Grotesk](https://github.com/floriankarsten/space-grotesk) (OFL, in
`assets`). RAM lighting uses the [PawnIO](https://github.com/namazso/PawnIO)
driver + modules (see [PAWNIO-NOTICE.md](PAWNIO-NOTICE.md)). Headset protocol:
[HeadsetControl PR #570](https://github.com/Sapd/HeadsetControl/pull/570).
EQ presets: [AutoEq](https://github.com/jaakkopasanen/AutoEq) (MIT, in
`assets`). Optional EQ engine: [Equalizer APO](https://equalizerapo.com/).
Protocol references: [Hypercolor](https://github.com/hyperb1iss/hypercolor),
[ckb-next](https://github.com/ckb-next/ckb-next),
[OpenRazer](https://github.com/openrazer/openrazer),
[Razer Naga Trinity MACOS](https://github.com/cepheiden/Razer-Naga-Trinity-MACOS),
[OpenRGB](https://github.com/CalcProgrammer1/OpenRGB),
[hidapi-rs](https://github.com/ruabmbua/hidapi-rs),
[OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub),
[liquidctl](https://github.com/liquidctl/liquidctl/blob/main/docs/developer/protocol/commander_core.md),
[FanControl.CorsairLink](https://github.com/EvanMulawski/FanControl.CorsairLink).