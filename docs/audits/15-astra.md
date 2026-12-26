# Astra review and test plan

Astra starts at main 28476f4, which includes the former qwen-modular branch.
Keep the existing running release intact. Use target/validation/astra for
offline builds and an isolated LOCALAPPDATA marker. No live probes, device
writes, setup, registration, startup changes or restarts during this pass.

## Security

- The legacy backup reader bounds the open handle and validates lighting and
  settings before seeding or restoring. Imports and full loads preview changed
  triggers with No selected by default. Only reviewed bytes are committed.
  The summary limits long lists to ten entries and excludes macro payloads.
  Only accept presets from trusted sources. Reject changes to active settings
  between review and commit. Concurrent processes can still race the final update.
- New native audio state lives under Program Files/Redline/Components.
  Setup records the installing user's SID and helper SHA-256 under HKLM.
  The attach action creates fixed-size files with explicit access for that
  account, Local Service (read), administrators and SYSTEM. Both reader and
  writer check file ownership, ACL, type and size. Old public state is ignored.
  The installed helper is checked against the package hash before elevation.
  Existing headset installs need matching Setup. No RAM elevation or service.
- Added guards for oversized internal SMBus arguments and a panicking headset
  worker. RAM transport, controller firmware and driver policy remain unchanged.

### Deferred acceptance

- [ ] Test standard-user setup and elevated setup. Confirm WriterSid matches
  the intended desktop user, Local Service can read, another account cannot
  change state, and the loaded APO bypasses missing or unsafe state.
- [ ] Verify repair, upgrade, different-user install, uninstall, private audio
  opt-in, existing policy, and mismatched helper rejection in a test environment.
  Setup currently treats automatic audio attachment as best effort.
- [ ] Review imported hot keys and a full restore, decline both, then accept a
  harmless preset. Verify no activation before consent and no partial writes.
