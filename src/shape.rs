//! The `Shape` trait every primitive implements, and the `HitRecord` it
//! returns to the shader.
//!
//! Each shape stores a `Transform` and intersects in its own simple object
//! space (unit sphere at the origin, the y = 0 plane, ...). The shared `hit`
//! method moves the ray into object space, calls `local_intersect`, and moves
//! the result back to world space.

use crate::material::Material;
use crate::ray::Ray;
use crate::transform::Transform;
use crate::vec3::Vec3;

/// Everything the shader needs about an intersection.
#[derive(Debug, Clone, Copy)]
pub struct HitRecord {
    /// Ray parameter of the hit (world-space ray).
    pub t: f64,
    /// World-space hit point.
    pub point: Vec3,
    /// Unit world-space surface normal, flipped to face the incoming ray.
    pub normal: Vec3,
    pub material: Material,
    /// Texture coordinates (u, v) in [0, 1] at the hit, for shapes that
    /// define a texture mapping (`Shape::local_uv`).
    pub uv: Option<(f64, f64)>,
}

/// `Sync` so the renderer can share the scene between worker threads.
pub trait Shape: Sync {
    fn transform(&self) -> &Transform;
    fn material(&self) -> &Material;

    /// Intersect an object-space ray. Returns the nearest `t` in
    /// (t_min, t_max) and the object-space normal there.
    fn local_intersect(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<(f64, Vec3)>;

    /// Texture coordinates for an object-space hit point. Shapes without a
    /// texture mapping keep the default (None).
    fn local_uv(&self, _local_point: Vec3) -> Option<(f64, f64)> {
        None
    }

    /// Intersect a world-space ray.
    ///
    /// The object-space direction is deliberately not re-normalized, so the
    /// `t` found in object space is the same `t` along the world ray.
    fn hit(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord> {
        let local_ray = ray.transform(&self.transform().inverse);
        let (t, local_normal) = self.local_intersect(&local_ray, t_min, t_max)?;

        let mut normal = self.transform().normal_to_world(local_normal);
        if normal.dot(ray.direction()) > 0.0 {
            normal = -normal;
        }
        // (u, v) is computed in object space, so the texture moves, turns
        // and scales with the shape's transform.
        let uv = self.local_uv(local_ray.at(t));
        Some(HitRecord { t, point: ray.at(t), normal, material: *self.material(), uv })
    }
}
