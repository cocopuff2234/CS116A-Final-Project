use std::f32::consts::{PI, TAU};
use std::fmt;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use glam::Vec3;
use image::{ImageError, ImageFormat, ImageReader};

#[derive(Debug)]
pub enum EnvMapError {
    Image(ImageError),
    InvalidDimensions { width: u32, height: u32 },
    PixelCountMismatch { expected: usize, actual: usize },
}

impl fmt::Display for EnvMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Image(error) => write!(f, "could not load environment image: {error}"),
            Self::InvalidDimensions { width, height } => {
                write!(f, "invalid environment map dimensions: {width}x{height}")
            }
            Self::PixelCountMismatch { expected, actual } => {
                write!(f, "expected {expected} environment pixels, got {actual}")
            }
        }
    }
}

impl std::error::Error for EnvMapError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Image(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ImageError> for EnvMapError {
    fn from(error: ImageError) -> Self {
        Self::Image(error)
    }
}

pub struct EnvMap {
    width: u32,
    height: u32,
    pixels: Vec<Vec3>,
}

impl EnvMap {
    /// Decode a Radiance HDR panorama into linear RGB without clipping to [0, 1].
    pub fn load(path: impl AsRef<Path>) -> Result<Self, EnvMapError> {
        let reader = BufReader::new(File::open(path).map_err(ImageError::from)?);
        // The Radiance decoder produces RGB32F, so this extracts the float buffer.
        let image = ImageReader::with_format(reader, ImageFormat::Hdr)
            .decode()?
            .into_rgb32f();
        let (width, height) = image.dimensions();
        let pixels = image
            .pixels()
            .map(|pixel| Vec3::from_array(pixel.0))
            .collect();
        Self::new(width, height, pixels)
    }

    /// Load a display-encoded panorama as linear RGB for environment lighting.
    pub fn load_ldr(path: impl AsRef<Path>) -> Result<Self, EnvMapError> {
        let image = image::open(path)?.into_rgb8();
        let (width, height) = image.dimensions();
        let pixels = image
            .pixels()
            .map(|pixel| {
                Vec3::from_array(pixel.0.map(|channel| {
                    let c = f32::from(channel) / 255.0;
                    if c <= 0.04045 {
                        c / 12.92
                    } else {
                        ((c + 0.055) / 1.055).powf(2.4)
                    }
                }))
            })
            .collect();
        Self::new(width, height, pixels)
    }

    /// Construct a map from linear RGB texels in row-major order, top row first.
    pub fn new(width: u32, height: u32, pixels: Vec<Vec3>) -> Result<Self, EnvMapError> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .filter(|&count| count != 0)
            .ok_or(EnvMapError::InvalidDimensions { width, height })?;
        if pixels.len() != expected {
            return Err(EnvMapError::PixelCountMismatch {
                expected,
                actual: pixels.len(),
            });
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Sample a Y-up equirectangular map, centered on -Z. Rotate the direction
    /// before calling to apply yaw. An invalid direction samples black.
    pub fn sample(&self, direction: Vec3) -> Vec3 {
        let Some(d) = direction.try_normalize() else {
            return Vec3::ZERO;
        };
        let u = if d.x == 0.0 && d.z == 0.0 {
            0.5 // Longitude is undefined at the poles; use the center meridian.
        } else {
            d.x.atan2(-d.z) / TAU + 0.5
        };
        let v = d.y.clamp(-1.0, 1.0).acos() / PI;

        // Integer coordinates denote texel centers. At the seam the two taps
        // straddle the last and first columns, while the poles clamp to one row.
        let x = u * self.width as f32 - 0.5;
        let y = v * self.height as f32 - 0.5;
        let x_floor = x.floor();
        let y_floor = y.floor();
        let width = i64::from(self.width);
        let x0 = (x_floor as i64).rem_euclid(width) as usize;
        let x1 = (x0 + 1) % self.width as usize;
        let last_row = i64::from(self.height) - 1;
        let y0 = (y_floor as i64).clamp(0, last_row) as usize;
        let y1 = (y_floor as i64 + 1).clamp(0, last_row) as usize;
        let texel = |x: usize, y: usize| self.pixels[y * self.width as usize + x];
        let top = texel(x0, y0).lerp(texel(x1, y0), x - x_floor);
        let bottom = texel(x0, y1).lerp(texel(x1, y1), x - x_floor);
        top.lerp(bottom, y - y_floor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_dimensions_and_pixel_count() {
        assert!(matches!(
            EnvMap::new(0, 1, vec![]),
            Err(EnvMapError::InvalidDimensions { .. })
        ));
        assert!(matches!(
            EnvMap::new(2, 1, vec![Vec3::ONE]),
            Err(EnvMapError::PixelCountMismatch { .. })
        ));
        let map = EnvMap::new(1, 1, vec![Vec3::splat(8.0)]).unwrap();
        assert_eq!(map.sample(Vec3::Z), Vec3::splat(8.0));
        assert_eq!(map.sample(Vec3::ZERO), Vec3::ZERO);
    }

    #[test]
    fn samples_y_up_panorama_and_bilinearly_filters() {
        let pixels = (0..15).map(|i| Vec3::splat(i as f32)).collect();
        let map = EnvMap::new(5, 3, pixels).unwrap();
        assert_eq!(map.sample(-2.0 * Vec3::Z), Vec3::splat(7.0));
        assert_eq!(map.sample(Vec3::Y), Vec3::splat(2.0));
        assert_eq!(map.sample(-Vec3::Y), Vec3::splat(12.0));
        assert_eq!(map.sample(Vec3::X), Vec3::splat(8.25));
        assert_eq!(map.sample(-Vec3::X), Vec3::splat(5.75));
        let longitude = TAU * 0.1;
        let colatitude = PI / 3.0;
        let direction = Vec3::new(
            colatitude.sin() * longitude.sin(),
            colatitude.cos(),
            -colatitude.sin() * longitude.cos(),
        );
        assert!(map.sample(direction).abs_diff_eq(Vec3::splat(5.0), 1e-5));
    }

    #[test]
    fn filters_across_the_longitude_seam() {
        let map = EnvMap::new(3, 1, vec![Vec3::ZERO, Vec3::splat(20.0), Vec3::splat(8.0)]).unwrap();
        let midpoint = Vec3::splat(4.0);
        assert_eq!(map.sample(Vec3::Z), midpoint);
        for x in [-1e-5, 1e-5] {
            assert!(map
                .sample(Vec3::new(x, 0.0, 1.0))
                .abs_diff_eq(midpoint, 1e-4));
        }
    }

    #[test]
    fn loads_png_panorama_in_linear_rgb() {
        let path = std::env::temp_dir().join(format!("ray_tracer_env_{}.png", std::process::id()));
        image::RgbImage::from_pixel(2, 1, image::Rgb([128, 0, 255]))
            .save(&path)
            .unwrap();
        let map = EnvMap::load_ldr(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        let pixel = map.sample(-Vec3::Z);
        assert!((pixel - Vec3::new(0.21586, 0.0, 1.0)).length() < 1e-5);
    }

    #[test]
    fn loads_radiance_rgb_above_one() {
        let path = std::env::temp_dir().join(format!("ray_tracer_env_{}.hdr", std::process::id()));
        // One RGBE pixel: [128, 64, 32] scaled by 2^(132 - 128 - 8).
        std::fs::write(
            &path,
            b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 1\n\x80\x40\x20\x84",
        )
        .unwrap();
        let map = EnvMap::load(&path);
        std::fs::remove_file(path).unwrap();
        assert_eq!(map.unwrap().sample(-Vec3::Z), Vec3::new(8.0, 4.0, 2.0));
    }
}
