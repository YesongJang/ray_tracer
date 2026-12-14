//! Object-to-world transform (translate, rotate, scale) shared by every shape.

use crate::mat4::Mat4;
use crate::vec3::Vec3;

#[derive(Debug, Clone, Copy)]
pub struct Transform {
    /// Object space -> world space.
    pub matrix: Mat4,
    /// World space -> object space; used to bring rays into object space.
    pub inverse: Mat4,
    /// Inverse-transpose of `matrix`; normals must use this so they stay
    /// perpendicular to the surface under non-uniform scale.
    normal_matrix: Mat4,
}

impl Transform {
    pub fn identity() -> Transform {
        Transform::from_matrix(Mat4::identity())
    }

    /// Build M = T * Rz * Ry * Rx * S. `rotate_deg` holds Euler angles in degrees.
    pub fn new(translate: Vec3, rotate_deg: Vec3, scale: Vec3) -> Transform {
        Transform::from_matrix(
            Mat4::translation(translate.x, translate.y, translate.z)
                * Mat4::rotation_z(rotate_deg.z)
                * Mat4::rotation_y(rotate_deg.y)
                * Mat4::rotation_x(rotate_deg.x)
                * Mat4::scaling(scale.x, scale.y, scale.z),
        )
    }

    /// Panics if `matrix` is singular (e.g. a zero scale), since such a
    /// shape could never be hit-tested.
    pub fn from_matrix(matrix: Mat4) -> Transform {
        let inverse = matrix.inverse().expect("shape transform must be invertible");
        Transform { matrix, inverse, normal_matrix: inverse.transpose() }
    }

    /// Map an object-space normal to a unit world-space normal.
    pub fn normal_to_world(&self, n: Vec3) -> Vec3 {
        let (x, y, z) = self.normal_matrix.transform_vector((n.x, n.y, n.z));
        Vec3::new(x, y, z).normalize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_vec_eq(a: Vec3, b: Vec3) {
        assert!((a - b).length() < 1e-9, "expected {} got {}", b, a);
    }

    #[test]
    fn translation_does_not_affect_normals() {
        let t = Transform::new(Vec3::new(5.0, -3.0, 2.0), Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
        assert_vec_eq(t.normal_to_world(Vec3::new(0.0, 1.0, 0.0)), Vec3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn rotation_rotates_normals() {
        let t = Transform::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 90.0), Vec3::new(1.0, 1.0, 1.0));
        assert_vec_eq(t.normal_to_world(Vec3::new(0.0, 1.0, 0.0)), Vec3::new(-1.0, 0.0, 0.0));
    }

    #[test]
    fn non_uniform_scale_keeps_normal_perpendicular() {
        // Squash a sphere to half height: the normal at the 45° point must tilt
        // toward +y (inverse-transpose), not toward +x as a plain transform would.
        let t = Transform::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.5, 1.0));
        let n = t.normal_to_world(Vec3::new(1.0, 1.0, 0.0).normalize());
        assert_vec_eq(n, Vec3::new(1.0, 2.0, 0.0).normalize());
    }

    #[test]
    fn inverse_undoes_matrix() {
        let t = Transform::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(10.0, 20.0, 30.0), Vec3::new(2.0, 3.0, 4.0));
        let p = t.matrix.transform_point((0.5, -1.0, 2.0));
        let (x, y, z) = t.inverse.transform_point(p);
        assert_vec_eq(Vec3::new(x, y, z), Vec3::new(0.5, -1.0, 2.0));
    }
}
