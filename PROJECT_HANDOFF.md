# Redline project handoff

## Starting a session

Read [AGENTS.md](AGENTS.md). Check `git rev-parse --show-toplevel` (expect `E:/Local AI Projects/Redline Opus`), `git status -sb` and `git log -1 --oneline`. Work on `opus`, which tracks `origin/opus`. Keep the original `E:\Local AI Projects\Redline` and the older OneDrive checkout untouched. Start from one [module](docs/modules/README.md) or one [shared task](docs/handoffs/00_MASTER_HANDOFF.md).

## Current work order

[Next steps](PROJECT_STATUS.md#6-next-steps), [held builds](PROJECT_STATUS.md#7-current-builds) and [verified checks](PROJECT_STATUS.md#5-automated-testing) are maintained in one place. Wireless playback EQ and physical mute require a separate owner-approved session outside a call. No hardware tests are implied by a handoff.

## Module completion requirement

- Every installed module must automatically load and apply its last saved profile when Redline launches, including Windows sign-in with the editor hidden. Verify an actual applied setting after relaunch. A matching preset in the UI or a file on disk alone is insufficient.
- Validate the profile and match it to supported, connected hardware. Test startup with the module omitted, the device unavailable, and the profile absent or invalid. Keep the startup path independent of editor controls and vendor software.
- Explain which saved settings are applied by Redline and which can persist in device memory. Verify firmware readback, recovery, and operation after Redline exits before marking an onboard profile complete. Treat power-cycle persistence as a separate check.

## Official test checklist

[Acceptance by task](ACCEPTANCE.md) records owner observations. [Validation procedures](docs/handoffs/05_TEST_AND_VALIDATION.md) separate isolated tests from live sessions. Record connection mode, build, outcome and what still needs proof. Keep personal data and raw logs private.

## History

[Prior work orders, implementation notes, prompts, builds and session log](docs/archive/PROJECT_HANDOFF.md) are retained for investigations. Use [decisions](docs/handoffs/06_DECISIONS_AND_CHANGELOG.md) for rationale. Keep new work in the relevant module or shared reference.
