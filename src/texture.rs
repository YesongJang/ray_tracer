//! Image textures: load a picture and look up its color at (u, v).
//!
//! Convention used everywhere in this ray tracer:
//!   u = 0 .. 1 goes left -> right across the image,
//!   v = 0 .. 1 goes bottom -> top of the image.
//! Image files store the TOP row first, so the lookup flips v
//! (row = (1 - v) * height).

use crate::film::Color;
use std::path::Path;

pub struct Texture {
    width: usize,
    height: usize,
    /// Linear-light colors, row 0 = top row of the image.
    pixels: Vec<Color>,
}

/// Index into `Scene::textures`. Kept as a small id (instead of the image
/// itself) so `Material` stays a cheap `Copy` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureId(pub usize);

impl Texture {
    /// Load a PNG or JPEG. Image files are sRGB, but shading is done in
    /// linear light (the renderer gamma-corrects at the end), so each
    /// channel is converted with c^2.2 here.
    pub fn load(path: impl AsRef<Path>) -> Result<Texture, String> {
        let path = path.as_ref();
        let img = image::open(path).map_err(|e| format!("{}: {}", path.display(), e))?.to_rgb8();
        let (w, h) = img.dimensions();
        let to_linear = |c: u8| (c as f64 / 255.0).powf(2.2);
        let pixels = img.pixels().map(|p| Color::new(to_linear(p[0]), to_linear(p[1]), to_linear(p[2]))).collect();
        Ok(Texture { width: w as usize, height: h as usize, pixels })
    }

    /// Build a texture from a function of (u, v); used for the test grid.
    pub fn from_fn(width: usize, height: usize, f: impl Fn(f64, f64) -> Color) -> Texture {
        let mut pixels = Vec::with_capacity(width * height);
        for row in 0..height {
            for col in 0..width {
                let u = (col as f64 + 0.5) / width as f64;
                let v = 1.0 - (row as f64 + 0.5) / height as f64; // row 0 is the top (v = 1)
                pixels.push(f(u, v));
            }
        }
        Texture { width, height, pixels }
    }

    #[allow(dead_code)] // used by tests
    pub fn width(&self) -> usize {
        self.width
    }

    #[allow(dead_code)] // used by tests
    pub fn height(&self) -> usize {
        self.height
    }

    /// Color at (u, v) with bilinear filtering (blends the 4 nearest pixels
    /// so the picture does not look blocky up close). u wraps around (the
    /// left and right edges of a world map meet), v is clamped.
    pub fn sample(&self, u: f64, v: f64) -> Color {
        let x = u.rem_euclid(1.0) * self.width as f64 - 0.5;
        let y = (1.0 - v.clamp(0.0, 1.0)) * self.height as f64 - 0.5; // flip v: top row first
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);

        let px = |col: i64, row: i64| {
            let col = col.rem_euclid(self.width as i64) as usize;
            let row = row.clamp(0, self.height as i64 - 1) as usize;
            self.pixels[row * self.width + col]
        };
        let (x0, y0) = (x0 as i64, y0 as i64);
        let top = px(x0, y0) * (1.0 - fx) + px(x0 + 1, y0) * fx;
        let bottom = px(x0, y0 + 1) * (1.0 - fx) + px(x0 + 1, y0 + 1) * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

/// Test texture: a 12 x 6 grid (30° cells) with colors that show the
/// orientation at a glance — red grows with u (left -> right), green grows
/// with v (bottom -> top), a white cap at the top (v near 1 = north), and
/// white grid lines.
pub fn uv_test_texture() -> Texture {
    Texture::from_fn(1024, 512, |u, v| {
        let line = |t: f64, n: f64| {
            let f = (t * n).fract();
            f < 0.012 || f > 0.988
        };
        if v > 0.92 {
            Color::new(1.0, 1.0, 1.0)
        } else if line(u, 12.0) || line(v, 6.0) {
            Color::new(0.9, 0.9, 0.9)
        } else {
            Color::new(0.1 + 0.8 * u, 0.1 + 0.8 * v, 0.25)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_color_eq(a: Color, b: Color) {
        assert!((a - b).length() < 1e-9, "expected {} got {}", b, a);
    }

    /// 2 x 2 texture: top row red, green; bottom row blue, white.
    fn quad() -> Texture {
        Texture::from_fn(2, 2, |u, v| match (u < 0.5, v > 0.5) {
            (true, true) => Color::new(1.0, 0.0, 0.0),
            (false, true) => Color::new(0.0, 1.0, 0.0),
            (true, false) => Color::new(0.0, 0.0, 1.0),
            (false, false) => Color::new(1.0, 1.0, 1.0),
        })
    }

    #[test]
    fn pixel_centers_return_exact_colors_and_v_is_flipped() {
        let t = quad();
        // v = 0.75 is the TOP row of the image (stored first).
        assert_color_eq(t.sample(0.25, 0.75), Color::new(1.0, 0.0, 0.0));
        assert_color_eq(t.sample(0.75, 0.75), Color::new(0.0, 1.0, 0.0));
        assert_color_eq(t.sample(0.25, 0.25), Color::new(0.0, 0.0, 1.0));
        assert_color_eq(t.sample(0.75, 0.25), Color::new(1.0, 1.0, 1.0));
    }

    #[test]
    fn bilinear_blends_between_pixels() {
        let t = quad();
        // Halfway between red and green on the top row.
        assert_color_eq(t.sample(0.5, 0.75), Color::new(0.5, 0.5, 0.0));
    }

    #[test]
    fn u_wraps_around_and_v_is_clamped() {
        let t = quad();
        assert_color_eq(t.sample(1.25, 0.75), t.sample(0.25, 0.75));
        assert_color_eq(t.sample(-0.75, 0.25), t.sample(0.25, 0.25));
        assert_color_eq(t.sample(0.25, 5.0), t.sample(0.25, 0.75));
    }

    #[test]
    fn earth_map_loads_with_expected_size() {
        let t = Texture::load("assets/earth-map.jpg").unwrap();
        assert_eq!((t.width(), t.height()), (1024, 512));
        // The south pole (bottom of the map, v = 0) is Antarctic ice: bright.
        let s = t.sample(0.5, 0.01);
        assert!(s.x > 0.5 && s.y > 0.5 && s.z > 0.5, "{}", s);
        // The middle of the Pacific (u = 0.05, at the equator) is dark blue water.
        let p = t.sample(0.05, 0.5);
        assert!(p.z > p.x && p.length() < 0.3, "{}", p);
    }
}
