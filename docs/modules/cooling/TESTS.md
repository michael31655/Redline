# Corsair Commander ST cooling verification

[Handoff](HANDOFF.md) / [Source map](MAP.md) / [Procedure](../../handoffs/05_TEST_AND_VALIDATION.md#shared-save-and-apply-and-cooling-focus)

## Offline

Use synthetic readings for the UI fixture. Restrict manual offline dispatch to the documented fixture operations. Test delayed discovery, malformed plans, lost sensors, ownership and return on failure. Never query the hub.

Use the [isolated gate](../../../verify-offline.ps1) from the repository root. Inspect the named tests before adding a focused regression. Confirm the intended test ran. An empty filter result gives no evidence.

- [`guard_rejects_loss_stalls_and_bad_sensors_and_enforces_thermal_floor`](../../../hardware/commander/src/session.rs)
- [`startup_requires_one_supported_controller_with_its_own_saved_plan`](../../../src/window/cooling/startup.rs)
- [`startup_retries_delayed_discovery_and_stops_on_ambiguity`](../../../src/window/cooling/startup.rs)
- [`snapshots_separate_pwm_rpm_from_rgb_occupancy`](../../../hardware/commander/src/attachments.rs)

## Live only after owner approval

Check actual RPM response, pump telemetry, coolant and fan behavior after tray close. Observe handback and recovery. Firmware experiments remain deferred.

Record the candidate, mode, expected and observed results in [acceptance](../../../ACCEPTANCE.md). Keep private identifiers and raw data out of Git.
