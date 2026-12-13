# Redline portable test build

Extract the full ZIP, keep `Hardware` next to `Redline.exe`, and run it. The editor, settings, and RAM
lighting presets work without installing a driver. Live RAM lighting on
supported AMD hardware requires the Windows-installed PawnIO driver and the
`Ram Driver\SmbusPIIX4.bin` file next to the executable in its subfolder.

For the RAM hardware test, first run `.\Redline.exe check-ram-driver` from an
elevated PowerShell session in the extracted folder. This verifies the module
file and checks whether Redline can open PawnIO. It sends no SMBus
transactions. If PawnIO is absent, run `Ram Driver\PawnIO_setup.exe` using
the default signed setup, then repeat the check. If another app already
installed PawnIO, leave that driver in place until it has been tested for
compatibility. Close other RGB utilities that access the DIMM LEDs before
applying a test color. Use **System > RAM lighting** to select the LEDs and
save and apply the color.

To check the Virtuoso SE’s existing wireless connection, run
`.\Redline.exe check-receiver`. It queries the headset and receiver without
altering their pairing or handing the physical mic mute button to Redline.

See `Ram Driver\PawnIO Notice.md` for the bundled component licenses.
