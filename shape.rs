// Erik Thompson, CS116A, Professor Smith
// Assignment 2 - Shape Architecture
// The code below shows my implementation of the common shape structure.
// Each shape stores a transform and implements its own hit method.
// -------------------------------------------------------------
use glam::{Mat4, Quat, Vec3};

use crate::{material::Material, ray::Ray};

#[derive(Clone, Copy, Debug)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self::identity()
    }
}

impl Transform {
    // Return an identity transform with no translation, rotation, or scale.
    pub fn identity() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
    pub fn new(translation: Vec3, rotation: Quat, scale: Vec3) -> Self {
        assert!(scale.x != 0.0 && scale.y != 0.0 && scale.z != 0.0);
        Self {
            translation,
            rotation,
            scale,
        }
    }
    pub fn matrix(&self) -> Mat4 {
        // Build the matrix used to move an object into the scene.
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
    pub fn inverse(&self) -> Mat4 {
        // Build the inverse matrix used to move a ray into object space.
        self.matrix().inverse()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Intersection {
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub material: Material,
    pub color: Vec3,
}

pub trait Shape {
    // Each shape supplies its own hit test implementation.
    fn hit(&self, ray: &Ray) -> Option<Intersection>;
    fn material(&self) -> Material;
    fn transform(&self) -> Transform;
}

pub(crate) fn world_intersection(
    ray: &Ray,
    t: f32,
    local_normal: Vec3,
    transform: Transform,
    material: Material,
) -> Intersection {
    // Transform the local normal back into world space using the inverse transpose matrix.
    let matrix = transform.matrix();
    let normal = matrix
        .inverse()
        .transpose()
        .transform_vector3(local_normal)
        .normalize();
    Intersection {
        t,
        point: ray.eval_point(t),
        normal,
        material,
        color: material.diffuse,
    }
}
