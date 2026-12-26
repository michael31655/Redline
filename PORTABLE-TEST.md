# Redline portable test build

Extract the full ZIP, keep `Hardware` next to `Redline.exe`, and run it. The editor, settings, and RAM
lighting presets work without installing a driver. Live RAM lighting on
supported AMD hardware requires the Windows-installed PawnIO driver and the
`Ram Driver\SmbusPIIX4.bin` file next to the executable in its subfolder.

For the RAM hardware test, run `.\Redline.exe check-ram-driver` from the same
normal Windows session you use to open Redline. It verifies the signed module
and tries to open PawnIO without sending SMBus commands. If access is denied,
the editor can save RAM presets locally and hardware lighting is blocked.
If the check succeeds, use **System → RAM Lighting** to select LEDs and apply
a test color with competing RGB writers paused. See the
[RAM hardware status](docs/modular/RAM_MODULE_REPORT.md).

To check the Virtuoso SE’s existing wireless connection, run
`.\Redline.exe check-receiver`. It queries the headset and receiver without
altering their pairing or handing the physical mic mute button to Redline.

See `Ram Driver\PawnIO Notice.md` for the bundled component licenses.
