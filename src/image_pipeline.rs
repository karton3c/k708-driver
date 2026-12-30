use crate::rgb565::{SCREEN_HEIGHT, SCREEN_WIDTH};
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageFormat, ImageReader, Rgba, RgbaImage};
use std::error::Error;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

#[cfg(test)]
const RGBA_BYTES_PER_PIXEL: usize = 4;
#[cfg(test)]
const SCREEN_RGBA_BYTES: usize = SCREEN_WIDTH * SCREEN_HEIGHT * RGBA_BYTES_PER_PIXEL;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeMode {
    Fit,
    Fill,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedImage {
    rgba: Vec<u8>,
}

impl PreparedImage {
    pub fn rgba8(&self) -> &[u8] {
        &self.rgba
    }

    pub fn into_rgba8(self) -> Vec<u8> {
        self.rgba
    }
}

pub fn load_and_resize(
    path: impl AsRef<Path>,
    mode: ResizeMode,
) -> Result<PreparedImage, ImagePipelineError> {
    let path = path.as_ref();
    let reader = ImageReader::open(path).map_err(|source| ImagePipelineError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let reader = reader
        .with_guessed_format()
        .map_err(|source| ImagePipelineError::Io {
            path: path.to_path_buf(),
            source,
        })?;

    match reader.format() {
        Some(ImageFormat::Png | ImageFormat::Jpeg) => {}
        format => {
            return Err(ImagePipelineError::UnsupportedFormat {
                path: path.to_path_buf(),
                format,
            });
        }
    }

    let decoded = reader
        .decode()
        .map_err(|source| ImagePipelineError::Decode {
            path: path.to_path_buf(),
            source,
        })?
        .into_rgba8();

    if decoded.width() == 0 || decoded.height() == 0 {
        return Err(ImagePipelineError::InvalidDecodedDimensions {
            width: decoded.width(),
            height: decoded.height(),
        });
    }

    let opaque = composite_over_black(decoded);
    let resized = match mode {
        ResizeMode::Fit => resize_fit(&opaque),
        ResizeMode::Fill => resize_fill(opaque),
    };

    Ok(PreparedImage {
        rgba: resized.into_raw(),
    })
}

fn composite_over_black(mut image: RgbaImage) -> RgbaImage {
    for pixel in image.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
        pixel[3] = 255;
    }

    image
}

fn resize_fit(image: &RgbaImage) -> RgbaImage {
    let (width, height) = fit_dimensions(image.width(), image.height());
    let fitted = imageops::resize(image, width, height, FilterType::Lanczos3);
    let mut output = RgbaImage::from_pixel(
        SCREEN_WIDTH as u32,
        SCREEN_HEIGHT as u32,
        Rgba([0, 0, 0, 255]),
    );
    let x = i64::from((SCREEN_WIDTH as u32 - width) / 2);
    let y = i64::from((SCREEN_HEIGHT as u32 - height) / 2);
    imageops::overlay(&mut output, &fitted, x, y);
    output
}

fn resize_fill(image: RgbaImage) -> RgbaImage {
    DynamicImage::ImageRgba8(image)
        .resize_to_fill(
            SCREEN_WIDTH as u32,
            SCREEN_HEIGHT as u32,
            FilterType::Lanczos3,
        )
        .into_rgba8()
}

fn fit_dimensions(source_width: u32, source_height: u32) -> (u32, u32) {
    let target_width = SCREEN_WIDTH as u32;
    let target_height = SCREEN_HEIGHT as u32;
    let source_ratio = u64::from(source_width) * u64::from(target_height);
    let target_ratio = u64::from(source_height) * u64::from(target_width);

    if source_ratio >= target_ratio {
        (
            target_width,
            scaled_dimension(source_height, target_width, source_width).clamp(1, target_height),
        )
    } else {
        (
            scaled_dimension(source_width, target_height, source_height).clamp(1, target_width),
            target_height,
        )
    }
}

fn scaled_dimension(value: u32, scale: u32, divisor: u32) -> u32 {
    let numerator = u64::from(value) * u64::from(scale);
    let rounded = (numerator + u64::from(divisor) / 2) / u64::from(divisor);
    rounded.min(u64::from(u32::MAX)) as u32
}

#[derive(Debug)]
pub enum ImagePipelineError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    UnsupportedFormat {
        path: PathBuf,
        format: Option<ImageFormat>,
    },
    Decode {
        path: PathBuf,
        source: image::ImageError,
    },
    InvalidDecodedDimensions {
        width: u32,
        height: u32,
    },
}

impl fmt::Display for ImagePipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(f, "Could not read image {}: {source}", path.display())
            }
            Self::UnsupportedFormat { path, format } => write!(
                f,
                "Unsupported image format for {}: {format:?}; expected PNG or JPEG",
                path.display()
            ),
            Self::Decode { path, source } => {
                write!(f, "Could not decode image {}: {source}", path.display())
            }
            Self::InvalidDecodedDimensions { width, height } => {
                write!(f, "Decoded image has invalid dimensions: {width}x{height}")
            }
        }
    }
}

impl Error for ImagePipelineError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Decode { source, .. } => Some(source),
            Self::UnsupportedFormat { .. } | Self::InvalidDecodedDimensions { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    struct TempImage(PathBuf);

    impl TempImage {
        fn new(extension: &str) -> Self {
            let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            Self(std::env::temp_dir().join(format!(
                "k708-image-pipeline-{}-{id}.{extension}",
                std::process::id()
            )))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempImage {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn write_png(path: &Path, image: &RgbaImage) {
        image
            .save_with_format(path, ImageFormat::Png)
            .expect("write PNG fixture");
    }

    fn write_jpeg(path: &Path, image: &image::RgbImage) {
        DynamicImage::ImageRgb8(image.clone())
            .save_with_format(path, ImageFormat::Jpeg)
            .expect("write JPEG fixture");
    }

    fn pixel(image: &PreparedImage, x: usize, y: usize) -> [u8; 4] {
        let offset = (y * SCREEN_WIDTH + x) * RGBA_BYTES_PER_PIXEL;
        image.rgba8()[offset..offset + RGBA_BYTES_PER_PIXEL]
            .try_into()
            .unwrap()
    }

    #[test]
    fn decodes_png_to_opaque_rgba() {
        let fixture = TempImage::new("png");
        let source = RgbaImage::from_pixel(4, 4, Rgba([200, 30, 10, 255]));
        write_png(fixture.path(), &source);

        let prepared = load_and_resize(fixture.path(), ResizeMode::Fit).unwrap();

        assert_eq!(prepared.rgba8().len(), SCREEN_RGBA_BYTES);
        assert_eq!(
            pixel(&prepared, SCREEN_WIDTH / 2, SCREEN_HEIGHT / 2),
            [200, 30, 10, 255]
        );
    }

    #[test]
    fn decodes_jpeg() {
        let fixture = TempImage::new("jpg");
        let source = image::RgbImage::from_pixel(8, 8, image::Rgb([180, 40, 20]));
        write_jpeg(fixture.path(), &source);

        let prepared = load_and_resize(fixture.path(), ResizeMode::Fit).unwrap();
        let center = pixel(&prepared, SCREEN_WIDTH / 2, SCREEN_HEIGHT / 2);

        assert_eq!(prepared.rgba8().len(), SCREEN_RGBA_BYTES);
        assert!(center[0].abs_diff(180) < 10);
        assert!(center[1].abs_diff(40) < 10);
        assert!(center[2].abs_diff(20) < 10);
        assert_eq!(center[3], 255);
    }

    #[test]
    fn fit_preserves_aspect_ratio_and_adds_black_letterboxing() {
        let fixture = TempImage::new("png");
        let source = RgbaImage::from_pixel(16, 8, Rgba([30, 80, 140, 255]));
        write_png(fixture.path(), &source);

        let prepared = load_and_resize(fixture.path(), ResizeMode::Fit).unwrap();

        assert_eq!(pixel(&prepared, 0, 0), [0, 0, 0, 255]);
        assert_eq!(pixel(&prepared, 0, 6), [0, 0, 0, 255]);
        assert_eq!(pixel(&prepared, SCREEN_WIDTH / 2, 7), [30, 80, 140, 255]);
        assert_eq!(
            pixel(&prepared, SCREEN_WIDTH / 2, SCREEN_HEIGHT - 1),
            [0, 0, 0, 255]
        );
    }

    #[test]
    fn fill_produces_exact_target_dimensions() {
        let fixture = TempImage::new("png");
        let source = RgbaImage::from_pixel(10, 10, Rgba([10, 20, 30, 255]));
        write_png(fixture.path(), &source);

        let prepared = load_and_resize(fixture.path(), ResizeMode::Fill).unwrap();

        assert_eq!(prepared.rgba8().len(), SCREEN_RGBA_BYTES);
        assert_eq!(
            prepared.rgba8().len(),
            SCREEN_WIDTH * SCREEN_HEIGHT * RGBA_BYTES_PER_PIXEL
        );
    }

    #[test]
    fn fill_crops_the_center_without_distorting_source_aspect_ratio() {
        let fixture = TempImage::new("png");
        let mut source = RgbaImage::new(2, 1);
        source.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        source.put_pixel(1, 0, Rgba([0, 0, 255, 255]));
        write_png(fixture.path(), &source);

        let prepared = load_and_resize(fixture.path(), ResizeMode::Fill).unwrap();

        let left = pixel(&prepared, 40, SCREEN_HEIGHT / 2);
        let right = pixel(&prepared, 200, SCREEN_HEIGHT / 2);
        assert!(left[0] > left[2]);
        assert!(right[2] > right[0]);
    }

    #[test]
    fn composites_transparent_pixels_over_black() {
        let fixture = TempImage::new("png");
        let mut source = RgbaImage::new(2, 1);
        source.put_pixel(0, 0, Rgba([255, 0, 0, 0]));
        source.put_pixel(1, 0, Rgba([0, 255, 0, 128]));
        write_png(fixture.path(), &source);

        let prepared = load_and_resize(fixture.path(), ResizeMode::Fill).unwrap();
        let fully_transparent = pixel(&prepared, 20, SCREEN_HEIGHT / 2);
        let half_transparent = pixel(&prepared, 220, SCREEN_HEIGHT / 2);

        assert!(fully_transparent[0] < 2);
        assert!(fully_transparent[1] < 2);
        assert!(fully_transparent[2] < 2);
        assert_eq!(fully_transparent[3], 255);
        assert!(half_transparent[1] > 100 && half_transparent[1] < 155);
        assert_eq!(half_transparent[3], 255);
    }

    #[test]
    fn rejects_missing_and_invalid_files() {
        let missing = TempImage::new("png");
        assert!(matches!(
            load_and_resize(missing.path(), ResizeMode::Fit),
            Err(ImagePipelineError::Io { .. })
        ));

        let invalid = TempImage::new("png");
        fs::write(invalid.path(), b"not an image").unwrap();
        let error = load_and_resize(invalid.path(), ResizeMode::Fit).unwrap_err();
        assert!(matches!(
            &error,
            ImagePipelineError::UnsupportedFormat { .. } | ImagePipelineError::Decode { .. }
        ));
        assert!(error.to_string().contains(invalid.path().to_str().unwrap()));
    }

    #[test]
    fn output_is_compatible_with_rgb565_converter() {
        let fixture = TempImage::new("png");
        let source = RgbaImage::from_pixel(
            SCREEN_WIDTH as u32,
            SCREEN_HEIGHT as u32,
            Rgba([255, 0, 0, 255]),
        );
        write_png(fixture.path(), &source);

        let prepared = load_and_resize(fixture.path(), ResizeMode::Fit).unwrap();
        let converted =
            crate::rgb565::rgba_to_rgb565_be(prepared.rgba8(), SCREEN_WIDTH, SCREEN_HEIGHT)
                .unwrap();

        assert_eq!(converted.len(), crate::rgb565::SCREEN_PIXEL_BYTES);
        assert_eq!(&converted[..2], &[0xf8, 0x00]);
    }
}
