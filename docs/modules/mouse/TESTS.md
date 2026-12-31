# Razer Naga Trinity verification

[Handoff](HANDOFF.md) / [Source map](MAP.md) / [Procedure](../../handoffs/05_TEST_AND_VALIDATION.md#mouse-module-offline-checks)

## Offline

Use identity op 0 and offline plans 11–21 only. Never open session op 1. Simulate a stale save, hidden profiles and malformed bindings. Check focus through resize and refresh.

Use the [isolated gate](../../../verify-offline.ps1) from the repository root. Inspect the named tests before adding a focused regression. Confirm the intended test ran. An empty filter result gives no evidence.

- [`dpi_panel_click_typing_and_slider_share_one_scale`](../../../src/window/panels/naga.rs)
- [`dpi_all_rows_keep_focus_selection_and_text_through_refresh_and_resize`](../../../src/window/panels/naga.rs)
- [`dpi_completion_confirms_only_the_unchanged_editor`](../../../src/window/panels/naga/dpi_save.rs)
- [`every_assignable_button_matches_the_planner_and_descriptor`](../../../hardware/naga/src/lib.rs)

## Live only after owner approval

Follow [desktop DPI](../../handoffs/05_TEST_AND_VALIDATION.md#dpi-typing-regression). Check the two buttons behind the wheel, active row, toast and tray behavior. Separate approval is needed for device memory.

Record the candidate, mode, expected and observed results in [acceptance](../../../ACCEPTANCE.md). Keep private identifiers and raw data out of Git.
