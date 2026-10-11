//! Perspective camera: converts normalized view-plane coordinates to rays.

use glam::Vec3;

use crate::ray::Ray;

/// A perspective camera that generates rays through a view plane.
pub struct Camera {
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    aspect: f32,
    fov_y_radians: f32,
    half_width: f32,
    half_height: f32,
}

impl Camera {
    /// Creates a camera using the world Y axis as the up direction.
    ///
    /// `fov_y_radians` is the vertical field of view in radians.
    /// Normalized view-plane coordinates use `(0, 0)` for the lower-left
    /// corner and `(1, 1)` for the upper-right corner.
    pub fn new(eye: Vec3, target: Vec3, aspect: f32, fov_y_radians: f32) -> Self {
        Self::new_with_up(eye, target, Vec3::Y, aspect, fov_y_radians)
    }

    /// Creates a camera with an explicitly supplied world-up direction.
    pub fn new_with_up(
        eye: Vec3,
        target: Vec3,
        world_up: Vec3,
        aspect: f32,
        fov_y_radians: f32,
    ) -> Self {
        assert!(aspect > 0.0, "Aspect ratio must be positive");
        assert!(
            fov_y_radians > 0.0 && fov_y_radians < std::f32::consts::PI,
            "Field of view must be between 0 and PI radians"
        );

        let forward_vector = target - eye;
        assert!(
            forward_vector.length_squared() > 0.0,
            "Camera eye and target must be different"
        );

        assert!(
            world_up.length_squared() > 0.0,
            "World-up vector must not be zero"
        );

        let forward = forward_vector.normalize();
        let normalized_world_up = world_up.normalize();

        assert!(
            forward.cross(normalized_world_up).length_squared() > 0.0,
            "World-up vector cannot be parallel to the viewing direction"
        );

        // Camera basis vectors for a right-handed coordinate system.
        let right = forward.cross(normalized_world_up).normalize();
        let up = right.cross(forward).normalize();

        let half_height = (fov_y_radians * 0.5).tan();
        let half_width = aspect * half_height;

        Self {
            eye,
            forward,
            right,
            up,
            aspect,
            fov_y_radians,
            half_width,
            half_height,
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.eye
    }

    pub fn forward(&self) -> Vec3 {
        self.forward
    }

    pub fn right(&self) -> Vec3 {
        self.right
    }

    pub fn up(&self) -> Vec3 {
        self.up
    }

    pub fn aspect(&self) -> f32 {
        self.aspect
    }

    pub fn fov_y_radians(&self) -> f32 {
        self.fov_y_radians
    }

    /// Returns a ray through normalized view-plane coordinates `(s, t)`.
    pub fn ray(&self, s: f32, t: f32) -> Ray {
        assert!((0.0..=1.0).contains(&s), "s must be between 0 and 1");
        assert!((0.0..=1.0).contains(&t), "t must be between 0 and 1");

        let x = (2.0 * s - 1.0) * self.half_width;
        let y = (2.0 * t - 1.0) * self.half_height;

        let direction = (self.forward + self.right * x + self.up * y).normalize();

        Ray::new(self.eye, direction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        let difference = (actual - expected).length();

        assert!(
            difference < 0.000001,
            "Expected {expected}, but got {actual}"
        );
    }

    fn test_camera() -> Camera {
        Camera::new(
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, -1.0),
            1.0,
            std::f32::consts::FRAC_PI_2,
        )
    }

    #[test]
    fn camera_basis_is_correct() {
        let camera = test_camera();

        assert_vec3_approx(camera.forward(), Vec3::new(0.0, 0.0, -1.0));
        assert_vec3_approx(camera.right(), Vec3::X);
        assert_vec3_approx(camera.up(), Vec3::Y);
    }

    #[test]
    fn center_ray_points_forward() {
        let camera = test_camera();
        let ray = camera.ray(0.5, 0.5);

        assert_eq!(ray.origin(), Vec3::ZERO);
        assert_vec3_approx(ray.direction(), Vec3::new(0.0, 0.0, -1.0));
    }

    #[test]
    fn corner_rays_are_correct() {
        let camera = test_camera();

        assert_vec3_approx(
            camera.ray(0.0, 0.0).direction(),
            Vec3::new(-1.0, -1.0, -1.0).normalize(),
        );
        assert_vec3_approx(
            camera.ray(1.0, 0.0).direction(),
            Vec3::new(1.0, -1.0, -1.0).normalize(),
        );
        assert_vec3_approx(
            camera.ray(0.0, 1.0).direction(),
            Vec3::new(-1.0, 1.0, -1.0).normalize(),
        );
        assert_vec3_approx(
            camera.ray(1.0, 1.0).direction(),
            Vec3::new(1.0, 1.0, -1.0).normalize(),
        );
    }

    #[test]
    fn generated_ray_direction_is_normalized() {
        let camera = test_camera();
        let ray = camera.ray(0.25, 0.75);

        assert!((ray.direction().length() - 1.0).abs() < 0.000001);
    }
}
