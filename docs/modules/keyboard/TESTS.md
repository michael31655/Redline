# Corsair K70 RGB MK.2 verification

[Handoff](HANDOFF.md) / [Source map](MAP.md) / [Procedure](../../handoffs/05_TEST_AND_VALIDATION.md#visual-checks)

## Offline

Use backend metadata ops 32 and 33 and hidden-window fixtures. The separate `redline_keyboard_v1` op 0 opens hardware, 1 writes colors and 2 switches playback. None is an offline check.

Use the [isolated gate](../../../verify-offline.ps1) from the repository root. Inspect the named tests before adding a focused regression. Confirm the intended test ran. An empty filter result gives no evidence.

- [`layout_query_is_hardware_free_and_bounded`](../../../hardware/keyboard/src/lib.rs)
- [`k70_keys_preserve_addresses_and_editor_geometry`](../../../src/hardware/keyboard.rs)
- [`keyboard_grid_paints_and_selects_native_keys_at_both_sizes`](../../../src/window/panels.rs)
- [`compact_keyboard_leaves_room_for_the_profile_legend`](../../../src/window/panels.rs)

## Live only after owner approval

Check corner drag, numpad and Profile label, resize, Cancel, save and restart. Verify firmware playback separately. Never save onboard slots as a side effect.

Record the candidate, mode, expected and observed results in [acceptance](../../../ACCEPTANCE.md). Keep private identifiers and raw data out of Git.
