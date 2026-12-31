# Corsair Vengeance DDR5 RGB verification

[Handoff](HANDOFF.md) / [Source map](MAP.md) / [Procedure](../../handoffs/05_TEST_AND_VALIDATION.md#ram-editor-selection)

## Offline

Use v3 metadata and synthetic slots through op 17. Op 3 reads real SMBIOS. Valid op 31 reaches hardware. Do not run ignored driver or DIMM probes. Keep the simulated driver core separate.

Use the [isolated gate](../../../verify-offline.ps1) from the repository root. Inspect the named tests before adding a focused regression. Confirm the intended test ran. An empty filter result gives no evidence.

- [`every_ram_identity_field_must_match`](../../../src/hardware/ram.rs)
- [`rapid_previews_coalesce_and_cancel_wins_without_losing_other_slots`](../../../src/window/ram_bridge/live.rs)
- [`discovery_requires_all_four_on_exactly_one_port_before_color`](../../../hardware/ram/src/protocol.rs)
- [`every_failed_bus_stage_stops_and_reports_port_recovery`](../../../hardware/ram/src/protocol.rs)

## Live only after owner approval

Use the [installer plan](../../audits/19-admin-ram-startup.md). Verify the four sticks and every LED, preview, Cancel, Save and sign-in. Stop on mixed colors or a competing writer.

Record the candidate, mode, expected and observed results in [acceptance](../../../ACCEPTANCE.md). Keep private identifiers and raw data out of Git.
