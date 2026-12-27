# Redline RGB driver core

This workspace library runs offline tests only. It is not a loadable Windows
driver. There is no device handle, driver installation, service, elevation,
hardware probe or transport. The editor keeps working with local presets.
The core uses Rust without the standard library, unsafe code or external crates.

## Scope

- The only candidate request is a 76-byte static color frame. Byte 0 is
  version 1, byte 1 selects one or more of four slots, and bytes 2 and 3 are
  zero. Each slot has six RGB triples. Unselected slots must contain zeroes.
- The caller cannot submit addresses, commands, controller IDs, firmware,
  DIMM identity, hardware handles, SPD data, or OS resource IDs.
- Trusted code must supply exclusive bindings to known six-LED lights. Check
  the whole target set before staging any data. Do not probe unselected slots.
  Reject aliases, disconnection, an unrecognized controller, update mode,
  invalid checksums, and binding changes. Each packet requires a matching
  checksum before commit. Completion reports only fully acknowledged slots.
  A failure can leave the last slot partially changed. Do not retry blindly.
- Packet fixtures come from the prior project implementation at 1465594
  and [Binho AN0016 §5.4](https://binho.io/api/download?file=pdf&id=AN0016&slug=an0016-ddr5-spd-hub-and-rgb#page=9).
  Test success is evidence about the simulation only.

## Before any physical integration

1. Establish a documented peripheral connection owned by Windows for the
   exact lighting endpoint. See [SPB connection IDs](https://learn.microsoft.com/windows-hardware/drivers/spb/connection-ids-for-spb-connected-peripheral-devices).
   An AMD SMBus controller or a memory inventory entry alone cannot identify
   such a connection. Do not bind the shared controller, scan addresses,
   or add a generic bus or port fallback. If there is no dedicated resource
   or approved vendor interface, keep the editor preset-only.
2. A future KMDF adapter must authorize the caller, verify the hardware ID
   and layout independently, pin the resource through every transfer, and
   implement bounded cancellation, idle handling and removal. Restrict the
   device ACL and provide a single buffered, write-authorized request. Copy
   the input once before checking length and contents. Never accept raw
   packets. Review [Microsoft IOCTL guidance](https://learn.microsoft.com/windows-hardware/drivers/kernel/security-issues-for-i-o-control-codes).
3. Preserve one normal Redline process. A loaded driver requires Windows
   [driver registration](https://learn.microsoft.com/windows-hardware/drivers/install/inf-addservice-directive)
   and can require one-time installer approval. No desktop helper, approval
   during use, scheduled task, or permissions change to another driver.
4. Use an isolated lab machine for HLK, fault injection and removal testing.
   Obtain [Microsoft signing](https://learn.microsoft.com/windows-hardware/drivers/dashboard/driver-signing-offerings)
   before deployment. Never weaken Windows protections on the daily PC.

Run cargo test -p redline-rgb-core --locked --offline. Tests use simulated
endpoints and exercise all mask bytes, malformed sizes, cancellation by
removal, timeout, checksum failure, wrong identity, rebind and slot order.
