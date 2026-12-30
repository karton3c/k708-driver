# K708 Pro screen protocol notes

This document records local USB descriptor observations and protocol details
reported by external USB captures. The screen protocol has not been exercised
locally. The encoder in this repository is offline-only and does not open a
device or send reports.

## Local interface discovery

The local Linux USB descriptors identify the wired keyboard as VID:PID
`320f:511b`. The screen-related endpoint pair described by the external
captures is present on USB `bInterfaceNumber=1`, the second interface when
counting interfaces from one:

- Usage Page: `0xff1c`
- Usage: `0x0092`
- Interrupt OUT endpoint: `0x05`
- Interrupt IN endpoint: `0x82`
- Maximum packet size: 64 bytes on both endpoints
- Report ID: `0x04`
- Report length: 64 bytes

The PeriHub document calls this "interface 2". That label uses one-based
interface counting; it corresponds to USB descriptor `bInterfaceNumber=1`.
The third interface, `bInterfaceNumber=2`, has Usage Page `0xffef`, Usage
`0x0000`, and an interrupt IN endpoint `0x84`; it does not have the reported
OUT endpoint `0x05`.

The existing HID transport selects `bInterfaceNumber=1` by VID:PID, Usage Page,
and Usage. USB endpoint addresses are not HID Report IDs: `0x05` and `0x82` are
endpoint addresses, while `0x04` is the report ID carried within each report.

## Report layout

The externally documented requests are 64 bytes long:

| Byte(s) | Meaning |
| --- | --- |
| 0 | Report ID `0x04` |
| 1-2 | Checksum, 16-bit little-endian |
| 3 | Command |
| 4 | Payload length, 0-56 |
| 5-6 | Offset, 16-bit little-endian |
| 7 | Zero in documented requests |
| 8-63 | Payload followed by zero-filled unused bytes |

The checksum is the sum of bytes 3 through 63 inclusive, stored little-endian
in bytes 1-2. The Report ID and checksum bytes are not included in the sum.

## Screen commands

- `0x23`: begin screen image upload; documented as having no payload and offset
  zero.
- `0x21`: screen image data; documented payloads contain 1-56 bytes and carry
  a 16-bit offset.

These command layouts are based on external captures of another K708 Pro and
are encoded here for offline packet preparation only. This module does not
perform an upload.

## Unknowns and evidence limits

- The command behavior and response handling have not been independently
  verified on this local keyboard.
- The exact acknowledgement/status semantics and timeout/retry behavior remain
  unknown.
- The reported image format and transfer padding are separate research
  findings. This encoder does not construct an image buffer or generate,
  validate, or assume any padding contents.
- Descriptor matching establishes an interface/endpoint correspondence, not
  that any particular screen command is safe or accepted by the device.
