# Shared task routing

For one device, go straight to its [module handoff](../modules/README.md). For priorities, builds or live approval, use [project status](../../PROJECT_STATUS.md#6-next-steps) and [owner acceptance](../../ACCEPTANCE.md). A source change never inherits a previous build's approval.

## Maintenance notes

Read only the relevant section. Start with the listed files and a reproducing test. Verify identifiers in source before editing.

| Task | First source | Targeted guidance |
|---|---|---|
| Styling, geometry, picking | `src/window/appearance.rs`, `src/window/color_picker.rs` | [Drawing and input](01_UI_DESIGN_SYSTEM.md#drawing-and-input) |
| Navigation, resizing, tray memory | `src/window.rs`, `src/window/panels/scale.rs`, `src/window/background.rs` | [Lifecycle rules](03_PERFORMANCE_AND_LIFECYCLE.md#lifecycle-rules) |
| Macros and game switches | `src/window/panels/macros.rs`, `src/window/game_profiles.rs` | [Automation](04_FEATURE_BEHAVIOR.md#profiles-and-automation) |
| Save, transfer, backup, report | `src/settings.rs`, `src/window/profile_backup.rs` and its submodules | [Recovery](04_FEATURE_BEHAVIOR.md#state-and-recovery), [preset creation](../audits/12-preset-creation.md#partial-repairs) |
| Setup, sign-in and admin RAM | `src/admin.rs`, `installer/`, `admin-startup.ps1` | [Consent](../audits/19-admin-ram-startup.md#installer-consent), [package checks](05_TEST_AND_VALIDATION.md#offline-installer-verification) |
| Shared DLL changes | `src/hardware.rs`, `hardware/backend.rs`, `hardware/catalog.txt` | [Safety](08_MODULE_SAFETY.md), [contract](../modular/CONTRACT.md), [replacement](../modular/START.md) |
| Plan or regression | `verify-offline.ps1`, `src/hardware/isolation.rs` | [Open requirements](02_IMPLEMENTATION_PLAN.md#current-astra-priorities), [tests](05_TEST_AND_VALIDATION.md#offline-validation), [evidence](../audits/16-offline-hardening.md#10-offline-readiness-and-boot-trial) |

## Closing a task

Change the shortest authoritative record. Keep next steps and evidence separate. In [decisions](06_DECISIONS_AND_CHANGELOG.md) record consequential tradeoffs and superseded choices. Use the [documentation checks](../README.md) before committing. See the [previous master handoff](../archive/00_MASTER_HANDOFF.md) only for older decisions or environment details.
