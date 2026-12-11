// Erik Thompson, CS116A, Professor Smith
// Assignment 3 - OBJ Reader
// Reads triangle meshes with independent position and normal indices.
// The textured loader also reads UVs and per-face materials.
// -------------------------------------------------------------
use std::{collections::HashMap, error::Error, fmt, fs, io, path::Path};

use glam::{Vec2, Vec3};

use crate::{
    indexed_triangle::IndexedTriangle,
    material::Material,
    obj_material::{load_materials, ObjSurface},
    polymesh::{FaceSurface, Polymesh},
    shape::Transform,
};

#[derive(Debug)]
pub enum ObjError {
    Io(io::Error),
    Parse { line: usize, message: String },
}

impl fmt::Display for ObjError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "Could not read OBJ file: {error}"),
            Self::Parse { line, message } => write!(f, "OBJ line {line}: {message}"),
        }
    }
}

impl Error for ObjError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Parse { .. } => None,
        }
    }
}

fn parse_error(line: usize, message: impl Into<String>) -> ObjError {
    ObjError::Parse {
        line,
        message: message.into(),
    }
}

pub fn load_obj(
    path: impl AsRef<Path>,
    transform: Transform,
    material: Material,
) -> Result<Polymesh, ObjError> {
    let text = fs::read_to_string(path).map_err(ObjError::Io)?;
    parse_obj(&text, transform, material)
}

pub fn parse_obj(
    text: &str,
    transform: Transform,
    material: Material,
) -> Result<Polymesh, ObjError> {
    parse_obj_impl(text, transform, material, None)
}

pub fn load_textured_obj(
    path: impl AsRef<Path>,
    texture_root: impl AsRef<Path>,
    transform: Transform,
    fallback: Material,
) -> Result<Polymesh, ObjError> {
    let path = path.as_ref();
    let text = fs::read_to_string(path).map_err(ObjError::Io)?;
    let libraries: Vec<_> = text
        .lines()
        .filter_map(|line| record_value(line, "mtllib"))
        .collect();
    let materials = load_materials(path, &libraries, texture_root.as_ref(), fallback);
    parse_obj_impl(&text, transform, fallback, Some(materials))
}

fn record_value<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let (record, value) = line
        .split('#')
        .next()?
        .trim()
        .split_once(char::is_whitespace)?;
    (record == name)
        .then(|| value.trim())
        .filter(|value| !value.is_empty())
}

fn parse_obj_impl(
    text: &str,
    transform: Transform,
    material: Material,
    mut materials: Option<HashMap<String, ObjSurface>>,
) -> Result<Polymesh, ObjError> {
    let textured = materials.is_some();
    let mut uvs = Vec::new();
    let mut surfaces = Vec::new();
    let mut surface_ids = HashMap::new();
    let mut active_surface = None;
    let mut face_surfaces = Vec::new();
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut triangles = Vec::new();

    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let content = line.split('#').next().unwrap_or("");
        let mut words = content.split_whitespace();
        match words.next() {
            Some("v") => vertices.push(parse_vector(words, line_number)?),
            Some("vn") => {
                let normal = parse_vector(words, line_number)?;
                let normal = normal.try_normalize().ok_or_else(|| {
                    parse_error(line_number, "normal must have a finite, nonzero length")
                })?;
                normals.push(normal);
            }
            Some("vt") if textured => {
                let mut uv = [0.0; 2];
                for coord in &mut uv {
                    *coord = words
                        .next()
                        .and_then(|part| part.parse::<f32>().ok())
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| {
                            parse_error(line_number, "expected two finite texture coordinates")
                        })?;
                }
                uvs.push(Vec2::from_array(uv));
            }
            Some("usemtl") if textured => {
                active_surface = record_value(line, "usemtl").and_then(|name| {
                    if let Some(&id) = surface_ids.get(name) {
                        return Some(id);
                    }
                    let surface = materials.as_mut()?.remove(name)?;
                    let id = surfaces.len();
                    surfaces.push(surface);
                    surface_ids.insert(name, id);
                    Some(id)
                });
            }
            Some("f") => {
                let corners: Vec<&str> = words.collect();
                if corners.len() != 3 {
                    return Err(parse_error(
                        line_number,
                        "only triangular faces are supported; triangulate the mesh before export",
                    ));
                }
                let mut vertex_indices = [0; 3];
                let mut normal_indices = [0; 3];
                let mut texture_indices = [None; 3];
                for (corner, token) in corners.iter().enumerate() {
                    let parts: Vec<&str> = token.split('/').collect();
                    if parts.len() != 3 || parts[0].is_empty() || parts[2].is_empty() {
                        return Err(parse_error(
                            line_number,
                            "face corners must use v//vn or v/vt/vn; export vertex normals",
                        ));
                    }
                    if textured && !parts[1].is_empty() {
                        texture_indices[corner] =
                            Some(parse_index(parts[1], uvs.len(), "texture", line_number)?);
                    } else if !parts[1].is_empty() {
                        let texture_index = parts[1]
                            .parse::<isize>()
                            .map_err(|_| parse_error(line_number, "invalid texture index"))?;
                        if texture_index == 0 {
                            return Err(parse_error(line_number, "OBJ indices cannot be zero"));
                        }
                    }
                    vertex_indices[corner] =
                        parse_index(parts[0], vertices.len(), "vertex", line_number)?;
                    normal_indices[corner] =
                        parse_index(parts[2], normals.len(), "normal", line_number)?;
                }
                triangles.push(IndexedTriangle::new(vertex_indices, normal_indices));
                if textured {
                    let uv = match texture_indices {
                        [Some(a), Some(b), Some(c)] => Some([uvs[a], uvs[b], uvs[c]]),
                        _ => None,
                    };
                    face_surfaces.push(active_surface.map(|surface| FaceSurface { surface, uv }));
                }
            }
            // Ignore texture coordinates, groups, material declarations, and other records.
            _ => {}
        }
    }

    let mut mesh = Polymesh::new(vertices, normals, triangles, transform, material);
    if textured {
        mesh.set_surfaces(surfaces, face_surfaces);
    }
    Ok(mesh)
}

fn parse_vector<'a>(words: impl Iterator<Item = &'a str>, line: usize) -> Result<Vec3, ObjError> {
    let components: Vec<&str> = words.collect();
    if components.len() != 3 {
        return Err(parse_error(
            line,
            "expected exactly three coordinates (x y z)",
        ));
    }
    let mut values = [0.0_f32; 3];
    for (index, component) in components.iter().enumerate() {
        values[index] = component
            .parse::<f32>()
            .map_err(|_| parse_error(line, format!("invalid coordinate '{component}'")))?;
        if !values[index].is_finite() {
            return Err(parse_error(line, "coordinates must be finite"));
        }
    }
    Ok(Vec3::new(values[0], values[1], values[2]))
}

fn parse_index(token: &str, count: usize, kind: &str, line: usize) -> Result<usize, ObjError> {
    let index = token
        .parse::<isize>()
        .map_err(|_| parse_error(line, format!("invalid {kind} index '{token}'")))?;
    // Negative indices count backward from the entries defined at this face.
    let resolved = if index > 0 {
        index - 1
    } else if index < 0 {
        count as isize + index
    } else {
        return Err(parse_error(line, "OBJ indices cannot be zero"));
    };
    if resolved < 0 || resolved as usize >= count {
        return Err(parse_error(
            line,
            format!("{kind} index '{token}' is out of range; define entries before faces"),
        ));
    }
    Ok(resolved as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ray::Ray, shape::Shape};

    const TRIANGLE: &str = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 2\n";

    fn parse(text: &str) -> Result<Polymesh, ObjError> {
        parse_obj(text, Transform::identity(), Material::matte(Vec3::ONE))
    }

    #[test]
    fn loads_triangle_and_intersects_it() {
        let mesh = parse(&format!("{TRIANGLE}f 1//1 2//1 3//1\n")).unwrap();
        assert_eq!(mesh.verticies.len(), 3);
        assert_eq!(mesh.normals, vec![Vec3::Z]);
        assert_eq!(mesh.triangles[0].vertex_indices, [0, 1, 2]);
        let hit = mesh
            .hit(&Ray::new(Vec3::new(0.25, 0.25, 1.0), -Vec3::Z))
            .unwrap();
        assert!((hit.t - 1.0).abs() < 1e-5);
        assert!((hit.normal - Vec3::Z).length() < 1e-5);
    }

    #[test]
    fn preserves_independent_normal_indices() {
        let text = format!("{TRIANGLE}vn 1 0 0\nf 1//2 2//1 3//2\nf 1//1 2//2 3//1\n");
        let mesh = parse(&text).unwrap();
        assert_eq!(mesh.triangles[0].normal_indices, [1, 0, 1]);
        assert_eq!(mesh.triangles[1].normal_indices, [0, 1, 0]);
        assert_eq!(
            mesh.triangles[0].vertex_indices,
            mesh.triangles[1].vertex_indices
        );
    }

    #[test]
    fn supports_negative_indices() {
        let mesh = parse(&format!("{TRIANGLE}f -3//-1 -2//-1 -1//-1")).unwrap();
        assert_eq!(mesh.triangles[0].vertex_indices, [0, 1, 2]);
        assert_eq!(mesh.triangles[0].normal_indices, [0, 0, 0]);
    }

    #[test]
    fn ignores_comments_groups_materials_and_texture_data() {
        let text = format!(
            "# comment\n{TRIANGLE}\nvt 0 0\ng example\nusemtl ignored\nf 1/1/1 2/1/1 3/1/1 # triangle\n"
        );
        assert_eq!(parse(&text).unwrap().triangles.len(), 1);
    }

    #[test]
    fn rejects_invalid_faces_with_line_numbers() {
        for face in [
            "f 1 2 3",
            "f 1//1 2//1 3//1 1//1",
            "f 0//1 2//1 3//1",
            "f 4//1 2//1 3//1",
            "f -4//1 2//1 3//1",
            "f 1//2 2//1 3//1",
            "f 1//0 2//1 3//1",
            "f 1///1 2//1 3//1",
            "f 1/x/1 2//1 3//1",
        ] {
            match parse(&format!("{TRIANGLE}{face}")) {
                Err(ObjError::Parse { line, .. }) => assert_eq!(line, 5),
                _ => panic!("expected a parse error for {face}"),
            }
        }
    }

    #[test]
    fn loads_bundled_public_domain_chair() {
        let mesh = parse(include_str!("assets/kenney_furniture/chair.obj")).unwrap();
        assert_eq!(mesh.verticies.len(), 77);
        assert_eq!(mesh.normals.len(), 6);
        assert_eq!(mesh.triangles.len(), 340);
        let target = Vec3::new(-0.1, 0.25, 0.1);
        // Sweep rays across the model rather than assuming a chair's open center is solid.
        let mut hits = 0;
        for row in 0..10 {
            for column in 0..10 {
                let origin = target
                    + Vec3::new(
                        (column as f32 - 4.5) * 0.025,
                        (row as f32 - 4.5) * 0.05,
                        -1.0,
                    );
                if mesh.hit(&Ray::new(origin, Vec3::Z)).is_some() {
                    hits += 1;
                }
            }
        }
        assert!(hits > 0);
    }

    #[test]
    fn rejects_invalid_vectors() {
        for text in ["v 1 2", "v x 0 0", "v NaN 0 0", "vn 0 0 0", "vn inf 0 0"] {
            assert!(matches!(parse(text), Err(ObjError::Parse { line: 1, .. })));
        }
    }
}
