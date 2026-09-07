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
