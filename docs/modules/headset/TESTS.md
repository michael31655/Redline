# Corsair Virtuoso SE verification

[Handoff](HANDOFF.md) / [Source map](MAP.md) / [Procedure](../../handoffs/05_TEST_AND_VALIDATION.md#headset-module-offline-checks)

## Offline

Use only model op 0 and ops 6–8 offline. Supply endpoint strings and audio samples in memory. Never enumerate live audio, run Setup, start a mic session or replay a recovery receipt.

Use the [isolated gate](../../../verify-offline.ps1) from the repository root. Inspect the named tests before adding a focused regression. Confirm the intended test ran. An empty filter result gives no evidence.

- [`playback_setup_is_wireless_first_and_independent_of_device_order`](../../../src/window/headset/audio/playback.rs)
- [`stress_reconnects_never_restart_after_opt_out_or_during_suspend`](../../../src/window/headset/mic_plan.rs)
- [`extreme_playback_and_rapid_edits_keep_last_request_and_channel_isolation`](../../../src/eq_dsp.rs)
- [`a_safety_mute_is_forgotten_once_anyone_unmutes`](../../../src/window/headset/mic_hold.rs)
- [`only_an_untouched_protective_mute_clears_on_reconnect`](../../../src/window/headset/mic_light.rs)
- [`both_logos_share_the_draft_brightness_and_editor_lifetime`](../../../src/window/headset/earcups.rs)

## Live only after owner approval

Use [wireless EQ first](../../handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first) and [wired mute](../../handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led). Confirm speech and silence independently of LED state. Preserve the seven-DLL test kit.

Record the candidate, mode, expected and observed results in [acceptance](../../../ACCEPTANCE.md). Keep private identifiers and raw data out of Git.
