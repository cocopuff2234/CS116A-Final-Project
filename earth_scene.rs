//! Textured Earth with a deterministic, emissive starfield.

use std::{path::Path, sync::Arc};

use glam::{Quat, Vec3};

use crate::{
    camera::Camera,
    film::Film,
    material::{Material, PointLight},
    render::render_scene,
    scene::Scene,
    shape::Transform,
    sphere::Sphere,
    texture::Texture,
};

const STAR_COLUMNS: usize = 24;
const STAR_ROWS: usize = 14;
const VERTICAL_FOV: f32 = 36.0;

/// Render to `output/earth.png`.
pub fn render_earth(
    texture_path: &Path,
    output: &Path,
    width: u32,
    height: u32,
) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("Earth render width and height must be nonzero".into());
    }
    // Film currently multiplies dimensions as u32 before allocating its pixels.
    if width.checked_mul(height).is_none() {
        return Err("Earth render dimensions exceed Film's pixel capacity".into());
    }
    let texture = Texture::load(texture_path).map_err(|error| {
        format!(
            "Failed to load Earth texture {}: {error}",
            texture_path.display()
        )
    })?;
    std::fs::create_dir_all(output).map_err(|error| {
        format!(
            "Failed to create output directory {}: {error}",
            output.display()
        )
    })?;

    let (scene, camera) = earth_scene(Arc::new(texture), width as f32 / height as f32);
    let mut film = Film::new(width, height);
    render_scene(&camera, &mut film, &scene);
    let path = output.join("earth.png");
    film.save_png(&path)
        .map_err(|error| format!("Failed to save {}: {error:?}", path.display()))
}

/// create Earth, one point light, and stars on a black background.
pub fn earth_scene(texture: Arc<Texture>, aspect: f32) -> (Scene, Camera) {
    assert!(aspect.is_finite() && aspect > 0.0);

    let half_height = (VERTICAL_FOV.to_radians() * 0.5).tan();
    let limiting_half_angle = (half_height * aspect.min(1.0)).atan();
    let distance = 1.0 / (0.72 * limiting_half_angle.sin());

    // u = .5 - atan2(z, x) / TAU: longitude -.02 * TAU centers Africa/Europe.
    // Near +X with +Y up, screen-right is -Z, so u increases screen-right.
    let longitude = -0.02 * std::f32::consts::TAU;
    let latitude = 12.0_f32.to_radians();
    let outward = Vec3::new(
        latitude.cos() * longitude.cos(),
        latitude.sin(),
        latitude.cos() * longitude.sin(),
    );
    let camera = Camera::new(
        outward * distance,
        Vec3::ZERO,
        Vec3::Y,
        VERTICAL_FOV,
        aspect,
    );

    let rotation = Quat::from_axis_angle(outward, 12.0_f32.to_radians());
    let mut scene = Scene::new(Vec3::ZERO);
    scene.add_shape(
        Sphere::with_material(
            Transform::new(Vec3::ZERO, rotation, Vec3::ONE),
            Material::new(Vec3::ONE, Vec3::splat(0.10), 48.0),
        )
        .with_texture(texture),
    );
    scene.add_light(PointLight::new(
        outward * 7.0 - camera.right() * 4.0 + camera.up() * 5.0,
        Vec3::new(1.0, 0.97, 0.91),
        1.15,
    ));

    let mut state = 0x116a_ea71_u32;
    for row in 0..STAR_ROWS {
        for column in 0..STAR_COLUMNS {
            let s = (column as f32 + 0.12 + 0.76 * random_unit(&mut state)) / STAR_COLUMNS as f32;
            let t = (row as f32 + 0.12 + 0.76 * random_unit(&mut state)) / STAR_ROWS as f32;
            let depth = distance + 6.0 + 4.0 * random_unit(&mut state);
            let center = camera.eye()
                + camera.forward() * depth
                + camera.right() * ((2.0 * s - 1.0) * depth * half_height * aspect)
                + camera.up() * ((1.0 - 2.0 * t) * depth * half_height);

            let size = random_unit(&mut state);
            let radius = depth * half_height * aspect.min(1.0) * (0.0015 + 0.0030 * size * size);
            let brightness = 0.55 + 0.45 * random_unit(&mut state);
            let tint = match (row * STAR_COLUMNS + column) % 7 {
                0 => Vec3::new(0.76, 0.86, 1.0),
                1 => Vec3::new(1.0, 0.88, 0.72),
                _ => Vec3::new(0.95, 0.97, 1.0),
            };
            scene.add_shape(Sphere::with_material(
                Transform::new(center, Quat::IDENTITY, Vec3::splat(radius)),
                Material::emissive(tint * brightness),
            ));
        }
    }
    (scene, camera)
}

fn random_unit(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state >> 8) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{material::shade_pixel, ray::Ray};
    use image::{Rgb, RgbImage};

    fn white_texture() -> Arc<Texture> {
        Arc::new(Texture::from_image(RgbImage::from_pixel(
            8,
            4,
            Rgb([255, 255, 255]),
        )))
    }

    #[test]
    fn geometry_light_and_geographic_orientation() {
        for aspect in [0.5, 1.0, 2.0] {
            let (scene, camera) = earth_scene(white_texture(), aspect);
            assert_eq!(scene.background, Vec3::ZERO);
            assert_eq!(scene.lights.len(), 1);
            assert_eq!(scene.shapes.len(), 1 + STAR_COLUMNS * STAR_ROWS);
            let earth = &scene.shapes[0];
            assert_eq!(earth.transform().translation, Vec3::ZERO);
            assert_eq!(earth.transform().scale, Vec3::ONE);
            let hit = earth.hit(&camera.ray(0.5, 0.5)).unwrap();
            let local = earth
                .transform()
                .inverse()
                .transform_point3(hit.point)
                .normalize();
            let u = (0.5 - local.z.atan2(local.x) / std::f32::consts::TAU).rem_euclid(1.0);
            assert!((u - 0.52).abs() < 1e-4);
            assert!(local.y > 0.0);
            let north = earth.transform().rotation * Vec3::Y;
            assert!(north.dot(camera.up()) > 0.9);
            assert!(north.dot(camera.right()).abs() > 0.1);
            for (s, t) in [(0.0, 0.5), (1.0, 0.5), (0.5, 0.0), (0.5, 1.0)] {
                assert!(earth.hit(&camera.ray(s, t)).is_none());
            }
            let light = scene.lights[0];
            assert!(light.intensity > 0.0);
            assert!(light.position.dot(camera.up()) > 0.0);
            assert!(light.position.dot(camera.right()) < 0.0);
            for star in &scene.shapes[1..] {
                let transform = star.transform();
                assert!(transform.scale.x > 0.0 && transform.scale.x < 1.0);
                assert!(transform.translation.dot(camera.forward()) > 5.0);
                let relative = transform.translation - camera.eye();
                let depth = relative.dot(camera.forward());
                let half_height = (camera.fov().to_radians() * 0.5).tan();
                assert!(relative.dot(camera.right()).abs() < depth * half_height * aspect);
                assert!(relative.dot(camera.up()).abs() < depth * half_height);
            }
        }
    }

    #[test]
    fn texture_longitude_increases_screen_right() {
        for aspect in [0.5, 1.0, 2.0] {
            let (scene, camera) = earth_scene(white_texture(), aspect);
            let earth = &scene.shapes[0];
            let longitude_at = |s| {
                let hit = earth.hit(&camera.ray(s, 0.5)).unwrap();
                let local = earth
                    .transform()
                    .inverse()
                    .transform_point3(hit.point)
                    .normalize();
                (0.5 - local.z.atan2(local.x) / std::f32::consts::TAU).rem_euclid(1.0)
            };
            let center = longitude_at(0.5);
            assert!(longitude_at(0.49) < center, "Left must have smaller u");
            assert!(longitude_at(0.51) > center, "Right must have larger u");
        }
    }

    #[test]
    fn stars_are_deterministic_and_emit_without_lights() {
        let (scene, camera) = earth_scene(white_texture(), 1.5);
        let (repeat, _) = earth_scene(white_texture(), 1.5);
        for (star, other) in scene.shapes[1..].iter().zip(&repeat.shapes[1..]) {
            assert_eq!(star.transform().translation, other.transform().translation);
            assert_eq!(star.transform().scale, other.transform().scale);
            let ray = Ray::new(camera.eye(), star.transform().translation - camera.eye());
            // Intersect the star directly: some are correctly occluded by Earth.
            let hit = star.hit(&ray).unwrap();
            let unlit = shade_pixel(&hit, camera.eye(), &[], |_, _| true);
            let lit = shade_pixel(&hit, camera.eye(), &scene.lights, |_, _| false);
            assert!(unlit.is_finite() && unlit.min_element() > 0.3);
            assert!((lit - unlit).length() < 1e-5);
        }
    }

    #[test]
    fn small_render_preserves_texture_color_variation_on_earth() {
        let texture = Texture::from_image(RgbImage::from_fn(64, 32, |x, y| {
            if (x / 4 + y / 4) % 2 == 0 {
                Rgb([230, 25, 15])
            } else {
                Rgb([15, 40, 230])
            }
        }));
        let (scene, camera) = earth_scene(Arc::new(texture), 1.0);
        let mut film = Film::new(32, 32);
        render_scene(&camera, &mut film, &scene);
        let mut red_pixels = 0;
        let mut blue_pixels = 0;
        for y in 0..film.height() {
            for x in 0..film.width() {
                let color = film.get_pixel(x, y);
                assert!(color.is_finite());
                let ray = camera.ray((x as f32 + 0.5) / 32.0, (y as f32 + 0.5) / 32.0);
                if scene.shapes[0].hit(&ray).is_some() {
                    if color.x > 2.0 * color.z && color.x > 0.03 {
                        red_pixels += 1;
                    }
                    if color.z > 2.0 * color.x && color.z > 0.03 {
                        blue_pixels += 1;
                    }
                }
            }
        }
        assert!(red_pixels > 10, "Earth must show red texture patches");
        assert!(blue_pixels > 10, "Earth must show blue texture patches");
    }

    #[test]
    fn rejects_zero_or_overflowing_dimensions_before_loading() {
        for (width, height) in [(0, 32), (32, 0), (u32::MAX, 2)] {
            let result = render_earth(Path::new("unused.png"), Path::new("unused"), width, height);
            assert!(result.is_err());
        }
    }
}
