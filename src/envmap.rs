//! HDR environment map (Image-Based Lighting lecture).
//!
//! An environment map is a photograph of all the light arriving at one point,
//! stored by DIRECTION in an equirectangular (latitude-longitude) image. One
//! lookup, "what light arrives from direction d?", is then the background a
//! camera ray sees when it misses, the reflection a mirror ray sees, and the
//! light a diffuse surface gathers (Blinn and Newell 1976; Debevec 1998).
//!
//! Convention (same as the course IBL exercise): right-handed, y up.
//!
//!        v=0  +----------------------------------+   straight up (+y)
//!      v=0.5  |+z      -x       -z       +x    +z|   the horizon
//!        v=1  +----------------------------------+   straight down (-y)
//!            u=0      0.25      0.5      0.75    1
//!
//! The middle of the image (u = 0.5) is straight ahead, -z; u grows toward
//! +x. A map is seen from the INSIDE, so it turns the opposite way from the
//! Earth texture wrapped around a sphere (`Sphere::local_uv`).

use crate::film::Color;
use crate::sampling::Rng;
use crate::vec3::Vec3;
use std::f64::consts::{PI, TAU};
use std::path::Path;

pub struct EnvMap {
    width: usize,
    height: usize,
    /// Linear HDR radiance, row 0 = top of the image (straight up).
    pixels: Vec<Color>,
    /// Turns the world around the y axis, in degrees, to put the sun where
    /// the shot needs it. Positive turns the image toward +x.
    pub rotation_deg: f64,
    /// Multiplies every lookup (a brightness knob for the light, separate
    /// from the camera exposure).
    pub intensity: f64,
    /// Tables for picking directions in proportion to their brightness.
    sampler: LuminanceSampler,
}

/// Importance sampling of the map by luminance (Pharr, Jakob and Humphreys,
/// Physically Based Rendering, 4th ed., sec. 12.5: "piecewise-constant 2D
/// distributions").
///
/// Each texel gets the weight  w(x, y) = luminance(texel) * sin(theta_y),
/// where theta_y is the texel row's angle from straight up. The sin is there
/// because the rows near the poles cover a much smaller piece of the sphere
/// than the rows at the horizon.
///
/// Picking a texel is done in two steps, both by inverting a running sum
/// (a cumulative distribution function, CDF) with a binary search:
///   1. a row, with probability = (row's total weight) / (total weight)
///   2. a column in that row, with probability = w(x, y) / (row's total)
struct LuminanceSampler {
    /// row_cdf[y] = sum of the weights of rows 0..=y, divided by the total.
    row_cdf: Vec<f64>,
    /// col_cdf[y * width + x] = running sum along row y, divided by the row total.
    col_cdf: Vec<f64>,
    /// w(x, y) / (sum of all weights), the probability of picking texel (x, y).
    texel_probability: Vec<f64>,
}

impl EnvMap {
    /// Load a Radiance `.hdr` file. Its values are already linear radiance
    /// (no sRGB decode, unlike the PNG/JPEG textures), and may be far above 1:
    /// the sun in an outdoor map is in the thousands.
    pub fn load(path: impl AsRef<Path>) -> Result<EnvMap, String> {
        let path = path.as_ref();
        let img = image::open(path).map_err(|e| format!("{}: {}", path.display(), e))?.into_rgb32f();
        let (w, h) = img.dimensions();
        let pixels = img.pixels().map(|p| Color::new(p.0[0] as f64, p.0[1] as f64, p.0[2] as f64)).collect();
        Ok(EnvMap::from_pixels(w as usize, h as usize, pixels))
    }

    /// Build a map from a function of (u, v), for tests.
    #[cfg(test)]
    pub fn from_fn(width: usize, height: usize, f: impl Fn(f64, f64) -> Color) -> EnvMap {
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                pixels.push(f((x as f64 + 0.5) / width as f64, (y as f64 + 0.5) / height as f64));
            }
        }
        EnvMap::from_pixels(width, height, pixels)
    }

    fn from_pixels(width: usize, height: usize, pixels: Vec<Color>) -> EnvMap {
        let sampler = LuminanceSampler::new(width, height, &pixels);
        EnvMap { width, height, pixels, rotation_deg: 0.0, intensity: 1.0, sampler }
    }

    /// Pick a random direction, bright parts of the map more often than dark
    /// ones. Returns the unit direction and its probability density per unit
    /// solid angle, p(w), which the Monte Carlo estimate divides by.
    pub fn sample_direction(&self, rng: &mut Rng) -> (Vec3, f64) {
        let s = &self.sampler;
        let y = pick(&s.row_cdf, rng.next_f64());
        let x = pick(&s.col_cdf[y * self.width..(y + 1) * self.width], rng.next_f64());
        // A uniformly random point inside the chosen texel.
        let u = (x as f64 + rng.next_f64()) / self.width as f64;
        let v = (y as f64 + rng.next_f64()) / self.height as f64;
        let dir = self.uv_to_direction(u, v);
        (dir, self.pdf_of_uv(u, v))
    }

    /// Probability density per unit solid angle that `sample_direction`
    /// returns direction `dir`. Multiple importance sampling needs it for
    /// directions found by the OTHER strategy (a cosine ray that escaped).
    pub fn pdf(&self, dir: Vec3) -> f64 {
        let (u, v) = self.direction_to_uv(dir);
        self.pdf_of_uv(u.rem_euclid(1.0), v)
    }

    /// Density change from the image to the sphere. A texel is 1/W by 1/H of
    /// the (u, v) square, so the density over (u, v) is P(texel) * W * H. The
    /// map covers phi in [0, 2pi] and theta in [0, pi], and a patch du dv
    /// covers solid angle dw = (2pi du)(pi dv) sin(theta), hence
    ///
    ///   p(w) = P(texel) * W * H / (2 pi^2 sin(theta))
    fn pdf_of_uv(&self, u: f64, v: f64) -> f64 {
        let x = ((u * self.width as f64) as usize).min(self.width - 1);
        let y = ((v.clamp(0.0, 1.0) * self.height as f64) as usize).min(self.height - 1);
        let sin_theta = (v * PI).sin();
        if sin_theta <= 0.0 {
            return 0.0;
        }
        let p_uv = self.sampler.texel_probability[y * self.width + x] * (self.width * self.height) as f64;
        p_uv / (2.0 * PI * PI * sin_theta)
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Light arriving from world direction `dir` (need not be unit length).
    pub fn radiance(&self, dir: Vec3) -> Color {
        let (u, v) = self.direction_to_uv(dir);
        self.sample(u, v) * self.intensity
    }

    /// Equirectangular mapping, direction -> (u, v):
    ///
    ///   u = atan2(d.x, -d.z) / 2pi + 0.5   longitude, measured from -z toward +x
    ///   v = acos(d.y) / pi                  angle down from straight up
    pub fn direction_to_uv(&self, dir: Vec3) -> (f64, f64) {
        let d = dir.normalize();
        let u = d.x.atan2(-d.z) / TAU + 0.5 - self.rotation_deg / 360.0;
        // Clamp: rounding can push d.y a hair past 1, and acos(1.0000001) = NaN.
        let v = d.y.clamp(-1.0, 1.0).acos() / PI;
        (u, v)
    }

    /// Inverse mapping, (u, v) -> unit direction. Used by the tests and to
    /// find where the brightest texel (the sun) is.
    pub fn uv_to_direction(&self, u: f64, v: f64) -> Vec3 {
        let phi = (u + self.rotation_deg / 360.0 - 0.5) * TAU;
        let theta = v * PI;
        Vec3::new(theta.sin() * phi.sin(), theta.cos(), -theta.sin() * phi.cos())
    }

    /// Bilinear lookup (Texture Mapping lecture): blend the four texels around
    /// (u, v). u wraps around (it is an angle); v is clamped (the poles don't
    /// wrap). A NaN coordinate returns loud magenta so the bug is visible.
    pub fn sample(&self, u: f64, v: f64) -> Color {
        if !u.is_finite() || !v.is_finite() {
            return Color::new(1.0, 0.0, 1.0);
        }
        // Texel centers sit at (i + 0.5) / width, hence the - 0.5.
        let x = u.rem_euclid(1.0) * self.width as f64 - 0.5;
        let y = v.clamp(0.0, 1.0) * self.height as f64 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let top = self.texel(x0, y0) * (1.0 - fx) + self.texel(x0 + 1, y0) * fx;
        let bottom = self.texel(x0, y0 + 1) * (1.0 - fx) + self.texel(x0 + 1, y0 + 1) * fx;
        top * (1.0 - fy) + bottom * fy
    }

    fn texel(&self, x: i64, y: i64) -> Color {
        let x = x.rem_euclid(self.width as i64) as usize;
        let y = y.clamp(0, self.height as i64 - 1) as usize;
        self.pixels[y * self.width + x]
    }

    /// Direction and value of the brightest texel (by luminance).
    pub fn brightest(&self) -> (Vec3, Color) {
        let (i, c) = self
            .pixels
            .iter()
            .enumerate()
            .max_by(|a, b| luminance(*a.1).total_cmp(&luminance(*b.1)))
            .expect("empty map");
        let (x, y) = (i % self.width, i / self.width);
        let u = (x as f64 + 0.5) / self.width as f64;
        let v = (y as f64 + 0.5) / self.height as f64;
        (self.uv_to_direction(u, v), *c)
    }
}

impl LuminanceSampler {
    fn new(width: usize, height: usize, pixels: &[Color]) -> LuminanceSampler {
        let mut weights = Vec::with_capacity(width * height);
        for y in 0..height {
            let sin_theta = ((y as f64 + 0.5) / height as f64 * PI).sin();
            for x in 0..width {
                // The tiny floor keeps every direction possible (p > 0), which
                // the estimate needs to stay unbiased where the map is black.
                weights.push(luminance(pixels[y * width + x]).max(1e-6) * sin_theta);
            }
        }
        let total: f64 = weights.iter().sum();
        let mut row_cdf = Vec::with_capacity(height);
        let mut col_cdf = Vec::with_capacity(width * height);
        let mut running = 0.0;
        for row in weights.chunks(width) {
            let row_total: f64 = row.iter().sum();
            let mut along = 0.0;
            for w in row {
                along += w;
                col_cdf.push(along / row_total);
            }
            running += row_total;
            row_cdf.push(running / total);
        }
        let texel_probability = weights.iter().map(|w| w / total).collect();
        LuminanceSampler { row_cdf, col_cdf, texel_probability }
    }
}

/// Inverse CDF: the first index whose running sum exceeds `r` (binary search).
fn pick(cdf: &[f64], r: f64) -> usize {
    cdf.partition_point(|&c| c <= r).min(cdf.len() - 1)
}

/// Perceived brightness of a linear RGB color (Rec. 709 weights).
pub fn luminance(c: Color) -> f64 {
    0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> EnvMap {
        EnvMap::from_fn(64, 32, |u, v| Color::new(u, v, 0.0))
    }

    fn assert_uv(got: (f64, f64), u: f64, v: f64) {
        assert!((got.0 - u).abs() < 1e-9 && (got.1 - v).abs() < 1e-9, "expected ({}, {}) got {:?}", u, v, got);
    }

    #[test]
    fn axis_directions_land_where_the_convention_says() {
        let m = map();
        assert_uv(m.direction_to_uv(Vec3::new(0.0, 0.0, -1.0)), 0.5, 0.5); // ahead
        assert_uv(m.direction_to_uv(Vec3::new(1.0, 0.0, 0.0)), 0.75, 0.5); // right
        assert_uv(m.direction_to_uv(Vec3::new(-1.0, 0.0, 0.0)), 0.25, 0.5); // left
        assert_eq!(m.direction_to_uv(Vec3::new(0.0, 1.0, 0.0)).1, 0.0); // up
        assert_eq!(m.direction_to_uv(Vec3::new(0.0, -1.0, 0.0)).1, 1.0); // down
    }

    #[test]
    fn uv_to_direction_inverts_direction_to_uv() {
        let mut m = map();
        m.rotation_deg = 37.0;
        for d in [Vec3::new(0.3, 0.5, -0.8), Vec3::new(-0.9, -0.2, 0.4), Vec3::new(0.1, 0.9, 0.2)] {
            let d = d.normalize();
            let (u, v) = m.direction_to_uv(d);
            assert!((m.uv_to_direction(u, v) - d).length() < 1e-9);
        }
    }

    #[test]
    fn rotation_turns_the_map_around_y() {
        let mut m = map();
        m.rotation_deg = 90.0;
        // After a 90 degree turn toward +x, what was straight ahead is on the right.
        assert_uv(m.direction_to_uv(Vec3::new(1.0, 0.0, 0.0)), 0.5, 0.5);
    }

    #[test]
    fn unnormalized_and_nearly_vertical_directions_are_not_nan() {
        let m = map();
        let c = m.radiance(Vec3::new(0.0, 5.0, 1e-17));
        assert!(c.x.is_finite() && c.y.is_finite() && c.z.is_finite());
        assert!(m.radiance(Vec3::new(0.0, 2.0, 0.0)).y < 0.05);
    }

    #[test]
    fn sample_wraps_u_and_clamps_v() {
        let m = EnvMap::from_fn(4, 2, |u, _| if u < 0.5 { Color::new(1.0, 1.0, 1.0) } else { Color::new(0.0, 0.0, 0.0) });
        // The seam at u = 0 is halfway between the last texel (black) and the first (white).
        assert!((m.sample(0.0, 0.5).x - 0.5).abs() < 1e-9);
        assert_eq!(m.sample(1.0, 0.5), m.sample(0.0, 0.5));
        assert_eq!(m.sample(0.125, -3.0), m.sample(0.125, 0.0));
        assert_eq!(m.sample(f64::NAN, 0.5), Color::new(1.0, 0.0, 1.0));
    }

    #[test]
    fn brightest_finds_the_sun() {
        let sun_dir = Vec3::new(0.6, 0.3, -0.5).normalize();
        let probe = map();
        let (su, sv) = probe.direction_to_uv(sun_dir);
        let m = EnvMap::from_fn(256, 128, |u, v| {
            if (u - su).abs() < 0.004 && (v - sv).abs() < 0.008 { Color::new(500.0, 400.0, 300.0) } else { Color::new(0.5, 0.5, 0.5) }
        });
        let (d, c) = m.brightest();
        assert!(c.x > 100.0);
        assert!(d.dot(sun_dir) > 0.999, "found {}", d);
    }

    #[test]
    fn pick_inverts_the_cdf() {
        let cdf = [0.1, 0.5, 0.5, 1.0];
        assert_eq!(pick(&cdf, 0.0), 0);
        assert_eq!(pick(&cdf, 0.3), 1);
        assert_eq!(pick(&cdf, 0.6), 3); // index 2 has zero weight, never picked
        assert_eq!(pick(&cdf, 0.999), 3);
    }

    #[test]
    fn importance_samples_land_on_the_sun_in_proportion_to_its_light() {
        // Sky of 1 everywhere, plus a sun texel patch at 10000.
        let probe = map();
        let sun_dir = Vec3::new(-0.4, 0.4, -0.8).normalize();
        let (su, sv) = probe.direction_to_uv(sun_dir);
        let m = EnvMap::from_fn(128, 64, |u, v| {
            if (u - su).abs() < 0.01 && (v - sv).abs() < 0.02 { Color::new(1e4, 1e4, 1e4) } else { Color::new(1.0, 1.0, 1.0) }
        });
        let mut rng = Rng::new(1);
        let n = 20_000;
        let near_sun = (0..n).filter(|_| m.sample_direction(&mut rng).0.dot(sun_dir) > 0.99).count();
        // Uniform sampling would hit this patch well under 1% of the time.
        assert!(near_sun as f64 / n as f64 > 0.9, "{}", near_sun);
    }

    #[test]
    fn pdf_integrates_to_one_over_the_sphere() {
        // Monte Carlo with uniform sphere directions: E[p(w) / (1 / 4pi)] = 1.
        let m = EnvMap::load("assets/venice_sunset_1k.hdr").unwrap();
        let mut rng = Rng::new(2);
        let n = 400_000;
        let mut sum = 0.0;
        for _ in 0..n {
            let z = 1.0 - 2.0 * rng.next_f64();
            let phi = TAU * rng.next_f64();
            let r = (1.0 - z * z).sqrt();
            sum += m.pdf(Vec3::new(r * phi.cos(), z, r * phi.sin())) * 4.0 * PI;
        }
        assert!((sum / n as f64 - 1.0).abs() < 0.05, "{}", sum / n as f64);
    }

    #[test]
    fn sampled_pdf_matches_pdf_of_the_direction() {
        let mut m = EnvMap::load("assets/venice_sunset_1k.hdr").unwrap();
        m.rotation_deg = -61.0;
        let mut rng = Rng::new(3);
        for _ in 0..1000 {
            let (d, p) = m.sample_direction(&mut rng);
            assert!((d.length() - 1.0).abs() < 1e-9);
            let q = m.pdf(d);
            assert!((p - q).abs() <= 1e-6 * p.max(1.0), "{} vs {}", p, q);
        }
    }

    #[test]
    fn loads_the_venice_hdr() {
        let m = EnvMap::load("assets/venice_sunset_1k.hdr").unwrap();
        assert_eq!((m.width(), m.height()), (1024, 512));
        // HDR: the sun is far brighter than a display's 1.0.
        assert!(luminance(m.brightest().1) > 100.0);
    }
}
