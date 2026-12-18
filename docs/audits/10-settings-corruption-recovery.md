# Audit 10 — Settings / Profile Corruption Recovery

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16. Follow-up found a save path that could replace an unreadable
shared lighting profile.

## Write side

Profile files use `settings::atomic_write` to sync a same-directory temporary
file and rename it into place. This protects against partial replacement. The
diagnostic log is appended separately, and atomic replacement alone does not
prevent overwriting settings after a failed read.

## Read side — per-file behavior under corruption

| File | Decoder | Panic-free | Corruption behavior |
|---|---|---|---|
| profile.txt | `decode_lighting` (main.rs 387) | yes — split-based, `ok_or` everywhere | Err → callers handle below |
| cooling-plans.txt | `parse_plans` (cooling.rs 278) | yes — `filter_map` per line | bad lines silently dropped; good plans kept |
| LED page files | `parse_colors` / `load` (led_pages.rs) | yes | NotFound → empty; other errors → status text |
| *.rgbtool backup | `decode`/`read_entries` (profile_backup.rs 67–111) | yes | textbook: magic prefix, `MAX_FILE` cap, `bytes.get(..)` bounds, trailing-data check, 7 legacy formats + current, restore rollback from before-snapshot |
| keyboard-mode.txt | `read_to_string(...).ok()` | yes | unreadable → treated as absent |

### GUI startup and save with an unreadable profile.txt

Startup reports an unreadable file in the UI and diagnostic log. Previously,
**Save and apply** could still treat that read error as an empty profile and
erase lighting settings belonging to other pages. It now stops before writing
and shows the error. An absent file still permits a first save, and a valid
file retains colors outside the edited page.

### Game-profile paths — handled

`apply_lighting` propagates via `?` → `report()` logs it (game_profiles.rs 151–154); the
recovery path uses `if let Ok(...)` (188). No crash, no wedge.

### CLI `--startup` (non-Windows only)

`load_profile()?` propagates → CLI exits with the error message. Correct for a headless
caller that must act.

### Nit 2 — duplicate plan keys

`parse_plans` builds a `BTreeMap`; two lines with the same key silently collapse
(last-wins). Trivial, but worth a comment at least.

## Verdict

The lighting save now preserves the existing file on read or parse errors.
Tests cover an absent file, a valid profile, a malformed profile, and access
being denied. These tests cover page-save behavior. Other recovery paths need
their own verification.

## Current source cross-check

Current backups are format 9, with legacy formats 1 through 8 supported by
the decoder. The Pump and RAM editors can fall back to an empty/default view
when their saved LED data cannot be read. Do not assume every parse error is
reported in an editor status line. Failed multi-file updates attempt rollback,
which can also fail. Missing-preset recovery in Audit 12 does not repair
already-existing corrupt presets.
