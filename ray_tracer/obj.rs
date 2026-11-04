//! A simplified Wavefront `.obj` reader.
//!
//! Supported lines:
//!
//! * `v x y z`: a vertex position
//! * `vn x y z`: a vertex normal
//! * `f a b c`: a face, where each corner is `v`, `v/vt`, `v//vn` or
//!   `v/vt/vn` (the `vt` texture index is read and ignored)
//! * `o name` / `g name`: start a named object (used to split a scene into
//!   separate meshes, each with its own material)
//!
//! Everything else (`vt`, `mtllib`, `usemtl`, `s`, comments...) is ignored.
//! Indices are 1-based; negative indices count back from the end of the list
//! so far. Faces with more than three corners are split into a triangle fan.
//! A face with no normals gets a flat face normal.
//!
//! Note that `.obj` indices are global to the file, so each object's mesh is
//! rebuilt with its own compact vertex and normal arrays.

use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::Path;

use glam::Vec3;

use crate::material::Material;
use crate::polymesh::{PolyMesh, Triangle};
use crate::transform::Transform;

/// One face corner: a vertex index and, if the file gave one, a normal index
/// (both zero-based, into the model's global arrays).
#[derive(Clone, Copy, Debug)]
struct Corner {
    vertex: usize,
    normal: Option<usize>,
}

/// A named object: its triangles, as corners into the model's arrays.
#[derive(Debug)]
struct Group {
    name: String,
    faces: Vec<[Corner; 3]>,
}

/// Everything read from an `.obj` file.
#[derive(Debug)]
pub struct ObjModel {
    vertices: Vec<Vec3>,
    normals: Vec<Vec3>,
    groups: Vec<Group>,
}

/// Why reading an `.obj` failed.
#[derive(Debug)]
pub enum ObjError {
    Io(std::io::Error),
    /// A malformed line (1-based line number).
    Parse { line: usize, message: String },
}

impl fmt::Display for ObjError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ObjError::Io(error) => write!(f, "could not read OBJ file: {error}"),
            ObjError::Parse { line, message } => write!(f, "OBJ line {line}: {message}"),
        }
    }
}

impl Error for ObjError {}

impl From<std::io::Error> for ObjError {
    fn from(error: std::io::Error) -> Self {
        ObjError::Io(error)
    }
}

fn parse_error(line: usize, message: impl Into<String>) -> ObjError {
    ObjError::Parse {
        line,
        message: message.into(),
    }
}

impl ObjModel {
    /// Reads and parses an `.obj` file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ObjError> {
        Self::parse(&fs::read_to_string(path)?)
    }

    /// Parses `.obj` text.
    pub fn parse(text: &str) -> Result<Self, ObjError> {
        let mut model = ObjModel {
            vertices: Vec::new(),
            normals: Vec::new(),
            groups: Vec::new(),
        };
        // Index of the group that new faces go into.
        let mut current: Option<usize> = None;

        for (line_index, raw_line) in text.lines().enumerate() {
            let line_number = line_index + 1;
            let line = raw_line.trim();
            let mut tokens = line.split_whitespace();

            let Some(keyword) = tokens.next() else {
                continue;
            };

            match keyword {
                "v" => model.vertices.push(parse_vec3(tokens, line_number)?),
                "vn" => model.normals.push(parse_vec3(tokens, line_number)?),
                "o" | "g" => {
                    let name = tokens.collect::<Vec<_>>().join(" ");
                    current = Some(model.group_index(&name));
                }
                "f" => {
                    let corners = tokens
                        .map(|token| model.parse_corner(token, line_number))
                        .collect::<Result<Vec<_>, _>>()?;

                    if corners.len() < 3 {
                        return Err(parse_error(line_number, "a face needs at least 3 corners"));
                    }

                    let group = match current {
                        Some(index) => index,
                        None => {
                            let index = model.group_index("default");
                            current = Some(index);
                            index
                        }
                    };

                    // Fan-triangulate: (0,1,2), (0,2,3), (0,3,4), ...
                    for i in 1..corners.len() - 1 {
                        model.groups[group]
                            .faces
                            .push([corners[0], corners[i], corners[i + 1]]);
                    }
                }
                _ => {}
            }
        }

        model.groups.retain(|group| !group.faces.is_empty());

        Ok(model)
    }

    /// Finds a group by name, creating it if needed.
    fn group_index(&mut self, name: &str) -> usize {
        if let Some(index) = self.groups.iter().position(|g| g.name == name) {
            return index;
        }

        self.groups.push(Group {
            name: name.to_string(),
            faces: Vec::new(),
        });

        self.groups.len() - 1
    }

    /// Parses one face corner token such as `5`, `5/2`, `5//7` or `5/2/7`.
    fn parse_corner(&self, token: &str, line: usize) -> Result<Corner, ObjError> {
        let mut parts = token.split('/');

        let vertex_text = parts.next().unwrap_or("");
        let _texture = parts.next();
        let normal_text = parts.next().filter(|text| !text.is_empty());

        let vertex = resolve_index(vertex_text, self.vertices.len(), "vertex", line)?;
        let normal = match normal_text {
            Some(text) => Some(resolve_index(text, self.normals.len(), "normal", line)?),
            None => None,
        };

        Ok(Corner { vertex, normal })
    }

    /// Names of the objects in the file, in order of appearance.
    pub fn group_names(&self) -> Vec<&str> {
        self.groups.iter().map(|g| g.name.as_str()).collect()
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.groups.iter().map(|g| g.faces.len()).sum()
    }

    /// Builds one mesh containing every object in the file.
    pub fn mesh(&self, transform: Transform, material: Material) -> PolyMesh {
        let faces: Vec<&[Corner; 3]> = self.groups.iter().flat_map(|g| g.faces.iter()).collect();

        self.build_mesh(&faces, transform, material)
    }

    /// Builds a mesh from just the object called `name`, or `None` if the
    /// file has no such object.
    pub fn group_mesh(
        &self,
        name: &str,
        transform: Transform,
        material: Material,
    ) -> Option<PolyMesh> {
        let group = self.groups.iter().find(|g| g.name == name)?;
        let faces: Vec<&[Corner; 3]> = group.faces.iter().collect();

        Some(self.build_mesh(&faces, transform, material))
    }

    /// Copies only the vertices and normals the given faces use into compact
    /// arrays, remaps the indices, and gives any normal-less corner a flat
    /// face normal.
    fn build_mesh(
        &self,
        faces: &[&[Corner; 3]],
        transform: Transform,
        material: Material,
    ) -> PolyMesh {
        let mut vertices: Vec<Vec3> = Vec::new();
        let mut normals: Vec<Vec3> = Vec::new();
        let mut triangles: Vec<Triangle> = Vec::with_capacity(faces.len());

        let mut vertex_map: HashMap<usize, usize> = HashMap::new();
        let mut normal_map: HashMap<usize, usize> = HashMap::new();

        for face in faces {
            let mut vertex_ids = [0; 3];
            let mut normal_ids = [0; 3];

            // The flat normal is computed lazily, once per face, from the
            // original positions.
            let mut flat_normal_id: Option<usize> = None;

            for (i, corner) in face.iter().enumerate() {
                vertex_ids[i] = *vertex_map.entry(corner.vertex).or_insert_with(|| {
                    vertices.push(self.vertices[corner.vertex]);
                    vertices.len() - 1
                });

                normal_ids[i] = match corner.normal {
                    Some(source) => *normal_map.entry(source).or_insert_with(|| {
                        normals.push(self.normals[source]);
                        normals.len() - 1
                    }),
                    None => *flat_normal_id.get_or_insert_with(|| {
                        let p0 = self.vertices[face[0].vertex];
                        let p1 = self.vertices[face[1].vertex];
                        let p2 = self.vertices[face[2].vertex];
                        normals.push((p1 - p0).cross(p2 - p0));
                        normals.len() - 1
                    }),
                };
            }

            triangles.push(Triangle::new(vertex_ids, normal_ids));
        }

        PolyMesh::new(vertices, normals, triangles, transform, material)
    }
}

/// Parses the first three numbers of a `v` / `vn` line.
fn parse_vec3<'a>(
    mut tokens: impl Iterator<Item = &'a str>,
    line: usize,
) -> Result<Vec3, ObjError> {
    let mut next = |axis: &str| -> Result<f32, ObjError> {
        let token = tokens
            .next()
            .ok_or_else(|| parse_error(line, format!("missing {axis} coordinate")))?;

        token
            .parse::<f32>()
            .map_err(|_| parse_error(line, format!("'{token}' is not a number")))
    };

    Ok(Vec3::new(next("x")?, next("y")?, next("z")?))
}

/// Converts a 1-based (or negative, relative) OBJ index to a zero-based one,
/// checking it against the number of entries read so far.
fn resolve_index(text: &str, count: usize, what: &str, line: usize) -> Result<usize, ObjError> {
    let value: i64 = text
        .parse()
        .map_err(|_| parse_error(line, format!("'{text}' is not a valid {what} index")))?;

    let index = if value > 0 {
        value - 1
    } else if value < 0 {
        count as i64 + value
    } else {
        return Err(parse_error(line, format!("{what} index 0 is not allowed")));
    };

    if index < 0 || index as usize >= count {
        return Err(parse_error(
            line,
            format!("{what} index {value} is out of range (have {count})"),
        ));
    }

    Ok(index as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ray::Ray;
    use crate::shape::Shape;

    fn material() -> Material {
        Material::lambert(Vec3::ONE)
    }

    fn assert_vec3_approx(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < 0.0001,
            "Expected {expected}, but got {actual}"
        );
    }

    const TRIANGLE: &str = "\
# one triangle with normals
v 0 0 0
v 2 0 0
v 0 2 0
vn 0 0 1
f 1//1 2//1 3//1
";

    #[test]
    fn reads_vertices_normals_and_a_triangle() {
        let model = ObjModel::parse(TRIANGLE).unwrap();
        let mesh = model.mesh(Transform::identity(), material());

        assert_eq!(model.vertex_count(), 3);
        assert_eq!(mesh.triangle_count(), 1);
        assert_eq!(mesh.vertices()[1], Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(mesh.normals(), &[Vec3::Z]);
    }

    #[test]
    fn accepts_every_corner_format_and_ignores_texture_indices() {
        let text = "\
v 0 0 0
v 1 0 0
v 0 1 0
vt 0 0
vn 0 0 1
f 1 2 3
f 1/1 2/1 3/1
f 1//1 2//1 3//1
f 1/1/1 2/1/1 3/1/1
";
        let model = ObjModel::parse(text).unwrap();

        assert_eq!(model.triangle_count(), 4);
    }

    #[test]
    fn missing_normals_become_flat_face_normals() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
        let mesh = ObjModel::parse(text)
            .unwrap()
            .mesh(Transform::identity(), material());

        // Counter-clockwise in the xy-plane faces +z.
        assert_eq!(mesh.normals().len(), 1);
        assert_vec3_approx(mesh.normals()[0], Vec3::Z);
    }

    #[test]
    fn quads_are_split_into_triangles() {
        let text = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n";
        let model = ObjModel::parse(text).unwrap();

        assert_eq!(model.triangle_count(), 2);
    }

    #[test]
    fn negative_indices_count_from_the_end() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\n";
        let mesh = ObjModel::parse(text)
            .unwrap()
            .mesh(Transform::identity(), material());

        assert_eq!(mesh.triangles()[0].vertices, [0, 1, 2]);
    }

    #[test]
    fn objects_become_separate_meshes_with_compact_indices() {
        let text = "\
o First
v 0 0 0
v 1 0 0
v 0 1 0
vn 0 0 1
f 1//1 2//1 3//1
o Second
v 5 0 0
v 6 0 0
v 5 1 0
vn 0 0 -1
f 4//2 5//2 6//2
";
        let model = ObjModel::parse(text).unwrap();
        assert_eq!(model.group_names(), vec!["First", "Second"]);

        // The second object's global indices (4, 5, 6) must be remapped to
        // a fresh 0..3 range with its own normal.
        let second = model
            .group_mesh("Second", Transform::identity(), material())
            .unwrap();
        assert_eq!(second.vertices().len(), 3);
        assert_eq!(second.triangles()[0].vertices, [0, 1, 2]);
        assert_eq!(second.normals(), &[Vec3::NEG_Z]);
        assert_eq!(second.vertices()[0], Vec3::new(5.0, 0.0, 0.0));

        assert!(model
            .group_mesh("Missing", Transform::identity(), material())
            .is_none());
    }

    #[test]
    fn a_shared_vertex_can_keep_several_normals() {
        // Vertex 1 is used by both triangles but with different normals.
        let text = "\
v 0 0 0
v 1 0 0
v 0 1 0
v 1 1 0
vn 0 0 1
vn 0 1 0
f 1//1 2//1 3//1
f 2//2 4//2 3//2
";
        let mesh = ObjModel::parse(text)
            .unwrap()
            .mesh(Transform::identity(), material());

        assert_eq!(mesh.vertices().len(), 4);
        assert_eq!(mesh.normals().len(), 2);
        assert_ne!(mesh.triangles()[0].normals[1], mesh.triangles()[1].normals[0]);
    }

    #[test]
    fn a_loaded_mesh_can_be_hit() {
        let mesh = ObjModel::parse(TRIANGLE)
            .unwrap()
            .mesh(Transform::identity(), material());
        let ray = Ray::new(Vec3::new(0.5, 0.5, 3.0), Vec3::NEG_Z);
        let hit = mesh.hit(&ray, 0.0, f32::INFINITY).unwrap();

        assert!((hit.t - 3.0).abs() < 0.0001);
    }

    #[test]
    fn bad_input_reports_the_line_number() {
        let error = ObjModel::parse("v 0 0 0\nv 1 abc 0\n").unwrap_err();
        assert!(error.to_string().contains("line 2"), "{error}");

        let error = ObjModel::parse("v 0 0 0\nf 1 2 3\n").unwrap_err();
        assert!(error.to_string().contains("out of range"), "{error}");

        let error = ObjModel::parse("v 0 0 0\nv 1 0 0\nf 1 2\n").unwrap_err();
        assert!(error.to_string().contains("at least 3"), "{error}");
    }
}
