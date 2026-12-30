use std::error::Error;
use std::fmt;

pub const KEYMAP_ENTRY_COUNT: usize = 128;
pub const KEYMAP_ENTRY_LENGTH: usize = 3;
pub const KEYMAP_LENGTH: usize = KEYMAP_ENTRY_COUNT * KEYMAP_ENTRY_LENGTH;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeymapEntry {
    index: usize,
    raw: [u8; KEYMAP_ENTRY_LENGTH],
}

impl KeymapEntry {
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn raw(&self) -> &[u8; KEYMAP_ENTRY_LENGTH] {
        &self.raw
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    entries: [KeymapEntry; KEYMAP_ENTRY_COUNT],
}

impl Keymap {
    pub fn parse(bytes: &[u8]) -> Result<Self, KeymapError> {
        if bytes.len() != KEYMAP_LENGTH {
            return Err(KeymapError::InvalidLength {
                expected: KEYMAP_LENGTH,
                actual: bytes.len(),
            });
        }

        let (records, remainder) = bytes.as_chunks::<KEYMAP_ENTRY_LENGTH>();
        if !remainder.is_empty() {
            return Err(KeymapError::InvalidLength {
                expected: KEYMAP_LENGTH,
                actual: bytes.len(),
            });
        }

        let entries = std::array::from_fn(|index| KeymapEntry {
            index,
            raw: records[index],
        });

        Ok(Self { entries })
    }

    pub fn entries(&self) -> &[KeymapEntry; KEYMAP_ENTRY_COUNT] {
        &self.entries
    }

    pub fn entry(&self, index: usize) -> Option<&KeymapEntry> {
        self.entries.get(index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapError {
    InvalidLength { expected: usize, actual: usize },
}

impl fmt::Display for KeymapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { expected, actual } => {
                write!(
                    f,
                    "Invalid keymap length: expected {expected} bytes, got {actual}"
                )
            }
        }
    }
}

impl Error for KeymapError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_preserves_all_entries_in_order() {
        let bytes = (0..KEYMAP_LENGTH)
            .map(|index| index as u8)
            .collect::<Vec<_>>();

        let keymap = Keymap::parse(&bytes).unwrap();

        assert_eq!(keymap.entries().len(), KEYMAP_ENTRY_COUNT);
        for (index, entry) in keymap.entries().iter().enumerate() {
            assert_eq!(entry.index(), index);
            assert_eq!(
                entry.raw(),
                &[
                    bytes[index * KEYMAP_ENTRY_LENGTH],
                    bytes[index * KEYMAP_ENTRY_LENGTH + 1],
                    bytes[index * KEYMAP_ENTRY_LENGTH + 2]
                ]
            );
        }
        assert_eq!(keymap.entry(KEYMAP_ENTRY_COUNT), None);
    }

    #[test]
    fn preserves_the_observed_first_entry_without_decoding_it() {
        let mut bytes = vec![0; KEYMAP_LENGTH];
        bytes[..KEYMAP_ENTRY_LENGTH].copy_from_slice(&[0x20, 0x00, 0x29]);

        let keymap = Keymap::parse(&bytes).unwrap();

        assert_eq!(keymap.entry(0).unwrap().raw(), &[0x20, 0x00, 0x29]);
    }

    #[test]
    fn rejects_inputs_with_inexact_lengths() {
        for actual in [KEYMAP_LENGTH - 1, KEYMAP_LENGTH + 1] {
            let bytes = vec![0; actual];

            assert_eq!(
                Keymap::parse(&bytes),
                Err(KeymapError::InvalidLength {
                    expected: KEYMAP_LENGTH,
                    actual,
                })
            );
        }
    }
}
