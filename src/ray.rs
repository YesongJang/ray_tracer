//! Ray struct and methods — THIS is the file you need to implement yourself.
//!
//! Assignment requirements this file must satisfy:
//!   1. A `Ray` struct with `origin` and `direction` members (Vec3).
//!   2. `new(origin, direction) -> Ray` constructor.
//!   3. Accessor methods for `origin` and `direction`.
//!   4. `at(t: f64) -> Vec3` — evaluate the point along the ray at parameter t.
//!   5. `transform(&self, m: &Mat4) -> Ray` — apply a 4x4 matrix to the ray.
//!   6. `impl fmt::Display for Ray` — print origin and direction.
//!   7. At least 5 `#[test]` functions in the `tests` module below.
//!
//! Everything below is a skeleton: struct fields and method signatures are
//! given, but the bodies are `todo!()`. Replace each `todo!()` with your own
//! implementation — do not just delete the comments, read them, they tell
//! you exactly what the method is supposed to compute.

use crate::mat4::Mat4;
use crate::vec3::Vec3;
use std::fmt;

pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl Ray {
    /// Construct a new Ray from an origin point and a direction vector.
    pub fn new(origin: Vec3, direction: Vec3) -> Ray {
        Ray { origin, direction }
    }

    /// Return the ray's origin point.
    ///
    /// Accessor methods conventionally borrow `&self` and return a copy
    /// (Vec3 is small and Copy) rather than a reference, so callers don't
    /// need to worry about lifetimes.
    pub fn origin(&self) -> Vec3 {
        self.origin
    }

    /// Return the ray's direction vector.
    pub fn direction(&self) -> Vec3 {
        self.direction
    }

    /// Evaluate the point along the ray at parameter `t`.
    ///
    /// Mathematically this is: P(t) = origin + t * direction
    /// e.g. at t = 0 you should get back the origin; at t = 1 you should
    /// get origin + direction.
    pub fn at(&self, t: f64) -> Vec3 {
        self.origin + self.direction * t
    }

    /// Return a new Ray with `m` applied to both the origin (as a point)
    /// and the direction (as a vector) of this ray.
    ///
    /// Mat4 provides `transform_point` (applies translation) and
    /// `transform_vector` (ignores translation) — think about which one
    /// belongs to origin and which belongs to direction, and why treating
    /// direction as a vector (not a point) matters for a ray.
    pub fn transform(&self, m: &Mat4) -> Ray {
        let (ox, oy, oz) = m.transform_point((self.origin.x, self.origin.y, self.origin.z));
        let (dx, dy, dz) = m.transform_vector((self.direction.x, self.direction.y, self.direction.z));
        Ray::new(Vec3::new(ox, oy, oz), Vec3::new(dx, dy, dz))
    }
}

/// Print a Ray for debugging, e.g.: "Ray(origin: (0, 0, 0), direction: (1, 0, 0))"
impl fmt::Display for Ray {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Ray(origin: {}, direction: {})", self.origin(), self.direction())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Below are 5 stub tests (the assignment's minimum). Each has a
    // one-line description of what it should check — replace the body
    // with real setup + assertions. Add more tests if you think of edge
    // cases worth covering (e.g. t = 0, negative t, zero direction).

    #[test]
    fn new_sets_origin_and_direction() {
        let origin = Vec3::new(1.0, 2.0, 3.0);
        let direction = Vec3::new(4.0, 5.0, 6.0);
        let ray = Ray::new(origin, direction);
        assert_eq!(ray.origin(), origin);
        assert_eq!(ray.direction(), direction);
    }

    #[test]
    fn at_returns_origin_when_t_is_zero() {
        let origin = Vec3::new(1.0, 2.0, 3.0);
        let direction = Vec3::new(1.0, 0.0, 0.0);
        let ray = Ray::new(origin, direction);
        assert_eq!(ray.at(0.0), origin);
    }

    #[test]
    fn at_evaluates_point_along_direction() {
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(ray.at(1.0), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(ray.at(2.5), Vec3::new(2.5, 0.0, 0.0));
    }

    #[test]
    fn transform_translates_origin_but_not_direction() {
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        let m = Mat4::translation(1.0, 2.0, 3.0);
        let transformed = ray.transform(&m);
        assert_eq!(transformed.origin(), Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(transformed.direction(), Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn display_formats_origin_and_direction() {
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        let s = format!("{}", ray);
        assert!(s.contains("(0, 0, 0)"));
        assert!(s.contains("(1, 0, 0)"));
    }
}
