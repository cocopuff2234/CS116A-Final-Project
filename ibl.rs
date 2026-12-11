//! Direct diffuse environment lighting and bounded specular transport.
use std::{f32::consts::TAU, num::NonZeroU32, ops::Range};

use glam::{Quat, Vec3};

use crate::{environment::EnvMap, material::IblSurface, ray::Ray, Camera, Film, Scene};

#[derive(Clone, Copy, Debug)]
pub struct IblSettings {
    pub samples: NonZeroU32,
    pub yaw_radians: f32,
    pub seed: u64,
    /// Optional ground height for a camera-visible shadow over the panorama.
    pub shadow_catcher_y: Option<f32>,
}

pub fn render_ibl(
    camera: &Camera,
    film: &mut Film,
    scene: &Scene,
    env: &EnvMap,
    settings: IblSettings,
) {
    let height = film.height();
    render_ibl_rows(camera, film, scene, env, settings, 0..height);
}

pub(crate) fn render_ibl_rows(
    camera: &Camera,
    film: &mut Film,
    scene: &Scene,
    env: &EnvMap,
    settings: IblSettings,
    rows: Range<u32>,
) {
    // Inverse-rotate the lookup direction to rotate the panorama in the world.
    let rotation = Quat::from_rotation_y(-settings.yaw_radians);
    let environment = |direction| env.sample(rotation * direction);
    let samples = settings.samples.get();
    for y in rows {
        for x in 0..film.width() {
            let index = u64::from(y) * u64::from(film.width()) + u64::from(x);
            let mut rng = Sampler(settings.seed ^ index.wrapping_mul(0x9e3779b97f4a7c15));
            let mut sum = Vec3::ZERO;
            for _ in 0..samples {
                let (dx, dy) = if samples == 1 {
                    (0.5, 0.5)
                } else {
                    (rng.unit(), rng.unit())
                };
                let ray = camera.ray(
                    (x as f32 + dx) / film.width() as f32,
                    (y as f32 + dy) / film.height() as f32,
                );
                sum += trace_ibl(
                    &ray,
                    scene,
                    &environment,
                    &mut rng,
                    4,
                    settings.shadow_catcher_y,
                );
            }
            film.set_pixel(x, y, sum / samples as f32);
        }
    }
}

fn trace_ibl(
    ray: &Ray,
    scene: &Scene,
    environment: &impl Fn(Vec3) -> Vec3,
    rng: &mut Sampler,
    specular_bounces: u32,
    shadow_catcher_y: Option<f32>,
) -> Vec3 {
    let Some(hit) = scene.hit(ray) else {
        let backdrop = environment(ray.direction());
        return shadow_catcher_y.map_or(backdrop, |y| {
            backdrop * shadow_visibility(ray, scene, rng, y)
        });
    };
    let exiting = hit.normal.dot(ray.direction()) > 0.0;
    let normal = if exiting { -hit.normal } else { hit.normal };
    let origin = hit.point + normal * 1e-4;
    let emitted = hit.material.emission;
    match hit.material.ibl_surface {
        IblSurface::Mirror(tint) if specular_bounces > 0 => {
            let incoming = ray.direction();
            let reflected = incoming - 2.0 * incoming.dot(normal) * normal;
            emitted
                + tint
                    * trace_ibl(
                        &Ray::new(origin, reflected),
                        scene,
                        environment,
                        rng,
                        specular_bounces - 1,
                        None,
                    )
        }
        IblSurface::Glass { ior } if specular_bounces > 0 => {
            let incoming = ray.direction();
            let mut trace_branch = |origin, direction| {
                trace_ibl(
                    &Ray::new(origin, direction),
                    scene,
                    environment,
                    rng,
                    specular_bounces - 1,
                    None,
                )
            };
            // The oriented normal points into the incident medium. Reflection
            // stays on that side; transmission starts on the other side.
            let reflected = incoming - 2.0 * incoming.dot(normal) * normal;
            match glass_transmission(incoming, normal, exiting, ior) {
                None => emitted + trace_branch(origin, reflected),
                Some((transmitted, fresnel)) => {
                    let reflected_light = if fresnel > 0.0 {
                        fresnel * trace_branch(origin, reflected)
                    } else {
                        Vec3::ZERO
                    };
                    let transmitted_light = if fresnel < 1.0 {
                        (1.0 - fresnel) * trace_branch(hit.point - normal * 1e-4, transmitted)
                    } else {
                        Vec3::ZERO
                    };
                    emitted + reflected_light + transmitted_light
                }
            }
        }
        IblSurface::Matte if hit.material.diffuse != Vec3::ZERO => {
            let direction = cosine_direction(normal, rng);
            if scene.is_occluded(&Ray::new(origin, direction)) {
                emitted
            } else {
                // The cosine-weighted PDF cancels the Lambertian cosine and 1/pi.
                emitted + hit.material.diffuse * environment(direction)
            }
        }
        _ => emitted,
    }
}

// `normal` faces the incident ray; None denotes total internal reflection.
fn glass_transmission(
    incoming: Vec3,
    normal: Vec3,
    exiting: bool,
    ior: f32,
) -> Option<(Vec3, f32)> {
    if ior == 1.0 {
        return Some((incoming, 0.0));
    }
    let cos_i = (-incoming.dot(normal)).clamp(0.0, 1.0);
    let tangent_i = incoming + cos_i * normal;
    let tangent_t = if exiting {
        tangent_i * ior
    } else {
        tangent_i / ior
    };
    let sin_t_squared = tangent_t.length_squared();
    if sin_t_squared >= 1.0 {
        return None;
    }
    let cos_t = (1.0 - sin_t_squared).sqrt();
    // On the high-to-low transition, use the transmitted angle so Schlick
    // approaches full reflection at the critical angle.
    let cos = if (exiting && ior > 1.0) || (!exiting && ior < 1.0) {
        cos_t
    } else {
        cos_i
    };
    let r0 = ((1.0 - ior) / (1.0 + ior)).powi(2);
    let fresnel = r0 + (1.0 - r0) * (1.0 - cos).powi(5);
    Some((tangent_t - cos_t * normal, fresnel))
}

fn shadow_visibility(ray: &Ray, scene: &Scene, rng: &mut Sampler, y: f32) -> f32 {
    if ray.direction().y >= -1e-6 || ray.origin().y <= y {
        return 1.0;
    }
    let t = (y - ray.origin().y) / ray.direction().y;
    let point = ray.eval_point(t) + Vec3::Y * 1e-4;
    let hemisphere = cosine_direction(Vec3::Y, rng);
    // Mix broad occlusion with near-vertical rays so the contact stays visible
    // against bright photographed floors. This is a compositing shadow, not GI.
    let direction = if rng.unit() < 0.6 {
        hemisphere.lerp(Vec3::Y, 0.65)
    } else {
        hemisphere
    };
    if scene.is_occluded(&Ray::new(point, direction)) {
        0.08
    } else {
        1.0
    }
}

fn cosine_direction(normal: Vec3, rng: &mut Sampler) -> Vec3 {
    let u = rng.unit();
    let angle = TAU * rng.unit();
    let (sin, cos) = angle.sin_cos();
    let tangent = if normal.y.abs() < 0.99 {
        Vec3::Y
    } else {
        Vec3::X
    }
    .cross(normal)
    .normalize();
    let bitangent = normal.cross(tangent);
    u.sqrt() * (tangent * cos + bitangent * sin) + (1.0 - u).sqrt() * normal
}

struct Sampler(u64);

impl Sampler {
    fn unit(&mut self) -> f32 {
        // SplitMix64 keeps neighboring pixels decorrelated and avoids a new dependency.
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        let z = z ^ (z >> 31);
        (z >> 40) as f32 * (1.0 / 16_777_216.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Material, Plane, Sphere, Transform};

    #[test]
    fn rendering_rows_separately_matches_the_full_frame() {
        let env = EnvMap::new(1, 1, vec![Vec3::ONE]).unwrap();
        let mut scene = Scene::new(Vec3::ZERO);
        scene.add_shape(Plane::new(
            Transform::identity(),
            Material::matte(Vec3::splat(0.5)),
        ));
        let camera = Camera::new(Vec3::new(0.0, 1.0, 2.0), Vec3::Y, Vec3::Y, 60.0, 1.0);
        let settings = IblSettings {
            samples: NonZeroU32::new(4).unwrap(),
            yaw_radians: 0.0,
            seed: 7,
            shadow_catcher_y: None,
        };
        let mut full = Film::new(5, 5);
        let mut split = Film::new(5, 5);
        render_ibl(&camera, &mut full, &scene, &env, settings);
        render_ibl_rows(&camera, &mut split, &scene, &env, settings, 3..5);
        render_ibl_rows(&camera, &mut split, &scene, &env, settings, 0..3);
        for y in 0..5 {
            for x in 0..5 {
                assert_eq!(split.get_pixel(x, y), full.get_pixel(x, y));
            }
        }
    }

    #[test]
    fn constant_environment_lights_diffuse_surface() {
        let env = Vec3::new(4.0, 2.0, 0.5);
        let albedo = Vec3::new(0.25, 0.2, 0.75);
        let mut scene = Scene::new(Vec3::ZERO);
        scene.add_shape(Plane::new(Transform::identity(), Material::matte(albedo)));
        let ray = Ray::new(Vec3::Y, -Vec3::Y);
        assert_eq!(
            trace_ibl(&ray, &scene, &|_| env, &mut Sampler(0), 4, None),
            env * albedo
        );
    }

    #[test]
    fn blocked_diffuse_ray_contributes_no_environment_light() {
        let mut scene = Scene::new(Vec3::ZERO);
        scene.add_shape(Plane::new(
            Transform::identity(),
            Material::matte(Vec3::ONE),
        ));
        scene.add_shape(Plane::new(
            Transform {
                translation: Vec3::Y * 2.0,
                ..Transform::identity()
            },
            Material::matte(Vec3::ONE),
        ));
        let ray = Ray::new(Vec3::Y, -Vec3::Y);
        assert_eq!(
            trace_ibl(&ray, &scene, &|_| Vec3::ONE, &mut Sampler(0), 4, None),
            Vec3::ZERO
        );
    }

    #[test]
    fn catcher_darkens_only_occluded_ground() {
        let mut scene = Scene::new(Vec3::ZERO);
        let down = Ray::new(Vec3::Y, -Vec3::Y);
        let up = Ray::new(Vec3::Y, Vec3::Y);
        assert_eq!(shadow_visibility(&down, &scene, &mut Sampler(0), 0.0), 1.0);
        scene.add_shape(Plane::new(
            Transform {
                translation: Vec3::Y * 2.0,
                ..Transform::identity()
            },
            Material::matte(Vec3::ONE),
        ));
        assert_eq!(shadow_visibility(&down, &scene, &mut Sampler(0), 0.0), 0.08);
        assert_eq!(shadow_visibility(&up, &scene, &mut Sampler(0), 0.0), 1.0);
    }

    #[test]
    fn glass_blends_reflection_and_transmission_at_normal_incidence() {
        let mut scene = Scene::new(Vec3::ZERO);
        scene.add_shape(Plane::new(Transform::identity(), Material::glass(1.5)));
        let ray = Ray::new(Vec3::Y, -Vec3::Y);
        let lookup = |d: Vec3| if d.y > 0.0 { Vec3::X } else { Vec3::Z };
        let color = trace_ibl(&ray, &scene, &lookup, &mut Sampler(0), 4, None);
        assert!(color.abs_diff_eq(Vec3::new(0.04, 0.0, 0.96), 1e-6));
    }

    #[test]
    fn glass_refraction_bends_toward_normal_on_entry_and_away_on_exit() {
        let air = Vec3::new(0.6, -0.8, 0.0);
        let expected_glass = Vec3::new(0.4, -0.84_f32.sqrt(), 0.0);
        let (in_glass, entry_fresnel) = glass_transmission(air, Vec3::Y, false, 1.5).unwrap();
        assert!(in_glass.abs_diff_eq(expected_glass, 1e-6));

        // Reverse the transmitted ray: glass-to-air refraction retraces it.
        let (back_in_air, exit_fresnel) =
            glass_transmission(-in_glass, -Vec3::Y, true, 1.5).unwrap();
        assert!(back_in_air.abs_diff_eq(-air, 1e-6));
        assert!((entry_fresnel - exit_fresnel).abs() < 1e-6);
        assert!(entry_fresnel > 0.04);
    }

    #[test]
    fn glass_above_critical_angle_only_reflects() {
        let mut scene = Scene::new(Vec3::ZERO);
        scene.add_shape(Plane::new(Transform::identity(), Material::glass(1.5)));
        let ray = Ray::new(-Vec3::Y, Vec3::new(0.8, 0.6, 0.0));
        let lookup = |d: Vec3| if d.y < 0.0 { Vec3::X } else { Vec3::Z };
        assert_eq!(
            trace_ibl(&ray, &scene, &lookup, &mut Sampler(0), 4, None),
            Vec3::X,
        );
    }

    #[test]
    fn glass_sphere_transmits_through_both_interfaces() {
        let mut scene = Scene::new(Vec3::ZERO);
        scene.add_shape(Sphere::with_material(
            Transform::identity(),
            Material::glass(1.5),
        ));
        let ray = Ray::new(2.0 * Vec3::Z, -Vec3::Z);
        let lookup = |d: Vec3| if d.z < 0.0 { Vec3::X } else { Vec3::ZERO };
        let color = trace_ibl(&ray, &scene, &lookup, &mut Sampler(0), 2, None);
        assert!(color.abs_diff_eq(Vec3::X * 0.96_f32.powi(2), 1e-6));
    }

    #[test]
    fn trapped_glass_ray_stops_at_bounce_limit() {
        let mut scene = Scene::new(Vec3::ZERO);
        scene.add_shape(Sphere::with_material(
            Transform::identity(),
            Material::glass(1.5),
        ));
        let ray = Ray::new(Vec3::Y * 0.8, Vec3::X);
        assert_eq!(
            trace_ibl(&ray, &scene, &|_| Vec3::ONE, &mut Sampler(0), 4, None),
            Vec3::ZERO,
        );
    }

    #[test]
    fn mirror_and_camera_misses_share_direction_lookup() {
        let mut scene = Scene::new(Vec3::ZERO);
        scene.add_shape(Plane::new(
            Transform::identity(),
            Material::mirror(Vec3::splat(0.5)),
        ));
        let lookup = |d: Vec3| Vec3::Y * d.y.max(0.0) * 4.0;
        let mut rng = Sampler(0);
        let miss = trace_ibl(
            &Ray::new(Vec3::Y, Vec3::Y),
            &scene,
            &lookup,
            &mut rng,
            4,
            None,
        );
        let mirror = trace_ibl(
            &Ray::new(Vec3::Y, -Vec3::Y),
            &scene,
            &lookup,
            &mut rng,
            4,
            None,
        );
        assert_eq!(miss, Vec3::Y * 4.0);
        assert_eq!(mirror, miss * 0.5);
    }
}
