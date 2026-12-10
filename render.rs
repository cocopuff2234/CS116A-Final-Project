// Erik Thompson, CS116A, Professor Smith
// Assignment 2 - Rendering
// The code below shows my updated rendering function.
// It traces camera rays through every pixel in the film.
// -------------------------------------------------------------
use glam::Vec3;

use crate::{camera::Camera, film::Film, material::shade_pixel, scene::Scene, sphere::Sphere};

pub fn render_scene(camera: &Camera, film: &mut Film, scene: &Scene) {
    // Trace one ray through the center of every film pixel.
    for y in 0..film.height() {
        for x in 0..film.width() {
            let s = (x as f32 + 0.5) / film.width() as f32;
            let t = (y as f32 + 0.5) / film.height() as f32;
            let ray = camera.ray(s, t);
            // Shade the closest hit, or use the background if the ray misses.
            let color = scene.hit(&ray).map_or(scene.background, |hit| {
                shade_pixel(&hit, camera.eye(), &scene.lights, |point, light| {
                    scene.is_shadowed(point, light)
                })
            });
            film.set_pixel(x, y, color);
        }
    }
}

pub fn render(camera: &Camera, film: &mut Film, spheres: &[Sphere], background: Vec3) {
    // This function keeps the original Stage 1 sphere-only render interface.
    let mut scene = Scene::new(background);
    for sphere in spheres {
        scene.add_shape(Sphere::new(sphere.center, sphere.radius, sphere.color));
    }
    render_scene(camera, film, &scene);
}
