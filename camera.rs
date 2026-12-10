// Erik Thompson, CS116A, Professor Smith
// Assignment 1 - Ray Tracer
// The code below shows my implementation of the camera struct,
// including a constructor and accessor methods.
// -------------------------------------------------------------
// first, import necessary libraries
use crate::ray::Ray;
use glam::Vec3;

// Implement the camera struct, defining eye, forward, up, right,
// aspect_ratio, fov, half_width, and half_height as members.
pub struct Camera {
    eye: Vec3,
    forward: Vec3,
    up: Vec3,
    right: Vec3,
    aspect_ratio: f32,
    fov: f32,
    half_width: f32,
    half_height: f32,
}

impl Camera {
    // Constructor: takes eye, target, up, fov, and aspect_ratio
    // as parameters and returns an instance of itself.
    pub fn new(eye: Vec3, target: Vec3, up_hint: Vec3, fov: f32, aspect_ratio: f32) -> Self {
        assert!(aspect_ratio > 0.0 && fov > 0.0 && fov < 180.0);

        let forward = (target - eye).normalize();
        let right = forward.cross(up_hint).normalize();
        let up = right.cross(forward).normalize();

        let half_height = (fov.to_radians() * 0.5).tan();
        let half_width = aspect_ratio * half_height;

        Self {
            eye,
            forward,
            up,
            right,
            aspect_ratio,
            fov,
            half_width,
            half_height,
        }
    }

    // Generate a camera ray from normalized viewplane coordinates.
    pub fn ray(&self, s: f32, t: f32) -> Ray {
        let x = (2.0 * s - 1.0) * self.half_width;
        let y = (1.0 - 2.0 * t) * self.half_height;

        Ray::new(self.eye, self.forward + x * self.right + y * self.up)
    }

    // Accessor for eye
    pub fn eye(&self) -> Vec3 {
        self.eye
    }

    // Accessor for forward
    pub fn forward(&self) -> Vec3 {
        self.forward
    }

    // Accessor for up
    pub fn up(&self) -> Vec3 {
        self.up
    }

    // Accessor for right
    pub fn right(&self) -> Vec3 {
        self.right
    }

    // Accessor for aspect_ratio
    pub fn aspect_ratio(&self) -> f32 {
        self.aspect_ratio
    }

    // Accessor for fov
    pub fn fov(&self) -> f32 {
        self.fov
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_ray_points_at_target() {
        let camera = Camera::new(Vec3::ZERO, -Vec3::Z, Vec3::Y, 90.0, 1.0);

        assert!((camera.ray(0.5, 0.5).direction() + Vec3::Z).length() < 1e-5);
    }

    #[test]
    fn corners_have_expected_directions() {
        let camera = Camera::new(Vec3::ZERO, -Vec3::Z, Vec3::Y, 90.0, 1.0);

        let top_left = Vec3::new(-1.0, 1.0, -1.0).normalize();
        let bottom_right = Vec3::new(1.0, -1.0, -1.0).normalize();

        assert!((camera.ray(0.0, 0.0).direction() - top_left).length() < 1e-5);

        assert!((camera.ray(1.0, 1.0).direction() - bottom_right).length() < 1e-5);
    }
}
