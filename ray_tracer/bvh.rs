//! A bounding volume hierarchy (BVH) over a mesh's triangles.
//!
//! The tree is built top-down: the triangles in a node are sorted by
//! centroid along the longest axis of their centroid bounds and split at
//! the median. Nodes are stored in one flat `Vec`; a node is either a leaf
//! (a range of the reordered triangle index list) or has two children (the
//! left child is the next node, the right child's index is stored).
//!
//! A ray visits a node only if it hits the node's box, and tests the nearer
//! child first, so most of the mesh is never touched.

use glam::Vec3;

use crate::polymesh::{Triangle, TriangleHit};
use crate::ray::Ray;

/// Triangles per leaf at most.
const LEAF_SIZE: usize = 4;

#[derive(Clone, Copy, Debug)]
struct Node {
    min: Vec3,
    max: Vec3,
    /// Leaf: first triangle in `order`. Inner node: index of the right child.
    start_or_right: usize,
    /// Leaf: number of triangles (> 0). Inner node: 0.
    count: usize,
}

/// The tree plus the triangle order it refers to.
pub struct Bvh {
    nodes: Vec<Node>,
    order: Vec<usize>,
}

impl Bvh {
    /// Builds a BVH for the given triangles.
    pub fn build(vertices: &[Vec3], triangles: &[Triangle]) -> Self {
        let boxes: Vec<(Vec3, Vec3)> = triangles
            .iter()
            .map(|t| {
                let p = t.vertices.map(|i| vertices[i]);
                (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]))
            })
            .collect();
        let centroids: Vec<Vec3> = boxes.iter().map(|(a, b)| (*a + *b) * 0.5).collect();

        let mut bvh = Self {
            nodes: Vec::new(),
            order: (0..triangles.len()).collect(),
        };

        if !triangles.is_empty() {
            let end = triangles.len();
            bvh.build_node(&boxes, &centroids, 0, end);
        }

        bvh
    }

    /// Builds the node for `order[start..end]` and returns its index.
    fn build_node(&mut self, boxes: &[(Vec3, Vec3)], centroids: &[Vec3], start: usize, end: usize) -> usize {
        let (mut min, mut max) = (boxes[self.order[start]].0, boxes[self.order[start]].1);
        let (mut cmin, mut cmax) = (centroids[self.order[start]], centroids[self.order[start]]);

        for &i in &self.order[start..end] {
            min = min.min(boxes[i].0);
            max = max.max(boxes[i].1);
            cmin = cmin.min(centroids[i]);
            cmax = cmax.max(centroids[i]);
        }

        let index = self.nodes.len();
        self.nodes.push(Node { min, max, start_or_right: start, count: end - start });

        if end - start <= LEAF_SIZE {
            return index;
        }

        // Split on the longest axis of the centroid box, at the median.
        let extent = cmax - cmin;
        let axis = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };

        if extent[axis] <= 0.0 {
            return index; // all centroids equal: keep as a (big) leaf
        }

        self.order[start..end].sort_by(|&a, &b| centroids[a][axis].total_cmp(&centroids[b][axis]));
        let mid = (start + end) / 2;

        self.build_node(boxes, centroids, start, mid);
        let right = self.build_node(boxes, centroids, mid, end);

        self.nodes[index].start_or_right = right;
        self.nodes[index].count = 0;

        index
    }

    /// Number of nodes (for reporting).
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Finds the closest triangle hit in `t_min..=t_max`.
    pub fn closest_hit(
        &self,
        vertices: &[Vec3],
        triangles: &[Triangle],
        ray: &Ray,
        t_min: f32,
        t_max: f32,
    ) -> Option<(usize, TriangleHit)> {
        if self.nodes.is_empty() {
            return None;
        }

        let origin = ray.origin();
        let inv = Vec3::new(
            1.0 / ray.direction().x,
            1.0 / ray.direction().y,
            1.0 / ray.direction().z,
        );

        let mut closest: Option<(usize, TriangleHit)> = None;
        let mut closest_t = t_max;
        let mut stack = [0usize; 64];
        let mut top = 1; // stack[0] = root (node 0)

        while top > 0 {
            top -= 1;
            let index = stack[top];
            let node = &self.nodes[index];

            if !hits_box(node.min, node.max, origin, inv, t_min, closest_t) {
                continue;
            }

            if node.count > 0 {
                for &i in &self.order[node.start_or_right..node.start_or_right + node.count] {
                    if let Some(hit) = triangles[i].hit(vertices, ray, t_min, closest_t) {
                        closest_t = hit.t;
                        closest = Some((i, hit));
                    }
                }
            } else {
                // Push the right child, then the left (visited first). The
                // left child always directly follows its parent.
                stack[top] = node.start_or_right;
                stack[top + 1] = index + 1;
                top += 2;
            }
        }

        closest
    }
}

/// Slab test of a ray (origin, reciprocal direction) against a box.
fn hits_box(min: Vec3, max: Vec3, origin: Vec3, inv: Vec3, t_min: f32, t_max: f32) -> bool {
    let (mut near, mut far) = (t_min, t_max);

    for axis in 0..3 {
        // A ray parallel to this slab (infinite reciprocal) must start
        // inside it; computing 0 * inf below would give NaN.
        if inv[axis].is_infinite() {
            if origin[axis] < min[axis] || origin[axis] > max[axis] {
                return false;
            }
            continue;
        }

        let t0 = (min[axis] - origin[axis]) * inv[axis];
        let t1 = (max[axis] - origin[axis]) * inv[axis];
        let (enter, exit) = if t0 < t1 { (t0, t1) } else { (t1, t0) };

        if enter > near {
            near = enter;
        }
        if exit < far {
            far = exit;
        }
        if near > far {
            return false;
        }
    }

    true
}
