# Redline portable test build

Keep the Hardware folder next to Redline.exe. Use the matching set of eight DLLs.
Mouse lighting, DPI and onboard controls require Hardware\RedlineNaga.dll.
Headset HID controls require Hardware\RedlineHeadset.dll. The portable ZIP does not install audio effects.
The RAM page requires `Hardware\RedlineRam.dll`. Use **Save preset** to store the
24 colors locally. The wheel and brightness preview only on screen. The
check-ram-driver command returns a preset-only error without opening hardware.
The RAM module runs in Redline. This ZIP includes no RAM driver or service.
See the [RAM report](docs/modular/RAM_MODULE_REPORT.md).

To check the Virtuoso SE’s existing wireless connection, run
`.\Redline.exe check-receiver`. It queries the headset and receiver without
altering their pairing or handing the physical mic mute button to Redline.
