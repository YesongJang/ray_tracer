//! The render loop: camera rays -> scene hit -> shade_pixel -> film.

use crate::camera::Camera;
use crate::film::{Color, Film};
use crate::material::shade_pixel;
use crate::ray::Ray;
use crate::scene::Scene;

/// Color seen along one ray.
pub fn trace(scene: &Scene, ray: &Ray) -> Color {
    match scene.hit(ray) {
        Some(hit) => shade_pixel(scene, &hit, ray),
        None => scene.background,
    }
}

/// Render the scene into `film`. Each pixel averages an n x n grid of rays
/// (n = `samples_per_axis`) to smooth jagged edges, then is gamma corrected
/// (shading is computed in linear light; PNGs are viewed in sRGB).
///
/// Rows are split between all CPU cores (mesh scenes test every triangle
/// per ray, so they are much slower than the sphere scenes).
pub fn render(camera: &Camera, scene: &Scene, film: &mut Film, samples_per_axis: u32) {
    let (w, h) = (film.width(), film.height());
    let n = samples_per_axis.max(1);
    let inv_samples = 1.0 / (n * n) as f64;

    let pixel = |x: u32, y: u32| -> Color {
        let mut sum = Color::new(0.0, 0.0, 0.0);
        for sy in 0..n {
            for sx in 0..n {
                let s = (x as f64 + (sx as f64 + 0.5) / n as f64) / w as f64;
                // Film row 0 is the top of the image, view-plane t = 0 is the bottom.
                let t = 1.0 - (y as f64 + (sy as f64 + 0.5) / n as f64) / h as f64;
                sum += trace(scene, &camera.get_ray(s, t));
            }
        }
        gamma_correct(sum * inv_samples)
    };

    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as u32;
    // Interleave rows (thread k takes rows k, k + threads, ...) so every
    // thread gets a mix of cheap and expensive parts of the image.
    let rows: Vec<Vec<(u32, Vec<Color>)>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|k| {
                let pixel = &pixel;
                s.spawn(move || {
                    (k..h).step_by(threads as usize).map(|y| (y, (0..w).map(|x| pixel(x, y)).collect())).collect()
                })
            })
            .collect();
        handles.into_iter().map(|t| t.join().expect("render thread panicked")).collect()
    });
    for (y, row) in rows.into_iter().flatten() {
        for (x, c) in row.into_iter().enumerate() {
            film.set_pixel(x as u32, y, c);
        }
    }
}

fn gamma_correct(c: Color) -> Color {
    let g = |v: f64| v.max(0.0).powf(1.0 / 2.2);
    Color::new(g(c.x), g(c.y), g(c.z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::PointLight;
    use crate::material::Material;
    use crate::sphere::Sphere;
    use crate::vec3::Vec3;

    const BG: Color = Color { x: 0.25, y: 0.25, z: 0.25 };

    fn camera() -> Camera {
        Camera::new(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
            60.0,
            1.0,
        )
    }

    #[test]
    fn miss_returns_background_and_hit_is_shaded() {
        let mut scene = Scene::new(BG, Color::new(0.0, 0.0, 0.0));
        scene.add_shape(Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, Material::lambert(Color::new(1.0, 0.0, 0.0))));
        scene.add_light(PointLight::new(Vec3::new(0.0, 0.0, 0.0), Color::new(1.0, 1.0, 1.0)));

        let cam = camera();
        assert_eq!(trace(&scene, &cam.get_ray(0.0, 0.0)), BG);
        // Light at the eye, head-on: full diffuse red.
        let c = trace(&scene, &cam.get_ray(0.5, 0.5));
        assert!((c - Color::new(1.0, 0.0, 0.0)).length() < 1e-9);
    }

    #[test]
    fn render_fills_every_pixel() {
        let scene = Scene::new(BG, Color::new(0.0, 0.0, 0.0));
        let mut film = Film::new(8, 6);
        render(&camera(), &scene, &mut film, 2);
        assert_eq!(film.get_pixel(7, 5), gamma_correct(BG));
    }

    #[test]
    fn gamma_keeps_black_and_white() {
        assert_eq!(gamma_correct(Color::new(0.0, 1.0, 0.0)), Color::new(0.0, 1.0, 0.0));
        assert!(gamma_correct(Color::new(0.5, 0.5, 0.5)).x > 0.5);
    }
}
