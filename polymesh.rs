// Erik Thompson, CS116A, Professor Smith
// Assignment 3 - Indexed Mesh
// A polymesh owns the position, normal, and indexed triangle arrays.
// An object-space BVH accelerates nearest-hit queries.
// -------------------------------------------------------------
use glam::{Vec2, Vec3};

use crate::{
    indexed_triangle::{IndexedTriangle, TriangleHit},
    material::Material,
    obj_material::ObjSurface,
    ray::Ray,
    shape::{world_intersection, Intersection, Shape, Transform},
};

const LEAF_SIZE: usize = 8;
const ROUNDING_MARGIN: f64 = 4.0 * f32::EPSILON as f64;

#[derive(Clone, Copy)]
struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    fn entry(self, ray: &SlabRay, limit: f32) -> Option<f64> {
        let mut entry = 0.0_f64;
        let mut exit = f64::from(limit);
        for axis in 0..3 {
            let min = f64::from(self.min[axis]);
            let max = f64::from(self.max[axis]);
            let origin = ray.origin[axis];
            let inverse = ray.inverse[axis];
            if inverse.is_infinite() {
                // A zero direction (including -0) is parallel to this slab.
                if origin < min || origin > max {
                    return None;
                }
                continue;
            }
            let a = (min - origin) * inverse;
            let b = (max - origin) * inverse;
            let near = a.min(b);
            let far = a.max(b);
            // Widen the interval slightly for the f32 triangle test. In particular,
            // a rounded edge hit or an equal-distance hit must not be pruned.
            entry = entry.max(near - near.abs() * ROUNDING_MARGIN);
            exit = exit.min(far + far.abs() * ROUNDING_MARGIN);
            if entry > exit {
                return None;
            }
        }
        Some(entry)
    }
}

struct SlabRay {
    origin: [f64; 3],
    inverse: [f64; 3],
}

struct BuildTriangle {
    bounds: Bounds,
    center: Vec3,
    index: u32,
}

struct BvhNode {
    bounds: Bounds,
    // In a leaf, first/count describe a range of triangle indices. In a branch,
    // count is zero; the left child follows this node and first is the right child.
    first: u32,
    count: u32,
}

struct Bvh {
    nodes: Box<[BvhNode]>,
    indices: Box<[u32]>,
}

impl Bvh {
    fn new(vertices: &[Vec3], triangles: &[IndexedTriangle]) -> Self {
        assert!(
            u32::try_from(triangles.len()).is_ok(),
            "Too many mesh triangles"
        );
        let mut items: Vec<_> = triangles
            .iter()
            .enumerate()
            .filter_map(|(index, triangle)| {
                let [a, b, c] = triangle.verticies(vertices);
                // Non-finite vertices cannot produce a hit in IndexedTriangle::hit.
                if !a.is_finite() || !b.is_finite() || !c.is_finite() {
                    return None;
                }
                let bounds = Bounds {
                    min: a.min(b).min(c),
                    max: a.max(b).max(c),
                };
                let center = bounds.min * 0.5 + bounds.max * 0.5;
                let pad = bounds.min.abs().max(bounds.max.abs()) * ROUNDING_MARGIN as f32;
                Some(BuildTriangle {
                    bounds: Bounds {
                        min: (bounds.min - pad).max(Vec3::splat(f32::MIN)),
                        max: (bounds.max + pad).min(Vec3::splat(f32::MAX)),
                    },
                    center,
                    index: index as u32,
                })
            })
            .collect();
        let mut nodes = Vec::new();
        if !items.is_empty() {
            Self::build(&mut nodes, &mut items, 0);
        }
        Self {
            nodes: nodes.into_boxed_slice(),
            indices: items.into_iter().map(|item| item.index).collect(),
        }
    }

    fn build(nodes: &mut Vec<BvhNode>, items: &mut [BuildTriangle], first: u32) {
        let mut bounds = items[0].bounds;
        let mut center_min = items[0].center;
        let mut center_max = center_min;
        for item in &items[1..] {
            bounds = bounds.union(item.bounds);
            center_min = center_min.min(item.center);
            center_max = center_max.max(item.center);
        }
        let node = nodes.len();
        nodes.push(BvhNode {
            bounds,
            first,
            count: items.len() as u32,
        });
        if items.len() <= LEAF_SIZE {
            return;
        }

        let extent = center_max - center_min;
        let axis = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };
        let mid = items.len() / 2;
        // A median split keeps recursion bounded even for identical centers.
        items.select_nth_unstable_by(mid, |a, b| {
            a.center[axis]
                .total_cmp(&b.center[axis])
                .then_with(|| a.index.cmp(&b.index))
        });
        let (left, right) = items.split_at_mut(mid);
        Self::build(nodes, left, first);
        nodes[node].first = nodes.len() as u32;
        nodes[node].count = 0;
        Self::build(nodes, right, first + mid as u32);
    }
}

pub(crate) struct FaceSurface {
    pub surface: usize,
    pub uv: Option<[Vec2; 3]>,
}

pub struct Polymesh {
    // Positions and topology must stay fixed after construction to keep the BVH valid.
    pub(crate) verticies: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub(crate) triangles: Vec<IndexedTriangle>,
    pub transform: Transform,
    pub material: Material,
    bvh: Bvh,
    surfaces: Vec<ObjSurface>,
    face_surfaces: Vec<Option<FaceSurface>>,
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
                triangle
                    .vertex_indices
                    .iter()
                    .all(|&index| index < verticies.len()),
                "Triangle references an out-of-range vertex index"
            );
            assert!(
                triangle
                    .normal_indices
                    .iter()
                    .all(|&index| index < normals.len()),
                "Triangle references an out-of-range normal index"
            );
        }
        let bvh = Bvh::new(&verticies, &triangles);
        Self {
            verticies,
            normals,
            triangles,
            transform,
            material,
            bvh,
            surfaces: Vec::new(),
            face_surfaces: Vec::new(),
        }
    }

    pub fn verticies(&self) -> &[Vec3] {
        &self.verticies
    }

    pub fn triangles(&self) -> &[IndexedTriangle] {
        &self.triangles
    }

    pub(crate) fn set_surfaces(
        &mut self,
        surfaces: Vec<ObjSurface>,
        faces: Vec<Option<FaceSurface>>,
    ) {
        debug_assert_eq!(faces.len(), self.triangles.len());
        self.surfaces = surfaces;
        self.face_surfaces = faces;
    }

    fn sample_material(&self, index: usize, weights: [f32; 3]) -> Option<Material> {
        let Some(Some(face)) = self.face_surfaces.get(index) else {
            return Some(self.material);
        };
        let uv = face
            .uv
            .map(|[a, b, c]| a * weights[0] + b * weights[1] + c * weights[2]);
        self.surfaces[face.surface].sample(uv)
    }

    fn closest_triangle(&self, ray: &Ray) -> Option<(usize, TriangleHit)> {
        let root = self.bvh.nodes.first()?;
        if !ray.origin().is_finite() || !ray.direction().is_finite() {
            return None;
        }
        let slabs = SlabRay {
            origin: ray.origin().to_array().map(f64::from),
            inverse: ray.direction().to_array().map(|d| f64::from(d).recip()),
        };
        root.bounds.entry(&slabs, f32::INFINITY)?;
        let mut closest = None;
        self.visit(0, ray, &slabs, &mut closest);
        closest
    }

    fn visit(
        &self,
        node_index: usize,
        ray: &Ray,
        slabs: &SlabRay,
        closest: &mut Option<(usize, TriangleHit)>,
    ) {
        let node = &self.bvh.nodes[node_index];
        if node.count != 0 {
            let first = node.first as usize;
            for &index in &self.bvh.indices[first..first + node.count as usize] {
                let index = index as usize;
                if let Some(hit) = self.triangles[index].hit(ray, &self.verticies) {
                    if closest.as_ref().map_or(true, |(best_index, best)| {
                        hit.t < best.t || (hit.t == best.t && index < *best_index)
                    }) && self.sample_material(index, hit.weights).is_some()
                    {
                        *closest = Some((index, hit));
                    }
                }
            }
            return;
        }

        let left = node_index + 1;
        let right = node.first as usize;
        let limit = closest.as_ref().map_or(f32::INFINITY, |(_, hit)| hit.t);
        let left_entry = self.bvh.nodes[left].bounds.entry(slabs, limit);
        let right_entry = self.bvh.nodes[right].bounds.entry(slabs, limit);
        let (near, far, far_entry) = match (left_entry, right_entry) {
            (Some(a), Some(b)) if a <= b => (left, right, b),
            (Some(a), Some(_)) => (right, left, a),
            (Some(_), None) => return self.visit(left, ray, slabs, closest),
            (None, Some(_)) => return self.visit(right, ray, slabs, closest),
            (None, None) => return,
        };
        self.visit(near, ray, slabs, closest);
        let limit = closest.as_ref().map_or(f32::INFINITY, |(_, hit)| hit.t);
        if far_entry <= f64::from(limit) {
            self.visit(far, ray, slabs, closest);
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

        let (index, hit) = self.closest_triangle(&local_ray)?;
        let triangle = &self.triangles[index];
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
            self.sample_material(index, hit.weights)?,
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
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::X + Vec3::Z,
                Vec3::Y + Vec3::Z,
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
        assert!(mesh
            .hit(&Ray::new(Vec3::new(2.0, 2.0, 3.0), -Vec3::Z))
            .is_none());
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
        let direction = matrix
            .transform_vector3(Vec3::new(0.2, 0.1, -1.0))
            .normalize();
        let ray = Ray::new(point - 5.0 * direction, direction);
        let hit = mesh.hit(&ray).unwrap();
        assert!((hit.t - 5.0).abs() < 1e-5);
        assert!((hit.point - point).length() < 1e-5);
        let expected_normal = matrix
            .inverse()
            .transpose()
            .transform_vector3(local_normal)
            .normalize();
        assert!((hit.normal - expected_normal).length() < 1e-5);
    }

    #[test]
    fn shared_edge_tie_across_leaves_keeps_earliest_triangle() {
        let mut triangles = vec![IndexedTriangle::new([0, 1, 2], [0; 3])];
        for _ in 0..LEAF_SIZE {
            triangles.push(IndexedTriangle::new([0, 2, 3], [1; 3]));
        }
        for _ in 1..LEAF_SIZE {
            triangles.push(IndexedTriangle::new([0, 1, 2], [0; 3]));
        }
        let mesh = Polymesh::new(
            vec![Vec3::ZERO, 2.0 * Vec3::X, 2.0 * Vec3::Y, -2.0 * Vec3::X],
            vec![Vec3::Z, Vec3::new(0.0, 1.0, 1.0).normalize()],
            triangles,
            Transform::identity(),
            Material::matte(Vec3::ONE),
        );
        // The left leaf is visited first, but triangle zero is in the right leaf.
        assert!(!mesh.bvh.indices[..LEAF_SIZE].contains(&0));
        for (origin, expected_t) in [(Vec3::Y + Vec3::Z, 1.0), (Vec3::ZERO, 0.0)] {
            let ray = Ray::new(origin, Vec3::new(-0.0, 0.0, -1.0));
            let hit = mesh.hit(&ray).unwrap();
            assert_eq!(hit.t, expected_t);
            assert_eq!(hit.normal, Vec3::Z);
        }
        let outside = Ray::new(Vec3::new(0.0, 2.01, 1.0), -Vec3::Z);
        assert!(mesh.hit(&outside).is_none());
    }

    #[test]
    fn bvh_matches_linear_scan_on_large_mesh() {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for z in [0.0, 1.0] {
            for y in 0..230 {
                for x in 0..230 {
                    let a = Vec3::new(x as f32, y as f32, z);
                    let first = vertices.len();
                    vertices.extend([a, a + Vec3::X, a + Vec3::Y]);
                    triangles.push(IndexedTriangle::new(
                        [first, first + 1, first + 2],
                        [0, 1, 2],
                    ));
                }
            }
        }
        let mesh = Polymesh::new(
            vertices,
            vec![Vec3::Z, Vec3::X, Vec3::Y],
            triangles,
            Transform::identity(),
            Material::matte(Vec3::ONE),
        );
        for ray in [
            Ray::new(Vec3::new(0.25, 0.25, 3.0), -Vec3::Z),
            Ray::new(Vec3::new(0.25, 0.25, -3.0), Vec3::Z),
            Ray::new(Vec3::new(90.5, 70.5, 0.5), -Vec3::Z),
            Ray::new(Vec3::new(90.25, 70.25, 6.0), Vec3::new(0.25, 0.125, -1.0)),
            Ray::new(Vec3::new(0.75, 0.75, 3.0), -Vec3::Z),
            Ray::new(Vec3::new(231.0, 231.0, 3.0), -Vec3::Z),
            Ray::new(Vec3::new(0.25, 0.25, 3.0), Vec3::Z),
        ] {
            let mut linear: Option<(usize, TriangleHit)> = None;
            for (index, triangle) in mesh.triangles().iter().enumerate() {
                if let Some(hit) = triangle.hit(&ray, mesh.verticies()) {
                    if linear.as_ref().map_or(true, |(_, best)| hit.t < best.t) {
                        linear = Some((index, hit));
                    }
                }
            }
            let result = |(index, hit): (usize, TriangleHit)| (index, hit.t, hit.weights);
            assert_eq!(mesh.closest_triangle(&ray).map(result), linear.map(result));
        }
    }

    #[test]
    fn empty_mesh_misses() {
        let mesh = Polymesh::new(
            vec![],
            vec![],
            vec![],
            Transform::identity(),
            Material::matte(Vec3::ONE),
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
