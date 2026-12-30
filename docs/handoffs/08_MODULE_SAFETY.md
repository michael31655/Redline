# Safety

Use trusted local builds. The loader rejects empty modules and reparse points
on the DLL or its immediate Hardware directory. Module dependencies resolve
through System32. A successful role check happens after loading code. It is
not authentication. Keep the install directory protected and never test an
untrusted DLL by loading it. Inspect the component directories and cleanup
targets with [the offline verifier](05_TEST_AND_VALIDATION.md#offline-installer-verification).
Verify effective Windows permissions separately in an installation test.

The caller owns every buffer passed to Redline's hardware exports. The
module borrows each buffer only for the duration of the call. Use valid,
non-overlapping regions. Input must be readable for the full stated length.
Output and error storage must be writable for their declared capacities.
Use a null pointer only with zero length. Keep the matching DLL loaded
until calls, sessions and cleanup have finished.

| Export | Calling convention and result |
|---|---|
| `redline_backend_v1` | C ABI. Input and output are each bounded to 16,384 bytes. Success returns the number of bytes produced. Failure returns -1. |
| `redline_keyboard_v1` | C ABI. Empty input for probe or firmware playback. A color write requires a full 144-key RGB frame. Zero means success, one means failure. |
| `redline_firefly_v1` | C ABI. The RGB value is passed by value. Operation 0 opens the interface. Operation 1 sets a solid color. Zero means success, one means failure. |

For Aura, Keyboard and Commander, `redline_backend_v1` op 33 returns
[USB model metadata](../modular/CONTRACT.md#usb-model-inventory) without
enumerating devices. Use empty input or Commander-only `[1]` for pump models.
Never use `list` as an offline test. It opens HID and can query the board.

For the offline Cooling fixture use only the Commander UI operations 14 to
25 on a test window. Supply synthetic readings to op 17. Require page 173,
device bit 3, base 0x1000, timer 0x4900 and version 1. Op 15 receives an
empty NUL-terminated directory. No module needs a writable profile path.
Keep the page loaded through op 20 and preserve the independent worker
reference until the fan session has returned control to firmware.

For RAM require `ram_ui03` and complete version 3 op 14 metadata. Never exercise valid op 31 offline. Review the [administrator RAM handoff](../audits/19-admin-ram-startup.md) before any deployment.
Op 3 reads real SMBIOS data. Skip it in offline tests. Use op 17 with
synthetic slots instead. Ops 0, 1, 2 and 4 must reject requests. Only
supply UI handles owned by the editor thread. Keep the original DLL
loaded through control destruction and the final picker callback.
Validate output capacity before any state change.

For the headset DLL, use only op 0 and ops 6 through 8 offline. These
describe the model, classify supplied strings and return embedded presets.
Do not enumerate live audio or call receiver, settings, session or recovery
operations in offline checks. Reject a changed description before opening
a hardware session. Keep consent and recovery receipts out of module data.

For the Naga DLL, offline inspection uses identity op 0 and ops 11 through
21. Check the mouse role before dispatch. Ops 14 through 21 describe the
model or prepare and validate bytes. None authorizes a write. Never open a
session with op 1 in an offline review. Keep serial, backup, readback and
rollback checks on the same physical session for live work.

For the Firefly DLL, offline inspection uses only `redline_backend_v1`
operation 32 with empty input and 512 bytes of output space. The separate
`redline_firefly_v1` operation 0 opens a physical device even though it
sends no lighting command. Never use it for offline selection tests.

When supplied, the error buffer holds a bounded NUL-terminated message on
failure. Never rely on previous error bytes after a successful call. Check
the hardware role before selecting a command. The same operation number
can describe entirely different actions in two modules. Even probing a
device can open a physical handle.

## RAM session limits

The [offline core](../../drivers/redline-rgb/README.md) trusts the adapter,
never user input, to own exclusive lighting resources. The adapter must
supply an acquisition generation and metadata-only binding checks. Reject
uncertain ownership. Stop and revalidate on any resource change, timeout,
loss of identity or failed transfer. Never retry an uncertain write. Bound
each wait independently with the request's remaining time. A signed package
or correct DIMM inventory does not establish safe bus ownership.

No raw controller, memory, SPD, firmware or arbitrary address interface.
Keep this project separate from other drivers, including any game controller.
No installation, driver registration, modified permissions or physical test
is covered by the offline results.
