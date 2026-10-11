//! `Film`: the pixel buffer (lower-left origin) and PNG output.

use std::path::Path;

use glam::Vec3;
use image::{Rgb, RgbImage};

/// Stores the color of every pixel in a rendered image.
///
/// Pixel colors are represented by `glam::Vec3` values. The three components
/// represent red, green, and blue and should normally be in the range
/// `0.0..=1.0`.
pub struct Film {
    width: u32,
    height: u32,
    pixels: Vec<Vec3>,
}

impl Film {
    /// Creates a film with the specified dimensions.
    ///
    /// Every pixel is initially set to black.
    pub fn new(width: u32, height: u32) -> Self {
        let pixel_count = (width as usize)
            .checked_mul(height as usize)
            .expect("Film dimensions are too large");

        Self {
            width,
            height,
            pixels: vec![Vec3::ZERO; pixel_count],
        }
    }
    /// Returns the width of the film in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the height of the film in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Sets a pixel's color.
    ///
    /// The origin `(0, 0)` is the lower-left corner of the film. This matches
    /// the camera's normalized-coordinate convention. PNG rows are flipped
    /// when the image is saved because image files normally begin at the
    /// upper-left corner.
    pub fn set_pixel(&mut self, x: u32, y: u32, color: Vec3) {
        let index = self.pixel_index(x, y);
        self.pixels[index] = color;
    }

    /// Returns a pixel's color.
    ///
    /// The origin `(0, 0)` is the lower-left corner of the film.
    pub fn get_pixel(&self, x: u32, y: u32) -> Vec3 {
        let index = self.pixel_index(x, y);
        self.pixels[index]
    }

    /// Saves the film as a PNG image.
    ///
    /// Floating-point color values are clamped to `0.0..=1.0` and converted
    /// to 8-bit color channels before being written to the file.
    pub fn save_png<P: AsRef<Path>>(&self, path: P) -> image::ImageResult<()> {
        let mut image = RgbImage::new(self.width, self.height);

        for y in 0..self.height {
            for x in 0..self.width {
                // Flip the y-coordinate because Film uses a lower-left
                // origin while image buffers use a top-left origin.
                let image_y = self.height - 1 - y;
                let color = self.get_pixel(x, y);

                image.put_pixel(x, image_y, Rgb(Self::to_rgb8(color)));
            }
        }

        image.save(path)
    }

    /// Converts a normalized RGB color into 8-bit RGB channels.
    fn to_rgb8(color: Vec3) -> [u8; 3] {
        [
            Self::to_byte(color.x),
            Self::to_byte(color.y),
            Self::to_byte(color.z),
        ]
    }

    /// Converts one normalized color channel into an 8-bit channel.
    fn to_byte(channel: f32) -> u8 {
        (channel.clamp(0.0, 1.0) * 255.0).round() as u8
    }

    /// Converts a two-dimensional pixel coordinate into the one-dimensional
    /// vector index used internally.
    fn pixel_index(&self, x: u32, y: u32) -> usize {
        assert!(x < self.width, "Pixel x-coordinate is out of bounds");
        assert!(y < self.height, "Pixel y-coordinate is out of bounds");

        (y * self.width + x) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        let difference = (actual - expected).length();

        assert!(
            difference < 0.000001,
            "Expected {expected}, but got {actual}"
        );
    }

    #[test]
    fn new_film_starts_with_black_pixels() {
        let film = Film::new(3, 2);

        assert_eq!(film.width(), 3);
        assert_eq!(film.height(), 2);
        assert_eq!(film.get_pixel(0, 0), Vec3::ZERO);
        assert_eq!(film.get_pixel(2, 1), Vec3::ZERO);
    }

    #[test]
    fn pixels_can_be_set_and_retrieved() {
        let mut film = Film::new(2, 2);
        let color = Vec3::new(0.25, 0.5, 1.0);

        film.set_pixel(1, 0, color);

        assert_vec3_approx(film.get_pixel(1, 0), color);
    }

    #[test]
    fn film_can_be_saved_and_read_as_png() {
        let path =
            std::env::temp_dir().join(format!("ray_tracer_film_test_{}.png", std::process::id()));

        let mut film = Film::new(2, 2);
        film.set_pixel(0, 0, Vec3::new(1.0, 0.0, 0.0));
        film.set_pixel(1, 0, Vec3::new(0.0, 1.0, 0.0));
        film.set_pixel(0, 1, Vec3::new(0.0, 0.0, 1.0));
        film.set_pixel(1, 1, Vec3::ONE);

        film.save_png(&path).expect("Film should save successfully");

        let saved_image = image::open(&path)
            .expect("Saved PNG should be readable")
            .to_rgb8();

        // Film coordinates use a lower-left origin, so the saved image's
        // upper-left pixel corresponds to film pixel (0, 1).
        assert_eq!(saved_image.get_pixel(0, 0), &Rgb([0, 0, 255]));
        assert_eq!(saved_image.get_pixel(1, 0), &Rgb([255, 255, 255]));
        assert_eq!(saved_image.get_pixel(0, 1), &Rgb([255, 0, 0]));
        assert_eq!(saved_image.get_pixel(1, 1), &Rgb([0, 255, 0]));

        fs::remove_file(path).expect("Temporary PNG should be removable");
    }
}
