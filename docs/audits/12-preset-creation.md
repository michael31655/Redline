# Redline preset creation and missing-file recovery

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Local Qwen drafted this review for baseline `8fc24b2`. Codex checked the claims against source and added the validation notes.

## Baseline behavior

- `src/settings.rs` uses Windows' Documents location for `Redline`. If Documents storage fails and local storage is available, it selects `%LOCALAPPDATA%\Redline` and records that decision in `.local-storage`.
- `src/main.rs`: `profile_path` and `load_profile` read `profile.txt` for active device lighting and three header counts. `profile.txt` does not gate seeding.
- `src/window/profile_backup.rs`: `SAVED` is `Saved Profile.redline`; `legacy()` also accepts `profile-backup.rgbtool`.
- `seed_initial_presets` skipped seeding when a `Presets` directory already existed, whether empty or partly missing, and also skipped when an old full backup existed.
- `load_sections` merges any presets found. If none exist, `legacy()` reports an error when neither old backup file is present; it reports that there is no saved profile.
- `settings::directory` also seeds, and both `check-storage` and normal startup call it. The fresh-folder diagnostic did not cover partial preset loss.
- Mobo Lighting Save and apply in `src/window.rs` writes the System preset through `save_section`. `save()` creates all 17 categories. `load()` restores found presets and writes `before-restore.rgbtool`.

## Failure

A `Presets` directory that exists but is empty or partly populated blocks seeding. `load_sections` then merges only what remains, so the missing categories keep their current runtime values during Load Profile.

## Implemented repair

At startup, Redline inspects each expected preset filename individually. It exports the missing presets from current settings and creates each file only if the path is absent. If an old whole-profile backup is the only saved snapshot, Redline uses it to seed the missing presets. Newer settings that the old format did not include keep their current values. The backup and runtime files are left intact.

## Verification cases

Run all cases in a temporary settings directory. Verification can use Redline's shared storage initializer, which also runs during normal startup.

1. Empty existing `Presets` directory: expect all 17 categories written.
2. Delete one preset file: expect that file restored, others untouched.
3. Edit the bytes of an existing preset, then start: expect bytes preserved exactly.
4. Legacy-only directory: expect values from `Saved Profile.redline` or `profile-backup.rgbtool` to load, with newer-format slots taken from current settings.

The Windows workspace tests passed all four cases. The portable verification used a temporary local storage root. It created all 17 presets in an empty folder, recreated a deleted Mouse Lighting preset, and found the other 16 hashes unchanged.

## Current source cross-check

On Windows, the settings directory initialization calls ensure_presets on
first access in a process. Errors are logged under preset-defaults and
initialization can continue. The helper seeds from the whole-profile backup
only when all 18 expected preset files are absent. It preserves existing
categories. Missing categories can be recreated, while a corrupt existing
file still needs a separate recovery path.

### Partial repairs

The startup path now reads only the runtime inputs required by missing
categories. Offline tests recreated each of the 17 presets byte for byte
with an unrelated file over the limit. When both RAM and mouse lighting
were missing and RAM settings exceeded the limit, neither was published.
The next attempt succeeded after fixing the source data. Load Profile and
setup transfer now name a damaged preset and leave its bytes unchanged.
The [recovery journal](../../src/window/profile_backup/journal.rs) now restores an
interrupted batch at the next launch or save. Real power loss is untested.

### Compatibility update

The earlier 17-category figures describe the previous format. The current suite exercises all 18 categories. The new Headset logo control preset is separate from the headset preferences read by the daily and beta builds. Old backup versions omit the additional slot. Current backup format 10 preserves it, and version 8 drops its unrelated shutdown slot. External permission-only imports are blocked.
