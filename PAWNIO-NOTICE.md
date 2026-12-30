# Historical PawnIO components in older Redline packages

The optional administrator startup script can separately stage an existing local copy of the signed SMBus module below. It neither installs nor distributes the kernel driver. See [administrator sign-in](docs/audits/19-admin-ram-startup.md).


The redistribution notes below describe previous packages. Current Astra packages contain no PawnIO components.

- The official PawnIO Setup 2.2.0 executable is redistributed unmodified.
  The official builds include a signed kernel driver. The separate source
  project describes the GPL-2.0 driver and its userspace IOCTL exception.
  [Official installer release](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0) ·
  [PawnIO driver project](https://github.com/namazso/PawnIO) ·
  [Distribution and license details](https://github.com/namazso/PawnIO.Modules/wiki/Using-PawnIO-Modules).
- The signed `SmbusPIIX4.bin` is from PawnIO.Modules 0.2.12, distributed
  under LGPL-2.1-or-later. The matching source archive beside it contains
  `SmbusPIIX4.p`, its includes, and `COPYING`.
  [Module release](https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.12).
