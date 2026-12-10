// Erik Thompson, CS116A, Professor Smith
// Assignment 1 - Ray Tracer
// The code below shows my implementation of the Film struct,
// including a constructor and accessor methods.
// -------------------------------------------------------------
// first, import necessary libraries

use glam::Vec3;
use image::{ImageBuffer, ImageError, Rgb};

#[derive(Debug)]
pub enum FilmError {
    Image(ImageError),
}

impl From<ImageError> for FilmError {
    fn from(error: ImageError) -> Self {
        FilmError::Image(error)
    }
}

pub struct Film {
    width: u32,
    height: u32,
    pixels: Vec<Vec3>,
}

impl Film {
    // Create a black film.
    pub fn new(width: u32, height: u32) -> Self {
        Self::with_background(width, height, Vec3::ZERO)
    }

    // Create a film filled with one color.
    pub fn with_background(width: u32, height: u32, background: Vec3) -> Self {
        Self {
            width,
            height,
            pixels: vec![background; (width * height) as usize],
        }
    }

    // Return the film width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    // Return the film height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn aspect(&self) -> f32 {
        self.width as f32 / self.height as f32
    }

    fn index(&self, x: u32, y: u32) -> usize {
        assert!(x < self.width && y < self.height);
        (y * self.width + x) as usize
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, color: Vec3) {
        let index = self.index(x, y);
        self.pixels[index] = color;
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> Vec3 {
        self.pixels[self.index(x, y)]
    }

    // Save the film as an 8-bit RGB PNG.
    pub fn save_png<P: AsRef<std::path::Path>>(&self, path: P) -> Result<(), FilmError> {
        let mut image = ImageBuffer::new(self.width, self.height);

        for y in 0..self.height {
            for x in 0..self.width {
                let color = self.get_pixel(x, y).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
                image.put_pixel(
                    x,
                    y,
                    Rgb([
                        color.x.round() as u8,
                        color.y.round() as u8,
                        color.z.round() as u8,
                    ]),
                );
            }
        }

        image.save(path).map_err(FilmError::from)
    }

    pub fn save<P: AsRef<std::path::Path>>(&self, path: P) -> Result<(), FilmError> {
        self.save_png(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_and_archive_pixel() {
        let mut f = Film::new(2, 2);
        f.set_pixel(1, 0, Vec3::new(1.0, 0.5, 0.0));
        assert_eq!(f.get_pixel(1, 0), Vec3::new(1.0, 0.5, 0.0));
        let path = std::env::temp_dir().join("ray_tracer_film_test.png");
        f.save_png(&path).unwrap();
        let saved = image::open(&path).unwrap().to_rgb8();
        assert_eq!(saved.get_pixel(1, 0).0, [255, 128, 0]);
        let _ = std::fs::remove_file(path);
    }
}
