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

    /// Rotation about the x axis by `deg` degrees (right-handed).
    pub fn rotation_x(deg: f64) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        let mut mat = Mat4::identity();
        mat.m[1][1] = c;
        mat.m[1][2] = -s;
        mat.m[2][1] = s;
        mat.m[2][2] = c;
        mat
    }

    /// Rotation about the y axis by `deg` degrees (right-handed).
    pub fn rotation_y(deg: f64) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        let mut mat = Mat4::identity();
        mat.m[0][0] = c;
        mat.m[0][2] = s;
        mat.m[2][0] = -s;
        mat.m[2][2] = c;
        mat
    }

    /// Rotation about the z axis by `deg` degrees (right-handed).
    pub fn rotation_z(deg: f64) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        let mut mat = Mat4::identity();
        mat.m[0][0] = c;
        mat.m[0][1] = -s;
        mat.m[1][0] = s;
        mat.m[1][1] = c;
        mat
    }

    pub fn transpose(&self) -> Self {
        let mut out = [[0.0; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                out[i][j] = self.m[j][i];
            }
        }
        Mat4 { m: out }
    }

    /// Inverse via Gauss-Jordan elimination with partial pivoting.
    /// Returns `None` for a singular matrix (e.g. a zero scale).
    pub fn inverse(&self) -> Option<Self> {
        let mut a = self.m;
        let mut inv = Mat4::identity().m;
        for col in 0..4 {
            let pivot = (col..4)
                .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))
                .unwrap();
            if a[pivot][col].abs() < 1e-12 {
                return None;
            }
            a.swap(col, pivot);
            inv.swap(col, pivot);

            let p = a[col][col];
            for j in 0..4 {
                a[col][j] /= p;
                inv[col][j] /= p;
            }
            for row in 0..4 {
                if row != col {
                    let f = a[row][col];
                    for j in 0..4 {
                        a[row][j] -= f * a[col][j];
                        inv[row][j] -= f * inv[col][j];
                    }
                }
            }
        }
        Some(Mat4 { m: inv })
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

    fn assert_mat_eq(a: Mat4, b: Mat4) {
        for i in 0..4 {
            for j in 0..4 {
                assert!((a.m[i][j] - b.m[i][j]).abs() < 1e-9, "{:?} != {:?}", a, b);
            }
        }
    }

    #[test]
    fn inverse_times_matrix_is_identity() {
        let m = Mat4::translation(1.0, -2.0, 3.0)
            * Mat4::rotation_y(30.0)
            * Mat4::rotation_x(-45.0)
            * Mat4::scaling(2.0, 0.5, 3.0);
        let inv = m.inverse().unwrap();
        assert_mat_eq(m * inv, Mat4::identity());
        assert_mat_eq(inv * m, Mat4::identity());
    }

    #[test]
    fn singular_matrix_has_no_inverse() {
        assert!(Mat4::scaling(1.0, 0.0, 1.0).inverse().is_none());
    }

    #[test]
    fn rotation_y_90_maps_x_to_minus_z() {
        let (x, y, z) = Mat4::rotation_y(90.0).transform_vector((1.0, 0.0, 0.0));
        assert!(x.abs() < 1e-9 && y.abs() < 1e-9 && (z + 1.0).abs() < 1e-9);
    }

    #[test]
    fn transpose_swaps_rows_and_columns() {
        let m = Mat4::translation(1.0, 2.0, 3.0);
        let t = m.transpose();
        assert_eq!(t.m[3][0], 1.0);
        assert_eq!(t.m[3][2], 3.0);
        assert_mat_eq(t.transpose(), m);
    }
}
