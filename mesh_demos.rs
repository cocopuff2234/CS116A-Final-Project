// Erik Thompson, CS116A, Professor Smith
// Assignment 3 - Hard and Smooth Edges
// -------------------------------------------------------------
use std::path::Path;

use glam::Vec3;

use crate::{
    camera::Camera,
    film::Film,
    indexed_triangle::IndexedTriangle,
    material::{Material, PointLight},
    polymesh::Polymesh,
    render::render_scene,
    scene::Scene,
    shape::Transform,
};

fn pyramid() -> Polymesh {
    let verticies = vec![
        Vec3::new(-1.0, -1.0, -1.0),
        Vec3::new(1.0, -1.0, -1.0),
        Vec3::new(1.0, -1.0, 1.0),
        Vec3::new(-1.0, -1.0, 1.0),
        Vec3::new(0.0, 1.0, 0.0),
    ];
    let normals = vec![
        Vec3::new(0.0, 1.0, -2.0).normalize(),
        Vec3::new(2.0, 1.0, 0.0).normalize(),
        Vec3::new(0.0, 1.0, 2.0).normalize(),
        Vec3::new(-2.0, 1.0, 0.0).normalize(),
        -Vec3::Y,
    ];
    // Faces share positions, but each face uses its own constant normal.
    let triangles = vec![
        IndexedTriangle::new([0, 4, 1], [0, 0, 0]),
        IndexedTriangle::new([1, 4, 2], [1, 1, 1]),
        IndexedTriangle::new([2, 4, 3], [2, 2, 2]),
        IndexedTriangle::new([3, 4, 0], [3, 3, 3]),
        IndexedTriangle::new([0, 1, 2], [4, 4, 4]),
        IndexedTriangle::new([0, 2, 3], [4, 4, 4]),
    ];
    Polymesh::new(
        verticies,
        normals,
        triangles,
        Transform::identity(),
        Material::new(Vec3::new(0.65, 0.30, 0.12), Vec3::splat(0.18), 32.0),
    )
}

fn smooth_patch() -> Polymesh {
    // Radius 1.5, sampled at 0, 22.5, 45, 67.5, and 90 degrees about Y.
    // Each column has a bottom and top vertex; the strip has no end caps.
    let verticies = vec![
        Vec3::new(1.5, -1.0, 0.0),
        Vec3::new(1.5, 1.0, 0.0),
        Vec3::new(1.3858193, -1.0, 0.57402515),
        Vec3::new(1.3858193, 1.0, 0.57402515),
        Vec3::new(1.0606602, -1.0, 1.0606602),
        Vec3::new(1.0606602, 1.0, 1.0606602),
        Vec3::new(0.57402515, -1.0, 1.3858193),
        Vec3::new(0.57402515, 1.0, 1.3858193),
        Vec3::new(0.0, -1.0, 1.5),
        Vec3::new(0.0, 1.0, 1.5),
    ];
    // Analytic cylinder normals are radial, not the individual face normals.
    let normals = vec![
        Vec3::X,
        Vec3::X,
        Vec3::new(0.9238795, 0.0, 0.38268343).normalize(),
        Vec3::new(0.9238795, 0.0, 0.38268343).normalize(),
        Vec3::new(1.0, 0.0, 1.0).normalize(),
        Vec3::new(1.0, 0.0, 1.0).normalize(),
        Vec3::new(0.38268343, 0.0, 0.9238795).normalize(),
        Vec3::new(0.38268343, 0.0, 0.9238795).normalize(),
        Vec3::Z,
        Vec3::Z,
    ];
    let triangles = vec![
        IndexedTriangle::new([0, 1, 2], [0, 1, 2]),
        IndexedTriangle::new([1, 3, 2], [1, 3, 2]),
        IndexedTriangle::new([2, 3, 4], [2, 3, 4]),
        IndexedTriangle::new([3, 5, 4], [3, 5, 4]),
        IndexedTriangle::new([4, 5, 6], [4, 5, 6]),
        IndexedTriangle::new([5, 7, 6], [5, 7, 6]),
        IndexedTriangle::new([6, 7, 8], [6, 7, 8]),
        IndexedTriangle::new([7, 9, 8], [7, 9, 8]),
    ];
    Polymesh::new(
        verticies,
        normals,
        triangles,
        Transform::identity(),
        Material::new(Vec3::new(0.12, 0.42, 0.65), Vec3::splat(0.3), 40.0),
    )
}

fn demo_scene(mesh: Polymesh) -> Scene {
    let mut scene = Scene::new(Vec3::new(0.025, 0.03, 0.045));
    scene.add_shape(mesh);
    scene.add_light(PointLight::new(
        Vec3::new(-3.0, 5.0, 5.0),
        Vec3::new(1.0, 0.92, 0.82),
        0.9,
    ));
    scene.add_light(PointLight::new(
        Vec3::new(5.0, 1.5, 2.0),
        Vec3::new(0.75, 0.85, 1.0),
        0.35,
    ));
    scene
}

fn demo_camera(target: Vec3, aspect: f32) -> Camera {
    // Keep the fixed view direction, but move back for portrait output.
    let offset = Vec3::new(4.0, 2.5, 5.0) / aspect.min(1.0);
    Camera::new(target + offset, target, Vec3::Y, 38.0, aspect)
}

/// Render the hardcoded indexed meshes into an output directory.
/// Creates the directory if needed and replaces the two demo PNGs if present.
pub fn render_demos(output: &Path, width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 || width.checked_mul(height).is_none() {
        return Err("Demo dimensions must be nonzero and width * height must fit in u32".into());
    }
    std::fs::create_dir_all(output)
        .map_err(|error| format!("Could not create {}: {error}", output.display()))?;

    let aspect = width as f32 / height as f32;
    for (filename, mesh, target) in [
        ("hard_edges.png", pyramid(), Vec3::new(0.0, -0.1, 0.0)),
        (
            "smooth_edges.png",
            smooth_patch(),
            Vec3::new(0.75, 0.0, 0.75),
        ),
    ] {
        let scene = demo_scene(mesh);
        let camera = demo_camera(target, aspect);
        let mut film = Film::new(width, height);
        render_scene(&camera, &mut film, &scene);
        let path = output.join(filename);
        film.save_png(&path)
            .map_err(|error| format!("Could not save {}: {error:?}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ray::Ray, shape::Shape};

    #[test]
    fn pyramid_shares_positions_but_splits_face_normals() {
        let mesh = pyramid();
        assert_eq!(mesh.verticies.len(), 5);
        assert_eq!(mesh.normals.len(), 5);
        assert_eq!(mesh.triangles.len(), 6);
        for (face, triangle) in mesh.triangles[..4].iter().enumerate() {
            assert_eq!(triangle.vertex_indices[1], 4);
            assert_eq!(triangle.normal_indices, [face; 3]);
        }
        assert_eq!(mesh.triangles[4].normal_indices, [4; 3]);
        assert_eq!(mesh.triangles[5].normal_indices, [4; 3]);
    }

    #[test]
    fn pyramid_has_outward_winding_and_flat_hits_on_every_face() {
        let mesh = pyramid();
        for triangle in &mesh.triangles {
            let [a, b, c] = triangle.verticies(&mesh.verticies);
            let geometric_normal = (b - a).cross(c - a).normalize();
            let normal = mesh.normals[triangle.normal_indices[0]];
            assert!((geometric_normal - normal).length() < 1e-5);
            let center = (a + b + c) / 3.0;
            assert!(normal.dot(center) > 0.0);
            let hit = mesh.hit(&Ray::new(center + normal * 2.0, -normal)).unwrap();
            assert!((hit.t - 2.0).abs() < 1e-5);
            assert!((hit.point - center).length() < 1e-5);
            assert!((hit.normal - normal).length() < 1e-5);
        }
        assert!(mesh
            .hit(&Ray::new(Vec3::new(3.0, 0.0, 3.0), Vec3::Y))
            .is_none());
    }

    #[test]
    fn smooth_triangles_share_normal_indices_and_edge_interpolation() {
        let mesh = smooth_patch();
        assert_eq!(mesh.verticies.len(), 10);
        assert_eq!(mesh.normals.len(), 10);
        assert_eq!(mesh.triangles.len(), 8);
        for (position, normal) in mesh.verticies.iter().zip(&mesh.normals) {
            let radial = Vec3::new(position.x, 0.0, position.z).normalize();
            assert!((radial - *normal).length() < 1e-5);
        }
        for pair in mesh.triangles.windows(2) {
            let mut weights = [[0.0; 3]; 2];
            let mut shared = 0;
            for (a, vertex) in pair[0].vertex_indices.iter().enumerate() {
                if let Some(b) = pair[1]
                    .vertex_indices
                    .iter()
                    .position(|other| other == vertex)
                {
                    assert_eq!(pair[0].normal_indices[a], pair[1].normal_indices[b]);
                    weights[0][a] = 0.5;
                    weights[1][b] = 0.5;
                    shared += 1;
                }
            }
            assert_eq!(shared, 2);
            let first = pair[0].interpolated_normal(&mesh.normals, weights[0]);
            let second = pair[1].interpolated_normal(&mesh.normals, weights[1]);
            assert!((first - second).length() < 1e-5);
        }
    }

    #[test]
    fn smooth_patch_has_outward_winding_and_interpolated_hits() {
        let mesh = smooth_patch();
        for triangle in &mesh.triangles {
            let [a, b, c] = triangle.verticies(&mesh.verticies);
            let center = (a + b + c) / 3.0;
            let geometric_normal = (b - a).cross(c - a).normalize();
            let expected = triangle.interpolated_normal(&mesh.normals, [1.0 / 3.0; 3]);
            assert!(geometric_normal.dot(expected) > 0.98);
            assert!((geometric_normal - expected).length() > 0.01);
            let hit = mesh
                .hit(&Ray::new(
                    center + geometric_normal * 2.0,
                    -geometric_normal,
                ))
                .unwrap();
            assert!((hit.t - 2.0).abs() < 1e-5);
            assert!((hit.normal - expected).length() < 1e-5);
        }
    }

    #[test]
    fn both_demos_render_visible_shaded_pixels() {
        for (mesh, target) in [
            (pyramid(), Vec3::new(0.0, -0.1, 0.0)),
            (smooth_patch(), Vec3::new(0.75, 0.0, 0.75)),
        ] {
            let scene = demo_scene(mesh);
            let camera = demo_camera(target, 1.0);
            let mut film = Film::new(24, 24);
            render_scene(&camera, &mut film, &scene);
            let mut visible = 0;
            for y in 0..24 {
                for x in 0..24 {
                    let color = film.get_pixel(x, y);
                    assert!(color.is_finite());
                    if color != scene.background {
                        visible += 1;
                    }
                }
            }
            assert!(visible > 24, "Demo mesh should occupy a visible area");
            assert!(visible < 24 * 24, "Camera should leave a background margin");
        }
    }

    #[test]
    fn rejects_invalid_dimensions_before_creating_output() {
        for (width, height) in [(0, 16), (16, 0), (u32::MAX, 2)] {
            assert!(render_demos(Path::new("unused_mesh_demo_output"), width, height).is_err());
        }
    }
}
