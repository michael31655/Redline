# Corsair Vengeance DDR5 RGB

`ram` / System / RAM Lighting / [`redline-ram`](../../../hardware/ram/src/lib.rs) / `RedlineRam.dll` / role `ram_ui03`

## Scope

RAM owns the DIMM editor, SMBIOS inventory and optional signed-driver transport. The host owns preset files, picker and the live preview queue.

## Preserve

Standard and portable modes edit local presets only. Hardware control is restricted to the opted-in installed administrator startup session. One process. No service, per-edit elevation or driver permission changes.

## Next verification

The isolated editor and simulated transport passed. One-approval Setup, sign-in and consistent output across four DIMMs still require live acceptance. The separate RGB driver core is simulation only.

[Source map and replacement task](MAP.md) / [Offline regression names and live limits](TESTS.md). Default to fixtures. Update this file when the boundary, decision or next check changes.
