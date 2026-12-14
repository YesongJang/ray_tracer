//! PolyMesh: an indexed triangle mesh shape.
//!
//! Storage follows the indexed method:
//!   - `vertices`  — each unique vertex position stored once.
//!   - `normals`   — each unique vertex normal stored once.
//!   - `triangles` — three indices into `vertices` and (optionally) three
//!                   indices into `normals`, one per corner.
//!
//! Because a triangle stores its own normal index per corner, one vertex can
//! be used with different normals by different triangles (a hard edge, e.g.
//! the corner of a pyramid), or with one shared normal (a smooth surface).
//!
//! `hit` tests the ray against every triangle (linear search) and keeps the
//! nearest one. Each triangle hit:
//!   1. intersects the ray with the triangle's plane,
//!   2. computes barycentric coordinates (alpha, beta, gamma) of the hit point
//!      from the ratios of sub-triangle areas — the point is inside the
//!      triangle when all three are >= 0,
//!   3. interpolates the normal as the weighted average
//!      alpha * n0 + beta * n1 + gamma * n2.

use crate::material::Material;
use crate::ray::Ray;
use crate::shape::Shape;
use crate::transform::Transform;
use crate::vec3::Vec3;

/// One triangle: indices into the mesh's vertex and normal arrays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    /// Indices into `PolyMesh::vertices`, counter-clockwise when seen from the front.
    pub v: [usize; 3],
    /// Indices into `PolyMesh::normals`, one per corner. `None` = no vertex
    /// normals, so the flat face normal is used (hard-edged look).
    pub n: Option<[usize; 3]>,
}

impl Triangle {
    pub fn new(v: [usize; 3]) -> Triangle {
        Triangle { v, n: None }
    }

    pub fn with_normals(v: [usize; 3], n: [usize; 3]) -> Triangle {
        Triangle { v, n: Some(n) }
    }
}

/// A triangle with its vertices (and normals) looked up from the mesh.
#[derive(Debug, Clone, Copy)]
pub struct TriangleData {
    pub p: [Vec3; 3],
    pub n: Option<[Vec3; 3]>,
}

/// Result of a single triangle hit test.
#[derive(Debug, Clone, Copy)]
pub struct TriangleHit {
    pub t: f64,
    /// Barycentric weights of the hit point for corners 0, 1, 2.
    pub bary: [f64; 3],
}

pub struct PolyMesh {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub triangles: Vec<Triangle>,
    transform: Transform,
    material: Material,
    /// Object-space bounding box, used to skip the whole mesh quickly when a
    /// ray clearly misses it. Inside the box we still test every triangle.
    bbox_min: Vec3,
    bbox_max: Vec3,
}

impl PolyMesh {
    /// Build a mesh. Panics if a triangle refers to a vertex or normal that
    /// does not exist, so a bad mesh fails loudly instead of rendering garbage.
    pub fn new(vertices: Vec<Vec3>, normals: Vec<Vec3>, triangles: Vec<Triangle>, material: Material) -> PolyMesh {
        for (i, tri) in triangles.iter().enumerate() {
            assert!(tri.v.iter().all(|&k| k < vertices.len()), "triangle {} has a bad vertex index", i);
            if let Some(n) = tri.n {
                assert!(n.iter().all(|&k| k < normals.len()), "triangle {} has a bad normal index", i);
            }
        }
        let (bbox_min, bbox_max) = bounds(&vertices);
        let normals = normals.into_iter().map(|n| n.normalize()).collect();
        PolyMesh { vertices, normals, triangles, transform: Transform::identity(), material, bbox_min, bbox_max }
    }

    /// Place the mesh in the world with a transform (default: identity).
    pub fn with_transform(mut self, transform: Transform) -> PolyMesh {
        self.transform = transform;
        self
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Object-space bounding box (min, max).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.bbox_min, self.bbox_max)
    }

    /// Fetch the vertices (and normals, if any) of triangle `i`.
    pub fn triangle(&self, i: usize) -> TriangleData {
        let tri = &self.triangles[i];
        TriangleData {
            p: tri.v.map(|k| self.vertices[k]),
            n: tri.n.map(|n| n.map(|k| self.normals[k])),
        }
    }

    /// Iterate over all triangles with their vertices and normals fetched.
    pub fn iter_triangles(&self) -> impl Iterator<Item = TriangleData> + '_ {
        (0..self.triangles.len()).map(move |i| self.triangle(i))
    }

    /// Give every vertex one normal: the average of the face normals of all
    /// triangles that share it (area weighted, since the cross product is
    /// not normalized). Use this for meshes that came without normals and
    /// should look smooth.
    #[allow(dead_code)] // used by tests; handy for normal-less .obj files
    pub fn compute_smooth_normals(&mut self) {
        let mut acc = vec![Vec3::new(0.0, 0.0, 0.0); self.vertices.len()];
        for tri in &self.triangles {
            let [a, b, c] = tri.v.map(|k| self.vertices[k]);
            let face = (b - a).cross(c - a);
            for &k in &tri.v {
                acc[k] += face;
            }
        }
        self.normals = acc.into_iter().map(|n| if n.length() > 0.0 { n.normalize() } else { n }).collect();
        for tri in &mut self.triangles {
            tri.n = Some(tri.v);
        }
    }

    /// Nearest triangle hit in (t_min, t_max) by linear search.
    /// Returns the triangle index and the hit.
    pub fn closest_triangle(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<(usize, TriangleHit)> {
        if !ray_hits_box(ray, self.bbox_min, self.bbox_max, t_min, t_max) {
            return None;
        }
        let mut closest = t_max;
        let mut result = None;
        for (i, tri) in self.iter_triangles().enumerate() {
            if let Some(hit) = intersect_triangle(ray, &tri.p, t_min, closest) {
                closest = hit.t;
                result = Some((i, hit));
            }
        }
        result
    }

    /// Normal at a hit on triangle `i`: interpolated vertex normals when the
    /// triangle has them, the flat face normal otherwise.
    pub fn normal_at(&self, i: usize, bary: [f64; 3]) -> Vec3 {
        let tri = self.triangle(i);
        match tri.n {
            Some([n0, n1, n2]) => interpolate_normal([n0, n1, n2], bary),
            None => face_normal(&tri.p),
        }
    }
}

impl Shape for PolyMesh {
    fn transform(&self) -> &Transform {
        &self.transform
    }

    fn material(&self) -> &Material {
        &self.material
    }

    fn local_intersect(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<(f64, Vec3)> {
        let (i, hit) = self.closest_triangle(ray, t_min, t_max)?;
        Some((hit.t, self.normal_at(i, hit.bary)))
    }
}

/// Unit normal of the triangle's plane (right-hand rule on p0 -> p1 -> p2).
pub fn face_normal(p: &[Vec3; 3]) -> Vec3 {
    (p[1] - p[0]).cross(p[2] - p[0]).normalize()
}

/// Weighted average of the three vertex normals, renormalized.
pub fn interpolate_normal(n: [Vec3; 3], bary: [f64; 3]) -> Vec3 {
    (n[0] * bary[0] + n[1] * bary[1] + n[2] * bary[2]).normalize()
}

/// Ray / triangle intersection.
///
/// 1. Plane of the triangle: N . (P - p0) = 0 with N = (p1 - p0) x (p2 - p0).
///    Substituting P = O + tD gives t = N . (p0 - O) / (N . D).
/// 2. Barycentric coordinates by area ratios. For the hit point P,
///      alpha = area(P, p1, p2) / area(p0, p1, p2)
///      beta  = area(p0, P, p2) / area(p0, p1, p2)
///      gamma = area(p0, p1, P) / area(p0, p1, p2)
///    using signed areas (cross products dotted with N), so a point outside
///    an edge gets a negative weight. Inside means all three are >= 0.
pub fn intersect_triangle(ray: &Ray, p: &[Vec3; 3], t_min: f64, t_max: f64) -> Option<TriangleHit> {
    let [p0, p1, p2] = *p;
    let n = (p1 - p0).cross(p2 - p0);
    let area2 = n.dot(n); // |N|^2: twice the area, times |N| (cancels below)
    if area2 < 1e-24 {
        return None; // degenerate (zero-area) triangle
    }

    let denom = n.dot(ray.direction());
    if denom.abs() < 1e-12 {
        return None; // ray parallel to the plane
    }
    let t = n.dot(p0 - ray.origin()) / denom;
    if t <= t_min || t >= t_max {
        return None;
    }

    let hit = ray.at(t);
    let alpha = (p1 - hit).cross(p2 - hit).dot(n) / area2;
    let beta = (p2 - hit).cross(p0 - hit).dot(n) / area2;
    let gamma = 1.0 - alpha - beta;

    // Small tolerance so rays exactly on a shared edge don't slip through the crack.
    const EDGE_EPS: f64 = -1e-9;
    if alpha < EDGE_EPS || beta < EDGE_EPS || gamma < EDGE_EPS {
        return None;
    }
    Some(TriangleHit { t, bary: [alpha, beta, gamma] })
}

fn bounds(vertices: &[Vec3]) -> (Vec3, Vec3) {
    let mut lo = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut hi = Vec3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for v in vertices {
        lo = Vec3::new(lo.x.min(v.x), lo.y.min(v.y), lo.z.min(v.z));
        hi = Vec3::new(hi.x.max(v.x), hi.y.max(v.y), hi.z.max(v.z));
    }
    (lo, hi)
}

/// Slab test against an axis-aligned box.
fn ray_hits_box(ray: &Ray, lo: Vec3, hi: Vec3, t_min: f64, t_max: f64) -> bool {
    let (o, d) = (ray.origin(), ray.direction());
    let mut t0 = t_min;
    let mut t1 = t_max;
    for (o, d, lo, hi) in [(o.x, d.x, lo.x, hi.x), (o.y, d.y, lo.y, hi.y), (o.z, d.z, lo.z, hi.z)] {
        // Pad the box a little so flat meshes (zero thickness) still pass.
        let (lo, hi) = (lo - 1e-9, hi + 1e-9);
        if d.abs() < 1e-15 {
            if o < lo || o > hi {
                return false;
            }
            continue;
        }
        let inv = 1.0 / d;
        let (mut a, mut b) = ((lo - o) * inv, (hi - o) * inv);
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        t0 = t0.max(a);
        t1 = t1.min(b);
        if t0 > t1 {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Hardcoded test meshes
// ---------------------------------------------------------------------------

/// Square pyramid with base `size` x `size` on y = 0 and apex at `height`.
/// Every face gets its own normal (each corner vertex is used with up to
/// four different normals), so the edges render hard.
pub fn pyramid(size: f64, height: f64, material: Material) -> PolyMesh {
    let h = size / 2.0;
    let vertices = vec![
        Vec3::new(-h, 0.0, h),  // 0 front-left
        Vec3::new(h, 0.0, h),   // 1 front-right
        Vec3::new(h, 0.0, -h),  // 2 back-right
        Vec3::new(-h, 0.0, -h), // 3 back-left
        Vec3::new(0.0, height, 0.0), // 4 apex
    ];
    // One triangle per side (+ two for the base), each side's normal shared by its 3 corners.
    let sides = [[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]];
    let mut normals = Vec::new();
    let mut triangles = Vec::new();
    for v in sides {
        let p = v.map(|k| vertices[k]);
        normals.push(face_normal(&p));
        let n = normals.len() - 1;
        triangles.push(Triangle::with_normals(v, [n, n, n]));
    }
    normals.push(Vec3::new(0.0, -1.0, 0.0));
    let down = normals.len() - 1;
    triangles.push(Triangle::with_normals([0, 3, 2], [down; 3]));
    triangles.push(Triangle::with_normals([0, 2, 1], [down; 3]));
    PolyMesh::new(vertices, normals, triangles, material)
}

/// A wavy surface made of many connected triangles: an n x n grid over
/// [-size/2, size/2]^2 with height y = amp * cos(r) bump. With `smooth`,
/// each grid vertex has one analytic normal shared by all its triangles, so
/// shading blends across edges; without it, the flat face normal is used and
/// the facets show.
pub fn bump_patch(n: usize, size: f64, amp: f64, smooth: bool, material: Material) -> PolyMesh {
    let k = 2.0 * std::f64::consts::PI / size; // one full wave across the patch
    let height = |x: f64, z: f64| amp * (0.5 + 0.5 * ((x * x + z * z).sqrt() * k).cos());

    let mut vertices = Vec::with_capacity((n + 1) * (n + 1));
    let mut normals = Vec::with_capacity((n + 1) * (n + 1));
    for j in 0..=n {
        for i in 0..=n {
            let x = -size / 2.0 + size * i as f64 / n as f64;
            let z = -size / 2.0 + size * j as f64 / n as f64;
            vertices.push(Vec3::new(x, height(x, z), z));
            // Normal of y = f(x, z) is (-df/dx, 1, -df/dz); use central differences.
            let e = 1e-4;
            let dx = (height(x + e, z) - height(x - e, z)) / (2.0 * e);
            let dz = (height(x, z + e) - height(x, z - e)) / (2.0 * e);
            normals.push(Vec3::new(-dx, 1.0, -dz));
        }
    }

    let idx = |i: usize, j: usize| j * (n + 1) + i;
    let mut triangles = Vec::with_capacity(2 * n * n);
    for j in 0..n {
        for i in 0..n {
            // Counter-clockwise seen from +y.
            let (a, b, c, d) = (idx(i, j), idx(i + 1, j), idx(i + 1, j + 1), idx(i, j + 1));
            for v in [[a, d, c], [a, c, b]] {
                triangles.push(if smooth { Triangle::with_normals(v, v) } else { Triangle::new(v) });
            }
        }
    }
    PolyMesh::new(vertices, if smooth { normals } else { Vec::new() }, triangles, material)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::Color;

    const EPS: f64 = 1e-9;

    fn gray() -> Material {
        Material::lambert(Color::new(0.5, 0.5, 0.5))
    }

    fn assert_vec_eq(a: Vec3, b: Vec3) {
        assert!((a - b).length() < 1e-6, "expected {} got {}", b, a);
    }

    /// Right triangle in the z = -5 plane, facing +z.
    fn tri() -> [Vec3; 3] {
        [Vec3::new(0.0, 0.0, -5.0), Vec3::new(2.0, 0.0, -5.0), Vec3::new(0.0, 2.0, -5.0)]
    }

    #[test]
    fn ray_hits_triangle_inside() {
        let ray = Ray::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = intersect_triangle(&ray, &tri(), 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 5.0).abs() < EPS);
        // P = 0.5 p0 + 0.25 p1 + 0.25 p2
        assert!((hit.bary[0] - 0.5).abs() < EPS);
        assert!((hit.bary[1] - 0.25).abs() < EPS);
        assert!((hit.bary[2] - 0.25).abs() < EPS);
    }

    #[test]
    fn barycentric_weights_reconstruct_hit_point() {
        let p = [Vec3::new(-1.0, 0.3, -4.0), Vec3::new(2.0, -0.5, -6.0), Vec3::new(0.2, 2.0, -5.0)];
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.1, 0.25, -1.0).normalize());
        let hit = intersect_triangle(&ray, &p, 0.0, f64::INFINITY).unwrap();
        let [a, b, c] = hit.bary;
        assert!((a + b + c - 1.0).abs() < EPS);
        assert_vec_eq(p[0] * a + p[1] * b + p[2] * c, ray.at(hit.t));
    }

    #[test]
    fn ray_outside_triangle_misses() {
        // Inside the plane's bounding square but past the hypotenuse.
        let ray = Ray::new(Vec3::new(1.5, 1.5, 0.0), Vec3::new(0.0, 0.0, -1.0));
        assert!(intersect_triangle(&ray, &tri(), 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn parallel_ray_and_triangle_behind_miss() {
        let parallel = Ray::new(Vec3::new(0.5, 0.5, -5.0), Vec3::new(1.0, 0.0, 0.0));
        assert!(intersect_triangle(&parallel, &tri(), 0.0, f64::INFINITY).is_none());
        let away = Ray::new(Vec3::new(0.5, 0.5, 0.0), Vec3::new(0.0, 0.0, 1.0));
        assert!(intersect_triangle(&away, &tri(), 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn hit_from_the_back_is_still_found() {
        let ray = Ray::new(Vec3::new(0.5, 0.5, -10.0), Vec3::new(0.0, 0.0, 1.0));
        assert!(intersect_triangle(&ray, &tri(), 0.0, f64::INFINITY).is_some());
    }

    #[test]
    fn indexed_storage_shares_vertices_and_fetches_per_triangle() {
        // Two triangles forming a quad share vertices 0 and 2.
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let normals = vec![Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 2.0)];
        let triangles = vec![Triangle::with_normals([0, 1, 2], [0, 0, 0]), Triangle::with_normals([0, 2, 3], [1, 1, 1])];
        let mesh = PolyMesh::new(vertices, normals, triangles, gray());
        assert_eq!(mesh.vertices.len(), 4);
        let all: Vec<TriangleData> = mesh.iter_triangles().collect();
        assert_eq!(all.len(), 2);
        assert_vec_eq(all[1].p[2], Vec3::new(0.0, 1.0, 0.0));
        // Normals are stored normalized.
        assert_vec_eq(all[1].n.unwrap()[0], Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    #[should_panic]
    fn bad_index_is_rejected() {
        PolyMesh::new(vec![Vec3::new(0.0, 0.0, 0.0)], vec![], vec![Triangle::new([0, 1, 2])], gray());
    }

    #[test]
    fn mesh_hit_finds_nearest_triangle() {
        // Two parallel triangles at z = -3 and z = -6, listed far first.
        let vertices = vec![
            Vec3::new(-1.0, -1.0, -6.0), Vec3::new(1.0, -1.0, -6.0), Vec3::new(0.0, 1.0, -6.0),
            Vec3::new(-1.0, -1.0, -3.0), Vec3::new(1.0, -1.0, -3.0), Vec3::new(0.0, 1.0, -3.0),
        ];
        let mesh = PolyMesh::new(vertices, vec![], vec![Triangle::new([0, 1, 2]), Triangle::new([3, 4, 5])], gray());
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = mesh.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 3.0).abs() < EPS);
        assert_vec_eq(hit.normal, Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    fn normal_is_weighted_average_of_vertex_normals() {
        let vertices = vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 2.0, 0.0)];
        let normals = vec![Vec3::new(1.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 1.0)];
        let mesh = PolyMesh::new(vertices, normals, vec![Triangle::with_normals([0, 1, 2], [0, 1, 2])], gray());
        // At vertex 0 the normal is n0; at the middle of edge 1-2 it is n1 = n2.
        assert_vec_eq(mesh.normal_at(0, [1.0, 0.0, 0.0]), Vec3::new(1.0, 0.0, 1.0).normalize());
        assert_vec_eq(mesh.normal_at(0, [0.0, 0.5, 0.5]), Vec3::new(0.0, 0.0, 1.0));
        // Through the full shape pipeline (ray from +z, near vertex 0).
        let ray = Ray::new(Vec3::new(0.01, 0.01, 5.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = mesh.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!(hit.normal.x > 0.6);
    }

    #[test]
    fn pyramid_has_hard_edges() {
        let p = pyramid(2.0, 1.0, gray());
        assert_eq!(p.triangle_count(), 6);
        // The apex vertex is shared by four faces with four different normals.
        let apex_normals: Vec<Vec3> = p.iter_triangles().filter(|t| t.p[2] == Vec3::new(0.0, 1.0, 0.0)).map(|t| t.n.unwrap()[2]).collect();
        assert_eq!(apex_normals.len(), 4);
        assert!(apex_normals[0].dot(apex_normals[1]) < 0.9);
        // Front face normal points toward +z and up.
        let ray = Ray::new(Vec3::new(0.0, 0.3, 5.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = p.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert_vec_eq(hit.normal, Vec3::new(0.0, 1.0, 1.0).normalize());
    }

    #[test]
    fn transformed_mesh_moves_with_transform() {
        let t = Transform::new(Vec3::new(0.0, 0.0, -10.0), Vec3::new(0.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 2.0));
        let p = pyramid(2.0, 1.0, gray()).with_transform(t);
        let ray = Ray::new(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = p.hit(&ray, 0.0, f64::INFINITY).unwrap();
        // Scaled 2x: front face spans z in [-10, -8]; at y = 0.5 it is at z = -8.5.
        assert!((hit.point.z + 8.5).abs() < 1e-9);
    }

    #[test]
    fn computed_smooth_normals_average_shared_faces() {
        // Two triangles folded 90° along the shared edge 0-1.
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 1.0, 0.0),
        ];
        let mut mesh = PolyMesh::new(vertices, vec![], vec![Triangle::new([0, 1, 2]), Triangle::new([0, 1, 3])], gray());
        mesh.compute_smooth_normals();
        // Edge vertices average +y and +z.
        assert_vec_eq(mesh.normals[0], Vec3::new(0.0, 1.0, 1.0).normalize());
        assert_vec_eq(mesh.normals[2], Vec3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn ray_missing_bounding_box_misses_mesh() {
        let p = pyramid(2.0, 1.0, gray());
        let ray = Ray::new(Vec3::new(5.0, 5.0, 5.0), Vec3::new(0.0, 0.0, -1.0));
        assert!(p.hit(&ray, 0.0, f64::INFINITY).is_none());
    }
}
