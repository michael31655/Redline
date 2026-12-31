# Corsair Elite Capellix XT AIO verification

[Handoff](HANDOFF.md) / [Source map](MAP.md) / [Procedure](../../handoffs/05_TEST_AND_VALIDATION.md#shared-save-and-apply-and-cooling-focus)

## Offline

Use descriptor operations 0–2 on synthetic inputs. Include unchanged LED count with changed model ID, malformed geometry and a fan RGB port present. Never send a controller frame.

Use the [isolated gate](../../../verify-offline.ps1) from the repository root. Inspect the named tests before adding a focused regression. Confirm the intended test ran. An empty filter result gives no evidence.

- [`model_manifest_preserves_led_addresses_and_zones`](../../../hardware/aio/src/lib.rs)
- [`frame_requires_matching_firmware_and_dedicated_pump_stream`](../../../hardware/aio/src/lib.rs)
- [`tagged_presets_cannot_apply_to_a_different_aio_with_the_same_count`](../../../src/window/led_pages.rs)
- [`pump_chip_tracks_current_selection_preview_cancel_and_commit`](../../../src/window/led_pages.rs)

## Live only after owner approval

With approval verify a static color while fans are managed, cancel, save, reopen, then verify fan readings and firmware handback. Record physical mapping separately.

Record the candidate, mode, expected and observed results in [acceptance](../../../ACCEPTANCE.md). Keep private identifiers and raw data out of Git.
