//! Film: an in-memory RGB image the renderer writes into, which can be
//! archived to a PNG file.

use crate::vec3::Vec3;
use std::path::Path;

/// RGB color with components in [0, 1].
pub type Color = Vec3;

pub struct Film {
    width: u32,
    height: u32,
    pixels: Vec<Color>,
}

impl Film {
    /// A film of the given size, cleared to black.
    pub fn new(width: u32, height: u32) -> Film {
        Film {
            width,
            height,
            pixels: vec![Color::new(0.0, 0.0, 0.0); (width * height) as usize],
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn aspect(&self) -> f64 {
        self.width as f64 / self.height as f64
    }

    /// (x, y) with (0, 0) at the top-left, matching PNG row order.
    pub fn set_pixel(&mut self, x: u32, y: u32, color: Color) {
        let i = self.index(x, y);
        self.pixels[i] = color;
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> Color {
        self.pixels[self.index(x, y)]
    }

    /// Write the film to a PNG, clamping each channel to [0, 1] -> [0, 255].
    pub fn save_png<P: AsRef<Path>>(&self, path: P) -> image::ImageResult<()> {
        let mut img = image::RgbImage::new(self.width, self.height);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgb(to_rgb8(self.get_pixel(x, y)));
        }
        img.save(path)
    }

    fn index(&self, x: u32, y: u32) -> usize {
        assert!(x < self.width && y < self.height, "pixel ({}, {}) out of bounds", x, y);
        (y * self.width + x) as usize
    }
}

pub fn to_rgb8(c: Color) -> [u8; 3] {
    let q = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [q(c.x), q(c.y), q(c.z)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_film_is_black_with_correct_size() {
        let film = Film::new(4, 3);
        assert_eq!(film.width(), 4);
        assert_eq!(film.height(), 3);
        assert_eq!(film.get_pixel(3, 2), Color::new(0.0, 0.0, 0.0));
    }

    #[test]
    fn set_then_get_pixel() {
        let mut film = Film::new(4, 3);
        let c = Color::new(0.2, 0.4, 0.6);
        film.set_pixel(1, 2, c);
        assert_eq!(film.get_pixel(1, 2), c);
        assert_eq!(film.get_pixel(2, 1), Color::new(0.0, 0.0, 0.0));
    }

    #[test]
    #[should_panic]
    fn out_of_bounds_pixel_panics() {
        Film::new(4, 3).set_pixel(4, 0, Color::new(1.0, 1.0, 1.0));
    }

    #[test]
    fn color_conversion_clamps() {
        assert_eq!(to_rgb8(Color::new(-1.0, 0.5, 2.0)), [0, 128, 255]);
    }

    #[test]
    fn png_round_trip() {
        let mut film = Film::new(3, 2);
        film.set_pixel(0, 0, Color::new(1.0, 0.0, 0.0));
        film.set_pixel(2, 0, Color::new(0.0, 1.0, 0.0));
        film.set_pixel(1, 1, Color::new(0.0, 0.0, 1.0));

        let path = std::env::temp_dir().join("ray_tracer_film_test.png");
        film.save_png(&path).unwrap();
        let img = image::open(&path).unwrap().to_rgb8();
        std::fs::remove_file(&path).ok();

        assert_eq!(img.dimensions(), (3, 2));
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(img.get_pixel(2, 0).0, [0, 255, 0]);
        assert_eq!(img.get_pixel(1, 1).0, [0, 0, 255]);
        assert_eq!(img.get_pixel(1, 0).0, [0, 0, 0]);
    }
}
