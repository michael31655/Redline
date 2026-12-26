# Modular workstream

[Isolated Astra build](../audits/15-astra.md#isolated-build) passed 155 offline
tests. Keep .no-startup-sync with the candidate. The owner has not requested
a live test. Do not open it, replace target/release or change the running copy.

Use the [ABI contract](CONTRACT.md), [module replacement guide](MODULE_GUIDE.md)
and [validation history](PROGRESS.md#validation-log) together. Use astra for
[review follow-up](../audits/15-astra.md) from merged main 28476f4.
Do not publish over the working release.

## Current state

- **RAM.** D16 split the page and guarded hardware transport into the RAM DLL.
  The single-process build removes the RAM approval helpers from the
  merged checkpoint. It passed 137 enabled serial tests, the Windows module
  UI check and the AIO manifest check. The exact old and merged main builds got Access denied opening the
  installed PawnIO driver in a standard desktop session before SMBus traffic.
  The current Flydigi driver setup and the remaining permission blocker are in
  the [RAM report](RAM_MODULE_REPORT.md).
- **Presets.** Startup fills missing presets and preserves existing files.
  Empty-folder, one-missing-file, and legacy-backup checks passed.
  [Preset audit](../audits/12-preset-creation.md)
- **Motherboard.** The Aura DLL owns hardware access. Logo and header 3
  runtime colors were verified independently. The isolated normal-bank Off
  test held dark through boot, but the automatic build only kept shutdown
  dark. Power-on and Restart still showed rainbow before Windows.
  [Motherboard notes](MODULE_GUIDE.md#motherboard-module)
- **AIO and Commander.** The AIO DLL owns the pump model descriptor,
  layout, and topology guard. Commander owns the current shared transport,
  fan control and required telemetry. The host owns the generic Pump Lighting
  editor. Fan RGB control is outside the current verified transport.
- **Cooling.** Automatic readings while the page is visible, Fixed %
  response, pump frame acknowledgement, and Use firmware passed desktop
  checks. Windows Restart reapplied the existing 35% plan. A full shutdown
  and power-on check, individual pump LED mapping, and other cooling modes
  still need physical verification.
- **Packaging.** Prior package inspection covered the six hardware DLLs
  and selectable components. Clean installation and hardware acceptance
  remain in the [official checklist](../../PROJECT_HANDOFF.md#official-test-checklist).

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
   service. Live tests require a supported standard-session driver path.
   Naga and headset module extraction, installer acceptance, and headset
   hardware/audio and spatial verification are tracked separately.
