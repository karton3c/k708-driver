# Binary map captures

This document records byte-level observations for two local captures. Capture
provenance has not been established; the proposed record formats and meanings
must be treated as candidate interpretations, not a verified device protocol.

## Keymap candidate

- Capture: `k708_keys.bin`
- Expected size: 384 bytes.
- Candidate structure: 128 ordered records of 3 raw bytes each.
- SHA-256: `13727b084a0c392f72500a9f0121e695098000724bcb1a9be695174bac0e6f7f`

### Verified byte observations

- 384 bytes divide exactly into 128 records of 3 bytes.
- Record 0 is `20 00 29`. This matches the reported example for Esc, but the
  meaning of that encoding has not been independently established.
- 30 records are `20 00 00`.
- The reported example `70 00 00` does not occur in this capture.

### Unknown semantics

The meaning of each byte, the interpretation of `20 00 00`, modifier and
special-function encodings, macro assignment encoding, and the physical meaning
of indices other than the reported first entry are unknown. No key names or
keycode semantics are inferred here.

## LED map candidate

- Capture: `k708_leds.bin`
- Expected size: 128 bytes.
- Candidate structure: 112 raw slot values followed by 16 bytes of unknown data.
- SHA-256: `a32b3922b61e3da6f745577048c4e26ae33137a3601d40ed82ffe4e03ca9155c`

### Verified byte observations

- The first 112 bytes contain values `0x00` through `0x5e` (0 through 94)
  exactly once each, followed by 17 occurrences of `0xff` at indices 95
  through 111.
- The final 16 bytes are:
  `00 0c 00 6b 00 24 00 7c 18 e4 18 e4 18 e4 18 e4`

### Unknown semantics

The first 112 bytes are a candidate slot-to-LED map. The reported meaning of
`0xff` as “no LED” is not independently verified. The final 16 bytes are kept
as uninterpreted metadata. No reference keyboard LED layout is applied.

## Provenance and evidence limits

The exact capture procedure, source command IDs, offsets, response assembly,
header removal, and transformations have not been established. The captures
were not included in the repository; the hashes above identify the locally
analyzed files only. A separate 384-byte RGB table has been reported as
possibly existing, but it is not available here and is outside this document's
scope.
