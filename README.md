# K708

Independent Redragon K708 Pro driver for Linux, written in Rust.

## Current status

- [x] HID device enumeration
- [ ] Device identification
- [ ] Read-only protocol implementation
- [ ] Device information
- [ ] Settings parser
- [ ] Keymap parser
- [ ] LED map parser
- [ ] Battery status
- [ ] Lighting control
- [ ] Key remapping
- [ ] Macro support
- [ ] Display support

## Safety

The initial implementation only enumerates HID interfaces.
It does not open the keyboard or read keyboard input reports.
