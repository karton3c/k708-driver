use crate::rgb565::SCREEN_PIXEL_BYTES;
use std::error::Error;
use std::fmt;

pub const SCREEN_PADDING_BYTES: usize = 736;
pub const TRANSFER_BUFFER_BYTES: usize = 65_536;
pub const TRANSFER_CHUNK_BYTES: usize = 56;
pub const TRANSFER_CHUNK_COUNT: usize = TRANSFER_BUFFER_BYTES.div_ceil(TRANSFER_CHUNK_BYTES);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenFrame {
    pixels: Vec<u8>,
}

impl ScreenFrame {
    pub fn new(pixels: &[u8]) -> Result<Self, ScreenTransferError> {
        if pixels.len() != SCREEN_PIXEL_BYTES {
            return Err(ScreenTransferError::InvalidFrameLength {
                expected: SCREEN_PIXEL_BYTES,
                actual: pixels.len(),
            });
        }

        Ok(Self {
            pixels: pixels.to_vec(),
        })
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenTransferPlan {
    buffer: Vec<u8>,
    offsets: Vec<u16>,
}

impl ScreenTransferPlan {
    pub fn new(frame: &ScreenFrame, padding: &[u8]) -> Result<Self, ScreenTransferError> {
        if padding.len() != SCREEN_PADDING_BYTES {
            return Err(ScreenTransferError::InvalidPaddingLength {
                expected: SCREEN_PADDING_BYTES,
                actual: padding.len(),
            });
        }

        let mut buffer = Vec::with_capacity(TRANSFER_BUFFER_BYTES);
        buffer.extend_from_slice(frame.pixels());
        buffer.extend_from_slice(padding);

        Self::from_buffer(buffer)
    }

    fn from_buffer(buffer: Vec<u8>) -> Result<Self, ScreenTransferError> {
        if buffer.len() != TRANSFER_BUFFER_BYTES {
            return Err(ScreenTransferError::InvalidTransferBufferLength {
                expected: TRANSFER_BUFFER_BYTES,
                actual: buffer.len(),
            });
        }

        let offsets = (0..buffer.len())
            .step_by(TRANSFER_CHUNK_BYTES)
            .map(|offset| {
                u16::try_from(offset).map_err(|_| ScreenTransferError::OffsetOutOfRange(offset))
            })
            .collect::<Result<Vec<_>, _>>()?;

        if offsets.len() != TRANSFER_CHUNK_COUNT {
            return Err(ScreenTransferError::InvalidChunkCount {
                expected: TRANSFER_CHUNK_COUNT,
                actual: offsets.len(),
            });
        }

        Ok(Self { buffer, offsets })
    }

    pub fn transfer_buffer(&self) -> &[u8] {
        &self.buffer
    }

    pub fn chunks(&self) -> impl ExactSizeIterator<Item = TransferChunk<'_>> {
        self.buffer
            .chunks(TRANSFER_CHUNK_BYTES)
            .zip(self.offsets.iter().copied())
            .map(|(payload, offset)| TransferChunk { offset, payload })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferChunk<'a> {
    pub offset: u16,
    pub payload: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenTransferError {
    InvalidFrameLength { expected: usize, actual: usize },
    InvalidPaddingLength { expected: usize, actual: usize },
    InvalidTransferBufferLength { expected: usize, actual: usize },
    InvalidChunkCount { expected: usize, actual: usize },
    OffsetOutOfRange(usize),
}

impl fmt::Display for ScreenTransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFrameLength { expected, actual } => write!(
                f,
                "Invalid RGB565 frame length: expected {expected} bytes, got {actual}"
            ),
            Self::InvalidPaddingLength { expected, actual } => write!(
                f,
                "Invalid screen padding length: expected {expected} bytes, got {actual}"
            ),
            Self::InvalidTransferBufferLength { expected, actual } => write!(
                f,
                "Invalid transfer buffer length: expected {expected} bytes, got {actual}"
            ),
            Self::InvalidChunkCount { expected, actual } => {
                write!(f, "Invalid chunk count: expected {expected}, got {actual}")
            }
            Self::OffsetOutOfRange(offset) => {
                write!(f, "Transfer chunk offset {offset} exceeds 16-bit range")
            }
        }
    }
}

impl Error for ScreenTransferError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_and_preserves_a_valid_frame() {
        let pixels = vec![0x5a; SCREEN_PIXEL_BYTES];

        let frame = ScreenFrame::new(&pixels).unwrap();

        assert_eq!(frame.pixels(), pixels);
    }

    #[test]
    fn rejects_invalid_frame_lengths() {
        for actual in [SCREEN_PIXEL_BYTES - 1, SCREEN_PIXEL_BYTES + 1] {
            let pixels = vec![0; actual];

            assert_eq!(
                ScreenFrame::new(&pixels),
                Err(ScreenTransferError::InvalidFrameLength {
                    expected: SCREEN_PIXEL_BYTES,
                    actual,
                })
            );
        }
    }

    #[test]
    fn rejects_invalid_padding_lengths() {
        let pixels = vec![0x12; SCREEN_PIXEL_BYTES];
        let frame = ScreenFrame::new(&pixels).unwrap();

        for actual in [0, SCREEN_PADDING_BYTES - 1, SCREEN_PADDING_BYTES + 1] {
            let padding = vec![0x34; actual];

            assert_eq!(
                ScreenTransferPlan::new(&frame, &padding),
                Err(ScreenTransferError::InvalidPaddingLength {
                    expected: SCREEN_PADDING_BYTES,
                    actual,
                })
            );
        }
    }

    #[test]
    fn rejects_invalid_transfer_buffer_lengths() {
        for actual in [TRANSFER_BUFFER_BYTES - 1, TRANSFER_BUFFER_BYTES + 1] {
            let buffer = vec![0; actual];

            assert_eq!(
                ScreenTransferPlan::from_buffer(buffer),
                Err(ScreenTransferError::InvalidTransferBufferLength {
                    expected: TRANSFER_BUFFER_BYTES,
                    actual,
                })
            );
        }
    }

    #[test]
    fn plans_exact_buffer_and_chunk_layout() {
        let pixels = vec![0x12; SCREEN_PIXEL_BYTES];
        let padding = vec![0x34; SCREEN_PADDING_BYTES];
        let frame = ScreenFrame::new(&pixels).unwrap();
        let plan = ScreenTransferPlan::new(&frame, &padding).unwrap();
        let chunks = plan.chunks().collect::<Vec<_>>();

        assert_eq!(plan.transfer_buffer().len(), TRANSFER_BUFFER_BYTES);
        assert_eq!(chunks.len(), 1_171);
        assert_eq!(chunks.first().unwrap().offset, 0x0000);
        assert_eq!(chunks.last().unwrap().offset, 0xfff0);
        assert_eq!(chunks.last().unwrap().payload.len(), 16);
        assert!(chunks[..chunks.len() - 1]
            .iter()
            .all(|chunk| chunk.payload.len() == TRANSFER_CHUNK_BYTES));
    }

    #[test]
    fn chunks_reconstruct_the_exact_frame_and_explicit_padding() {
        let pixels = (0..SCREEN_PIXEL_BYTES)
            .map(|index| (index % 251) as u8)
            .collect::<Vec<_>>();
        let padding = (0..SCREEN_PADDING_BYTES)
            .map(|index| (255 - index % 251) as u8)
            .collect::<Vec<_>>();
        let frame = ScreenFrame::new(&pixels).unwrap();
        let plan = ScreenTransferPlan::new(&frame, &padding).unwrap();

        let mut reconstructed = Vec::with_capacity(TRANSFER_BUFFER_BYTES);
        for chunk in plan.chunks() {
            assert_eq!(
                usize::from(chunk.offset),
                reconstructed.len(),
                "chunk offset must equal its position in the transfer buffer"
            );
            reconstructed.extend_from_slice(chunk.payload);
        }

        let mut expected = pixels;
        expected.extend_from_slice(&padding);
        assert_eq!(reconstructed, expected);
        assert_eq!(reconstructed, plan.transfer_buffer());
    }

    #[test]
    fn encodes_every_planned_chunk_as_a_valid_screen_data_report() {
        let pixels = (0..SCREEN_PIXEL_BYTES)
            .map(|index| (index.wrapping_mul(31) % 256) as u8)
            .collect::<Vec<_>>();
        let padding = (0..SCREEN_PADDING_BYTES)
            .map(|index| (index.wrapping_mul(17).wrapping_add(3) % 256) as u8)
            .collect::<Vec<_>>();
        let frame = ScreenFrame::new(&pixels).unwrap();
        let plan = ScreenTransferPlan::new(&frame, &padding).unwrap();

        let mut report_count = 0;
        let mut last_report = None;

        for chunk in plan.chunks() {
            let report = crate::screen_protocol::encode_screen_data_chunk(
                usize::from(chunk.offset),
                chunk.payload,
            )
            .unwrap();

            assert_eq!(report[0], 0x04);
            assert_eq!(report[3], 0x21);
            assert_eq!(usize::from(report[4]), chunk.payload.len());
            assert_eq!(u16::from_le_bytes([report[5], report[6]]), chunk.offset);
            assert_eq!(&report[8..8 + chunk.payload.len()], chunk.payload);

            let expected_checksum: u16 = report[3..].iter().map(|&byte| u16::from(byte)).sum();
            assert_eq!(
                u16::from_le_bytes([report[1], report[2]]),
                expected_checksum
            );
            assert!(report[8 + chunk.payload.len()..]
                .iter()
                .all(|&byte| byte == 0));

            report_count += 1;
            last_report = Some(report);
        }

        assert_eq!(report_count, 1_171);
        let last_report = last_report.unwrap();
        assert_eq!(u16::from_le_bytes([last_report[5], last_report[6]]), 0xfff0);
        assert_eq!(last_report[4], 16);
    }
}
