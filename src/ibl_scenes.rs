//! Final project scenes: image-based lighting with an HDR environment map.
//!
//! One scene, five spheres on a floor, lit ONLY by a photograph of Venice at
//! sunset (no point lights). The same scene and camera are also rendered the
//! way the renderer worked before this project (flat background color, one
//! point light where the sun is, no mirror or glass, gamma only) for the
//! before-and-after pair.

use crate::camera::Camera;
use crate::envmap::EnvMap;
use crate::film::{Color, Film};
use crate::light::PointLight;
use crate::material::Material;
use crate::plane::Plane;
use crate::render::{RenderOptions, ToneMap, render};
use crate::scene::{EnvSampling, Scene};
use crate::sphere::Sphere;
use crate::vec3::Vec3;
use std::time::Instant;

pub const ENV_FILE: &str = "assets/venice_sunset_1k.hdr";
/// Turns the map so the setting sun sits ahead and to the left of the
/// camera, behind the glass, low on the horizon.
const ENV_ROTATION_DEG: f64 = -61.0;
/// Largest value one diffuse bounce may return (see `render::clamp_firefly`).
pub const FIREFLY_CLAMP: f64 = 20.0;

/// The camera shared by every image of the scene, so pairs line up exactly.
pub struct Shot {
    pub eye: Vec3,
    pub target: Vec3,
    pub vfov_deg: f64,
}

pub const HERO_SHOT: Shot = Shot {
    eye: Vec3 { x: 0.0, y: 1.5, z: 7.8 },
    target: Vec3 { x: 0.0, y: 0.8, z: 0.0 },
    vfov_deg: 34.0,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Lighting {
    /// The project: HDR map as background, reflection and light.
    Ibl { sampling: EnvSampling, firefly_clamp: bool },
    /// The renderer before the project, for the "before" image.
    BaseRenderer,
}

fn gray(v: f64) -> Color {
    Color::new(v, v, v)
}

pub fn load_env() -> EnvMap {
    let mut env = EnvMap::load(ENV_FILE).unwrap_or_else(|e| panic!("could not load the environment map: {}", e));
    env.rotation_deg = ENV_ROTATION_DEG;
    env
}

/// The spheres: (center, radius, material).
fn spheres() -> Vec<(Vec3, f64, Material)> {
    vec![
        // Hero: clear glass, index 1.5.
        (Vec3::new(0.0, 1.0, 0.0), 1.0, Material::glass(1.5, gray(0.0))),
        // Chrome: a mirror that keeps 90% of the light.
        (Vec3::new(-2.15, 0.8, -0.9), 0.8, Material::mirror(gray(0.9))),
        // Matte white: lit only by the photograph.
        (Vec3::new(2.1, 0.7, -0.7), 0.7, Material::lambert(gray(0.75))),
        // Green bottle glass: absorbs red and blue (Beer-Lambert).
        (Vec3::new(1.15, 0.5, 1.45), 0.5, Material::glass(1.52, Color::new(1.6, 0.12, 0.9))),
        // Gold: a mirror that reflects more red and green than blue.
        (Vec3::new(-1.05, 0.45, 1.6), 0.45, Material::mirror(Color::new(0.95, 0.72, 0.32))),
    ]
}

pub fn ibl_scene(lighting: Lighting, env: &EnvMap) -> Scene {
    let floor = Material::lambert(gray(0.5));
    match lighting {
        Lighting::Ibl { sampling, firefly_clamp } => {
            // No point lights and no ambient: every bit of light comes from the map.
            let mut scene = Scene::new(gray(0.0), gray(0.0));
            scene.environment = Some(load_env());
            scene.env_sampling = sampling;
            if firefly_clamp {
                scene.firefly_clamp = FIREFLY_CLAMP;
            }
            scene.add_shape(Plane::ground(0.0, floor));
            for (c, r, m) in spheres() {
                scene.add_shape(Sphere::new(c, r, m));
            }
            scene
        }
        Lighting::BaseRenderer => {
            // What the renderer could do before: a flat sky color, a little
            // ambient, and a warm point light placed where the sun is in the map.
            let (sun_dir, _) = env.brightest();
            let mut scene = Scene::new(Color::new(0.55, 0.45, 0.42), gray(0.12));
            scene.add_light(PointLight::new(sun_dir * 60.0, Color::new(1.0, 0.75, 0.5)));
            scene.add_shape(Plane::ground(0.0, floor));
            for (c, r, m) in spheres() {
                scene.add_shape(Sphere::new(c, r, m.without_reflection_or_refraction()));
            }
            scene
        }
    }
}

/// Render one image and report the measurement the poster needs:
/// resolution, samples, render time, threads.
pub fn render_shot(name: &str, scene: &Scene, shot: &Shot, size: (u32, u32), options: &RenderOptions) -> f64 {
    let mut film = Film::new(size.0, size.1);
    let camera = Camera::new(shot.eye, shot.target, Vec3::new(0.0, 1.0, 0.0), shot.vfov_deg, film.aspect());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let start = Instant::now();
    render(&camera, scene, &mut film, options);
    let secs = start.elapsed().as_secs_f64();
    let spp = options.samples_per_axis * options.samples_per_axis;
    println!("rendered {} ({}x{}, {} spp, {} threads) in {:.1}s", name, size.0, size.1, spp, threads, secs);
    crate::save(&film, name);
    secs
}

/// Exposure for the Venice map with Reinhard tone mapping, in stops.
const EXPOSURE_STOPS: f64 = 0.0;

fn ibl_options(samples_per_axis: u32) -> RenderOptions {
    RenderOptions { samples_per_axis, exposure: 2f64.powf(EXPOSURE_STOPS), tone_map: ToneMap::Reinhard }
}

/// `ray_tracer ibl-preview`: small and fast, for setting up the shot.
/// The settings of the final images.
const FINAL: Lighting = Lighting::Ibl { sampling: EnvSampling::Mis, firefly_clamp: true };

pub fn run_preview() {
    let env = load_env();
    let scene = ibl_scene(FINAL, &env);
    render_shot("ibl_preview.png", &scene, &HERO_SHOT, (640, 360), &ibl_options(4));
}

/// `ray_tracer ibl`: every image for the final project.
pub fn run_all() {
    let env = load_env();
    let (sun, value) = env.brightest();
    println!("environment {} ({}x{}), sun at {} with value {}", ENV_FILE, env.width(), env.height(), sun, value);
    let ibl = ibl_scene(FINAL, &env);

    // Hero image: full HD, 16 x 16 = 256 rays per pixel.
    render_shot("ibl_hero.png", &ibl, &HERO_SHOT, (1920, 1080), &ibl_options(16));

    // Before and after: same camera, same size, same sample count.
    let pair = (1280, 720);
    let base = ibl_scene(Lighting::BaseRenderer, &env);
    render_shot("ibl_before_point_light.png", &base, &HERO_SHOT, pair, &RenderOptions::basic(8));
    render_shot("ibl_after_environment_map.png", &ibl, &HERO_SHOT, pair, &ibl_options(8));

    // Known artifact and its fix: fireflies. Cosine sampling finds the sun
    // only by luck; MIS also aims at it, and weights the lucky hits down.
    let naive = ibl_scene(Lighting::Ibl { sampling: EnvSampling::Cosine, firefly_clamp: false }, &env);
    render_shot("ibl_bug_fireflies_cosine_sampling.png", &naive, &HERO_SHOT, pair, &ibl_options(8));
    render_shot("ibl_fix_mis_sampling.png", &ibl, &HERO_SHOT, pair, &ibl_options(8));

    // Tone mapping: the same HDR film shown with gamma only (clips) vs Reinhard.
    let gamma_only = RenderOptions { tone_map: ToneMap::GammaOnly, ..ibl_options(8) };
    render_shot("ibl_tonemap_gamma_only.png", &ibl, &HERO_SHOT, pair, &gamma_only);
}

/// Root-mean-square difference between two films (display values, 0..1).
fn rmse(a: &Film, b: &Film) -> f64 {
    let mut sum = 0.0;
    for y in 0..a.height() {
        for x in 0..a.width() {
            let d = a.get_pixel(x, y) - b.get_pixel(x, y);
            sum += d.dot(d) / 3.0;
        }
    }
    (sum / (a.width() * a.height()) as f64).sqrt()
}

fn render_film(scene: &Scene, size: (u32, u32), options: &RenderOptions) -> (Film, f64) {
    let mut film = Film::new(size.0, size.1);
    let s = &HERO_SHOT;
    let camera = Camera::new(s.eye, s.target, Vec3::new(0.0, 1.0, 0.0), s.vfov_deg, film.aspect());
    let start = Instant::now();
    render(&camera, scene, &mut film, options);
    (film, start.elapsed().as_secs_f64())
}

/// `ray_tracer ibl-noise`: the poster's measurement. Error against a
/// high-sample reference, versus samples per pixel and render time, for the
/// two ways of gathering light from the map. Neither uses the firefly clamp,
/// so both converge to the same (unbiased) answer.
pub fn run_noise_measurement() {
    let env = load_env();
    let size = (480, 270);
    let cosine = ibl_scene(Lighting::Ibl { sampling: EnvSampling::Cosine, firefly_clamp: false }, &env);
    let luminance = ibl_scene(Lighting::Ibl { sampling: EnvSampling::Luminance, firefly_clamp: false }, &env);
    let mis = ibl_scene(Lighting::Ibl { sampling: EnvSampling::Mis, firefly_clamp: false }, &env);
    let reference_axis = 48; // 2304 samples per pixel
    let (reference, secs) = render_film(&mis, size, &ibl_options(reference_axis));
    println!("reference: {}x{}, {} spp, {:.1}s", size.0, size.1, reference_axis * reference_axis, secs);
    crate::save(&reference, "ibl_noise_reference.png");

    let mut csv = String::from("method,spp,seconds,rmse\n");
    println!("{:<10} {:>5} {:>8} {:>8}", "method", "spp", "seconds", "RMSE");
    for (name, scene) in [("cosine", &cosine), ("luminance", &luminance), ("mis", &mis)] {
        for axis in [1, 2, 4, 8, 16] {
            let (film, secs) = render_film(scene, size, &ibl_options(axis));
            let e = rmse(&film, &reference);
            let spp = axis * axis;
            println!("{:<10} {:>5} {:>8.2} {:>8.4}", name, spp, secs, e);
            csv += &format!("{},{},{:.3},{:.5}\n", name, spp, secs, e);
            if axis == 4 {
                crate::save(&film, &format!("ibl_noise_{}_16spp.png", name));
            }
        }
    }
    std::fs::write("renders/ibl_noise.csv", csv).expect("write csv");
    println!("wrote renders/ibl_noise.csv");
}
