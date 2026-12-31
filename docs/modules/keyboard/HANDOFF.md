# Corsair K70 RGB MK.2

`keyboard` / Keyboard / [`redline-keyboard`](../../../hardware/keyboard/src/lib.rs) / `RedlineKeyboard.dll` / role `keyboard`

## Scope

K70 identity, physical layout, labels and LED commands belong to the module. The host draws the native grid, handles selection and saves local lighting profiles.

## Preserve

Keep slot IDs independent of draw order. Never equate local profile selection or firmware playback with an onboard profile write. Preserve drag gutters, keyboard focus and multiselect.

## Next verification

Geometry and model decoding have fixture coverage. Verify actual physical keys, color fidelity, save, startup and firmware return with owner approval.

[Source map and replacement task](MAP.md) / [Offline regression names and live limits](TESTS.md). Default to fixtures. Update this file when the boundary, decision or next check changes.
