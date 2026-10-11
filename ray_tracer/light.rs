//! Point lights.

use glam::Vec3;

/// A point light that shines equally in all directions.
///
/// `intensity` is an RGB color/brightness. There is no distance falloff.
#[derive(Clone, Copy, Debug)]
pub struct PointLight {
    pub position: Vec3,
    pub intensity: Vec3,
}

impl PointLight {
    pub fn new(position: Vec3, intensity: Vec3) -> Self {
        Self {
            position,
            intensity,
        }
    }
}
