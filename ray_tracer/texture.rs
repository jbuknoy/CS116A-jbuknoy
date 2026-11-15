//! `Texture`: an image that can be looked up with `(u, v)` coordinates.
//!
//! # Conventions
//!
//! * `u` runs left to right across the image, `v` runs bottom to top, both
//!   from 0 to 1. So `(0, 0)` is the image's *lower-left* corner and `(1, 1)`
//!   the upper-right. This matches the `Film`, which also has a lower-left
//!   origin.
//! * Image files store their top row first, so `sample` flips `v` when it
//!   converts to a row number. That is the "flip v" step from the assignment,
//!   done once here so no other code has to think about it.
//! * `u` wraps around (the left and right edges of an Earth map are the same
//!   meridian), while `v` is clamped (the poles do not wrap).
//! * Pixels are converted from sRGB to *linear* light when the image is
//!   loaded, because the shader works in linear light and `render.rs`
//!   gamma-encodes the final result. Without this the picture would come out
//!   washed out and too bright.
//!
//! Lookups are bilinear: the four pixels around the sample point are blended,
//! which avoids blocky pixels when the texture is magnified on screen.

use std::fmt;
use std::path::Path;

use glam::Vec3;

/// Display gamma used to convert 8-bit image colors to linear light. This is
/// the same value `render.rs` uses to encode the finished image.
const GAMMA: f32 = 2.2;

/// An RGB image stored as linear-light colors, with `(u, v)` lookup.
pub struct Texture {
    width: u32,
    height: u32,
    /// Row-major, top row first (the same order as an image file).
    pixels: Vec<Vec3>,
}

impl fmt::Debug for Texture {
    // The pixel array is huge, so only print the size.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Texture {{ {}x{} }}", self.width, self.height)
    }
}

impl Texture {
    /// Reads an image file (JPEG or PNG) into a texture.
    ///
    /// The `image` crate needs its `jpeg` feature enabled in `Cargo.toml` to
    /// read `.jpg` files.
    pub fn load(path: impl AsRef<Path>) -> image::ImageResult<Self> {
        let image = image::open(path)?.to_rgb8();
        let (width, height) = (image.width(), image.height());

        let mut pixels = Vec::with_capacity((width * height) as usize);

        for y in 0..height {
            for x in 0..width {
                let [r, g, b] = image.get_pixel(x, y).0;

                pixels.push(srgb_to_linear(Vec3::new(
                    r as f32 / 255.0,
                    g as f32 / 255.0,
                    b as f32 / 255.0,
                )));
            }
        }

        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Builds a texture from linear-light colors, top row first.
    ///
    /// Panics if `pixels.len() != width * height` or either size is zero.
    pub fn from_pixels(width: u32, height: u32, pixels: Vec<Vec3>) -> Self {
        assert!(width > 0 && height > 0, "Texture must not be empty");
        assert_eq!(
            pixels.len(),
            (width * height) as usize,
            "Pixel count must equal width * height"
        );

        Self {
            width,
            height,
            pixels,
        }
    }

    /// A test pattern for checking orientation: red grows with `u`, green
    /// grows with `v`, and white grid lines mark every 1/12 in `u` and 1/6
    /// in `v`. A thick black bar along the top edge marks the north side, so
    /// a picture that is upside down or mirrored is obvious at a glance.
    pub fn test_grid(width: u32, height: u32) -> Self {
        let mut pixels = Vec::with_capacity((width * height) as usize);

        for row in 0..height {
            for column in 0..width {
                let u = (column as f32 + 0.5) / width as f32;
                // Row 0 is the top of the image, i.e. v close to 1.
                let v = 1.0 - (row as f32 + 0.5) / height as f32;

                let on_line = |value: f32, divisions: f32, width: f32| {
                    let cell = value * divisions;
                    (cell - cell.round()).abs() < width
                };

                let color = if v > 0.94 {
                    Vec3::ZERO
                } else if on_line(u, 12.0, 0.04) || on_line(v, 6.0, 0.06) {
                    Vec3::ONE
                } else {
                    Vec3::new(u, v, 0.25)
                };

                pixels.push(color);
            }
        }

        Self::from_pixels(width, height, pixels)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The stored color of pixel `(x, y)`, where `y = 0` is the *top* row.
    pub fn pixel(&self, x: u32, y: u32) -> Vec3 {
        self.pixels[(y * self.width + x) as usize]
    }

    /// Looks up the color at `(u, v)` with bilinear filtering.
    ///
    /// `u` wraps around, so any value is accepted (`1.25` is the same as
    /// `0.25`). `v` is clamped to `0..=1`.
    pub fn sample(&self, u: f32, v: f32) -> Vec3 {
        // Wrap u into 0..1 and clamp v.
        let u = u - u.floor();
        let v = v.clamp(0.0, 1.0);

        // Pixel (x, y) has its center at (x + 0.5, y + 0.5) in image space,
        // so shift by half a pixel to find the surrounding pixel centers.
        // Flipping v turns "bottom to top" into the file's "top to bottom".
        let x = u * self.width as f32 - 0.5;
        let y = (1.0 - v) * self.height as f32 - 0.5;

        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;

        let column = |i: f32| i.rem_euclid(self.width as f32) as u32; // wraps
        let row = |j: f32| j.clamp(0.0, self.height as f32 - 1.0) as u32; // clamps

        let (xa, xb) = (column(x0), column(x0 + 1.0));
        let (ya, yb) = (row(y0), row(y0 + 1.0));

        let top = self.pixel(xa, ya) * (1.0 - fx) + self.pixel(xb, ya) * fx;
        let bottom = self.pixel(xa, yb) * (1.0 - fx) + self.pixel(xb, yb) * fx;

        top * (1.0 - fy) + bottom * fy
    }
}

/// Converts display (sRGB-like) colors to linear light.
fn srgb_to_linear(color: Vec3) -> Vec3 {
    color.powf(GAMMA)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < 0.0001,
            "Expected {expected}, but got {actual}"
        );
    }

    /// 2x2 texture: top row red, green; bottom row blue, white.
    fn quad() -> Texture {
        Texture::from_pixels(
            2,
            2,
            vec![
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(0.0, 0.0, 1.0),
                Vec3::ONE,
            ],
        )
    }

    #[test]
    fn pixel_centers_map_to_the_right_pixels() {
        let texture = quad();

        // Pixel centers are at u = 0.25 / 0.75. v = 1 is the TOP of the
        // picture (the file's first row), v = 0 the bottom.
        assert_vec3_approx(texture.sample(0.25, 1.0), Vec3::new(1.0, 0.0, 0.0));
        assert_vec3_approx(texture.sample(0.75, 1.0), Vec3::new(0.0, 1.0, 0.0));
        assert_vec3_approx(texture.sample(0.25, 0.0), Vec3::new(0.0, 0.0, 1.0));
        assert_vec3_approx(texture.sample(0.75, 0.0), Vec3::ONE);
    }

    #[test]
    fn samples_between_pixels_are_blended() {
        let texture = quad();

        // The exact middle is the average of all four pixels.
        assert_vec3_approx(texture.sample(0.5, 0.5), Vec3::splat(0.5));
        // Halfway between the two top pixels: red and green mix.
        assert_vec3_approx(texture.sample(0.5, 1.0), Vec3::new(0.5, 0.5, 0.0));
    }

    #[test]
    fn u_wraps_and_v_clamps() {
        let texture = quad();

        assert_vec3_approx(texture.sample(1.25, 0.75), texture.sample(0.25, 0.75));
        assert_vec3_approx(texture.sample(-0.75, 0.75), texture.sample(0.25, 0.75));
        assert_vec3_approx(texture.sample(0.3, 2.0), texture.sample(0.3, 1.0));
        assert_vec3_approx(texture.sample(0.3, -1.0), texture.sample(0.3, 0.0));
    }

    #[test]
    fn the_left_right_seam_blends_the_last_and_first_columns() {
        let texture = quad();
        let seam = Vec3::new(0.5, 0.5, 0.0); // green (right) mixed with red (left)

        assert_vec3_approx(texture.sample(0.0, 1.0), seam);
        assert_vec3_approx(texture.sample(1.0, 1.0), seam);
    }

    #[test]
    fn test_grid_has_black_bar_on_top_and_known_gradient() {
        let grid = Texture::test_grid(240, 120);

        // Top row is the north bar.
        assert_vec3_approx(grid.pixel(100, 0), Vec3::ZERO);
        // Away from the lines, red follows u and green follows v.
        let color = grid.sample(0.30, 0.45);
        assert!((color - Vec3::new(0.30, 0.45, 0.25)).length() < 0.03, "{color}");
        assert_eq!((grid.width(), grid.height()), (240, 120));
    }

    #[test]
    fn srgb_values_become_linear_on_load_conversion() {
        // Mid-grey 0.5 in an image is about 0.218 in linear light.
        assert_vec3_approx(
            srgb_to_linear(Vec3::splat(0.5)),
            Vec3::splat(0.5_f32.powf(2.2)),
        );
        assert_vec3_approx(srgb_to_linear(Vec3::ONE), Vec3::ONE);
    }

    #[test]
    #[should_panic(expected = "Pixel count")]
    fn wrong_pixel_count_is_rejected() {
        Texture::from_pixels(2, 2, vec![Vec3::ZERO; 3]);
    }

    #[test]
    fn the_earth_map_loads_if_present() {
        // Skipped quietly when run from another folder.
        let Ok(texture) = Texture::load("assets/earth-map.jpg") else {
            return;
        };

        assert_eq!((texture.width(), texture.height()), (1024, 512));
        // The bottom row is Antarctica: bright white ice.
        assert!(texture.sample(0.5, 0.0).x > 0.5, "Antarctica should be white");
    }
}
