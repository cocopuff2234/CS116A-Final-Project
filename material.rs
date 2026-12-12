// Erik Thompson, CS116A, Professor Smith
// Assignment 2 - Materials and Lighting
use glam::Vec3;

use crate::{ray::Ray, shape::Intersection};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IblSurface {
    Matte,
    Mirror(Vec3),
    Glass { ior: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub diffuse: Vec3,
    pub specular: Vec3,
    pub shininess: f32,
    pub emission: Vec3,
    pub ibl_surface: IblSurface,
}

impl Material {
    pub fn new(diffuse: Vec3, specular: Vec3, shininess: f32) -> Self {
        assert!(shininess >= 0.0);
        Self {
            diffuse,
            specular,
            shininess,
            emission: Vec3::ZERO,
            ibl_surface: IblSurface::Matte,
        }
    }

    /// A visible emitter that does not add a point light.
    pub fn emissive(color: Vec3) -> Self {
        Self {
            emission: color,
            ..Self::matte(Vec3::ZERO)
        }
    }

    pub fn mirror(tint: Vec3) -> Self {
        Self {
            ibl_surface: IblSurface::Mirror(tint),
            ..Self::new(Vec3::ZERO, tint, 128.0)
        }
    }

    /// Clear, untinted dielectric for IBL, with air on the outside.
    /// Panics if `ior` is not finite and strictly positive.
    pub fn glass(ior: f32) -> Self {
        assert!(
            ior.is_finite() && ior > 0.0,
            "glass IOR must be finite and positive"
        );
        Self {
            ibl_surface: IblSurface::Glass { ior },
            ..Self::matte(Vec3::ZERO)
        }
    }

    pub fn matte(diffuse: Vec3) -> Self {
        Self::new(diffuse, Vec3::ZERO, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLight {
    pub position: Vec3,
    pub color: Vec3,
    pub intensity: f32,
}

impl PointLight {
    pub fn new(position: Vec3, color: Vec3, intensity: f32) -> Self {
        Self {
            position,
            color,
            intensity,
        }
    }
}

pub fn shade_pixel<F>(hit: &Intersection, eye: Vec3, lights: &[PointLight], is_shadowed: F) -> Vec3
where
    F: Fn(Vec3, Vec3) -> bool,
{
    // Start with a small ambient contribution so that unlit surfaces remain visible.
    let view = (eye - hit.point).normalize_or_zero();
    let mut color = hit.material.emission + hit.material.diffuse * 0.04;
    if hit.material.diffuse == Vec3::ZERO && hit.material.specular == Vec3::ZERO {
        return color;
    }
    for light in lights {
        if is_shadowed(hit.point + hit.normal * 1e-4, light.position) {
            continue;
        }
        let light_direction = (light.position - hit.point).normalize_or_zero();
        let diffuse_amount = hit.normal.dot(light_direction).max(0.0);
        if diffuse_amount <= 0.0 {
            continue;
        }
        // Blinn-Phong uses the halfway vector between the viewer and the light.
        let half_vector = (light_direction + view).normalize_or_zero();
        let specular_amount = hit
            .normal
            .dot(half_vector)
            .max(0.0)
            .powf(hit.material.shininess);
        let light_color = light.color * light.intensity;
        color += hit.material.diffuse * light_color * diffuse_amount;
        color += hit.material.specular * light_color * specular_amount;
    }
    color
}

pub fn shadow_ray(point: Vec3, light_position: Vec3) -> (Ray, f32) {
    let to_light = light_position - point;
    (Ray::new(point, to_light), to_light.length())
}
