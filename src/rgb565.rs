use std::error::Error;
use std::fmt;

pub const SCREEN_WIDTH: usize = 240;
pub const SCREEN_HEIGHT: usize = 135;
pub const SCREEN_PIXEL_BYTES: usize = SCREEN_WIDTH * SCREEN_HEIGHT * 2;

const RGBA_CHANNELS_PER_PIXEL: usize = 4;
const RGB565_BYTES_PER_PIXEL: usize = 2;

pub fn rgba_to_rgb565_be(rgba: &[u8], width: usize, height: usize) -> Result<Vec<u8>, Rgb565Error> {
    if width == 0 || height == 0 {
        return Err(Rgb565Error::InvalidDimensions { width, height });
    }

    let pixel_count = width.checked_mul(height).ok_or(Rgb565Error::SizeOverflow)?;
    let expected_input_length = pixel_count
        .checked_mul(RGBA_CHANNELS_PER_PIXEL)
        .ok_or(Rgb565Error::SizeOverflow)?;
    let output_length = pixel_count
        .checked_mul(RGB565_BYTES_PER_PIXEL)
        .ok_or(Rgb565Error::SizeOverflow)?;

    if rgba.len() != expected_input_length {
        return Err(Rgb565Error::InvalidInputLength {
            expected: expected_input_length,
            actual: rgba.len(),
        });
    }

    let mut output = Vec::with_capacity(output_length);

    let (pixels, _) = rgba.as_chunks::<RGBA_CHANNELS_PER_PIXEL>();

    for pixel in pixels {
        let red = pixel[0];
        let green = pixel[1];
        let blue = pixel[2];

        let value =
            ((u16::from(red) >> 3) << 11) | ((u16::from(green) >> 2) << 5) | (u16::from(blue) >> 3);

        output.push((value >> 8) as u8);
        output.push(value as u8);
    }

    Ok(output)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rgb565Error {
    InvalidDimensions { width: usize, height: usize },
    SizeOverflow,
    InvalidInputLength { expected: usize, actual: usize },
}

impl fmt::Display for Rgb565Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDimensions { width, height } => {
                write!(f, "Image dimensions must be nonzero, got {width}x{height}")
            }
            Self::SizeOverflow => write!(f, "Image dimensions overflow buffer size calculation"),
            Self::InvalidInputLength { expected, actual } => write!(
                f,
                "Invalid RGBA input length: expected {expected} bytes, got {actual}"
            ),
        }
    }
}

impl Error for Rgb565Error {}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert_pixel(red: u8, green: u8, blue: u8) -> Vec<u8> {
        rgba_to_rgb565_be(&[red, green, blue, 0xff], 1, 1).unwrap()
    }

    #[test]
    fn converts_primary_colors_and_black_and_white() {
        assert_eq!(convert_pixel(0xff, 0x00, 0x00), [0xf8, 0x00]);
        assert_eq!(convert_pixel(0x00, 0xff, 0x00), [0x07, 0xe0]);
        assert_eq!(convert_pixel(0x00, 0x00, 0xff), [0x00, 0x1f]);
        assert_eq!(convert_pixel(0xff, 0xff, 0xff), [0xff, 0xff]);
        assert_eq!(convert_pixel(0x00, 0x00, 0x00), [0x00, 0x00]);
    }

    #[test]
    fn ignores_alpha() {
        let opaque = rgba_to_rgb565_be(&[0x72, 0xa5, 0x3c, 0xff], 1, 1).unwrap();
        let transparent = rgba_to_rgb565_be(&[0x72, 0xa5, 0x3c, 0x00], 1, 1).unwrap();

        assert_eq!(opaque, transparent);
    }

    #[test]
    fn rejects_incorrect_and_empty_input_lengths() {
        assert_eq!(
            rgba_to_rgb565_be(&[0; 3], 1, 1),
            Err(Rgb565Error::InvalidInputLength {
                expected: 4,
                actual: 3,
            })
        );
        assert_eq!(
            rgba_to_rgb565_be(&[], 1, 1),
            Err(Rgb565Error::InvalidInputLength {
                expected: 4,
                actual: 0,
            })
        );
    }

    #[test]
    fn rejects_zero_dimensions_and_overflow() {
        assert_eq!(
            rgba_to_rgb565_be(&[], 0, 1),
            Err(Rgb565Error::InvalidDimensions {
                width: 0,
                height: 1,
            })
        );
        assert_eq!(
            rgba_to_rgb565_be(&[], usize::MAX, 2),
            Err(Rgb565Error::SizeOverflow)
        );
        assert_eq!(
            rgba_to_rgb565_be(&[], usize::MAX / 4 + 1, 1),
            Err(Rgb565Error::SizeOverflow)
        );
    }

    #[test]
    fn converts_multiple_pixels_in_input_order() {
        let rgba = [
            0xff, 0x00, 0x00, 0xff, 0x00, 0xff, 0x00, 0x80, 0x00, 0x00, 0xff, 0x00,
        ];

        assert_eq!(
            rgba_to_rgb565_be(&rgba, 3, 1).unwrap(),
            [0xf8, 0x00, 0x07, 0xe0, 0x00, 0x1f]
        );
    }

    #[test]
    fn produces_exact_screen_pixel_buffer_length() {
        let rgba = vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * RGBA_CHANNELS_PER_PIXEL];
        let converted = rgba_to_rgb565_be(&rgba, SCREEN_WIDTH, SCREEN_HEIGHT).unwrap();

        assert_eq!(converted.len(), SCREEN_PIXEL_BYTES);
        assert_eq!(converted.len(), 64_800);
    }
}
