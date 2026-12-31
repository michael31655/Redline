> Historical snapshot of `docs/modular/START.md` at `f325adf`. Commands, priorities and approvals are historical. [Current routing](../../AGENTS.md).

# Modular workstream

**Astra editor checkpoint.** Keep device discovery off the paint and navigation
paths. Preserve per-editor swatches and the late inventory update in RAM op 17.
Do not reuse Headset 107 for the viewport. Follow [the design guide](../handoffs/01_UI_DESIGN_SYSTEM.md)
and [pending UI checks](../audits/15-astra.md#editor-pass).

**Astra beta** is built with `build-astra.ps1` into `target/astra/beta/Redline.exe`.
Leave `target/astra/release` and `target/release` untouched. Only after explicit
approval and a full tray Exit, `build-astra.ps1 -PublishDaily` promotes that
beta without rebuilding. The packaging scripts with `-Astra` read the daily folder.
Do not launch the editor or install the package until testing is approved.

[RAM driver core](../../drivers/redline-rgb/README.md) passed 13 offline simulations,
including loss of ownership during writes. The core is separate from the app.
The owner approved an optional [administrator startup path](../audits/19-admin-ram-startup.md)
using signed PawnIO. Full Setup may install it when absent and explicitly
selected via Enable RAM startup. No deployment or physical test
is authorized. Standard and portable sessions still edit presets only.

[Current Astra results and pending checks](../audits/15-astra.md#isolated-build)

Keep `.no-startup-sync` with the candidate. The owner accepted the headset
persistence fix at `7c11489` and approved its promotion to the daily Astra folder.
Future live tests and promotions require separate approval.

Use the [ABI contract](../modular/CONTRACT.md), [module replacement guide](../modular/MODULE_GUIDE.md)
and [validation history](../modular/PROGRESS.md#validation-log) together. Use astra for
[review follow-up](../audits/15-astra.md) from merged main 28476f4.
Do not publish over the working release.

[Keyboard and module isolation](../modular/PROGRESS.md#keyboard-and-module-isolation)
is a source-only checkpoint. The daily and wireless EQ beta are unchanged.
Build the EXE and DLLs as a set. A missing or mismatched DLL disables that
backend, including portable Firefly. Wireless EQ remains first next session.

The [mousepad editor](../modular/PROGRESS.md#mousepad-editor) is verified offline.
Keep the matching Firefly DLL with this source build. The standalone mat
fixture excludes the mouse DLL. Leave live USB checks for an approved session.

The [headset source checkpoint](../modular/PROGRESS.md#headset-module) moves audio
recognition and bundled EQ data behind the selected DLL. Keep old releases
intact. Use [offline checks](../handoffs/05_TEST_AND_VALIDATION.md#headset-module-offline-checks)
until the owner is ready outside a call for the staged wireless EQ test.

## Maintenance references

Read the [handoff index](../handoffs/00_MASTER_HANDOFF.md#maintenance-notes)
for source-level decisions previously kept in comments. Update the relevant
handoff and the ABI contract whenever a device rule changes. Ship the
[shared safety file](../handoffs/08_MODULE_SAFETY.md) with source checkouts
because the hardware crates read it at compile time.

## Current state

- **[Modular cleanup](../modular/PROGRESS.md#modular-cleanup).** Use the Commander DLL for
  the entire Cooling editor. Keep discovery scoped to the open editor. Selected
  modules supply Windows USB model labels. Live acceptance remains pending.

- **RAM.** The optional [RAM DLL](../modular/PROGRESS.md#ram-editor-dll) runs in process. Editor preview
  and local presets work without a driver. Enable RAM startup copies trusted settings once into protected storage. Hardware output remains unverified. [RAM report](../modular/RAM_MODULE_REPORT.md)
- **Presets.** Startup fills missing presets and preserves existing files.
  Empty-folder, one-missing-file, and legacy-backup checks passed.
  [Preset audit](../audits/12-preset-creation.md)
- **Motherboard.** The [Aura editor](../modular/PROGRESS.md#motherboard-editor) now supplies
  the zone list, picker labels and status along with hardware access. Use a
  matching DLL and EXE for the next candidate. Logo and header 3
  runtime colors were verified independently. The isolated normal-bank Off
  test held dark through boot, but the automatic build only kept shutdown
  dark. Power-on and Restart still showed rainbow before Windows.
  [Motherboard notes](../modular/MODULE_GUIDE.md#motherboard-module)
- **AIO and Commander.** The AIO DLL owns the pump model descriptor,
  layout, and topology guard. Commander owns the current shared transport,
  fan control and required telemetry. The host owns the generic Pump Lighting
  editor. Fan RGB control is outside the current verified transport.
- **Cooling.** Automatic readings while the page is visible, Fixed %
  response, pump frame acknowledgement, and Use firmware passed desktop
  checks. Windows Restart reapplied the existing 35% plan. A full shutdown
  and power-on check, individual pump LED mapping, and other cooling modes
  still need physical verification.
- **Packaging.** New Astra packages contain eight hardware DLLs. Setup
  installs `RedlineRam.dll` only for RAM. The ZIP includes it. Neither
  ships a RAM driver. Keep the seven-DLL daily and EQ beta intact.
  Clean installation and hardware acceptance
  remain in the [official checklist](../../PROJECT_HANDOFF.md#official-test-checklist).

- **Mouse and headset.** Both HID backends are selectable. The [mouse module](../modular/PROGRESS.md#astra-mouse-checkpoint) owns DPI rules, button assignments, recovery packet checks, map data and artwork. Preserve host file storage, rollback coordination and Windows audio. See [Naga](../modular/CONTRACT.md#12-naga) and
  [Virtuoso](../modular/CONTRACT.md#13-headset). Offline selection passed, including
  omitted, swapped and missing modules. See the [audit](../audits/15-astra.md#daily-astra-update) for live coverage.

## Startup requirement

Apply each supported saved profile at launch and Windows sign-in without
creating editor controls. This is a target, not a universal current behavior.
Aura setup, cooling, device watches and headset initialization begin from
the host startup path. The sign-in recovery reapplies supported runtime
lighting. RAM and pump per-LED presets do not have a general startup replay.

## Development and verification

1. Verify missing, omitted, and mismatched module behavior as well as the
   normal path. Keep live hardware tests separate from artifact and UI tests.
2. Test with isolated settings. Build with `build.cmd --windows-gnu` and run the
   locked workspace tests with `-- --test-threads=1` for repeatable results.
   Use the staged executable with matching adjacent `Hardware` DLLs for
   `check-module-ui`. That command covers Commander and the host UI harness.
3. Preserve the host-owned timer contract and update the ABI documentation
   alongside changes. Keep build caches and capture files out of Git.
4. For RAM, maintain a single process and avoid an elevation helper or
   service. Live tests require approval and an isolated installation.
   Installer acceptance, mouse hardware checks and headset
   hardware/audio and spatial verification are tracked separately.
