//! Infinite plane shape: the y = 0 plane with normal +y in object space,
//! positioned and tilted in the world by its transform.

use crate::material::Material;
use crate::ray::Ray;
use crate::shape::Shape;
use crate::transform::Transform;
use crate::vec3::Vec3;

pub struct Plane {
    transform: Transform,
    material: Material,
}

impl Plane {
    pub fn new(transform: Transform, material: Material) -> Plane {
        Plane { transform, material }
    }

    /// Horizontal ground plane at height `y`.
    pub fn ground(y: f64, material: Material) -> Plane {
        let transform = Transform::new(Vec3::new(0.0, y, 0.0), Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
        Plane::new(transform, material)
    }
}

impl Shape for Plane {
    fn transform(&self) -> &Transform {
        &self.transform
    }

    fn material(&self) -> &Material {
        &self.material
    }

    /// Solve O.y + t * D.y = 0. A ray parallel to the plane never hits it.
    fn local_intersect(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<(f64, Vec3)> {
        let dy = ray.direction().y;
        if dy.abs() < 1e-12 {
            return None;
        }
        let t = -ray.origin().y / dy;
        if t > t_min && t < t_max {
            Some((t, Vec3::new(0.0, 1.0, 0.0)))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::Color;

    const EPS: f64 = 1e-9;

    fn gray() -> Material {
        Material::lambert(Color::new(0.5, 0.5, 0.5))
    }

    #[test]
    fn ray_pointing_down_hits_ground() {
        let p = Plane::ground(-1.0, gray());
        let ray = Ray::new(Vec3::new(2.0, 3.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        let hit = p.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 4.0).abs() < EPS);
        assert!((hit.point - Vec3::new(2.0, -1.0, 0.0)).length() < EPS);
        assert!((hit.normal - Vec3::new(0.0, 1.0, 0.0)).length() < EPS);
    }

    #[test]
    fn oblique_ray_hit_point_has_plane_height() {
        let p = Plane::ground(0.0, gray());
        let ray = Ray::new(Vec3::new(0.0, 2.0, 5.0), Vec3::new(0.3, -0.5, -1.0).normalize());
        let hit = p.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!(hit.point.y.abs() < EPS);
    }

    #[test]
    fn parallel_ray_misses() {
        let p = Plane::ground(0.0, gray());
        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        assert!(p.hit(&ray, 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn ray_pointing_away_misses() {
        let p = Plane::ground(0.0, gray());
        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
        assert!(p.hit(&ray, 0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn hit_from_below_flips_normal_toward_ray() {
        let p = Plane::ground(0.0, gray());
        let ray = Ray::new(Vec3::new(0.0, -2.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
        let hit = p.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!((hit.normal - Vec3::new(0.0, -1.0, 0.0)).length() < EPS);
    }

    #[test]
    fn tilted_plane_uses_rotated_normal() {
        // Rotate the plane -90° about z so its normal points along +x: the wall x = 3.
        let t = Transform::new(Vec3::new(3.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -90.0), Vec3::new(1.0, 1.0, 1.0));
        let p = Plane::new(t, gray());
        let ray = Ray::new(Vec3::new(10.0, 1.0, 1.0), Vec3::new(-1.0, 0.0, 0.0));
        let hit = p.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!((hit.t - 7.0).abs() < EPS);
        assert!((hit.normal - Vec3::new(1.0, 0.0, 0.0)).length() < EPS);
    }
}
