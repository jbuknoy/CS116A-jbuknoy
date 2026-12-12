//! Surface of revolution: spin a 2D profile curve around the Y axis to make
//! a triangle mesh (helmet, shield, pommel, grip...).
//!
//! A profile is a list of `(r, y)` points: distance from the axis and
//! height. Each profile point becomes a ring of `segments` vertices at
//! angles `phi = 2 pi j / segments`:
//!
//! ```text
//! position = (r cos phi, y, r sin phi)
//! normal   = (n_r cos phi, n_y, n_r sin phi)
//! ```
//!
//! # The three details that go wrong
//!
//! * **Smooth normals.** The normal is computed from the *profile* (the
//!   2D normal of the curve, `(dy, -dr)` for the tangent `(dr, dy)`), not by
//!   averaging triangles, so lighting is exact and rings blend smoothly.
//! * **The seam.** Column `segments` is column `0` (indices wrap with `%`),
//!   so there is no duplicated seam column to disagree about normals.
//! * **The poles.** A profile point with `r == 0` is a single vertex shared
//!   by the whole ring. The triangles that touch it are emitted as single
//!   triangles instead of quads, so no zero-area (degenerate) triangle
//!   exists.

use glam::Vec3;

use crate::material::Material;
use crate::polymesh::{PolyMesh, Triangle};
use crate::transform::Transform;

/// Points closer to the axis than this are treated as the pole.
const POLE_EPS: f32 = 1e-6;

/// Builds a surface of revolution.
///
/// * `profile`: `(r, y)` points. An open profile runs bottom to top with the
///   outside on the +r side; a `closed` one is a loop (a torus tube) that
///   should run counter-clockwise in the `(r, y)` plane.
/// * `skip`: optional filter; a triangle whose centroid (object space)
///   makes it return true is left out (used for the helmet's eye slit).
pub fn revolve(
    profile: &[(f32, f32)],
    segments: usize,
    closed: bool,
    transform: Transform,
    material: Material,
    skip: Option<&dyn Fn(Vec3) -> bool>,
) -> PolyMesh {
    assert!(profile.len() >= 2, "A profile needs at least two points");
    assert!(segments >= 3, "A revolution needs at least three segments");

    let n = profile.len();
    let profile_normals = profile_normals(profile, closed);
    let is_pole = |i: usize| profile[i].0.abs() < POLE_EPS;

    // One ring of vertices per profile point (one vertex for a pole).
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut ring_start = Vec::with_capacity(n);

    for i in 0..n {
        ring_start.push(vertices.len());
        let (r, y) = profile[i];
        let (nr, ny) = profile_normals[i];

        if is_pole(i) {
            vertices.push(Vec3::new(0.0, y, 0.0));
            normals.push(Vec3::new(0.0, ny.signum(), 0.0));
            continue;
        }

        for j in 0..segments {
            let phi = std::f32::consts::TAU * j as f32 / segments as f32;
            let (s, c) = phi.sin_cos();

            vertices.push(Vec3::new(r * c, y, r * s));
            normals.push(Vec3::new(nr * c, ny, nr * s));
        }
    }

    // Index of the vertex for profile point `i`, column `j`.
    let index = |i: usize, j: usize| {
        if is_pole(i) {
            ring_start[i]
        } else {
            ring_start[i] + j % segments
        }
    };

    let mut triangles = Vec::new();
    let mut add = |a: usize, b: usize, c: usize| {
        let centroid = (vertices[a] + vertices[b] + vertices[c]) / 3.0;

        if skip.is_none_or(|f| !f(centroid)) {
            triangles.push(Triangle::new([a, b, c], [a, b, c]));
        }
    };

    let bands = if closed { n } else { n - 1 };

    for i in 0..bands {
        let i1 = (i + 1) % n;

        for j in 0..segments {
            let a = index(i, j);
            let b = index(i, j + 1);
            let c = index(i1, j + 1);
            let d = index(i1, j);

            if is_pole(i) {
                add(a, c, d);
            } else if is_pole(i1) {
                add(a, b, c);
            } else {
                add(a, b, c);
                add(a, c, d);
            }
        }
    }

    PolyMesh::new(vertices, normals, triangles, transform, material)
}

/// The outward 2D normal `(n_r, n_y)` at each profile point, from the
/// central difference of its neighbors (one-sided at the ends of an open
/// profile).
fn profile_normals(profile: &[(f32, f32)], closed: bool) -> Vec<(f32, f32)> {
    let n = profile.len();

    (0..n)
        .map(|i| {
            let (prev, next) = if closed {
                (profile[(i + n - 1) % n], profile[(i + 1) % n])
            } else {
                (profile[i.saturating_sub(1)], profile[(i + 1).min(n - 1)])
            };

            let (dr, dy) = (next.0 - prev.0, next.1 - prev.1);
            let length = (dr * dr + dy * dy).sqrt().max(1e-12);

            (dy / length, -dr / length)
        })
        .collect()
}

/// Profile of a sphere of radius `radius`, bottom pole to top pole.
pub fn sphere_profile(radius: f32, steps: usize) -> Vec<(f32, f32)> {
    (0..=steps)
        .map(|k| {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * k as f32 / steps as f32;
            ((radius * a.cos()).max(0.0), radius * a.sin())
        })
        .collect()
}

/// Profile of a cylinder of radius `radius` and half-length `half` with
/// hemispherical caps (a capsule), bottom pole to top pole.
pub fn capsule_profile(radius: f32, half: f32, cap_steps: usize) -> Vec<(f32, f32)> {
    let mut profile = Vec::new();

    for k in 0..=cap_steps {
        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_2 * k as f32 / cap_steps as f32;
        profile.push(((radius * a.cos()).max(0.0), -half + radius * a.sin()));
    }
    for k in 0..=cap_steps {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / cap_steps as f32;
        profile.push(((radius * a.cos()).max(0.0), half + radius * a.sin()));
    }

    profile
}

/// Closed circular profile (a torus tube) of tube radius `tube`, centered at
/// `(r0, y0)`.
pub fn tube_profile(r0: f32, y0: f32, tube: f32, steps: usize) -> Vec<(f32, f32)> {
    (0..steps)
        .map(|k| {
            let a = std::f32::consts::TAU * k as f32 / steps as f32;
            (r0 + tube * a.cos(), y0 + tube * a.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ray::Ray;
    use crate::shape::Shape;

    fn dome(segments: usize) -> PolyMesh {
        revolve(
            &sphere_profile(1.0, 12),
            segments,
            false,
            Transform::identity(),
            Material::lambert(Vec3::ONE),
            None,
        )
    }

    #[test]
    fn no_triangle_is_degenerate_even_at_the_poles() {
        let mesh = dome(16);

        for (v, _) in mesh.iter_triangles() {
            let area = (v[1] - v[0]).cross(v[2] - v[0]).length() * 0.5;
            assert!(area > 1e-6, "degenerate triangle {v:?}");
        }
    }

    #[test]
    fn a_sphere_profile_has_the_expected_triangle_count() {
        // 12 bands: 2 pole bands of `segments` triangles, 10 bands of quads.
        let mesh = dome(16);

        assert_eq!(mesh.triangle_count(), 16 * 2 + 16 * 10 * 2);
    }

    #[test]
    fn vertices_lie_on_the_sphere_and_normals_point_outward() {
        let mesh = dome(20);

        for (v, n) in mesh.vertices().iter().zip(mesh.normals()) {
            assert!((v.length() - 1.0).abs() < 1e-4);
            assert!((*n - v.normalize()).length() < 0.02, "normal {n} at {v}");
        }
    }

    #[test]
    fn seam_is_smooth_a_ray_across_phi_zero_gets_a_continuous_normal() {
        let mesh = dome(16);
        let mut last: Option<Vec3> = None;

        // Sweep rays across the seam (phi = 0 is the +X side).
        for k in -20..=20 {
            let z = k as f32 * 0.01;
            let ray = Ray::new(Vec3::new(3.0, 0.2, z), Vec3::NEG_X);
            let hit = mesh.hit(&ray, 0.0, f32::INFINITY).expect("hit");

            if let Some(prev) = last {
                assert!((hit.normal - prev).length() < 0.05, "jump at z = {z}");
            }
            last = Some(hit.normal);
        }
    }

    #[test]
    fn a_ray_down_the_axis_hits_the_pole_with_the_axis_normal() {
        let mesh = dome(16);
        let ray = Ray::new(Vec3::new(0.0, 5.0, 0.0), Vec3::NEG_Y);
        let hit = mesh.hit(&ray, 0.0, f32::INFINITY).expect("hit");

        assert!((hit.t - 4.0).abs() < 1e-3);
        assert!((hit.normal - Vec3::Y).length() < 0.01);
    }

    #[test]
    fn skip_filter_removes_triangles() {
        let all = dome(16).triangle_count();
        let skip = |c: Vec3| c.x > 0.5;
        let mesh = revolve(
            &sphere_profile(1.0, 12),
            16,
            false,
            Transform::identity(),
            Material::lambert(Vec3::ONE),
            Some(&skip),
        );

        assert!(mesh.triangle_count() < all);
    }

    #[test]
    fn a_closed_tube_profile_makes_a_torus_without_poles() {
        let mesh = revolve(
            &tube_profile(1.0, 0.0, 0.2, 8),
            12,
            true,
            Transform::identity(),
            Material::lambert(Vec3::ONE),
            None,
        );

        assert_eq!(mesh.triangle_count(), 8 * 12 * 2);
    }
}
