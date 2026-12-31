# ASUS Aura motherboard verification

[Handoff](HANDOFF.md) / [Source map](MAP.md) / [Procedure](../../handoffs/05_TEST_AND_VALIDATION.md#motherboard-offline-checks)

## Offline

Synthetic topology and profile bytes only. Metadata ops 8 and 33 are offline. Even read-only discovery and preview touch hardware. Leave the ignored real-board probe alone.

Use the [isolated gate](../../../verify-offline.ps1) from the repository root. Inspect the named tests before adding a focused regression. Confirm the intended test ran. An empty filter result gives no evidence.

- [`boot_trial_preserves_shutdown_and_never_touches_unselected_headers`](../../../hardware/aura/src/protocol.rs)
- [`each_ar32_output_routes_only_its_own_color_and_led_count`](../../../hardware/aura/src/protocol.rs)
- [`profile_change_requires_new_preview_and_shutdown_never_commits`](../../../src/hardware/aura/boot.rs)
- [`reordered_and_absent_zones_keep_their_original_profile_slots`](../../../src/window/lighting_layout.rs)

## Live only after owner approval

Follow [the trial sequence](../../handoffs/05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial). Observe off, cold power-on, Restart, BIOS and sign-in separately. Require separate permission for memory writes.

Record the candidate, mode, expected and observed results in [acceptance](../../../ACCEPTANCE.md). Keep private identifiers and raw data out of Git.
