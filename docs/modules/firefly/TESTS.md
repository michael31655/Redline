# Razer Firefly V2 verification

[Handoff](HANDOFF.md) / [Source map](MAP.md) / [Procedure](../../handoffs/05_TEST_AND_VALIDATION.md#mousepad-offline-checks)

## Offline

Use only backend op 32 with empty input and 512 bytes of output capacity. Legacy `redline_firefly_v1` op 0 opens hardware. Use fixtures to reject ambiguous collections and invalid art.

Use the [isolated gate](../../../verify-offline.ps1) from the repository root. Inspect the named tests before adding a focused regression. Confirm the intended test ran. An empty filter result gives no evidence.

- [`reject_malformed_mousepad_art_and_inventory`](../../../src/hardware/firefly.rs)
- [`firefly_interface_excludes_other_collections_and_the_naga`](../../../hardware/firefly/src/protocol.rs)
- [`saved_solid_color_and_black_keep_the_original_rgb_offsets`](../../../hardware/firefly/src/protocol.rs)
- [`stage_uses_draft_color_and_restores_black_without_a_device`](../../../src/window/lighting_stage.rs)

## Live only after owner approval

Compare mat-only and combined installs. Verify solid black and a bright color, Cancel, Save and apply and reconnection. Confirm mouse lighting stays unchanged.

Record the candidate, mode, expected and observed results in [acceptance](../../../ACCEPTANCE.md). Keep private identifiers and raw data out of Git.
