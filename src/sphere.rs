//! Sphere shape: a unit sphere at the origin in object space, placed and
//! sized in the world by its transform.

use crate::material::Material;
use crate::ray::Ray;
use crate::shape::Shape;
use crate::transform::Transform;
use crate::vec3::Vec3;

pub struct Sphere {
    transform: Transform,
    material: Material,
}

impl Sphere {
    /// A round sphere at `center` with the given `radius`.
    pub fn new(center: Vec3, radius: f64, material: Material) -> Sphere {
        let transform = Transform::new(center, Vec3::new(0.0, 0.0, 0.0), Vec3::new(radius, radius, radius));
        Sphere { transform, material }
    }

    /// Any transform of the unit sphere (e.g. non-uniform scale -> ellipsoid).
    pub fn with_transform(transform: Transform, material: Material) -> Sphere {
        Sphere { transform, material }
    }
}

impl Shape for Sphere {
    fn transform(&self) -> &Transform {
        &self.transform
    }

    fn material(&self) -> &Material {
        &self.material
    }

    /// Substituting P(t) = O + tD into |P|^2 = 1 gives
    ///   (D.D) t^2 + 2 (D.O) t + O.O - 1 = 0,
    /// solved with the half-b form of the quadratic formula.
    fn local_intersect(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<(f64, Vec3)> {
        let o = ray.origin();
        let d = ray.direction();
        let a = d.dot(d);
        let half_b = o.dot(d);
        let c = o.dot(o) - 1.0;
        let discriminant = half_b * half_b - a * c;
        if discriminant < 0.0 {
            return None;
        }

        let sqrt_d = discriminant.sqrt();
        // Try the nearer root first; fall back to the far one (ray starts inside).
        for t in [(-half_b - sqrt_d) / a, (-half_b + sqrt_d) / a] {
            if t > t_min && t < t_max {
                // On a unit sphere at the origin the normal is the point itself.
                return Some((t, ray.at(t)));
            }
        }
        None
    }

    /// Spherical texture mapping for the unit sphere (y = north pole):
    ///
    ///   alpha = atan2(x, z)   angle around the y axis, -pi .. pi
    ///                         (0 = facing +z, increasing toward +x = east)
    ///   theta = acos(y)       angle down from the north pole, 0 .. pi
    ///
    ///   u = (alpha + pi) / (2 pi)   0 .. 1, left -> right across the map
    ///   v = 1 - theta / pi          0 at the south pole, 1 at the north pole
    ///
    /// With an equirectangular map (longitude left -> right, north at the
    /// top) the center of the map (u = 0.5) faces +z, north is up, and east
    /// is to the right when you look at the sphere from outside, so the
    /// image is not mirrored.
    fn local_uv(&self, p: Vec3) -> Option<(f64, f64)> {
        use std::f64::consts::PI;
        let p = p.normalize(); // on the surface already; guards rounding
        let alpha = p.x.atan2(p.z);
        let theta = p.y.clamp(-1.0, 1.0).acos();
        Some(((alpha + PI) / (2.0 * PI), 1.0 - theta / PI))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::Color;

    const EPS: f64 = 1e-9;

    fn red() -> Material {
        Material::lambert(Color::new(1.0, 0.0, 0.0))
    }

    fn unit_sphere_at(z: f64) -> Sphere {
        Sphere::new(Vec3::new(0.0, 0.0, z), 1.0, red())
    }

    #[test]
    fn ray_through_center_hits_near_side() {
        let s = unit_sphere_at(-5.0);
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = s.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 4.0).abs() < EPS);
        assert!((hit.point - Vec3::new(0.0, 0.0, -4.0)).length() < EPS);
        assert!((hit.normal - Vec3::new(0.0, 0.0, 1.0)).length() < EPS);
        assert_eq!(hit.material, red());
    }

    #[test]
    fn ray_missing_sphere_returns_none() {
        let s = unit_sphere_at(-5.0);
        let ray = Ray::new(Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        assert!(s.hit(&ray, 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn tangent_ray_hits_once() {
        let s = unit_sphere_at(-5.0);
        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = s.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 5.0).abs() < EPS);
        assert!((hit.point - Vec3::new(0.0, 1.0, -5.0)).length() < EPS);
    }

    #[test]
    fn sphere_behind_ray_is_not_hit() {
        let s = unit_sphere_at(5.0);
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        assert!(s.hit(&ray, 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn ray_from_inside_hits_far_side_with_flipped_normal() {
        let s = unit_sphere_at(0.0);
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        let hit = s.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 1.0).abs() < EPS);
        assert!((hit.point - Vec3::new(1.0, 0.0, 0.0)).length() < EPS);
        // Normal faces back toward the ray origin.
        assert!((hit.normal - Vec3::new(-1.0, 0.0, 0.0)).length() < EPS);
    }

    #[test]
    fn scaled_translated_sphere_hit_lies_on_surface() {
        let center = Vec3::new(1.0, -2.0, -6.0);
        let s = Sphere::new(center, 2.5, red());
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.2, -0.3, -1.0).normalize());
        let hit = s.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!(((hit.point - center).length() - 2.5).abs() < 1e-9);
        // Normal of a round sphere points straight out from the center.
        assert!((hit.normal - (hit.point - center).normalize()).length() < 1e-9);
    }

    #[test]
    fn uv_center_of_map_faces_plus_z() {
        let s = Sphere::new(Vec3::new(0.0, 0.0, 0.0), 1.0, red());
        let (u, v) = s.local_uv(Vec3::new(0.0, 0.0, 1.0)).unwrap();
        assert!((u - 0.5).abs() < EPS && (v - 0.5).abs() < EPS);
    }

    #[test]
    fn uv_poles_and_east_direction() {
        let s = Sphere::new(Vec3::new(0.0, 0.0, 0.0), 1.0, red());
        // North pole -> top of the map (v = 1), south pole -> bottom (v = 0).
        assert!((s.local_uv(Vec3::new(0.0, 1.0, 0.0)).unwrap().1 - 1.0).abs() < EPS);
        assert!(s.local_uv(Vec3::new(0.0, -1.0, 0.0)).unwrap().1.abs() < EPS);
        // +x is a quarter turn east: u = 0.75 (to the right of the center).
        assert!((s.local_uv(Vec3::new(1.0, 0.0, 0.0)).unwrap().0 - 0.75).abs() < EPS);
        // -x is a quarter turn west: u = 0.25.
        assert!((s.local_uv(Vec3::new(-1.0, 0.0, 0.0)).unwrap().0 - 0.25).abs() < EPS);
    }

    #[test]
    fn uv_follows_the_transform() {
        // Rotate the sphere 90° about y: the point that faced +x (u = 0.75)
        // now faces -z... and the point now facing the +z camera is the one
        // that faced -x before (u = 0.25).
        let t = Transform::new(Vec3::new(0.0, 0.0, -5.0), Vec3::new(0.0, 90.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
        let s = Sphere::with_transform(t, red());
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        let (u, v) = s.hit(&ray, 0.0, f64::INFINITY).unwrap().uv.unwrap();
        assert!((u - 0.25).abs() < 1e-9, "u = {}", u);
        assert!((v - 0.5).abs() < 1e-9);
    }

    #[test]
    fn t_max_excludes_farther_hits() {
        let s = unit_sphere_at(-5.0);
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        assert!(s.hit(&ray, 0.0, 3.0).is_none());
    }
}
