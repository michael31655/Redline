# Module work

Start with one [module handoff](../modules/README.md). Read its MAP for the seam between module, host and transport. Check [safety](../handoffs/08_MODULE_SAFETY.md) before changing the ABI. A role check cannot authenticate code.

## Replacement workflow

1. Identify the installer key, DLL role, profile format and transport. Compare to [replacement status](PROGRESS.md#replacement-status). A replacement that exceeds existing capacity needs a versioned migration.
2. Start with a failing offline fixture. Keep unrelated devices unchanged. Follow [the guide](MODULE_GUIDE.md#replacing-a-device-after-the-split) and the relevant operation table in [CONTRACT](CONTRACT.md). Prefer changing only model data when the transport already fits.
3. For a new choice follow [the template](MODULE_GUIDE.md#offline-module-template) and [packaging contract](CONTRACT.md#packaging-catalog-contract). Add a module handoff, tests, source pointer and catalog route together.
4. Run the isolated checks, including omitted, missing, swapped and damaged modules. Document physical gaps. See [completion criteria](../../PROJECT_HANDOFF.md#module-completion-requirement).

## Startup requirement

A saved profile should apply with the editor hidden. Verify the real behavior per device. Windows sign-in, device memory and pre-Windows lighting are distinct. Offline success alone cannot prove physical replay.

## Development and verification

Use [the offline gate](../handoffs/05_TEST_AND_VALIDATION.md#modular-cleanup-checks) and the module TESTS file. No build promotion, driver installation or live probe is part of this task. [Earlier workstream notes](../archive/START.md) are historical.
