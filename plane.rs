// Erik Thompson, CS116A, Professor Smith
// Assignment 2 - Plane Shape
// The code below shows my implementation of an infinite plane.
// The plane is defined as y = 0 in its local coordinate system.
// -------------------------------------------------------------
use glam::Vec3;

use crate::{
    material::Material,
    ray::Ray,
    shape::{world_intersection, Intersection, Shape, Transform},
};

pub struct Plane {
    pub transform: Transform,
    pub material: Material,
}

impl Plane {
    // Constructor: takes a transform and material and returns a plane.
    pub fn new(transform: Transform, material: Material) -> Self {
        Self {
            transform,
            material,
        }
    }
}

impl Shape for Plane {
    fn hit(&self, ray: &Ray) -> Option<Intersection> {
        // Transform the ray into the plane's local coordinate system first.
        let inverse = self.transform.inverse();
        let origin = inverse.transform_point3(ray.origin());
        let direction = inverse.transform_vector3(ray.direction());
        if direction.y.abs() < 1e-6 {
            return None;
        }
        // Solve the plane equation to find the ray parameter t.
        let t = -origin.y / direction.y;
        if t < 0.0 {
            return None;
        }
        Some(world_intersection(
            ray,
            t,
            Vec3::Y,
            self.transform,
            self.material,
        ))
    }
    fn material(&self) -> Material {
        self.material
    }
    fn transform(&self) -> Transform {
        self.transform
    }
}
