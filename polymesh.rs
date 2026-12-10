// Erik Thompson, CS116A, Professor Smith
// Assignment 3 - Indexed Mesh
// A polymesh owns the position, normal, and indexed triangle arrays.
// The mesh tests every triangle and returns the nearest intersection.
// -------------------------------------------------------------
use glam::Vec3;

use crate::{
    indexed_triangle::{IndexedTriangle, TriangleHit},
    material::Material,
    ray::Ray,
    shape::{world_intersection, Intersection, Shape, Transform},
};

pub struct Polymesh {
    pub verticies: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub triangles: Vec<IndexedTriangle>,
    pub transform: Transform,
    pub material: Material,
}

impl Polymesh {
    pub fn new(
        verticies: Vec<Vec3>,
        normals: Vec<Vec3>,
        triangles: Vec<IndexedTriangle>,
        transform: Transform,
        material: Material,
    ) -> Self {
        for triangle in &triangles {
            assert!(
                triangle.vertex_indices.iter().all(|&index| index < verticies.len()),
                "Triangle references an out-of-range vertex index"
            );
            assert!(
                triangle.normal_indices.iter().all(|&index| index < normals.len()),
                "Triangle references an out-of-range normal index"
            );
        }
        Self {
            verticies,
            normals,
            triangles,
            transform,
            material,
        }
    }
}

impl Shape for Polymesh {
    fn hit(&self, ray: &Ray) -> Option<Intersection> {
        let inverse = self.transform.inverse();
        let origin = inverse.transform_point3(ray.origin());
        let direction = inverse.transform_vector3(ray.direction());
        let direction_length = direction.length();
        if !direction_length.is_finite() || direction_length <= 0.0 {
            return None;
        }
        let local_ray = Ray::new(origin, direction);

        let mut closest: Option<(&IndexedTriangle, TriangleHit)> = None;
        for triangle in &self.triangles {
            if let Some(hit) = triangle.hit(&local_ray, &self.verticies) {
                if closest.as_ref().map_or(true, |(_, best)| hit.t < best.t) {
                    closest = Some((triangle, hit));
                }
            }
        }

        let (triangle, hit) = closest?;
        let mut local_normal = triangle.interpolated_normal(&self.normals, hit.weights);
        // Opposing or zero vertex normals can cancel; use the geometric normal instead.
        if local_normal == Vec3::ZERO {
            let [a, b, c] = triangle.verticies(&self.verticies);
            local_normal = (b - a).cross(c - a).normalize();
        }

        // Ray::new normalizes the local direction, so convert local t back to world t.
        let t = hit.t / direction_length;
        if !t.is_finite() {
            return None;
        }
        Some(world_intersection(
            ray,
            t,
            local_normal,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_hit_keeps_nearest_triangle_and_its_normal() {
        let mesh = Polymesh::new(
            vec![
                Vec3::ZERO, Vec3::X, Vec3::Y,
                Vec3::Z, Vec3::X + Vec3::Z, Vec3::Y + Vec3::Z,
            ],
            vec![Vec3::Z, Vec3::new(0.0, 1.0, 1.0).normalize()],
            vec![
                IndexedTriangle::new([0, 1, 2], [0, 0, 0]),
                IndexedTriangle::new([3, 4, 5], [1, 1, 1]),
            ],
            Transform::identity(),
            Material::matte(Vec3::X),
        );
        let ray = Ray::new(Vec3::new(0.25, 0.25, 3.0), -Vec3::Z);
        let hit = mesh.hit(&ray).unwrap();
        assert!((hit.t - 2.0).abs() < 1e-5);
        assert!((hit.normal - mesh.normals[1]).length() < 1e-5);
        assert_eq!(hit.material, mesh.material);
        assert!(mesh.hit(&Ray::new(Vec3::new(2.0, 2.0, 3.0), -Vec3::Z)).is_none());
    }

    #[test]
    fn scaled_mesh_preserves_world_hit_distance_and_normal() {
        let transform = Transform::new(
            Vec3::new(1.0, 2.0, 3.0),
            glam::Quat::from_rotation_y(0.4),
            Vec3::new(2.0, 3.0, 4.0),
        );
        let local_normal = Vec3::new(1.0, 0.0, 1.0).normalize();
        let mesh = Polymesh::new(
            vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            vec![local_normal],
            vec![IndexedTriangle::new([0, 1, 2], [0, 0, 0])],
            transform,
            Material::matte(Vec3::ONE),
        );
        let matrix = transform.matrix();
        let point = matrix.transform_point3(Vec3::new(0.25, 0.25, 0.0));
        let direction = matrix.transform_vector3(Vec3::new(0.2, 0.1, -1.0)).normalize();
        let ray = Ray::new(point - 5.0 * direction, direction);
        let hit = mesh.hit(&ray).unwrap();
        assert!((hit.t - 5.0).abs() < 1e-5);
        assert!((hit.point - point).length() < 1e-5);
        let expected_normal = matrix.inverse().transpose()
            .transform_vector3(local_normal).normalize();
        assert!((hit.normal - expected_normal).length() < 1e-5);
    }

    #[test]
    fn empty_mesh_misses() {
        let mesh = Polymesh::new(
            vec![], vec![], vec![], Transform::identity(), Material::matte(Vec3::ONE),
        );
        assert!(mesh.hit(&Ray::new(Vec3::Z, -Vec3::Z)).is_none());
    }

    #[test]
    #[should_panic(expected = "out-of-range vertex index")]
    fn constructor_rejects_invalid_vertex_indices() {
        Polymesh::new(
            vec![Vec3::ZERO],
            vec![Vec3::Z],
            vec![IndexedTriangle::new([0, 1, 2], [0, 0, 0])],
            Transform::identity(),
            Material::matte(Vec3::ONE),
        );
    }

    #[test]
    #[should_panic(expected = "out-of-range normal index")]
    fn constructor_rejects_invalid_normal_indices() {
        Polymesh::new(
            vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            vec![],
            vec![IndexedTriangle::new([0, 1, 2], [0, 0, 0])],
            Transform::identity(),
            Material::matte(Vec3::ONE),
        );
    }
}
