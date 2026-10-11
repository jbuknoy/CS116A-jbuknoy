//! `Ray`: an origin and direction, with `at(t)` and matrix transforms.

use glam::{Mat4, Vec3};
use std::fmt;

// Represents a ray in 3D space.
//
// Ray has an origin (point) and a direction (vector).
pub struct Ray {
    origin: Vec3,
    direction: Vec3,
}

impl Ray {
    // Creates a new ray with the given origin and direction.
    pub fn new(origin: Vec3, direction: Vec3) -> Self {
        Self { origin, direction }
    }

    // Returns the origin of the ray.
    pub fn origin(&self) -> Vec3 {
        self.origin
    }

    // Returns the direction of the ray.
    pub fn direction(&self) -> Vec3 {
        self.direction
    }

    // Returns the point at the given distance along the ray.
    //
    // Point is calculated as `origin + direction * t`.
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.direction * t
    }

    // Transforms the ray by the given matrix.
    //
    // Origin and direction are transformed separately.
    pub fn transform(&self, matrix: Mat4) -> Self {
        let origin = matrix.transform_point3(self.origin);
        let direction = matrix.transform_vector3(self.direction);

        Self::new(origin, direction)
    }
}

// Formats the ray as a string using println!("{}", ray).
impl fmt::Display for Ray {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Ray {{ origin: {}, direction: {} }}",
            self.origin, self.direction
        )
    }
}

#[cfg(test)]
mod tests {
    // Imports Ray, Vec3, and Mat4 from the outer module.
    use super::*;

    #[test]
    fn ray_can_be_created() {
        // Create a ray with a given starting point and direction.
        let ray = Ray::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 5.0, 6.0));

        // Check that the origin and direction are set correctly.
        assert_eq!(ray.origin(), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(ray.direction(), Vec3::new(4.0, 5.0, 6.0));
    }

    #[test]
    fn ray_accessors_return_correct_values() {
        // Create a ray with predefined
        let ray = Ray::new(Vec3::ZERO, Vec3::X);

        // Verify that the accessor methods return the correct values.
        assert_eq!(ray.origin(), Vec3::ZERO);
        assert_eq!(ray.direction(), Vec3::X);
    }

    #[test]
    fn ray_at_zero_returns_origin() {
        // Create a ray starting at (1.0, 2.0, 3.0) with X direction.
        let ray = Ray::new(Vec3::new(1.0, 2.0, 3.0), Vec3::X);

        // At t = 0, the point should be the ray's origin.
        assert_eq!(ray.at(0.0), Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn ray_at_two_returns_correct_point() {
        // Create a ray with a starting point and direction
        let ray = Ray::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(2.0, 0.0, 1.0));

        // At t = 2, the point should be transformed correctly.
        //
        // (1, 2, 3) + 2 * (2, 0, 1) = (5, 2, 5)
        assert_eq!(ray.at(2.0), Vec3::new(5.0, 2.0, 5.0));
    }

    #[test]
    fn ray_can_be_transformed_and_displayed() {
        // Create a ray at (1, 2, 3) pointing in the X direction.
        let ray = Ray::new(Vec3::new(1.0, 2.0, 3.0), Vec3::X);

        // Create a matrix that moves points by (10, 20, 30).
        let translation = Mat4::from_translation(Vec3::new(10.0, 20.0, 30.0));

        // Apply the transformation matrix to the ray.
        let transformed_ray = ray.transform(translation);

        // The origin should be translated by (10, 20, 30).
        assert_eq!(transformed_ray.origin(), Vec3::new(11.0, 22.0, 33.0));

        // Translation should not change the direction vector.
        assert_eq!(transformed_ray.direction(), Vec3::X);

        // Conver the ray to text using its Display implementation.
        let output = format!("{}", ray);

        // Verify that the output contains the origin and direction.
        assert!(output.contains("origin"));
        assert!(output.contains("direction"));
    }
}
