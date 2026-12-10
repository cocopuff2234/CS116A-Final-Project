// Erik Thompson, CS116A, Professor Smith
// Assignment 1 - Rays
// The code below shows my implementation of the ray struct,
// including a constructor, accessor methods, and methods for
// transformations and evaluating at a point. Also included are
// 5 test functions to ensure the code works as intended.
// -------------------------------------------------------------
// First, import the library needed to implement struct members
// and associated functions.
use glam::{Mat4, Vec3};

// Define struct, ray, along with members origin and direction,
// both of which are of the type Vec3.
pub struct Ray {
    origin: Vec3,
    direction: Vec3,
}

// IMPLement functionality for ray. Constructor, accessor, and
// functionality methods.
impl Ray {
    // Constructor, new: takes two Vec3's: origin & direction
    // and returns an instance of itself.
    pub fn new(origin: Vec3, direction: Vec3) -> Self {
        Self {
            origin,
            direction: direction.normalize(),
        }
    }

    // Accessor for origin, takes a ray and returns its origin.
    pub fn origin(&self) -> Vec3 {
        self.origin
    }

    // Accessor for origin, take a ray and returns its direction.
    pub fn direction(&self) -> Vec3 {
        self.direction
    }

    // eval_point: takes a ray and applies the parametric equation:
    // P(t) = origin + t * direction, to track the point as a function
    // of time.
    pub fn eval_point(&self, t: f32) -> Vec3 {
        self.origin + t * self.direction
    }

    // transform: takes a ray and a 4x4 matrix to transform its position
    // and direction. transform_point3 and transform_vector3 are
    // methods from the library used to computed the transformation.
    pub fn transform(&self, matrix: Mat4) -> Ray {
        Ray {
            origin: matrix.transform_point3(self.origin),
            direction: matrix.transform_vector3(self.direction).normalize(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};

    #[test]
    fn create_ray() {
        let ray = Ray::new(Vec3::ZERO, Vec3::X);

        assert_eq!(ray.origin(), Vec3::ZERO);
        assert_eq!(ray.direction(), Vec3::X);
    }

    #[test]
    fn access_origin() {
        let origin = Vec3::new(6.0, 2.0, 1.0);
        let ray = Ray::new(origin, Vec3::X);

        assert_eq!(ray.origin(), origin);
    }

    #[test]
    fn access_direction() {
        let direction = Vec3::new(1.0, 2.0, 3.0);
        let ray = Ray::new(Vec3::ZERO, direction);

        assert_eq!(ray.direction(), direction.normalize());
    }

    #[test]
    fn test_point() {
        let ray = Ray::new(Vec3::ZERO, Vec3::X);

        assert_eq!(ray.eval_point(6.0), Vec3::new(6.0, 0.0, 0.0));
    }

    #[test]
    fn test_transform() {
        let ray = Ray::new(Vec3::ZERO, Vec3::X);
        let matrix = Mat4::from_translation(Vec3::new(4.0, 5.0, 6.0));

        let transformed = ray.transform(matrix);

        assert_eq!(transformed.origin(), Vec3::new(4.0, 5.0, 6.0));
        assert_eq!(transformed.direction(), Vec3::X);
    }
}
