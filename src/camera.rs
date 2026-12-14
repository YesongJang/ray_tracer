//! Pinhole camera: builds an orthonormal basis (u, v, w) from eye/target/up
//! and generates rays through a view plane one unit in front of the eye.

use crate::ray::Ray;
use crate::vec3::Vec3;

pub struct Camera {
    pub eye: Vec3,
    // Orthonormal camera basis: u = right, v = up, w = backward (eye - target).
    pub u: Vec3,
    pub v: Vec3,
    pub w: Vec3,
    // View plane (at distance 1 along -w), described by its lower-left
    // corner and the two edge vectors spanning it.
    lower_left: Vec3,
    horizontal: Vec3,
    vertical: Vec3,
}

impl Camera {
    /// `vfov_deg` is the vertical field of view in degrees and `aspect` is
    /// width / height of the image.
    pub fn new(eye: Vec3, target: Vec3, up: Vec3, vfov_deg: f64, aspect: f64) -> Camera {
        let w = (eye - target).normalize();
        let u = up.cross(w).normalize();
        let v = w.cross(u);

        let half_height = (vfov_deg.to_radians() / 2.0).tan();
        let half_width = aspect * half_height;

        let lower_left = eye - u * half_width - v * half_height - w;
        let horizontal = u * (2.0 * half_width);
        let vertical = v * (2.0 * half_height);

        Camera { eye, u, v, w, lower_left, horizontal, vertical }
    }

    /// Ray from the eye through normalized view-plane coordinate (s, t),
    /// where (0, 0) is the bottom-left corner and (1, 1) the top-right.
    /// The returned direction is unit length.
    pub fn get_ray(&self, s: f64, t: f64) -> Ray {
        let point = self.lower_left + self.horizontal * s + self.vertical * t;
        Ray::new(self.eye, (point - self.eye).normalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    fn assert_vec_eq(a: Vec3, b: Vec3) {
        assert!((a - b).length() < EPS, "expected {} got {}", b, a);
    }

    /// Camera at the origin looking down -z with a 90° vfov and 2:1 aspect,
    /// so the view plane at z = -1 spans x in [-2, 2] and y in [-1, 1].
    fn simple_camera() -> Camera {
        Camera::new(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
            90.0,
            2.0,
        )
    }

    #[test]
    fn basis_is_orthonormal_and_aligned() {
        let cam = simple_camera();
        assert_vec_eq(cam.u, Vec3::new(1.0, 0.0, 0.0));
        assert_vec_eq(cam.v, Vec3::new(0.0, 1.0, 0.0));
        assert_vec_eq(cam.w, Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    fn basis_is_orthonormal_for_arbitrary_view() {
        let cam = Camera::new(
            Vec3::new(3.0, 2.0, 5.0),
            Vec3::new(-1.0, 0.5, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            60.0,
            4.0 / 3.0,
        );
        for b in [cam.u, cam.v, cam.w] {
            assert!((b.length() - 1.0).abs() < EPS);
        }
        assert!(cam.u.dot(cam.v).abs() < EPS);
        assert!(cam.v.dot(cam.w).abs() < EPS);
        assert!(cam.w.dot(cam.u).abs() < EPS);
        // Right-handed: u x v = w
        assert_vec_eq(cam.u.cross(cam.v), cam.w);
    }

    #[test]
    fn center_ray_points_at_target() {
        let eye = Vec3::new(3.0, 2.0, 5.0);
        let target = Vec3::new(-1.0, 0.5, 0.0);
        let cam = Camera::new(eye, target, Vec3::new(0.0, 1.0, 0.0), 60.0, 4.0 / 3.0);
        let ray = cam.get_ray(0.5, 0.5);
        assert_vec_eq(ray.origin(), eye);
        assert_vec_eq(ray.direction(), (target - eye).normalize());
    }

    #[test]
    fn corner_rays_hit_expected_view_plane_corners() {
        let cam = simple_camera();
        let cases = [
            ((0.0, 0.0), Vec3::new(-2.0, -1.0, -1.0)), // bottom-left
            ((1.0, 0.0), Vec3::new(2.0, -1.0, -1.0)),  // bottom-right
            ((0.0, 1.0), Vec3::new(-2.0, 1.0, -1.0)),  // top-left
            ((1.0, 1.0), Vec3::new(2.0, 1.0, -1.0)),   // top-right
        ];
        for ((s, t), corner) in cases {
            let ray = cam.get_ray(s, t);
            assert_vec_eq(ray.origin(), Vec3::new(0.0, 0.0, 0.0));
            assert_vec_eq(ray.direction(), corner.normalize());
        }
    }

    #[test]
    fn ray_directions_are_unit_length() {
        let cam = simple_camera();
        for &(s, t) in &[(0.1, 0.9), (0.33, 0.25), (0.75, 0.6)] {
            assert!((cam.get_ray(s, t).direction().length() - 1.0).abs() < EPS);
        }
    }
}
