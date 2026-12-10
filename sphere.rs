// Erik Thompson, CS116A, Professor Smith
// Assignment 2 - Sphere Shape
// The code below shows my updated sphere implementation.
// A sphere is intersected in its local unit-sphere coordinates.
// -------------------------------------------------------------
use std::sync::Arc;

use glam::Vec3;

use crate::{
    material::Material,
    ray::Ray,
    shape::{world_intersection, Intersection, Shape, Transform},
    texture::{spherical_uv, Texture},
};

pub struct Sphere {
    pub center: Vec3,
    pub radius: f32,
    pub color: Vec3,
    pub transform: Transform,
    pub material: Material,
    pub texture: Option<Arc<Texture>>,
}

impl Sphere {
    // Constructor: takes a center, radius, and color.
    // This also creates a default material for the sphere.
    pub fn new(center: Vec3, radius: f32, color: Vec3) -> Self {
        assert!(radius > 0.0);
        Self {
            center,
            radius,
            color,
            transform: Transform::new(center, glam::Quat::IDENTITY, Vec3::splat(radius)),
            material: Material::new(color, Vec3::splat(0.35), 32.0),
            texture: None,
        }
    }
    pub fn with_material(transform: Transform, material: Material) -> Self {
        // Constructor used when the material and transform are supplied separately.
        Self {
            center: transform.translation,
            radius: transform.scale.x,
            color: material.diffuse,
            transform,
            material,
            texture: None,
        }
    }
    pub fn with_texture(mut self, texture: Arc<Texture>) -> Self {
        self.texture = Some(texture);
        self
    }
    pub fn intersect(&self, ray: &Ray) -> Option<Intersection> {
        self.hit(ray)
    }
}

impl Shape for Sphere {
    fn hit(&self, ray: &Ray) -> Option<Intersection> {
        // Transform the ray into object space before solving the sphere equation.
        let inverse = self.transform.inverse();
        let origin = inverse.transform_point3(ray.origin());
        let direction = inverse.transform_vector3(ray.direction());
        let a = direction.length_squared();
        let b = 2.0 * origin.dot(direction);
        let c = origin.length_squared() - 1.0;
        // Substitute the ray into the unit sphere equation x^2 + y^2 + z^2 = 1.
        let discriminant = b * b - 4.0 * a * c;
        if discriminant < 0.0 {
            return None;
        }
        let root = discriminant.sqrt();
        let t0 = (-b - root) / (2.0 * a);
        let t1 = (-b + root) / (2.0 * a);
        let t = [t0, t1]
            .into_iter()
            .filter(|t| *t >= 0.0)
            .fold(f32::INFINITY, f32::min);
        if !t.is_finite() {
            return None;
        }
        // Use the nearest nonnegative root and calculate the local normal.
        let local_point = origin + t * direction;
        // Only replace diffuse: specular color and shininess stay unchanged.
        // Object-space coordinates keep the image attached under any transform.
        let mut material = self.material;
        if let Some(texture) = &self.texture {
            material.diffuse = texture.sample(spherical_uv(local_point));
        }
        Some(world_intersection(
            ray,
            t,
            local_point.normalize(),
            self.transform,
            material,
        ))
    }
    fn material(&self) -> Material {
        self.material
    }
    fn transform(&self) -> Transform {
        self.transform
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hit_returns_nearest_point() {
        let s = Sphere::new(Vec3::ZERO, 1.0, Vec3::X);
        let h = s
            .intersect(&Ray::new(Vec3::new(0.0, 0.0, 3.0), -Vec3::Z))
            .unwrap();
        assert!((h.t - 2.0).abs() < 1e-5);
        assert!((h.point - Vec3::new(0.0, 0.0, 1.0)).length() < 1e-5);
    }
    #[test]
    fn texture_stays_in_object_space_and_only_replaces_diffuse() {
        use glam::Quat;
        use image::{Rgb, RgbImage};
        let texture = Arc::new(Texture::from_image(RgbImage::from_fn(4, 3, |x, y| {
            Rgb([(x * 80) as u8, (y * 100) as u8, 32])
        })));
        let material = Material::new(Vec3::ONE, Vec3::splat(0.23), 73.0);
        let transform = Transform::new(
            Vec3::new(3.0, -2.0, 4.0),
            Quat::from_rotation_y(0.7) * Quat::from_rotation_z(0.3),
            Vec3::new(2.0, 1.5, 0.5),
        );
        let sphere = Sphere::with_material(transform, material).with_texture(texture.clone());
        for local in [Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::X] {
            let origin = transform.matrix().transform_point3(local * 3.0);
            let hit = sphere
                .hit(&Ray::new(origin, transform.translation - origin))
                .unwrap();
            let expected = texture.sample(spherical_uv(local));
            assert!((hit.material.diffuse - expected).length() < 1e-4);
            assert!((hit.color - expected).length() < 1e-4);
            assert_eq!(hit.material.specular, material.specular);
            assert_eq!(hit.material.shininess, material.shininess);
            let ambient = crate::material::shade_pixel(&hit, origin, &[], |_, _| false);
            assert!((ambient - expected * 0.04).length() < 1e-5);
        }
    }

    #[test]
    fn miss_returns_none() {
        let s = Sphere::new(Vec3::ZERO, 1.0, Vec3::X);
        assert!(s
            .intersect(&Ray::new(Vec3::new(0.0, 2.0, 3.0), -Vec3::Z))
            .is_none());
    }
}
