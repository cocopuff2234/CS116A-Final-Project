// Erik Thompson, CS116A, Professor Smith
// Assignment 3 - OBJ Scene
// Builds a lit scene from imported meshes and frames three camera views.
// -------------------------------------------------------------
use std::{error::Error, io, path::PathBuf};

use glam::Vec3;

use crate::{
    camera::Camera,
    material::{Material, PointLight},
    obj::load_obj,
    polymesh::Polymesh,
    scene::Scene,
    shape::Transform,
};

pub struct ObjScene {
    pub scene: Scene,
    pub target: Vec3,
    pub radius: f32,
}

impl ObjScene {
    pub fn load(paths: &[PathBuf]) -> Result<Self, Box<dyn Error>> {
        Self::load_framed(paths, &[])
    }

    pub fn load_framed(paths: &[PathBuf], frame_paths: &[PathBuf]) -> Result<Self, Box<dyn Error>> {
        let mut frame_indices = Vec::new();
        for path in frame_paths {
            let index = paths
                .iter()
                .position(|candidate| candidate == path)
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!(
                            "Framing path {} must also be provided with --obj",
                            path.display()
                        ),
                    )
                })?;
            frame_indices.push(index);
        }
        let colors = [
            Vec3::new(0.65, 0.30, 0.16),
            Vec3::new(0.30, 0.20, 0.12),
            Vec3::new(0.48, 0.52, 0.58),
        ];
        let mut meshes = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let material = Material::new(colors[index % colors.len()], Vec3::splat(0.3), 48.0);
            let mesh = load_obj(path, Transform::identity(), material).map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{}: {error}", path.display()),
                )
            })?;
            println!(
                "Loaded {}: {} vertices, {} normals, {} triangles",
                path.display(),
                mesh.verticies.len(),
                mesh.normals.len(),
                mesh.triangles.len()
            );
            meshes.push(mesh);
        }
        Ok(Self::with_framing(meshes, &frame_indices)?)
    }

    pub fn new(meshes: Vec<Polymesh>) -> Result<Self, io::Error> {
        Self::with_framing(meshes, &[])
    }

    fn with_framing(meshes: Vec<Polymesh>, frame_indices: &[usize]) -> Result<Self, io::Error> {
        let mut minimum = Vec3::splat(f32::INFINITY);
        let mut maximum = Vec3::splat(f32::NEG_INFINITY);
        // Unselected meshes still render and cast shadows, but do not affect framing.
        for (index, mesh) in meshes.iter().enumerate() {
            if !frame_indices.is_empty() && !frame_indices.contains(&index) {
                continue;
            }
            let matrix = mesh.transform.matrix();
            for triangle in &mesh.triangles {
                for position in triangle.verticies(&mesh.verticies) {
                    let world = matrix.transform_point3(position);
                    if !world.is_finite() {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "Mesh contains a nonfinite transformed position",
                        ));
                    }
                    minimum = minimum.min(world);
                    maximum = maximum.max(world);
                }
            }
        }
        let target = minimum * 0.5 + maximum * 0.5;
        let radius = (maximum - target).length();
        if !target.is_finite() || !radius.is_finite() || radius <= 0.0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "OBJ scene must contain triangles with a finite, nonzero extent",
            ));
        }

        let mut scene = Scene::new(Vec3::new(0.025, 0.03, 0.04));
        for mesh in meshes {
            scene.add_shape(mesh);
        }
        for (offset, color, intensity) in [
            (Vec3::new(-3.0, 4.0, -4.0), Vec3::new(1.0, 0.90, 0.80), 1.1),
            (Vec3::new(4.0, 2.0, -2.0), Vec3::new(0.70, 0.82, 1.0), 0.5),
            (Vec3::new(1.0, 3.0, 0.2), Vec3::ONE, 0.8),
        ] {
            scene.add_light(PointLight::new(target + radius * offset, color, intensity));
        }
        Ok(Self {
            scene,
            target,
            radius,
        })
    }

    pub fn cameras(&self, aspect: f32) -> [Camera; 3] {
        let fov = 45.0_f32;
        let vertical_half_angle = (fov * 0.5).to_radians();
        let horizontal_half_angle = (vertical_half_angle.tan() * aspect).atan();
        let distance = self.radius / vertical_half_angle.min(horizontal_half_angle).sin() * 0.72;
        // Shift the composition upward to keep the backdrop's lower edge out of frame.
        let target = self.target + Vec3::Y * self.radius * 0.055;
        [
            Vec3::new(0.4, 0.05, -2.0),
            Vec3::new(-0.5, 0.08, -2.0),
            Vec3::new(0.15, 0.2, -2.0),
        ]
        .map(|offset| {
            Camera::new(
                target + offset.normalize() * distance,
                target,
                Vec3::Y,
                fov,
                aspect,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{film::Film, obj::parse_obj, render::render_scene, shape::Shape};

    fn mesh() -> Polymesh {
        parse_obj(
            "v -1 -1 0\nv 1 -1 0\nv 0 1 0\nvn 0 0 1\nf 1//1 2//1 3//1",
            Transform::identity(),
            Material::matte(Vec3::ONE),
        )
        .unwrap()
    }

    #[test]
    fn builds_lights_and_distinct_cameras() {
        let scene = ObjScene::new(vec![mesh()]).unwrap();
        assert_eq!(scene.scene.shapes.len(), 1);
        assert_eq!(scene.scene.lights.len(), 3);
        assert_eq!(scene.target, Vec3::ZERO);
        let cameras = scene.cameras(4.0 / 3.0);
        assert_ne!(cameras[0].eye(), cameras[1].eye());
        assert_ne!(cameras[1].eye(), cameras[2].eye());
        for camera in cameras {
            assert!(
                (camera.forward()
                    - (scene.target + Vec3::Y * scene.radius * 0.055 - camera.eye()).normalize())
                .length()
                    < 1e-5
            );
        }
    }

    #[test]
    fn bounds_include_mesh_transform() {
        let mut mesh = mesh();
        mesh.transform.translation = Vec3::new(5.0, 2.0, -3.0);
        let scene = ObjScene::new(vec![mesh]).unwrap();
        assert!((scene.target - Vec3::new(5.0, 2.0, -3.0)).length() < 1e-5);
    }

    #[test]
    fn framing_excludes_backdrop_but_keeps_it_in_scene() {
        let subject = mesh();
        let mut backdrop = mesh();
        backdrop.transform.scale = Vec3::splat(100.0);
        backdrop.transform.translation = Vec3::new(0.0, 0.0, 6.0);
        let scene = ObjScene::with_framing(vec![subject, backdrop], &[0]).unwrap();
        assert_eq!(scene.scene.shapes.len(), 2);
        assert_eq!(scene.target, Vec3::ZERO);
        assert!((scene.radius - 2.0_f32.sqrt()).abs() < 1e-5);
        for camera in scene.cameras(4.0 / 3.0) {
            assert!(camera.eye().z < scene.target.z);
        }
    }

    #[test]
    fn framing_path_must_be_an_imported_path() {
        assert!(ObjScene::load_framed(&[], &[PathBuf::from("missing.obj")]).is_err());
    }

    #[test]
    fn rejects_empty_scenes() {
        assert!(ObjScene::new(vec![]).is_err());
    }

    #[test]
    fn imported_mesh_renders_from_all_three_views() {
        let mesh = mesh();
        assert!(mesh.hit(&crate::ray::Ray::new(Vec3::Z, -Vec3::Z)).is_some());
        let scene = ObjScene::new(vec![mesh]).unwrap();
        for camera in scene.cameras(1.0) {
            let mut film = Film::new(8, 8);
            render_scene(&camera, &mut film, &scene.scene);
            let mut shaded_pixels = 0;
            for y in 0..8 {
                for x in 0..8 {
                    let color = film.get_pixel(x, y);
                    assert!(color.is_finite());
                    if color != scene.scene.background {
                        shaded_pixels += 1;
                    }
                }
            }
            assert!(shaded_pixels > 0);
        }
    }
}
