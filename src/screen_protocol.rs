use crate::protocol::{MAX_PAYLOAD, REPORT_ID, REPORT_LENGTH};
use std::error::Error;
use std::fmt;

const SCREEN_BEGIN_COMMAND: u8 = 0x23;
const SCREEN_DATA_COMMAND: u8 = 0x21;
const OFFSET_MAX: usize = u16::MAX as usize;

pub fn encode_screen_begin() -> Result<[u8; REPORT_LENGTH], ScreenProtocolError> {
    encode_report(SCREEN_BEGIN_COMMAND, 0, &[])
}

pub fn encode_screen_data_chunk(
    offset: usize,
    payload: &[u8],
) -> Result<[u8; REPORT_LENGTH], ScreenProtocolError> {
    if payload.is_empty() {
        return Err(ScreenProtocolError::EmptyDataChunk);
    }

    encode_report(SCREEN_DATA_COMMAND, offset, payload)
}

fn encode_report(
    command: u8,
    offset: usize,
    payload: &[u8],
) -> Result<[u8; REPORT_LENGTH], ScreenProtocolError> {
    if payload.len() > MAX_PAYLOAD {
        return Err(ScreenProtocolError::PayloadTooLarge {
            maximum: MAX_PAYLOAD,
            actual: payload.len(),
        });
    }

    let offset = u16::try_from(offset).map_err(|_| ScreenProtocolError::OffsetOutOfRange {
        offset,
        maximum: OFFSET_MAX,
    })?;

    if let Some(last_byte_offset) = payload.len().checked_sub(1) {
        let last_byte_offset = usize::from(offset).checked_add(last_byte_offset).ok_or(
            ScreenProtocolError::BufferRangeOutOfRange {
                offset: usize::from(offset),
                length: payload.len(),
                maximum: OFFSET_MAX,
            },
        )?;

        if last_byte_offset > OFFSET_MAX {
            return Err(ScreenProtocolError::BufferRangeOutOfRange {
                offset: usize::from(offset),
                length: payload.len(),
                maximum: OFFSET_MAX,
            });
        }
    }

    let mut report = [0u8; REPORT_LENGTH];
    report[0] = REPORT_ID;
    report[3] = command;
    report[4] = payload.len() as u8;
    report[5..7].copy_from_slice(&offset.to_le_bytes());
    report[8..8 + payload.len()].copy_from_slice(payload);

    let checksum: u16 = report[3..].iter().map(|&byte| u16::from(byte)).sum();
    report[1..3].copy_from_slice(&checksum.to_le_bytes());

    Ok(report)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenProtocolError {
    EmptyDataChunk,
    PayloadTooLarge {
        maximum: usize,
        actual: usize,
    },
    OffsetOutOfRange {
        offset: usize,
        maximum: usize,
    },
    BufferRangeOutOfRange {
        offset: usize,
        length: usize,
        maximum: usize,
    },
}

impl fmt::Display for ScreenProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDataChunk => write!(f, "Screen data chunk must not be empty"),
            Self::PayloadTooLarge { maximum, actual } => write!(
                f,
                "Screen payload exceeds maximum size: {actual} bytes (maximum {maximum})"
            ),
            Self::OffsetOutOfRange { offset, maximum } => write!(
                f,
                "Screen offset {offset} exceeds the 16-bit maximum {maximum}"
            ),
            Self::BufferRangeOutOfRange {
                offset,
                length,
                maximum,
            } => write!(
                f,
                "Screen payload range at offset {offset} with length {length} exceeds the 16-bit maximum {maximum}"
            ),
        }
    }
}

impl Error for ScreenProtocolError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_screen_begin_with_known_checksum() {
        let report = encode_screen_begin().unwrap();

        assert_eq!(report[0], REPORT_ID);
        assert_eq!(&report[1..3], &[0x23, 0x00]);
        assert_eq!(&report[3..8], &[0x23, 0x00, 0x00, 0x00, 0x00]);
        assert!(report[8..].iter().all(|&byte| byte == 0));
    }

    #[test]
    fn encodes_data_chunk_fields_and_payload() {
        let payload = [0x12, 0x34, 0xab];

        let report = encode_screen_data_chunk(0x1234, &payload).unwrap();

        assert_eq!(report[0], REPORT_ID);
        assert_eq!(report[3], SCREEN_DATA_COMMAND);
        assert_eq!(report[4], payload.len() as u8);
        assert_eq!(&report[5..7], &[0x34, 0x12]);
        assert_eq!(report[7], 0);
        assert_eq!(&report[8..11], &payload);
        assert!(report[11..].iter().all(|&byte| byte == 0));
        assert_eq!(&report[1..3], &[0x5b, 0x01]);
    }

    #[test]
    fn accepts_the_maximum_payload() {
        let payload = [0x5a; MAX_PAYLOAD];

        let report = encode_screen_data_chunk(0, &payload).unwrap();

        assert_eq!(report[4], MAX_PAYLOAD as u8);
        assert_eq!(&report[8..], &payload);
    }

    #[test]
    fn rejects_invalid_payload_lengths() {
        assert_eq!(
            encode_screen_data_chunk(0, &[]),
            Err(ScreenProtocolError::EmptyDataChunk)
        );

        assert_eq!(
            encode_screen_data_chunk(0, &[0; MAX_PAYLOAD + 1]),
            Err(ScreenProtocolError::PayloadTooLarge {
                maximum: MAX_PAYLOAD,
                actual: MAX_PAYLOAD + 1,
            })
        );
    }

    #[test]
    fn rejects_unrepresentable_offsets_and_ranges() {
        assert_eq!(
            encode_screen_data_chunk(OFFSET_MAX + 1, &[0x01]),
            Err(ScreenProtocolError::OffsetOutOfRange {
                offset: OFFSET_MAX + 1,
                maximum: OFFSET_MAX,
            })
        );

        assert_eq!(
            encode_screen_data_chunk(OFFSET_MAX, &[0x01, 0x02]),
            Err(ScreenProtocolError::BufferRangeOutOfRange {
                offset: OFFSET_MAX,
                length: 2,
                maximum: OFFSET_MAX,
            })
        );
    }

    #[test]
    fn accepts_a_chunk_ending_at_the_last_representable_byte() {
        let report = encode_screen_data_chunk(0xfff0, &[0; 16]).unwrap();

        assert_eq!(&report[5..7], &[0xf0, 0xff]);
        assert_eq!(report[4], 16);
    }
}
