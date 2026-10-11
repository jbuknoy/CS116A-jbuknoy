//! `Transform`: a shape's translation, rotation and scale.
//!
//! Hit testing is done in *object space* (a canonical unit sphere or the
//! plane `y = 0`). The transform maps the world-space ray into object space
//! and maps the results (point, normal) back out.

use glam::{Mat4, Vec3};

use crate::ray::Ray;

/// Stores a shape's translation, rotation, and scale.
///
/// The combined matrix is `T * Rz * Ry * Rx * S`: a shape is first scaled,
/// then rotated, then translated into the world. The matrix, its inverse, and
/// the normal matrix (the inverse transpose) are computed once when the
/// transform is created so that hit testing stays cheap.
///
/// Rotation is stored as Euler angles in radians around the X, Y, and Z axes.
#[derive(Clone, Copy, Debug)]
pub struct Transform {
    translation: Vec3,
    rotation: Vec3,
    scale: Vec3,
    matrix: Mat4,
    inverse: Mat4,
    normal_matrix: Mat4,
}

impl Transform {
    /// Creates a transform from a translation, Euler rotation (radians), and
    /// non-uniform scale.
    pub fn new(translation: Vec3, rotation: Vec3, scale: Vec3) -> Self {
        assert!(
            scale.x != 0.0 && scale.y != 0.0 && scale.z != 0.0,
            "Transform scale components must be non-zero"
        );

        let matrix = Mat4::from_translation(translation)
            * Mat4::from_rotation_z(rotation.z)
            * Mat4::from_rotation_y(rotation.y)
            * Mat4::from_rotation_x(rotation.x)
            * Mat4::from_scale(scale);
        let inverse = matrix.inverse();
        let normal_matrix = inverse.transpose();

        Self {
            translation,
            rotation,
            scale,
            matrix,
            inverse,
            normal_matrix,
        }
    }

    /// A transform that leaves everything unchanged.
    pub fn identity() -> Self {
        Self::new(Vec3::ZERO, Vec3::ZERO, Vec3::ONE)
    }

    /// A transform that only translates.
    pub fn from_translation(translation: Vec3) -> Self {
        Self::new(translation, Vec3::ZERO, Vec3::ONE)
    }

    pub fn translation(&self) -> Vec3 {
        self.translation
    }

    pub fn rotation(&self) -> Vec3 {
        self.rotation
    }

    pub fn scale(&self) -> Vec3 {
        self.scale
    }

    /// Object space -> world space.
    pub fn matrix(&self) -> Mat4 {
        self.matrix
    }

    /// World space -> object space.
    pub fn inverse_matrix(&self) -> Mat4 {
        self.inverse
    }

    pub fn point_to_world(&self, point: Vec3) -> Vec3 {
        self.matrix.transform_point3(point)
    }

    pub fn point_to_object(&self, point: Vec3) -> Vec3 {
        self.inverse.transform_point3(point)
    }

    /// Converts a world-space ray into object space.
    ///
    /// The direction is intentionally *not* re-normalized. That keeps the ray
    /// parameter `t` identical in both spaces, so `t` found against the
    /// untransformed shape can be used directly with the world-space ray.
    pub fn ray_to_object(&self, ray: &Ray) -> Ray {
        ray.transform(self.inverse)
    }

    /// Converts an object-space surface normal into a unit world-space normal.
    ///
    /// Normals transform by the inverse transpose, which keeps them
    /// perpendicular to the surface under non-uniform scale.
    pub fn normal_to_world(&self, normal: Vec3) -> Vec3 {
        self.normal_matrix.transform_vector3(normal).normalize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < 0.00001,
            "Expected {expected}, but got {actual}"
        );
    }

    #[test]
    fn identity_leaves_points_unchanged() {
        let t = Transform::identity();
        let p = Vec3::new(1.0, 2.0, 3.0);

        assert_vec3_approx(t.point_to_world(p), p);
        assert_vec3_approx(t.point_to_object(p), p);
    }

    #[test]
    fn scale_then_translate() {
        let t = Transform::new(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, Vec3::splat(2.0));

        assert_vec3_approx(t.point_to_world(Vec3::X), Vec3::new(12.0, 0.0, 0.0));
        assert_vec3_approx(t.point_to_object(Vec3::new(12.0, 0.0, 0.0)), Vec3::X);
    }

    #[test]
    fn rotation_about_z_turns_x_into_y() {
        let t = Transform::new(
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, std::f32::consts::FRAC_PI_2),
            Vec3::ONE,
        );

        assert_vec3_approx(t.point_to_world(Vec3::X), Vec3::Y);
    }

    #[test]
    fn ray_to_object_preserves_t() {
        let t = Transform::new(Vec3::new(0.0, 0.0, -5.0), Vec3::ZERO, Vec3::splat(2.0));
        let ray = Ray::new(Vec3::ZERO, Vec3::NEG_Z);
        let local = t.ray_to_object(&ray);

        // World point at t = 3 must equal the object point at t = 3 mapped out.
        assert_vec3_approx(t.point_to_world(local.at(3.0)), ray.at(3.0));
    }

    #[test]
    fn normals_stay_perpendicular_under_non_uniform_scale() {
        // Scaling x by 4 flattens a 45-degree surface; its normal must tilt.
        let t = Transform::new(Vec3::ZERO, Vec3::ZERO, Vec3::new(4.0, 1.0, 1.0));
        let n = t.normal_to_world(Vec3::new(1.0, 1.0, 0.0).normalize());
        let tangent = t.matrix.transform_vector3(Vec3::new(1.0, -1.0, 0.0));

        assert!(n.dot(tangent).abs() < 0.00001);
        assert!((n.length() - 1.0).abs() < 0.00001);
    }
}
