//! The math of metal reflection: mirror direction, Schlick's Fresnel
//! approximation, and glossy (perturbed) reflection directions.
//!
//! * `reflect`: the mirror direction `r = d - 2 (d.n) n`.
//! * `fresnel_schlick`: Schlick (1994), `F = F0 + (1 - F0) (1 - cos)^5`.
//!   `F0` is the reflectance looking straight at the surface. For metals it
//!   is a color (gold reflects more red/green than blue), which is what
//!   gives each metal its tint. At grazing angles `F` goes to 1 (white).
//! * `glossy_direction`: distributed ray tracing (Cook, Porter and
//!   Carpenter 1984). The mirror direction is nudged by a random vector in a
//!   ball whose size is the roughness, so one ray picks one direction from a
//!   lobe around the mirror direction. Averaging many pixel samples blurs
//!   the reflection.

use glam::Vec3;

use crate::rng::Rng;

/// Tries before giving up and using the exact mirror direction.
const MAX_GLOSSY_TRIES: u32 = 8;

/// Mirror reflection of the incoming direction `incoming` about the unit
/// normal `normal`.
pub fn reflect(incoming: Vec3, normal: Vec3) -> Vec3 {
    incoming - normal * (2.0 * incoming.dot(normal))
}

/// Schlick's approximation of the Fresnel reflectance for a surface with
/// reflectance `f0` at normal incidence, seen at angle `cos_theta` (the
/// cosine between the normal and the direction to the viewer).
pub fn fresnel_schlick(f0: Vec3, cos_theta: f32) -> Vec3 {
    let c = (1.0 - cos_theta.clamp(0.0, 1.0)).powi(5);

    f0 + (Vec3::ONE - f0) * c
}

/// A glossy reflection direction: the mirror direction `mirror` plus a random
/// offset of length up to `roughness`, normalized. Directions that point
/// into the surface (against `normal`) are rejected and drawn again; after a
/// few failures the exact mirror direction is used. `roughness == 0` is a
/// perfect mirror.
pub fn glossy_direction(mirror: Vec3, normal: Vec3, roughness: f32, rng: &mut Rng) -> Vec3 {
    if roughness <= 0.0 {
        return mirror;
    }

    for _ in 0..MAX_GLOSSY_TRIES {
        let direction = (mirror + rng.in_unit_ball() * roughness).normalize();

        if direction.dot(normal) > 0.0 {
            return direction;
        }
    }

    mirror
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflect_flips_the_normal_component() {
        let r = reflect(Vec3::new(1.0, -1.0, 0.0), Vec3::Y);

        assert!((r - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-6);
    }

    #[test]
    fn schlick_is_f0_head_on_and_white_at_grazing() {
        let f0 = Vec3::new(1.0, 0.71, 0.29);

        assert!((fresnel_schlick(f0, 1.0) - f0).length() < 1e-6);
        assert!((fresnel_schlick(f0, 0.0) - Vec3::ONE).length() < 1e-6);
    }

    #[test]
    fn schlick_grows_as_the_angle_gets_shallower() {
        let f0 = Vec3::splat(0.04);
        let steep = fresnel_schlick(f0, 0.9).x;
        let shallow = fresnel_schlick(f0, 0.1).x;

        assert!(shallow > steep);
    }

    #[test]
    fn zero_roughness_is_the_mirror_direction() {
        let mut rng = Rng::new(1);
        let mirror = Vec3::new(0.0, 1.0, 0.0);

        assert_eq!(glossy_direction(mirror, Vec3::Y, 0.0, &mut rng), mirror);
    }

    #[test]
    fn glossy_directions_stay_above_the_surface_and_near_the_mirror() {
        let mut rng = Rng::new(2);
        // A grazing mirror direction: many raw samples would point down.
        let mirror = Vec3::new(1.0, 0.05, 0.0).normalize();

        for _ in 0..2000 {
            let d = glossy_direction(mirror, Vec3::Y, 0.3, &mut rng);

            assert!(d.dot(Vec3::Y) > 0.0);
            assert!((d.length() - 1.0).abs() < 1e-4);
            assert!(d.dot(mirror) > 0.8);
        }
    }

    #[test]
    fn larger_roughness_spreads_directions_more() {
        let mirror = Vec3::Y;
        let spread = |roughness: f32| {
            let mut rng = Rng::new(3);
            (0..2000)
                .map(|_| 1.0 - glossy_direction(mirror, Vec3::Y, roughness, &mut rng).dot(mirror))
                .sum::<f32>()
                / 2000.0
        };

        assert!(spread(0.4) > spread(0.05));
    }
}
