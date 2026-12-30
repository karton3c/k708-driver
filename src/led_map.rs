use std::error::Error;
use std::fmt;

pub const LED_SLOT_COUNT: usize = 112;
pub const LED_METADATA_LENGTH: usize = 16;
pub const LED_MAP_LENGTH: usize = LED_SLOT_COUNT + LED_METADATA_LENGTH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedMap {
    slot_values: [u8; LED_SLOT_COUNT],
    unknown_metadata: [u8; LED_METADATA_LENGTH],
}

impl LedMap {
    pub fn parse(bytes: &[u8]) -> Result<Self, LedMapError> {
        if bytes.len() != LED_MAP_LENGTH {
            return Err(LedMapError::InvalidLength {
                expected: LED_MAP_LENGTH,
                actual: bytes.len(),
            });
        }

        let mut slot_values = [0; LED_SLOT_COUNT];
        slot_values.copy_from_slice(&bytes[..LED_SLOT_COUNT]);

        let mut unknown_metadata = [0; LED_METADATA_LENGTH];
        unknown_metadata.copy_from_slice(&bytes[LED_SLOT_COUNT..]);

        Ok(Self {
            slot_values,
            unknown_metadata,
        })
    }

    pub fn slot_values(&self) -> &[u8; LED_SLOT_COUNT] {
        &self.slot_values
    }

    pub fn unknown_metadata(&self) -> &[u8; LED_METADATA_LENGTH] {
        &self.unknown_metadata
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedMapError {
    InvalidLength { expected: usize, actual: usize },
}

impl fmt::Display for LedMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { expected, actual } => {
                write!(
                    f,
                    "Invalid LED map length: expected {expected} bytes, got {actual}"
                )
            }
        }
    }
}

impl Error for LedMapError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_slot_values_and_unknown_metadata() {
        let bytes = (0..LED_MAP_LENGTH)
            .map(|index| index as u8)
            .collect::<Vec<_>>();

        let map = LedMap::parse(&bytes).unwrap();

        assert_eq!(map.slot_values().len(), LED_SLOT_COUNT);
        assert_eq!(map.slot_values(), &bytes[..LED_SLOT_COUNT]);
        assert_eq!(
            map.unknown_metadata(),
            &bytes[LED_SLOT_COUNT..LED_MAP_LENGTH]
        );
    }

    #[test]
    fn preserves_ff_slot_values() {
        let mut bytes = vec![0; LED_MAP_LENGTH];
        bytes[95..112].fill(0xff);

        let map = LedMap::parse(&bytes).unwrap();

        assert_eq!(&map.slot_values()[95..112], &[0xff; 17]);
    }

    #[test]
    fn rejects_inputs_with_inexact_lengths() {
        for actual in [LED_MAP_LENGTH - 1, LED_MAP_LENGTH + 1] {
            let bytes = vec![0; actual];

            assert_eq!(
                LedMap::parse(&bytes),
                Err(LedMapError::InvalidLength {
                    expected: LED_MAP_LENGTH,
                    actual,
                })
            );
        }
    }
}
