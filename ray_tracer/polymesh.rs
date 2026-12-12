//! `PolyMesh`: a triangle mesh stored with the *indexed* method.
//!
//! Positions and normals are each stored once in their own array. A
//! `Triangle` holds only indices: three into the vertex array and three into
//! the normal array. This has two consequences worth knowing:
//!
//! * Vertices shared by several triangles are stored once.
//! * A vertex can have more than one normal, because each triangle corner
//!   picks its own normal index. A pyramid apex, for example, is one vertex
//!   but has a different (flat) normal in each of the four faces that meet
//!   there; a smooth surface instead points all corners at one shared normal.
//!
//! `PolyMesh::hit` linearly tests every triangle (no acceleration structure
//! beyond one bounding box for the whole mesh) and shades with the normal
//! interpolated across the triangle from its three vertex normals.

use glam::Vec3;

use crate::bvh::Bvh;
use crate::material::Material;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};
use crate::transform::Transform;

/// Smallest `|determinant|` treated as a non-parallel ray/triangle pair.
const PARALLEL_EPSILON: f32 = 1e-12;

/// One triangle of a mesh, stored as indices into the mesh's arrays.
///
/// `vertices[i]` indexes `PolyMesh::vertices()` and `normals[i]` indexes
/// `PolyMesh::normals()`. Corner `i` of the triangle uses both entries `i`.
/// Counter-clockwise winding (seen from outside) is the convention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Triangle {
    pub vertices: [usize; 3],
    pub normals: [usize; 3],
}

/// Result of a ray/triangle intersection.
///
/// `u` and `v` are the barycentric coordinates of the hit relative to the
/// triangle's second and third corners; the weight of the first corner is
/// `1 - u - v`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriangleHit {
    pub t: f32,
    pub u: f32,
    pub v: f32,
}

impl Triangle {
    pub fn new(vertices: [usize; 3], normals: [usize; 3]) -> Self {
        Self { vertices, normals }
    }

    /// Intersects a ray with this triangle.
    ///
    /// `mesh_vertices` is the mesh's shared vertex array. The hit point is
    /// written as both a point on the ray and a point on the triangle:
    ///
    /// ```text
    /// origin + t * direction = p0 + u * (p1 - p0) + v * (p2 - p0)
    /// ```
    ///
    /// which is a 3x3 linear system in `(t, u, v)`. It is solved with
    /// Cramer's rule (the Moller-Trumbore arrangement of it). The hit is
    /// inside the triangle when `u >= 0`, `v >= 0` and `u + v <= 1`.
    pub fn hit(
        &self,
        mesh_vertices: &[Vec3],
        ray: &Ray,
        t_min: f32,
        t_max: f32,
    ) -> Option<TriangleHit> {
        let p0 = mesh_vertices[self.vertices[0]];
        let edge1 = mesh_vertices[self.vertices[1]] - p0;
        let edge2 = mesh_vertices[self.vertices[2]] - p0;

        let direction = ray.direction();
        let p_vec = direction.cross(edge2);
        let determinant = edge1.dot(p_vec);

        // Determinant ~ 0: the ray is parallel to the triangle's plane.
        if determinant.abs() < PARALLEL_EPSILON {
            return None;
        }

        let inverse = 1.0 / determinant;
        let to_origin = ray.origin() - p0;

        let u = to_origin.dot(p_vec) * inverse;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }

        let q_vec = to_origin.cross(edge1);
        let v = direction.dot(q_vec) * inverse;
        if v < 0.0 || u + v > 1.0 {
            return None;
        }

        let t = edge2.dot(q_vec) * inverse;
        if t < t_min || t > t_max {
            return None;
        }

        Some(TriangleHit { t, u, v })
    }

    /// Blends the three vertex normals using the hit's barycentric weights
    /// and returns the unit result: `(1-u-v)*n0 + u*n1 + v*n2`.
    ///
    /// `mesh_normals` is the mesh's shared normal array. If the blend
    /// cancels to zero (opposing normals), the triangle's geometric normal
    /// is used instead so the result is always a valid unit vector.
    pub fn interpolated_normal(
        &self,
        mesh_vertices: &[Vec3],
        mesh_normals: &[Vec3],
        hit: &TriangleHit,
    ) -> Vec3 {
        let n0 = mesh_normals[self.normals[0]];
        let n1 = mesh_normals[self.normals[1]];
        let n2 = mesh_normals[self.normals[2]];

        let blended = n0 * (1.0 - hit.u - hit.v) + n1 * hit.u + n2 * hit.v;

        if blended.length_squared() > 1e-12 {
            blended.normalize()
        } else {
            self.geometric_normal(mesh_vertices)
        }
    }

    /// The flat face normal from the vertex winding (counter-clockwise is
    /// outward). Not normalized by the cross product's magnitude when the
    /// triangle is degenerate; returns zero in that case.
    pub fn geometric_normal(&self, mesh_vertices: &[Vec3]) -> Vec3 {
        let p0 = mesh_vertices[self.vertices[0]];
        let p1 = mesh_vertices[self.vertices[1]];
        let p2 = mesh_vertices[self.vertices[2]];

        (p1 - p0).cross(p2 - p0).normalize_or_zero()
    }
}

/// A triangle mesh shape.
pub struct PolyMesh {
    vertices: Vec<Vec3>,
    normals: Vec<Vec3>,
    triangles: Vec<Triangle>,
    transform: Transform,
    material: Material,
    /// Object-space bounding box (min, max), used to skip the whole mesh
    /// quickly when a ray cannot touch it.
    bounds: (Vec3, Vec3),
    /// Bounding volume hierarchy over the triangles (see `bvh.rs`).
    bvh: Bvh,
    /// When false, `hit` tests every triangle (the Stage 3 behavior), kept
    /// for correctness checks and before/after timing.
    use_bvh: bool,
}

impl PolyMesh {
    /// Creates a mesh from explicit arrays.
    ///
    /// Panics if any triangle index is out of range. Normals are normalized.
    pub fn new(
        vertices: Vec<Vec3>,
        normals: Vec<Vec3>,
        triangles: Vec<Triangle>,
        transform: Transform,
        material: Material,
    ) -> Self {
        for (i, triangle) in triangles.iter().enumerate() {
            for &index in &triangle.vertices {
                assert!(index < vertices.len(), "Triangle {i}: vertex index {index} out of range");
            }
            for &index in &triangle.normals {
                assert!(index < normals.len(), "Triangle {i}: normal index {index} out of range");
            }
        }

        let normals = normals.into_iter().map(Vec3::normalize_or_zero).collect();
        let bounds = compute_bounds(&vertices);
        let bvh = Bvh::build(&vertices, &triangles);

        Self {
            vertices,
            normals,
            triangles,
            transform,
            material,
            bounds,
            bvh,
            use_bvh: true,
        }
    }

    /// Turns the BVH on or off (off = test every triangle).
    pub fn with_bvh(mut self, enabled: bool) -> Self {
        self.use_bvh = enabled;
        self
    }

    /// Number of BVH nodes.
    pub fn bvh_node_count(&self) -> usize {
        self.bvh.node_count()
    }

    /// Closest triangle hit by testing every triangle.
    pub fn closest_triangle_linear(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<(usize, TriangleHit)> {
        let mut closest = None;
        let mut closest_t = t_max;

        for (index, triangle) in self.triangles.iter().enumerate() {
            if let Some(hit) = triangle.hit(&self.vertices, ray, t_min, closest_t) {
                closest_t = hit.t;
                closest = Some((index, hit));
            }
        }

        closest
    }

    /// Builds a mesh from positions and faces with *flat* shading: every
    /// triangle gets one face normal that all three of its corners share, so
    /// edges between triangles look hard.
    pub fn with_flat_normals(
        vertices: Vec<Vec3>,
        faces: &[[usize; 3]],
        transform: Transform,
        material: Material,
    ) -> Self {
        let mut normals = Vec::with_capacity(faces.len());
        let mut triangles = Vec::with_capacity(faces.len());

        for (i, &face) in faces.iter().enumerate() {
            let triangle = Triangle::new(face, [i, i, i]);
            normals.push(triangle.geometric_normal(&vertices));
            triangles.push(triangle);
        }

        Self::new(vertices, normals, triangles, transform, material)
    }

    /// Builds a mesh from positions and faces with *smooth* shading: each
    /// vertex gets one normal (the sum of the face normals around it,
    /// weighted by face area), shared by every triangle that uses it.
    pub fn with_smooth_normals(
        vertices: Vec<Vec3>,
        faces: &[[usize; 3]],
        transform: Transform,
        material: Material,
    ) -> Self {
        let mut normals = vec![Vec3::ZERO; vertices.len()];

        for &face in faces {
            let p0 = vertices[face[0]];
            let p1 = vertices[face[1]];
            let p2 = vertices[face[2]];
            // The cross product's length is twice the triangle's area, so
            // summing it un-normalized weights larger faces more.
            let weighted = (p1 - p0).cross(p2 - p0);

            for &index in &face {
                normals[index] += weighted;
            }
        }

        let triangles = faces.iter().map(|&face| Triangle::new(face, face)).collect();

        Self::new(vertices, normals, triangles, transform, material)
    }

    /// Replaces the mesh's transform (builder style).
    pub fn with_transform(mut self, transform: Transform) -> Self {
        self.transform = transform;
        self
    }

    pub fn vertices(&self) -> &[Vec3] {
        &self.vertices
    }

    pub fn normals(&self) -> &[Vec3] {
        &self.normals
    }

    pub fn triangles(&self) -> &[Triangle] {
        &self.triangles
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Object-space bounding box as `(min, max)`.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.bounds
    }

    /// The three vertex positions of triangle `index`.
    pub fn triangle_vertices(&self, index: usize) -> [Vec3; 3] {
        self.triangles[index].vertices.map(|i| self.vertices[i])
    }

    /// The three vertex normals of triangle `index`.
    pub fn triangle_normals(&self, index: usize) -> [Vec3; 3] {
        self.triangles[index].normals.map(|i| self.normals[i])
    }

    /// Iterates over the triangles, yielding each one's three vertex
    /// positions and three vertex normals.
    pub fn iter_triangles(&self) -> impl Iterator<Item = ([Vec3; 3], [Vec3; 3])> + '_ {
        (0..self.triangles.len()).map(|i| (self.triangle_vertices(i), self.triangle_normals(i)))
    }

    /// Slab test of an object-space ray against the bounding box.
    fn hits_bounds(&self, ray: &Ray, t_min: f32, t_max: f32) -> bool {
        let (min, max) = self.bounds;
        let (origin, direction) = (ray.origin(), ray.direction());
        let (mut near, mut far) = (t_min, t_max);

        for axis in 0..3 {
            let (o, d) = (origin[axis], direction[axis]);

            if d.abs() < 1e-12 {
                // Parallel to this slab: must start inside it.
                if o < min[axis] || o > max[axis] {
                    return false;
                }
                continue;
            }

            let t0 = (min[axis] - o) / d;
            let t1 = (max[axis] - o) / d;
            let (t_enter, t_exit) = if t0 < t1 { (t0, t1) } else { (t1, t0) };

            near = near.max(t_enter);
            far = far.min(t_exit);

            if near > far {
                return false;
            }
        }

        true
    }
}

/// Axis-aligned bounds of a point set; a zero box at the origin if empty.
fn compute_bounds(points: &[Vec3]) -> (Vec3, Vec3) {
    let Some(&first) = points.first() else {
        return (Vec3::ZERO, Vec3::ZERO);
    };

    points
        .iter()
        .fold((first, first), |(min, max), &p| (min.min(p), max.max(p)))
}

impl Shape for PolyMesh {
    fn transform(&self) -> &Transform {
        &self.transform
    }

    fn material(&self) -> &Material {
        &self.material
    }

    fn hit(&self, ray: &Ray, t_min: f32, t_max: f32) -> Option<HitRecord<'_>> {
        // Work in object space; `t` is the same in both spaces because the
        // transformed ray direction is not renormalized.
        let local = self.transform.ray_to_object(ray);

        if !self.hits_bounds(&local, t_min, t_max) {
            return None;
        }

        // Find the closest triangle: through the BVH, or by testing all.
        let closest = if self.use_bvh {
            self.bvh.closest_hit(&self.vertices, &self.triangles, &local, t_min, t_max)
        } else {
            self.closest_triangle_linear(&local, t_min, t_max)
        };

        let (index, hit) = closest?;
        let object_normal =
            self.triangles[index].interpolated_normal(&self.vertices, &self.normals, &hit);
        let mut normal = self.transform.normal_to_world(object_normal);

        // Meshes are treated as two-sided: face the viewer, so open meshes
        // (a vase's inside, a backdrop seen from behind) still shade.
        if normal.dot(ray.direction()) > 0.0 {
            normal = -normal;
        }

        Some(HitRecord {
            t: hit.t,
            point: ray.at(hit.t),
            normal,
            material: &self.material,
            uv: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bvh_matches_brute_force_on_a_sphere_mesh() {
        use crate::revolve::{revolve, sphere_profile};

        let mesh = revolve(&sphere_profile(1.0, 20), 40, false, Transform::identity(), material(), None);
        let mut seed = 12345u32;
        let mut rand = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16777216.0
        };

        for _ in 0..3000 {
            let origin = Vec3::new(rand() * 6.0 - 3.0, rand() * 6.0 - 3.0, rand() * 6.0 - 3.0);
            let target = Vec3::new(rand() * 2.0 - 1.0, rand() * 2.0 - 1.0, rand() * 2.0 - 1.0);
            let ray = Ray::new(origin, target - origin);

            let a = mesh.closest_triangle_linear(&ray, 1e-4, f32::INFINITY);
            let b = mesh.bvh.closest_hit(&mesh.vertices, &mesh.triangles, &ray, 1e-4, f32::INFINITY);

            assert_eq!(a.map(|h| h.0), b.map(|h| h.0));
            if let (Some(a), Some(b)) = (a, b) {
                assert!((a.1.t - b.1.t).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn bvh_has_fewer_nodes_than_twice_the_triangles() {
        use crate::revolve::{revolve, sphere_profile};

        let mesh = revolve(&sphere_profile(1.0, 20), 40, false, Transform::identity(), material(), None);

        assert!(mesh.bvh_node_count() < 2 * mesh.triangle_count());
    }

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < 0.0001,
            "Expected {expected}, but got {actual}"
        );
    }

    fn material() -> Material {
        Material::lambert(Vec3::ONE)
    }

    /// One triangle in the z = 0 plane with a corner at the origin.
    fn single_triangle(normals: [Vec3; 3]) -> PolyMesh {
        PolyMesh::new(
            vec![Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 0.0)],
            normals.to_vec(),
            vec![Triangle::new([0, 1, 2], [0, 1, 2])],
            Transform::identity(),
            material(),
        )
    }

    fn down_ray(x: f32, y: f32) -> Ray {
        Ray::new(Vec3::new(x, y, 5.0), Vec3::NEG_Z)
    }

    /// Square-based pyramid with its apex up, flat shaded.
    fn pyramid() -> PolyMesh {
        let vertices = vec![
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(-1.0, 0.0, 1.0),
            Vec3::new(0.0, 1.5, 0.0),
        ];
        let faces = [
            [0, 1, 4],
            [1, 2, 4],
            [2, 3, 4],
            [3, 0, 4],
            [0, 2, 1],
            [0, 3, 2],
        ];

        PolyMesh::with_flat_normals(vertices, &faces, Transform::identity(), material())
    }

    #[test]
    fn triangle_hit_inside_returns_t_and_barycentrics() {
        let mesh = single_triangle([Vec3::Z; 3]);
        let hit = mesh.triangles()[0]
            .hit(mesh.vertices(), &down_ray(0.5, 0.5), 0.0, f32::INFINITY)
            .unwrap();

        assert!((hit.t - 5.0).abs() < 0.0001);
        assert!((hit.u - 0.25).abs() < 0.0001);
        assert!((hit.v - 0.25).abs() < 0.0001);
    }

    #[test]
    fn triangle_misses_outside_edges_and_parallel_rays() {
        let mesh = single_triangle([Vec3::Z; 3]);
        let triangle = mesh.triangles()[0];
        let verts = mesh.vertices();

        // Beyond the hypotenuse, and on the negative side of an edge.
        assert!(triangle.hit(verts, &down_ray(1.5, 1.5), 0.0, f32::INFINITY).is_none());
        assert!(triangle.hit(verts, &down_ray(-0.1, 0.5), 0.0, f32::INFINITY).is_none());
        // Parallel to the plane.
        let parallel = Ray::new(Vec3::new(0.0, 0.0, 1.0), Vec3::X);
        assert!(triangle.hit(verts, &parallel, 0.0, f32::INFINITY).is_none());
    }

    #[test]
    fn triangle_hit_respects_t_range() {
        let mesh = single_triangle([Vec3::Z; 3]);
        let triangle = mesh.triangles()[0];

        assert!(triangle.hit(mesh.vertices(), &down_ray(0.5, 0.5), 6.0, f32::INFINITY).is_none());
        assert!(triangle.hit(mesh.vertices(), &down_ray(0.5, 0.5), 0.0, 4.0).is_none());
    }

    #[test]
    fn normals_are_interpolated_by_barycentric_weights() {
        // Three different corner normals. At each corner the hit must return
        // (almost exactly) that corner's normal, and in the middle a blend.
        let normals = [Vec3::Z, Vec3::X, Vec3::Y];
        let mesh = single_triangle(normals);
        let normal_at = |x: f32, y: f32| {
            let hit = mesh.triangles()[0]
                .hit(mesh.vertices(), &down_ray(x, y), 0.0, f32::INFINITY)
                .unwrap();
            mesh.triangles()[0].interpolated_normal(mesh.vertices(), mesh.normals(), &hit)
        };

        // Sample just inside each corner; allow a little blending error.
        let near = |actual: Vec3, expected: Vec3| assert!((actual - expected).length() < 0.01);
        near(normal_at(0.001, 0.001), Vec3::Z);
        near(normal_at(1.998, 0.001), Vec3::X);
        near(normal_at(0.001, 1.998), Vec3::Y);

        // Centroid (2/3, 2/3): equal weights 1/3 each.
        assert_vec3_approx(
            normal_at(2.0 / 3.0, 2.0 / 3.0),
            Vec3::ONE.normalize(),
        );
    }

    #[test]
    fn mesh_hit_returns_the_closest_triangle() {
        // Two parallel triangles; the nearer one (z = 1) must win.
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(2.0, 0.0, 1.0),
            Vec3::new(0.0, 2.0, 1.0),
        ];
        let mesh = PolyMesh::with_flat_normals(
            vertices,
            &[[0, 1, 2], [3, 4, 5]],
            Transform::identity(),
            material(),
        );
        let hit = mesh.hit(&down_ray(0.5, 0.5), 0.0, f32::INFINITY).unwrap();

        assert!((hit.t - 4.0).abs() < 0.0001);
        assert_vec3_approx(hit.point, Vec3::new(0.5, 0.5, 1.0));
    }

    #[test]
    fn pyramid_faces_have_hard_edges_and_apex_has_four_normals() {
        let mesh = pyramid();

        // Apex (vertex 4) is shared by four faces, each with its own normal.
        let apex_normals: Vec<usize> = mesh
            .triangles()
            .iter()
            .filter(|t| t.vertices.contains(&4))
            .map(|t| t.normals[t.vertices.iter().position(|&v| v == 4).unwrap()])
            .collect();
        assert_eq!(apex_normals.len(), 4);
        let mut unique = apex_normals.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 4);

        // A ray from the +x side hits the +x face: normal leans toward +x.
        let ray = Ray::new(Vec3::new(5.0, 0.5, 0.0), Vec3::NEG_X);
        let hit = mesh.hit(&ray, 0.0, f32::INFINITY).unwrap();
        assert!(hit.normal.x > 0.5 && hit.normal.y > 0.0);
        // Flat: the same normal anywhere on that face.
        let ray2 = Ray::new(Vec3::new(5.0, 0.4, 0.3), Vec3::NEG_X);
        assert_vec3_approx(hit.normal, mesh.hit(&ray2, 0.0, f32::INFINITY).unwrap().normal);
    }

    #[test]
    fn smooth_normals_average_the_faces_around_a_vertex() {
        // A "roof": two triangles sharing the edge 1-2, folded 90 degrees.
        let vertices = vec![
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 2.0),
            Vec3::new(1.0, 0.0, 2.0),
        ];
        let mesh = PolyMesh::with_smooth_normals(
            vertices,
            &[[0, 1, 2], [1, 3, 2]],
            Transform::identity(),
            material(),
        );

        // Shared vertices 1 and 2 get a blended normal, unit length.
        for &shared in &[1, 2] {
            assert!((mesh.normals()[shared].length() - 1.0).abs() < 0.0001);
        }
        assert_eq!(mesh.normals().len(), 4);
    }

    #[test]
    fn iter_triangles_yields_vertices_and_normals() {
        let mesh = pyramid();
        let all: Vec<_> = mesh.iter_triangles().collect();

        assert_eq!(all.len(), mesh.triangle_count());
        let (positions, normals) = all[0];
        assert_eq!(positions, mesh.triangle_vertices(0));
        assert_eq!(normals, mesh.triangle_normals(0));
        assert_eq!(positions[2], Vec3::new(0.0, 1.5, 0.0));
    }

    #[test]
    fn transform_moves_scales_and_rotates_the_mesh() {
        let mut mesh = single_triangle([Vec3::Z; 3]);
        mesh.transform = Transform::new(
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::ZERO,
            Vec3::splat(2.0),
        );
        // Triangle now spans x 10..14, y 0..4; ray at (11, 1) hits at z = 0.
        let ray = Ray::new(Vec3::new(11.0, 1.0, 5.0), Vec3::NEG_Z);
        let hit = mesh.hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert!((hit.t - 5.0).abs() < 0.0001);
        assert_vec3_approx(hit.normal, Vec3::Z);
    }

    #[test]
    fn bounding_box_rejects_rays_that_miss_the_mesh() {
        let mesh = pyramid();
        let miss = Ray::new(Vec3::new(5.0, 5.0, 5.0), Vec3::X);

        assert!(mesh.hit(&miss, 0.0, f32::INFINITY).is_none());
        let (min, max) = mesh.bounds();
        assert_vec3_approx(min, Vec3::new(-1.0, 0.0, -1.0));
        assert_vec3_approx(max, Vec3::new(1.0, 1.5, 1.0));
    }

    #[test]
    fn normal_faces_the_viewer_from_either_side() {
        let mesh = single_triangle([Vec3::Z; 3]);
        let from_front = mesh.hit(&down_ray(0.5, 0.5), 0.0, f32::INFINITY).unwrap();
        let from_back = mesh
            .hit(&Ray::new(Vec3::new(0.5, 0.5, -5.0), Vec3::Z), 0.0, f32::INFINITY)
            .unwrap();

        assert_vec3_approx(from_front.normal, Vec3::Z);
        assert_vec3_approx(from_back.normal, Vec3::NEG_Z);
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn out_of_range_indices_are_rejected() {
        PolyMesh::new(
            vec![Vec3::ZERO; 3],
            vec![Vec3::Z],
            vec![Triangle::new([0, 1, 5], [0, 0, 0])],
            Transform::identity(),
            material(),
        );
    }
}
