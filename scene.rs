// Erik Thompson, CS116A, Professor Smith
// Assignment 2 - Scene
// The code below shows my implementation of the scene structure.
// A scene stores shapes, lights, and the background color.
// -------------------------------------------------------------
use glam::Vec3;

use crate::{
    material::{shadow_ray, PointLight},
    ray::Ray,
    shape::{Intersection, Shape},
};

pub struct Scene {
    pub shapes: Vec<Box<dyn Shape>>,
    pub lights: Vec<PointLight>,
    pub background: Vec3,
}

impl Scene {
    // Constructor: takes a background color and returns an empty scene.
    pub fn new(background: Vec3) -> Self {
        Self {
            shapes: Vec::new(),
            lights: Vec::new(),
            background,
        }
    }
    pub fn add_shape<S: Shape + 'static>(&mut self, shape: S) {
        // Store all of the different shape types using the Shape trait.
        self.shapes.push(Box::new(shape));
    }
    pub fn add_light(&mut self, light: PointLight) {
        self.lights.push(light);
    }
    pub fn hit(&self, ray: &Ray) -> Option<Intersection> {
        // Test every shape and keep the closest intersection found.
        self.shapes
            .iter()
            .filter_map(|shape| shape.hit(ray))
            .min_by(|a, b| a.t.total_cmp(&b.t))
    }
    pub(crate) fn is_occluded(&self, ray: &Ray) -> bool {
        self.shapes
            .iter()
            .any(|shape| shape.hit(ray).is_some_and(|hit| hit.t > 1e-5))
    }
    pub fn is_shadowed(&self, point: Vec3, light_position: Vec3) -> bool {
        // A point is in shadow when another shape is between the point and light.
        let (ray, distance) = shadow_ray(point, light_position);
        self.shapes.iter().any(|shape| {
            shape
                .hit(&ray)
                .is_some_and(|hit| hit.t > 1e-5 && hit.t < distance)
        })
    }
}
