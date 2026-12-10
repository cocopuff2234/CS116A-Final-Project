// Erik Thompson, CS116A, Professor Smith
// Assignment 3 - Indexed Triangle
// Each triangle references positions and normals stored by a mesh.
// The hit test returns the ray parameter and barycentric weights.
// -------------------------------------------------------------
use glam::Vec3;

use crate::ray::Ray;

#[derive(Debug)]
pub struct TriangleHit {
    pub t: f32,
    pub weights: [f32; 3],
}

pub struct IndexedTriangle {
    pub vertex_indices: [usize; 3],
    pub normal_indices: [usize; 3],
}

impl IndexedTriangle {
    pub fn new(vertex_indices: [usize; 3], normal_indices: [usize; 3]) -> Self {
        Self {
            vertex_indices,
            normal_indices,
        }
    }

    // Retrieves the triangle's three positions from the mesh's vertex array.
    pub fn verticies(&self, positions: &[Vec3]) -> [Vec3; 3] {
        [
            positions[self.vertex_indices[0]],
            positions[self.vertex_indices[1]],
            positions[self.vertex_indices[2]],
        ]
    }

    pub fn normals(&self, vertex_normals: &[Vec3]) -> [Vec3; 3] {
        [
            vertex_normals[self.normal_indices[0]],
            vertex_normals[self.normal_indices[1]],
            vertex_normals[self.normal_indices[2]],
        ]
    }

    // Möller–Trumbore intersection from Lecture 12, slide 10.
    // Weights correspond to the triangle's vertices (a, b, c).
    pub fn hit(&self, ray: &Ray, positions: &[Vec3]) -> Option<TriangleHit> {
        let [a, b, c] = self.verticies(positions);
        let e1 = b - a;
        let e2 = c - a;

        let p = ray.direction().cross(e2);
        let det = e1.dot(p);
        if !det.is_finite() || det.abs() < 1e-8 {
            return None;
        }

        let inv = 1.0 / det;
        let s = ray.origin() - a;
        let beta = s.dot(p) * inv;
        if !beta.is_finite() || beta < 0.0 || beta > 1.0 {
            return None;
        }

        let q = s.cross(e1);
        let gamma = ray.direction().dot(q) * inv;
        if !gamma.is_finite() || gamma < 0.0 || beta + gamma > 1.0 {
            return None;
        }

        let t = e2.dot(q) * inv;
        if !t.is_finite() || t < 0.0 {
            return None;
        }

        Some(TriangleHit {
            t,
            weights: [1.0 - beta - gamma, beta, gamma],
        })
    }

    pub fn interpolated_normal(&self, vertex_normals: &[Vec3], weights: [f32; 3]) -> Vec3 {
        let [a, b, c] = self.normals(vertex_normals);
        (weights[0] * a + weights[1] * b + weights[2] * c).normalize_or_zero()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_hit_returns_distance_and_corner_weights() {
        let positions = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let triangle = IndexedTriangle::new([0, 1, 2], [0, 0, 0]);
        for direction in [Vec3::Z, -Vec3::Z] {
            let ray = Ray::new(Vec3::new(0.25, 0.25, 0.0) - direction, direction);
            let hit = triangle.hit(&ray, &positions).unwrap();
            assert!((hit.t - 1.0).abs() < 1e-5);
            for (actual, expected) in hit.weights.into_iter().zip([0.5, 0.25, 0.25]) {
                assert!((actual - expected).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn triangle_hit_accepts_edges_and_vertices() {
        let positions = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let triangle = IndexedTriangle::new([0, 1, 2], [0, 0, 0]);
        for point in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::new(0.5, 0.5, 0.0)] {
            assert!(triangle.hit(&Ray::new(point + Vec3::Z, -Vec3::Z), &positions).is_some());
        }
    }

    #[test]
    fn triangle_hit_rejects_misses_parallel_rays_and_hits_behind_ray() {
        let positions = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let triangle = IndexedTriangle::new([0, 1, 2], [0, 0, 0]);
        for ray in [
            Ray::new(Vec3::new(0.75, 0.75, 1.0), -Vec3::Z),
            Ray::new(Vec3::new(0.25, 0.25, 1.0), Vec3::X),
            Ray::new(Vec3::new(0.25, 0.25, 1.0), Vec3::Z),
        ] {
            assert!(triangle.hit(&ray, &positions).is_none());
        }
    }

    #[test]
    fn interpolated_normal_uses_independent_normal_indices() {
        let triangle = IndexedTriangle::new([0, 1, 2], [2, 0, 1]);
        let normals = [Vec3::X, Vec3::Y, Vec3::Z];
        let actual = triangle.interpolated_normal(&normals, [0.5, 0.25, 0.25]);
        let expected = Vec3::new(0.25, 0.25, 0.5).normalize();
        assert!((actual - expected).length() < 1e-5);
    }

    #[test]
    fn triangle_hit_rejects_degenerate_triangle() {
        let triangle = IndexedTriangle::new([0, 1, 2], [0, 0, 0]);
        let positions = [Vec3::ZERO, Vec3::X, 2.0 * Vec3::X];
        assert!(triangle.hit(&Ray::new(Vec3::Z, -Vec3::Z), &positions).is_none());
    }
}
