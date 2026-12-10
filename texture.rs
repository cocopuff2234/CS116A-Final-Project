//! Image sampling and object-space spherical texture coordinates.
use std::{
    f32::consts::{PI, TAU},
    path::Path,
};

use glam::{Vec2, Vec3};
use image::{ImageError, RgbImage};

#[derive(Debug)]
pub struct Texture {
    image: RgbImage,
}

impl Texture {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ImageError> {
        Ok(Self::from_image(image::open(path)?.to_rgb8()))
    }

    pub fn from_image(image: RgbImage) -> Self {
        assert!(
            image.width() > 0 && image.height() > 0,
            "Texture must not be empty"
        );
        Self { image }
    }

    /// Bilinear sampling: longitude wraps, latitude clamps at the poles.
    /// v=0 addresses the top row, matching image files (north is up).
    pub fn sample(&self, uv: Vec2) -> Vec3 {
        let width = self.image.width() as i64;
        let height = self.image.height() as i64;
        // Texel centers are (i + .5) / dimension. Wrap the two horizontal
        // neighbors independently so filtering remains continuous at the seam.
        let x = uv.x.rem_euclid(1.0) * width as f32 - 0.5;
        let y = uv.y.clamp(0.0, 1.0) * height as f32 - 0.5;
        let x0 = x.floor() as i64;
        let y0 = y.floor() as i64;
        let pixel = |x: i64, y: i64| {
            let rgb = self
                .image
                .get_pixel(x.rem_euclid(width) as u32, y.clamp(0, height - 1) as u32)
                .0;
            Vec3::new(rgb[0] as f32, rgb[1] as f32, rgb[2] as f32) / 255.0
        };
        let upper = pixel(x0, y0).lerp(pixel(x0 + 1, y0), x - x.floor());
        let lower = pixel(x0, y0 + 1).lerp(pixel(x0 + 1, y0 + 1), x - x.floor());
        upper.lerp(lower, y - y.floor())
    }
}

/// Map a canonical sphere point to longitude u and north-to-south latitude v.
/// The minus sign makes longitude increase screen-right when +Y is up,
/// rather than mirroring the continents. The seam lies on the -X meridian.
pub fn spherical_uv(local_point: Vec3) -> Vec2 {
    let p = local_point.normalize();
    // Longitude is undefined exactly at a pole; use a stable meridian rather
    // than amplifying tiny inverse-transform rounding errors through atan2.
    let u = if p.x * p.x + p.z * p.z < 1e-12 {
        0.5
    } else {
        (0.5 - p.z.atan2(p.x) / TAU).rem_euclid(1.0)
    };
    Vec2::new(u, p.y.clamp(-1.0, 1.0).acos() / PI)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn close(a: Vec3, b: Vec3) {
        assert!((a - b).length() < 1e-5, "{a:?} != {b:?}");
    }

    #[test]
    fn cardinal_directions_and_poles() {
        for (point, expected) in [
            (Vec3::X, Vec2::new(0.5, 0.5)),
            (Vec3::Z, Vec2::new(0.25, 0.5)),
            (-Vec3::Z, Vec2::new(0.75, 0.5)),
            (-Vec3::X, Vec2::new(0.0, 0.5)),
        ] {
            assert!((spherical_uv(point) - expected).length() < 1e-5);
        }
        assert!(spherical_uv(Vec3::Y).y.abs() < 1e-6);
        assert!((spherical_uv(-Vec3::Y).y - 1.0).abs() < 1e-6);
        assert_eq!(spherical_uv(Vec3::X * 3.0), spherical_uv(Vec3::X));
    }

    #[test]
    fn labeled_grid_preserves_rows_columns_and_filters() {
        let image = RgbImage::from_fn(2, 2, |x, y| match (x, y) {
            (0, 0) => Rgb([255, 0, 0]),
            (1, 0) => Rgb([0, 255, 0]),
            (0, 1) => Rgb([0, 0, 255]),
            _ => Rgb([255, 255, 255]),
        });
        let texture = Texture::from_image(image);
        close(texture.sample(Vec2::new(0.25, 0.25)), Vec3::X);
        close(texture.sample(Vec2::new(0.75, 0.25)), Vec3::Y);
        close(texture.sample(Vec2::new(0.25, 0.75)), Vec3::Z);
        close(texture.sample(Vec2::new(0.75, 0.75)), Vec3::ONE);
        close(texture.sample(Vec2::splat(0.5)), Vec3::splat(0.5));
        close(texture.sample(Vec2::new(0.25, 0.0)), Vec3::X);
        close(texture.sample(Vec2::new(0.25, 1.0)), Vec3::Z);
        close(
            texture.sample(Vec2::new(0.0, 0.25)),
            texture.sample(Vec2::new(1.0, 0.25)),
        );
        close(texture.sample(Vec2::new(-0.25, 0.25)), Vec3::Y);
    }

    #[test]
    fn one_pixel_texture_is_constant() {
        let texture = Texture::from_image(RgbImage::from_pixel(1, 1, Rgb([255, 0, 0])));
        for uv in [Vec2::ZERO, Vec2::ONE, Vec2::new(-2.3, 4.0)] {
            close(texture.sample(uv), Vec3::X);
        }
    }

    #[test]
    fn missing_image_reports_error() {
        assert!(Texture::load("assets/not-a-texture.png").is_err());
    }
}
