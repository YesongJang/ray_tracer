//! Random numbers and random directions for Monte Carlo sampling (Sampling
//! and Distributed Ray Tracing lecture).

use crate::vec3::Vec3;
use std::f64::consts::TAU;

/// A small xorshift random number generator. Not for cryptography, but fast
/// and good enough to scatter rays. Each pixel gets its own generator seeded
/// from its position, so renders are repeatable and threads never share one.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        // Scramble the seed (splitmix64 step) so neighboring pixels, whose
        // seeds differ by 1, start far apart. The state must never be 0.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Rng((z ^ (z >> 31)) | 1)
    }

    /// Uniform random number in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Two unit vectors that, with the unit vector `n`, form an orthonormal basis.
pub fn tangent_frame(n: Vec3) -> (Vec3, Vec3) {
    // Any vector not parallel to n works as a helper for the cross product.
    let helper = if n.x.abs() < 0.9 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 1.0, 0.0) };
    let tangent = n.cross(helper).normalize();
    let bitangent = n.cross(tangent);
    (tangent, bitangent)
}

/// Random unit direction in the hemisphere around the unit normal `n`,
/// chosen with probability density p(w) = cos(theta) / pi, where theta is
/// the angle from the normal (Malley's method: pick a point uniformly on the
/// unit disc, then lift it straight up onto the hemisphere).
///
/// Why this density: the diffuse reflection integral is
///
///   L_o = (k_d / pi) * integral of L_i(w) cos(theta) dw
///
/// and the Monte Carlo estimate of it with one sample is
/// (k_d / pi) L_i(w) cos(theta) / p(w) = k_d L_i(w). The cosine and the pi
/// cancel, so the diffuse shader only multiplies the traced light by k_d.
pub fn cosine_direction(n: Vec3, rng: &mut Rng) -> Vec3 {
    let phi = TAU * rng.next_f64();
    let r2 = rng.next_f64();
    let r = r2.sqrt();
    let (t, b) = tangent_frame(n);
    t * (r * phi.cos()) + b * (r * phi.sin()) + n * (1.0 - r2).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_is_in_unit_interval_and_repeatable() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1000 {
            let x = a.next_f64();
            assert!((0.0..1.0).contains(&x));
            assert_eq!(x, b.next_f64());
        }
    }

    #[test]
    fn rng_mean_is_about_one_half() {
        let mut rng = Rng::new(7);
        let n = 100_000;
        let mean: f64 = (0..n).map(|_| rng.next_f64()).sum::<f64>() / n as f64;
        assert!((mean - 0.5).abs() < 0.01, "mean {}", mean);
    }

    #[test]
    fn cosine_directions_are_unit_and_above_the_surface() {
        let n = Vec3::new(1.0, 2.0, -0.5).normalize();
        let mut rng = Rng::new(3);
        for _ in 0..1000 {
            let w = cosine_direction(n, &mut rng);
            assert!((w.length() - 1.0).abs() < 1e-9);
            assert!(w.dot(n) >= 0.0);
        }
    }

    #[test]
    fn cosine_weighting_has_mean_cosine_two_thirds() {
        // For p(w) = cos/pi, E[cos theta] = 2/3 (uniform sampling would give 1/2).
        let n = Vec3::new(0.0, 1.0, 0.0);
        let mut rng = Rng::new(11);
        let count = 200_000;
        let mean: f64 = (0..count).map(|_| cosine_direction(n, &mut rng).y).sum::<f64>() / count as f64;
        assert!((mean - 2.0 / 3.0).abs() < 0.005, "mean cos {}", mean);
    }
}
