# Redline

[Project status and next steps](PROJECT_STATUS.md) | [Coding agents](AGENTS.md) | [Module handoffs](docs/modules/README.md)

Native Windows lighting and peripheral editor written in Rust — motherboard
RGB, keyboard, mouse, mousepad, headset, and fan control in one window.

## Supported hardware

- ASUS Aura motherboards: RGB headers and logo
- Corsair K70 RGB MK.2 keyboard, Virtuoso SE headset
- Corsair Vengeance DDR5 RGB memory (local editor and optional administrator lighting)
- Corsair Elite Capellix XT pump lighting, Commander ST cooling
- Razer Naga Trinity mouse, Firefly V2 mousepad

## Install

There is no public installer yet — build one locally (see Build below). The
setup package lets you choose the hardware modules to install; the portable
ZIP just needs its `Hardware` folder kept next to `Redline.exe`.
`Redline.exe list-modules` shows the active choices.

## Quick start

- Pick a device page or a **System** tab (Mobo Lighting, Pump lighting, RAM
  lighting, Cooling), choose a color, **Save and apply**. Colors persist
  across launches. Standard RAM mode uses **Save preset** and previews on screen.
  The experimental [administrator sign-in option](docs/audits/19-admin-ram-startup.md)
  is available on supported AMD systems. Check **Enable RAM startup** in
  full Setup to install the signed PawnIO driver if missing, copy trusted
  settings once and use the installation approval. Existing driver
  registrations are preserved. Restart if requested, otherwise sign out
  and back in. Later opt-in through Settings requires an installed driver
  and separate approval. Prompt count and physical output need live testing.
- **Settings** covers launch at startup, close to tray, and **Game Profiles**
  (link a game to a lighting color, DPI, or mouse button profile).
- Settings and profiles live in **Documents > Redline** (falls back to Local
  AppData); `check-storage` shows the active folder.

Page-by-page behavior: [User guide](docs/USER_GUIDE.md).

## Build

Use `./build-astra.ps1` to stage a Windows GNU beta in `target/astra/beta`.
It can build while the daily copy runs. After approval and a full tray Exit,
`./build-astra.ps1 -PublishDaily` copies those exact binaries into
`target/astra/release`. Pass `-Astra` to either packaging script to keep
its output there under `target/astra/setup` or `target/astra/portable-test`.
The portable marker prevents automatic startup path repair. The app still
uses real profiles and hardware. Setup installs to the usual system path.

- `.\build.cmd --windows-gnu` (Rust GNU toolchain + MSYS2 MinGW binutils) or
  `.\build.cmd` (MSVC) → fixed path `target\release\Redline.exe`, which keeps
  sign-in startup entries valid. Close the running editor before rebuilding.
- `.\package-installer.ps1` → `target\setup\Redline-Setup.exe` (needs WiX
  6.0.2 with Bal, plus Util for the [full RAM bundle](docs/audits/19-admin-ram-startup.md#packaging)). `.\package-portable-test.ps1` →
  `target\portable-test\Redline-portable-test.zip`, see
  [PORTABLE-TEST.md](PORTABLE-TEST.md).
- CLI: `list`, `list-modules`, `apply <color>`, `enable-startup` /
  `disable-startup`, `check-storage`, `check-receiver`, `check-headset-audio`,
  `check-ram-driver`.
- [Offline source checks](docs/README.md) and [official test checklist](ACCEPTANCE.md).

## Credits

Fonts [Oxanium](https://github.com/sevmeyer/oxanium) /
[Space Grotesk](https://github.com/floriankarsten/space-grotesk) (OFL, in
`assets`). RAM editing uses the optional `RedlineRam.dll`. The full Setup can include the opt-in PawnIO installer. The portable ZIP and fallback Setup do not install it. Headset protocol:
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