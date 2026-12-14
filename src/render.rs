//! The render loop: camera rays -> `trace` -> tone mapping -> film.
//!
//! `trace` is a recursive (Whitted-style) ray tracer extended for image-based
//! lighting: mirror and glass surfaces spawn reflected and refracted rays,
//! diffuse surfaces send one random ray into the environment, and every ray
//! that escapes the scene returns the light of the HDR map in its direction.

use crate::camera::Camera;
use crate::film::{Color, Film};
use crate::material::{Glass, diffuse_color, shade_pixel};
use crate::optics::{reflect, refract, schlick};
use crate::ray::Ray;
use crate::sampling::{Rng, cosine_direction};
use crate::envmap::EnvMap;
use crate::scene::{EnvSampling, SURFACE_EPS, Scene};
use crate::shape::HitRecord;
use std::f64::consts::PI;

/// Bounces followed before a path is cut off (returns black). Glass needs
/// many: near grazing angles Fresnel reflects ~80% at every inner surface, so
/// light that got in bounces around inside for a while (with 6 bounces a
/// grazing ray through a sphere lost 5% of its light; with 10, 2%).
pub const MAX_DEPTH: u32 = 10;

/// Diffuse bounces stop sooner: each one costs a full random path, and after
/// a few the light that is left is small. Past the cut a diffuse surface
/// keeps only its other terms (emission, point lights, ambient, mirror), so
/// light that bounced between diffuse surfaces many times comes out slightly
/// too dark.
pub const MAX_DIFFUSE_DEPTH: u32 = 3;

const BLACK: Color = Color { x: 0.0, y: 0.0, z: 0.0 };

/// How film values (linear light, any size) become displayable pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToneMap {
    /// Clamp to [0, 1] then gamma: what the renderer did before HDR. Fine
    /// for point-lit scenes, but anything brighter than 1 clips to white.
    GammaOnly,
    /// Reinhard et al. 2002, global operator: c / (1 + c), then gamma.
    Reinhard,
}

#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    /// n x n camera rays per pixel.
    pub samples_per_axis: u32,
    /// Brightness multiplier applied before tone mapping. In photographic
    /// stops: exposure = 2^stops.
    pub exposure: f64,
    pub tone_map: ToneMap,
}

impl RenderOptions {
    /// The original renderer's output: no exposure change, gamma only.
    pub fn basic(samples_per_axis: u32) -> RenderOptions {
        RenderOptions { samples_per_axis, exposure: 1.0, tone_map: ToneMap::GammaOnly }
    }
}

/// Color seen along one ray, for the tests.
#[cfg(test)]
pub fn trace(scene: &Scene, ray: &Ray) -> Color {
    trace_path(scene, ray, 0, &mut Rng::new(0))
}

/// Light arriving at the ray origin along `ray`, after `depth` bounces.
pub fn trace_path(scene: &Scene, ray: &Ray, depth: u32, rng: &mut Rng) -> Color {
    trace_ray(scene, ray, depth, rng, OnMiss::Full)
}

/// What a ray returns if it escapes to the environment map.
#[derive(Clone, Copy)]
enum OnMiss {
    /// All of the map's light (camera, mirror, glass and Cosine-mode rays).
    Full,
    /// Nothing: the cosine bounce in Luminance mode, whose light from the
    /// map was already counted by the luminance sample.
    Nothing,
    /// The MIS share of the map's light, for the cosine bounce in Mis mode.
    /// Holds the cosine density p_c(w) = cos(theta) / pi of the bounce.
    MisWeighted { cosine_pdf: f64 },
}

fn trace_ray(scene: &Scene, ray: &Ray, depth: u32, rng: &mut Rng, on_miss: OnMiss) -> Color {
    if depth > MAX_DEPTH {
        return BLACK;
    }
    let Some(hit) = scene.hit(ray) else {
        // MISS: the ray leaves the scene. With an environment map the
        // photograph IS the light, so this one line is the background, the
        // reflection in the mirror and the light the diffuse floor gathers.
        let light = scene.background_radiance(ray.direction());
        return match (on_miss, &scene.environment) {
            (OnMiss::Full, _) | (_, None) => light,
            (OnMiss::Nothing, _) => BLACK,
            (OnMiss::MisWeighted { cosine_pdf }, Some(env)) => {
                light * balance_heuristic(cosine_pdf, env.pdf(ray.direction()))
            }
        };
    };
    if let Some(glass) = hit.material.glass {
        return shade_glass(scene, &hit, ray, glass, depth, rng);
    }

    let m = &hit.material;
    // Emission + ambient + Blinn-Phong from the point lights (unchanged).
    let mut color = shade_pixel(scene, &hit, ray);

    // Image-based diffuse lighting. The diffuse integral
    //   L = (k_d / pi) * integral over the hemisphere of L_in(w) cos(theta) dw
    // is estimated with ONE direction w drawn with density cos(theta) / pi,
    // which makes the estimate just k_d * L_in(w) (see `cosine_direction`).
    // Many camera rays per pixel average the noise away. The Luminance and
    // Mis modes add a second direction aimed at the bright parts of the map.
    let kd = diffuse_color(scene, &hit);
    if let Some(env) = &scene.environment
        && kd.length() > 0.0
        && depth < MAX_DIFFUSE_DEPTH
    {
        let mode = scene.env_sampling;
        if mode != EnvSampling::Cosine {
            color += kd * direct_environment(scene, env, &hit, rng, mode == EnvSampling::Mis);
        }
        let w = cosine_direction(hit.normal, rng);
        let on_miss = match mode {
            EnvSampling::Cosine => OnMiss::Full,
            EnvSampling::Luminance => OnMiss::Nothing,
            EnvSampling::Mis => OnMiss::MisWeighted { cosine_pdf: hit.normal.dot(w).max(0.0) / PI },
        };
        let bounce = Ray::new(hit.point + hit.normal * SURFACE_EPS, w);
        let incoming = trace_ray(scene, &bounce, depth + 1, rng, on_miss);
        color += kd * clamp_firefly(incoming, scene.firefly_clamp);
    }

    // Perfect mirror (Whitted 1980): one ray in the reflected direction.
    if m.mirror.length() > 0.0 {
        let d = ray.direction().normalize();
        let bounce = Ray::new(hit.point + hit.normal * SURFACE_EPS, reflect(d, hit.normal));
        color += m.mirror * trace_path(scene, &bounce, depth + 1, rng);
    }
    color
}

/// Light from the map reaching a diffuse point DIRECTLY, divided by k_d.
/// Monte Carlo with one direction w drawn from the map's luminance
/// distribution (density p_l(w), see `EnvMap::sample_direction`):
///
///   integral of (1 / pi) L_env(w) cos(theta) dw  ~  L_env(w) cos(theta) / (pi p_l(w))
///
/// The sun, a few texels holding most of the light, is now picked most of
/// the time instead of almost never, and a shadow ray decides if it is seen.
///
/// With `mis`, the sample is weighted by the balance heuristic (Veach and
/// Guibas 1995) against the cosine sample, which can also find the same
/// direction: see `balance_heuristic`.
fn direct_environment(scene: &Scene, env: &EnvMap, hit: &HitRecord, rng: &mut Rng, mis: bool) -> Color {
    let (w, light_pdf) = env.sample_direction(rng);
    let cos_theta = hit.normal.dot(w);
    if cos_theta <= 0.0 || light_pdf <= 0.0 {
        return BLACK; // below the surface: no light from there
    }
    let shadow_ray = Ray::new(hit.point + hit.normal * SURFACE_EPS, w);
    if scene.is_blocked(&shadow_ray, f64::INFINITY) {
        return BLACK;
    }
    let weight = if mis { balance_heuristic(light_pdf, cos_theta / PI) } else { 1.0 };
    env.radiance(w) * (cos_theta / (PI * light_pdf) * weight)
}

/// Multiple importance sampling, balance heuristic (Veach and Guibas 1995).
///
/// The map's light reaches a diffuse point by two strategies: the luminance
/// sample (good at the small bright sun) and the cosine sample (good at the
/// big dim sky, and at directions near the normal). Counting both in full
/// would count that light twice; using only one throws away what the other
/// does well. Instead each strategy's sample is weighted by
///
///   weight = p_this(w) / (p_this(w) + p_other(w))
///
/// The two weights for any direction add to 1, so the light is counted
/// exactly once on average, and each direction is mostly trusted to the
/// strategy more likely to have produced it.
fn balance_heuristic(this_pdf: f64, other_pdf: f64) -> f64 {
    if this_pdf + other_pdf <= 0.0 { 0.0 } else { this_pdf / (this_pdf + other_pdf) }
}

/// A glass surface splits the light: a fraction R (Fresnel, by Schlick's
/// approximation) is reflected and 1 - R is refracted by Snell's law.
///
///   L = R * L_reflected + (1 - R) * L_refracted
///
/// Both rays are traced (no random choice), so glass adds no noise.
fn shade_glass(scene: &Scene, hit: &HitRecord, ray: &Ray, glass: Glass, depth: u32, rng: &mut Rng) -> Color {
    let d = ray.direction().normalize();
    let n = hit.normal; // faces the incoming ray, on either side
    // Entering (front face): air -> glass. Leaving (back face): glass -> air.
    let (n1, n2) = if hit.front_face { (1.0, glass.ior) } else { (glass.ior, 1.0) };
    let cos_i = -d.dot(n);
    let r = schlick(cos_i, n1, n2);

    // EPSILON FIX: start each new ray just off the surface ON THE SIDE IT
    // TRAVELS TO. The reflected ray stays on the incoming side (+n); the
    // refracted ray crosses the surface (-n). Offsetting the refracted ray by
    // +n would start it outside again, and it would re-hit the same surface.
    let reflected = Ray::new(hit.point + n * SURFACE_EPS, reflect(d, n));
    let mut color = trace_path(scene, &reflected, depth + 1, rng) * r;
    if let Some(t) = refract(d, n, n1 / n2) {
        let refracted = Ray::new(hit.point - n * SURFACE_EPS, t);
        color += trace_path(scene, &refracted, depth + 1, rng) * (1.0 - r);
    } // else: total internal reflection, r == 1 and all the light reflected.

    // Beer-Lambert: if this ray reached the hit from INSIDE the glass, it
    // travelled hit.t through it and lost exp(-sigma_a * distance).
    if !hit.front_face {
        let s = hit.t * ray.direction().length();
        color = color * beer_lambert(glass.absorption, s);
    }
    color
}

/// Fraction of light that survives distance `s` in a medium with absorption
/// coefficient `sigma_a`: exp(-sigma_a s), per channel.
pub fn beer_lambert(sigma_a: Color, s: f64) -> Color {
    Color::new((-sigma_a.x * s).exp(), (-sigma_a.y * s).exp(), (-sigma_a.z * s).exp())
}

/// FIREFLIES. The sun in an HDR map is a few texels thousands of times
/// brighter than the rest. A random diffuse ray finds it rarely, and that one
/// sample is so bright it leaves a white speck no amount of averaging removes
/// soon. Clamping what one diffuse bounce may return removes the specks at the
/// cost of a little energy (the price is bias: the image gets slightly darker
/// than the true answer). Importance sampling the map would fix it unbiased.
fn clamp_firefly(c: Color, max: f64) -> Color {
    Color::new(c.x.min(max), c.y.min(max), c.z.min(max))
}

/// Render the scene into `film`. Each pixel averages an n x n grid of rays
/// (n = `samples_per_axis`), then is tone mapped (shading is computed in
/// linear light; PNGs are viewed in sRGB).
///
/// Rows are split between all CPU cores. Every pixel has its own random
/// number generator seeded from its position, so a render is repeatable and
/// does not depend on which thread drew which row.
pub fn render(camera: &Camera, scene: &Scene, film: &mut Film, options: &RenderOptions) {
    let (w, h) = (film.width(), film.height());
    let n = options.samples_per_axis.max(1);
    let inv_samples = 1.0 / (n * n) as f64;

    let pixel = |x: u32, y: u32| -> Color {
        let mut rng = Rng::new((y as u64) * (w as u64) + x as u64);
        let mut sum = Color::new(0.0, 0.0, 0.0);
        for sy in 0..n {
            for sx in 0..n {
                let s = (x as f64 + (sx as f64 + 0.5) / n as f64) / w as f64;
                // Film row 0 is the top of the image, view-plane t = 0 is the bottom.
                let t = 1.0 - (y as f64 + (sy as f64 + 0.5) / n as f64) / h as f64;
                sum += trace_path(scene, &camera.get_ray(s, t), 0, &mut rng);
            }
        }
        tone_map(sum * inv_samples, options.exposure, options.tone_map)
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

/// Linear HDR color -> display value in [0, 1]:
///   1. exposure:  c = exposure * c
///   2. compress:  Reinhard c / (1 + c) maps [0, inf) into [0, 1) per channel,
///                 so a sky at 50 and a sun at 5000 both stay below white
///                 (GammaOnly skips this and the film clamps at 1)
///   3. encode:    c^(1/2.2) for the monitor
pub fn tone_map(c: Color, exposure: f64, op: ToneMap) -> Color {
    let c = c * exposure;
    let c = match op {
        ToneMap::GammaOnly => c,
        ToneMap::Reinhard => Color::new(c.x / (1.0 + c.x), c.y / (1.0 + c.y), c.z / (1.0 + c.z)),
    };
    gamma_correct(c)
}

fn gamma_correct(c: Color) -> Color {
    let g = |v: f64| v.max(0.0).powf(1.0 / 2.2);
    Color::new(g(c.x), g(c.y), g(c.z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envmap::EnvMap;
    use crate::light::PointLight;
    use crate::material::Material;
    use crate::plane::Plane;
    use crate::sphere::Sphere;
    use crate::vec3::Vec3;

    const BG: Color = Color { x: 0.25, y: 0.25, z: 0.25 };
    const WHITE: Color = Color { x: 1.0, y: 1.0, z: 1.0 };

    fn camera() -> Camera {
        Camera::new(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 1.0, 0.0),
            60.0,
            1.0,
        )
    }

    fn assert_color_near(a: Color, b: Color, tol: f64) {
        assert!((a - b).length() < tol, "expected {} got {}", b, a);
    }

    /// Environment that is `sky` above the horizon and `ground` below.
    fn two_tone_env(sky: Color, ground: Color) -> EnvMap {
        EnvMap::from_fn(64, 32, move |_, v| if v < 0.5 { sky } else { ground })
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
    fn miss_returns_the_environment_when_there_is_one() {
        let mut scene = Scene::new(BG, BG);
        scene.environment = Some(two_tone_env(Color::new(3.0, 4.0, 5.0), BG));
        let up = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.1, 1.0, 0.0));
        assert_color_near(trace(&scene, &up), Color::new(3.0, 4.0, 5.0), 1e-9);
    }

    #[test]
    fn mirror_sees_the_environment_behind_the_camera() {
        // Looking straight down at a mirror floor shows straight up.
        let mut scene = Scene::new(BG, BG);
        scene.environment = Some(two_tone_env(Color::new(2.0, 0.0, 0.0), Color::new(0.0, 0.0, 2.0)));
        scene.add_shape(Plane::ground(0.0, Material::mirror(Color::new(0.5, 0.5, 0.5))));
        let down = Ray::new(Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        assert_color_near(trace(&scene, &down), Color::new(1.0, 0.0, 0.0), 1e-9);
    }

    #[test]
    fn clear_glass_sphere_passes_almost_all_light_head_on() {
        // Head-on through a sphere: two surfaces, each reflecting R0 = 4%,
        // and the reflected rays see black. 0.96 * 0.96 = 0.9216 of the light
        // straight behind gets through (plus a sliver bounced inside).
        let mut scene = Scene::new(Color::new(0.0, 0.0, 0.0), BG);
        let env = EnvMap::from_fn(256, 128, |u, v| {
            if (u - 0.5).abs() < 0.05 && (v - 0.5).abs() < 0.05 { WHITE } else { Color::new(0.0, 0.0, 0.0) }
        });
        scene.environment = Some(env);
        scene.add_shape(Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, Material::glass(1.5, Color::new(0.0, 0.0, 0.0))));
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        let c = trace(&scene, &ray);
        assert!(c.x > 0.92 && c.x < 0.93, "got {}", c);
    }

    #[test]
    fn glass_conserves_energy_in_a_uniform_world() {
        // In a uniformly white world every path through clear glass ends in
        // white, so R + (1 - R) = 1 at any angle. Anything else means light
        // was created or lost (e.g. a wrong epsilon side or a missing TIR).
        let mut scene = Scene::new(WHITE, BG);
        scene.environment = Some(EnvMap::from_fn(8, 4, |_, _| WHITE));
        scene.add_shape(Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, Material::glass(1.5, Color::new(0.0, 0.0, 0.0))));
        for x in [0.0, 0.3, 0.7, 0.95, 0.999] {
            let ray = Ray::new(Vec3::new(x, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
            let c = trace(&scene, &ray);
            // Paths cut at MAX_DEPTH lose a little; edge rays bounce the most.
            assert!(c.x > 0.97 && c.x < 1.0 + 1e-9, "x = {}: {}", x, c);
        }
    }

    #[test]
    fn tinted_glass_absorbs_by_beer_lambert() {
        let sigma = Color::new(0.5, 0.0, 0.0);
        let mut scene = Scene::new(WHITE, BG);
        scene.environment = Some(EnvMap::from_fn(8, 4, |_, _| WHITE));
        scene.add_shape(Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, Material::glass(1.5, sigma)));
        let c = trace(&scene, &Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0)));
        // Green and blue pass; red loses about exp(-0.5 * 2) along the diameter.
        assert!(c.y > 0.99, "{}", c);
        assert!((c.x - (-1.0f64).exp()).abs() < 0.05, "{}", c);
        assert!((beer_lambert(sigma, 0.0) - WHITE).length() < 1e-12);
    }

    #[test]
    fn white_diffuse_floor_under_uniform_sky_converges_to_the_sky() {
        // The furnace test: a white Lambert floor in a uniform environment of
        // brightness L reflects exactly L. Averaging many random samples
        // must approach it.
        let mut scene = Scene::new(BG, Color::new(0.0, 0.0, 0.0));
        scene.environment = Some(EnvMap::from_fn(8, 4, |_, _| Color::new(2.0, 2.0, 2.0)));
        scene.add_shape(Plane::ground(0.0, Material::lambert(WHITE)));
        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        let mut rng = Rng::new(5);
        let n = 4000;
        let mut sum = Color::new(0.0, 0.0, 0.0);
        for _ in 0..n {
            sum += trace_path(&scene, &ray, 0, &mut rng);
        }
        assert_color_near(sum / n as f64, Color::new(2.0, 2.0, 2.0), 1e-9);
    }

    #[test]
    fn luminance_sampling_converges_to_the_same_answer_with_less_noise() {
        // White floor under a sky of 1 with a small sun: both estimators must
        // agree on the mean (no light counted twice or lost), and luminance
        // sampling must be much less noisy.
        let sun_dir = Vec3::new(0.3, 0.6, -0.5).normalize();
        let probe = EnvMap::from_fn(8, 4, |_, _| WHITE);
        let (su, sv) = probe.direction_to_uv(sun_dir);
        let make = |mode| {
            let mut scene = Scene::new(BG, Color::new(0.0, 0.0, 0.0));
            scene.environment = Some(EnvMap::from_fn(256, 128, |u, v| {
                if (u - su).abs() < 0.005 && (v - sv).abs() < 0.01 { Color::new(2000.0, 2000.0, 2000.0) } else { WHITE }
            }));
            scene.env_sampling = mode;
            scene.add_shape(Plane::ground(0.0, Material::lambert(Color::new(0.5, 0.5, 0.5))));
            scene
        };
        let stats = |scene: &Scene| {
            let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
            let mut rng = Rng::new(4);
            let n = 40_000;
            let xs: Vec<f64> = (0..n).map(|_| trace_path(scene, &ray, 0, &mut rng).x).collect();
            let mean = xs.iter().sum::<f64>() / n as f64;
            let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
            (mean, var)
        };
        let (m_cos, v_cos) = stats(&make(EnvSampling::Cosine));
        let (m_lum, v_lum) = stats(&make(EnvSampling::Luminance));
        let (m_mis, _) = stats(&make(EnvSampling::Mis));
        assert!((m_mis - m_lum).abs() / m_lum < 0.1, "mis {} luminance {}", m_mis, m_lum);
        assert!((m_cos - m_lum).abs() / m_lum < 0.1, "cosine {} luminance {}", m_cos, m_lum);
        // Measured: about 3.5x less variance here; with a smaller, brighter sun (as in
        // a real map) the gap grows, because the cosine estimate's variance
        // grows with the sun's brightness squared.
        assert!(v_lum * 3.0 < v_cos, "variance cosine {} luminance {}", v_cos, v_lum);
    }

    #[test]
    fn diffuse_ball_is_brighter_on_the_side_facing_the_bright_sky() {
        let mut scene = Scene::new(BG, Color::new(0.0, 0.0, 0.0));
        scene.environment = Some(two_tone_env(Color::new(4.0, 4.0, 4.0), Color::new(0.1, 0.1, 0.1)));
        scene.add_shape(Sphere::new(Vec3::new(0.0, 0.0, 0.0), 1.0, Material::lambert(Color::new(0.5, 0.5, 0.5))));
        let average = |origin: Vec3| {
            let mut rng = Rng::new(9);
            let ray = Ray::new(origin, -origin.normalize());
            (0..2000).map(|_| trace_path(&scene, &ray, 0, &mut rng).x).sum::<f64>() / 2000.0
        };
        let top = average(Vec3::new(0.0, 5.0, 0.0));
        let bottom = average(Vec3::new(0.0, -5.0, 0.0));
        assert!(top > 1.8 && bottom < 0.3, "top {} bottom {}", top, bottom);
    }

    #[test]
    fn firefly_clamp_limits_one_diffuse_bounce() {
        let mut scene = Scene::new(BG, Color::new(0.0, 0.0, 0.0));
        scene.environment = Some(EnvMap::from_fn(8, 4, |_, _| Color::new(1000.0, 1000.0, 1000.0)));
        scene.add_shape(Plane::ground(0.0, Material::lambert(WHITE)));
        scene.firefly_clamp = 10.0;
        let ray = Ray::new(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        assert_color_near(trace(&scene, &ray), Color::new(10.0, 10.0, 10.0), 1e-9);
    }

    #[test]
    fn render_fills_every_pixel() {
        let scene = Scene::new(BG, Color::new(0.0, 0.0, 0.0));
        let mut film = Film::new(8, 6);
        render(&camera(), &scene, &mut film, &RenderOptions::basic(2));
        assert_eq!(film.get_pixel(7, 5), gamma_correct(BG));
    }

    #[test]
    fn gamma_keeps_black_and_white() {
        assert_eq!(gamma_correct(Color::new(0.0, 1.0, 0.0)), Color::new(0.0, 1.0, 0.0));
        assert!(gamma_correct(Color::new(0.5, 0.5, 0.5)).x > 0.5);
    }

    #[test]
    fn reinhard_keeps_bright_values_below_white_and_in_order() {
        let tm = |v: f64| tone_map(Color::new(v, v, v), 1.0, ToneMap::Reinhard).x;
        assert_eq!(tm(0.0), 0.0);
        assert!(tm(1.0) < tm(10.0) && tm(10.0) < tm(1000.0) && tm(1000.0) < 1.0);
        // Gamma only: everything past 1 is the same clipped white once the film clamps it.
        assert!(tone_map(Color::new(10.0, 10.0, 10.0), 1.0, ToneMap::GammaOnly).x > 1.0);
        // One stop up doubles the light before compression.
        assert_eq!(tone_map(WHITE, 2.0, ToneMap::Reinhard), tone_map(WHITE * 2.0, 1.0, ToneMap::Reinhard));
    }
}
