# Redline portable test build

Keep the Hardware folder next to Redline.exe for other devices.
The RAM page is built into the executable. Use **Save preset** to store the
24 colors locally. The wheel and brightness preview only on screen. The
check-ram-driver command returns a preset-only error without opening hardware.
Do not install the legacy driver included by the older packaging scripts.
See the [RAM report](docs/modular/RAM_MODULE_REPORT.md).

To check the Virtuoso SE’s existing wireless connection, run
`.\Redline.exe check-receiver`. It queries the headset and receiver without
altering their pairing or handing the physical mic mute button to Redline.

See `Ram Driver\PawnIO Notice.md` for the bundled component licenses.
