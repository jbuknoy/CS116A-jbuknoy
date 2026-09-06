use glam::{Mat4, Vec3};
use std::fmt;

struct Ray {
    origin: Vec3,
    direction: Vec3,
}

impl Ray {
    // Creates a new ray from origin and direction
    fn new(origin: Vec3, direction: Vec3) -> Self {
        Self { origin, direction }
    }

    // Returns origin
    fn origin(&self) -> &Vec3 {
        &self.origin
    }

    // Returns direction of ray
    fn direction(&self) -> &Vec3 {
        &self.direction
    }

    fn calc(&self, t: f32) -> &Vec3 {
        self.origin + self.direction * t
    }

    fn transform(&self, matrix: Mat4) -> Self {
        let origin = matrix.transform_point3(self.origin);
        let direction = matrix.transform_vector3(self.direction);

        Self::new(origin, direction);
    }
}

impl fmt::Display for Ray {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Ray {{ origin: {}, direction: {} }}",
            self.origin, self.direction
        )
    }
}

mod ray;

use glam::Vec3;
use ray::Ray;

fn main() {
    let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));

    println!("{}", ray);

    let point = ray.at(2.0);
    println!("Point at t=2: {}", point);
}
