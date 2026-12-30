# K708

Independent Redragon K708 Pro Linux driver prototype written in Rust.

## Current status

- [x] HID interface discovery for VID:PID `320f:511b`
- [x] Read-query transport for the vendor HID interface
- [x] Requests for device information (`0x03`), settings (`0x05`), and battery (`0x1a`)
- [ ] Verified response checksum and status handling
- [ ] Device information, settings, and battery parsers
- [ ] Keymap and LED map parsing
- [ ] Lighting control, key remapping, macro, and display support

## Usage

- `k708 devices` lists matching HID interfaces without opening one.
- `k708 protocol-check` checks local request packet construction; it does not access USB.
- `k708 info`, `k708 settings`, and `k708 battery` open the matching vendor interface and send the corresponding read query.
- `k708 image-convert <INPUT> <OUTPUT.rgb565> (--fit|--fill)` converts a PNG/JPEG to raw 240×135 RGB565 big-endian pixels without communicating with the keyboard. It never overwrites an existing output file.

The current query commands display response metadata, not raw response payload bytes. If `~/k708-dump/settings-05.bin` or `~/k708-dump/battery-1a.bin` exists, the corresponding command compares it with the response without modifying the snapshot.

## Protocol status

The current implementation uses report ID `0x04`, a 64-byte report, an 8-byte header, and a maximum 56-byte payload. It checks response report ID, length, declared payload size, command, size, and offset. Response checksum and status semantics are not verified and are not interpreted as success or failure.

The command sizes and hardware identifiers are based on current project observations and captures; behavior has not been independently validated across device revisions.

## Safety and limitations

This is not a keyboard input capture tool. Reports with IDs other than the vendor protocol report are discarded without printing or storing their contents. Raw vendor response payloads are also not printed or stored by the CLI.

The three implemented device queries are the only protocol operations currently exposed. No lighting, keymap, macro, or other configuration operation is implemented. Do not infer undocumented protocol behavior from unparsed response bytes.
