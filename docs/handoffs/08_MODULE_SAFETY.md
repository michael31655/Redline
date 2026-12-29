# Safety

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

For RAM require `ram_ui02` and the complete op 14 metadata before use.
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
