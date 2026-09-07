use std::ops::Mul;

/// A 4x4 matrix stored in row-major order, used for transforming rays
/// (translation, rotation, scale) in the renderer.
///
/// NOTE: This type is provided as supporting infrastructure for the Ray
/// assignment (it is not itself part of the graded Ray deliverable). Feel
/// free to extend it, but the logic you need to write yourselves lives in
/// `ray.rs`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat4 {
    pub m: [[f64; 4]; 4],
}

impl Mat4 {
    /// The 4x4 identity matrix.
    pub fn identity() -> Self {
        let mut m = [[0.0; 4]; 4];
        for i in 0..4 {
            m[i][i] = 1.0;
        }
        Mat4 { m }
    }

    /// Build a matrix from an explicit row-major 4x4 array.
    pub fn from_rows(m: [[f64; 4]; 4]) -> Self {
        Mat4 { m }
    }

    /// A translation matrix by (x, y, z).
    pub fn translation(x: f64, y: f64, z: f64) -> Self {
        let mut mat = Mat4::identity();
        mat.m[0][3] = x;
        mat.m[1][3] = y;
        mat.m[2][3] = z;
        mat
    }

    /// A uniform/non-uniform scale matrix.
    pub fn scaling(x: f64, y: f64, z: f64) -> Self {
        let mut mat = Mat4::identity();
        mat.m[0][0] = x;
        mat.m[1][1] = y;
        mat.m[2][2] = z;
        mat
    }

    /// Transform a point (x, y, z), i.e. treat the implicit 4th (w)
    /// component as 1.0, and apply translation.
    pub fn transform_point(&self, p: (f64, f64, f64)) -> (f64, f64, f64) {
        let (x, y, z) = p;
        let w = 1.0;
        (
            self.m[0][0] * x + self.m[0][1] * y + self.m[0][2] * z + self.m[0][3] * w,
            self.m[1][0] * x + self.m[1][1] * y + self.m[1][2] * z + self.m[1][3] * w,
            self.m[2][0] * x + self.m[2][1] * y + self.m[2][2] * z + self.m[2][3] * w,
        )
    }

    /// Transform a direction (x, y, z), i.e. treat the implicit 4th (w)
    /// component as 0.0, so translation has no effect.
    pub fn transform_vector(&self, v: (f64, f64, f64)) -> (f64, f64, f64) {
        let (x, y, z) = v;
        let w = 0.0;
        (
            self.m[0][0] * x + self.m[0][1] * y + self.m[0][2] * z + self.m[0][3] * w,
            self.m[1][0] * x + self.m[1][1] * y + self.m[1][2] * z + self.m[1][3] * w,
            self.m[2][0] * x + self.m[2][1] * y + self.m[2][2] * z + self.m[2][3] * w,
        )
    }
}

impl Mul for Mat4 {
    type Output = Mat4;

    fn mul(self, rhs: Mat4) -> Mat4 {
        let mut out = [[0.0; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += self.m[i][k] * rhs.m[k][j];
                }
                out[i][j] = sum;
            }
        }
        Mat4 { m: out }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_does_not_change_point() {
        let identity = Mat4::identity();
        assert_eq!(identity.transform_point((1.0, 2.0, 3.0)), (1.0, 2.0, 3.0));
    }

    #[test]
    fn translation_moves_point_but_not_vector() {
        let t = Mat4::translation(1.0, 2.0, 3.0);
        assert_eq!(t.transform_point((0.0, 0.0, 0.0)), (1.0, 2.0, 3.0));
        assert_eq!(t.transform_vector((0.0, 0.0, 0.0)), (0.0, 0.0, 0.0));
    }
}
