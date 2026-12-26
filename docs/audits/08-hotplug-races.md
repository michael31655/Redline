# Audit 08 — Hot-Plug / Device-Removal Races

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16. Static review only. Device-read failures surface in the UI.
Cooling recovery after a changed HID path remains open.

## Method

Followed every device-access path through a "device yanked mid-operation" scenario:
one-shot writes (CLI/GUI apply), the cooling hub loop (detect → monitor → tick), headset
polling, Razer exchanges, and module-DLL calls.

## Findings

### 1. One-shot writes (apply, EQ, RGB pages) — clean

Every HID open/send/read is `Result`-propagated (`razer::exchange` `?`s on send/get;
`devices::device` errors bubble to status labels). A yank mid-write = an error message, next
operation re-enumerates. `razer::exchange` reads `response[1]/[6]/[7..9]` from a
zero-initialized `[0; 91]` buffer, so even a truncated reply can't index OOB.

### 2. Cooling hub loop

- With no hub detected, the Cooling page retries discovery.
- A previously detected hub can return sensor errors while the monitor stays
  alive with its original HID path. Those errors update the status text, but
  do not trigger discovery. A reconnect that changes the HID path can leave
  the page reading the old path.
- The busy flags clear when the scan workers catch a panic or cannot post
  their completion messages. This is separate from unplug recovery.

### 3. Headset — clean

`collect()` (headset.rs 174–190) maps open failures to `report.note` text; battery/spatial
use `.ok()`. Poll continues every 4 s, so reconnect is automatic.

### 4. Module DLLs — clean from the host side

Commander opens HID per operation (`wire.rs`: `HidApi::new()` per call, `BUSY` on
contention); a yanked hub yields an error string through `module.call`, rendered like any
other error. DLL statics are per-process, so no cross-instance state to corrupt.

## Verdict

The code handles device-read errors visibly. Automatic Cooling recovery
after a reconnect to a different HID path still needs a fix and a physical
test. This follow-up changed the audit only.

## Current source cross-check

Headset refresh uses a shorter cadence on the Device page and a slower
background cadence when the battery gauge is active. It depends on successful
worker completion. [Astra](15-astra.md) catches worker panics, retains an
unfinished request on a stale notification and checks for missed replies
on headset timer ticks. Treat port re-enumeration and ownership recovery as live acceptance
checks rather than assuming a fresh handle always solves a disconnect.
