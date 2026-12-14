mod camera;
mod envmap;
mod film;
mod ibl_scenes;
mod light;
mod mat4;
mod material;
mod obj;
mod optics;
mod plane;
mod polymesh;
mod ray;
mod render;
mod sampling;
mod scene;
mod shape;
mod sphere;
mod texture;
mod transform;
mod vec3;

use camera::Camera;
use film::{Color, Film};
use light::PointLight;
use material::Material;
use plane::Plane;
use render::{RenderOptions, render};
use scene::Scene;
use sphere::Sphere;
use std::time::Instant;
use transform::Transform;
use vec3::Vec3;

const WIDTH: u32 = 1024;
const HEIGHT: u32 = 768;
/// 4 x 4 = 16 rays per pixel for smooth edges.
const SAMPLES_PER_AXIS: u32 = 4;
/// Mesh scenes test every triangle per ray (linear search), so they use
/// 3 x 3 = 9 rays per pixel to keep render times reasonable.
const MESH_SAMPLES_PER_AXIS: u32 = 3;

const RED: Color = Color { x: 0.75, y: 0.06, z: 0.05 };
const GREEN: Color = Color { x: 0.08, y: 0.50, z: 0.12 };
const BLUE: Color = Color { x: 0.06, y: 0.12, z: 0.70 };
const GOLD: Color = Color { x: 0.80, y: 0.55, z: 0.08 };
const GROUND: Color = Color { x: 0.45, y: 0.45, z: 0.45 };
const SKY: Color = Color { x: 0.18, y: 0.25, z: 0.42 };

fn gray(v: f64) -> Color {
    Color::new(v, v, v)
}

/// Four spheres of different sizes resting on the ground (y = radius).
fn add_four_spheres(scene: &mut Scene, materials: [Material; 4]) {
    let spheres = [
        (Vec3::new(-1.6, 1.0, 0.0), 1.0),
        (Vec3::new(0.9, 0.8, -1.2), 0.8),
        (Vec3::new(2.4, 0.6, 1.0), 0.6),
        (Vec3::new(-0.1, 0.5, 1.7), 0.5),
    ];
    for ((center, radius), m) in spheres.into_iter().zip(materials) {
        scene.add_shape(Sphere::new(center, radius, m));
    }
}

fn glossy(c: Color, shininess: f64) -> Material {
    Material::blinn_phong(c, gray(0.5), shininess)
}

/// Image 1: Blinn-Phong on every sphere, white key light + soft cool fill.
fn blinn_phong_scene() -> Scene {
    let mut scene = Scene::new(SKY, gray(0.05));
    scene.add_shape(Plane::ground(0.0, Material::lambert(GROUND)));
    add_four_spheres(&mut scene, [glossy(RED, 60.0), glossy(GREEN, 60.0), glossy(BLUE, 60.0), glossy(GOLD, 60.0)]);
    scene.add_light(PointLight::new(Vec3::new(-6.0, 8.0, 6.0), Color::new(0.95, 0.92, 0.85)));
    scene.add_light(PointLight::new(Vec3::new(7.0, 5.0, 4.0), Color::new(0.25, 0.30, 0.40)));
    scene
}

/// Image 2: Lambert only (no specular), low warm "sunset" light for long
/// shadows plus a weak blue sky fill.
fn lambert_scene() -> Scene {
    let mut scene = Scene::new(Color::new(0.30, 0.18, 0.15), gray(0.04));
    scene.add_shape(Plane::ground(0.0, Material::lambert(GROUND)));
    add_four_spheres(
        &mut scene,
        [Material::lambert(RED), Material::lambert(GREEN), Material::lambert(BLUE), Material::lambert(GOLD)],
    );
    scene.add_light(PointLight::new(Vec3::new(-7.0, 3.5, 9.0), Color::new(1.0, 0.62, 0.30)));
    scene.add_light(PointLight::new(Vec3::new(4.0, 9.0, 8.0), Color::new(0.12, 0.16, 0.30)));
    scene
}

/// Image 3: Lambert and Blinn-Phong side by side under two colored lights,
/// which cast two differently tinted shadows per sphere.
fn mixed_scene() -> Scene {
    let mut scene = Scene::new(gray(0.02), gray(0.03));
    scene.add_shape(Plane::ground(0.0, Material::lambert(gray(0.6))));
    add_four_spheres(
        &mut scene,
        [
            Material::lambert(gray(0.8)),                        // matte white
            Material::blinn_phong(gray(0.8), gray(0.7), 120.0),  // glossy white
            Material::lambert(GOLD),                             // matte gold
            Material::blinn_phong(BLUE, gray(0.6), 30.0),        // glossy blue
        ],
    );
    scene.add_light(PointLight::new(Vec3::new(-5.0, 6.0, 4.0), Color::new(0.95, 0.35, 0.55)));
    scene.add_light(PointLight::new(Vec3::new(5.0, 6.0, 3.0), Color::new(0.25, 0.70, 0.95)));
    scene
}

/// Image 4: four identical red spheres, shininess increasing left to right.
fn shininess_scene() -> Scene {
    let mut scene = Scene::new(SKY, gray(0.05));
    scene.add_shape(Plane::ground(0.0, Material::lambert(GROUND)));
    for (i, p) in [5.0, 20.0, 80.0, 400.0].into_iter().enumerate() {
        let x = -3.3 + 2.2 * i as f64;
        scene.add_shape(Sphere::new(Vec3::new(x, 0.9, 0.0), 0.9, Material::blinn_phong(RED, gray(0.6), p)));
    }
    scene.add_light(PointLight::new(Vec3::new(-2.0, 7.0, 7.0), Color::new(0.95, 0.95, 0.95)));
    scene.add_light(PointLight::new(Vec3::new(5.0, 6.0, 9.0), Color::new(0.20, 0.20, 0.25)));
    scene
}

/// Image 5: hardcoded pyramid — flat faces, hard edges.
fn pyramid_scene() -> Scene {
    let mut scene = Scene::new(SKY, gray(0.05));
    scene.add_shape(Plane::ground(0.0, Material::lambert(GROUND)));
    let t = Transform::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 30.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
    scene.add_shape(polymesh::pyramid(2.4, 1.8, glossy(GOLD, 40.0)).with_transform(t));
    scene.add_light(PointLight::new(Vec3::new(-6.0, 8.0, 6.0), Color::new(0.95, 0.92, 0.85)));
    scene.add_light(PointLight::new(Vec3::new(7.0, 5.0, 4.0), Color::new(0.25, 0.30, 0.40)));
    scene
}

/// Image 6: the same bumpy patch of connected triangles, flat shaded on
/// the left (face normals) and smooth shaded on the right (interpolated
/// vertex normals).
fn flat_vs_smooth_scene() -> Scene {
    let mut scene = Scene::new(SKY, gray(0.05));
    scene.add_shape(Plane::ground(0.0, Material::lambert(GROUND)));
    for (x, smooth) in [(-1.6, false), (1.6, true)] {
        let t = Transform::new(Vec3::new(x, 0.01, 0.0), Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0));
        scene.add_shape(polymesh::bump_patch(10, 3.0, 0.8, smooth, glossy(BLUE, 60.0)).with_transform(t));
    }
    scene.add_light(PointLight::new(Vec3::new(-4.0, 7.0, 6.0), Color::new(0.95, 0.92, 0.85)));
    scene.add_light(PointLight::new(Vec3::new(6.0, 4.0, 5.0), Color::new(0.25, 0.30, 0.40)));
    scene
}

/// Load every object of an .obj file into `scene`. Returns each object's
/// name and world bounding box.
fn add_obj(scene: &mut Scene, path: &str) -> Vec<(String, (Vec3, Vec3))> {
    let objects = obj::load_obj(path).unwrap_or_else(|e| panic!("could not read {}: {}", path, e));
    assert!(!objects.is_empty(), "{} has no faces", path);
    let mut boxes = Vec::new();
    let mut total = 0;
    for o in objects {
        println!("  {:<28} {:>7} triangles", o.name, o.mesh.triangle_count());
        total += o.mesh.triangle_count();
        boxes.push((o.name, o.mesh.bounds()));
        scene.add_shape(o.mesh);
    }
    println!("  {} triangles total", total);
    boxes
}

fn union(boxes: impl Iterator<Item = (Vec3, Vec3)>) -> (Vec3, Vec3) {
    boxes.reduce(|a, b| (vmin(a.0, b.0), vmax(a.1, b.1))).expect("no boxes")
}

fn vmin(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

fn vmax(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

/// Camera on a sphere around `target`: azimuth 0 = looking down -z (from +z),
/// positive azimuth swings to the right (+x), elevation tilts up.
fn orbit(target: Vec3, distance: f64, azimuth_deg: f64, elevation_deg: f64) -> Vec3 {
    let (az, el) = (azimuth_deg.to_radians(), elevation_deg.to_radians());
    target + Vec3::new(az.sin() * el.cos(), el.sin(), az.cos() * el.cos()) * distance
}

fn save(film: &Film, name: &str) {
    std::fs::create_dir_all("renders").expect("create renders/");
    let path = format!("renders/{}", name);
    film.save_png(&path).expect("write png");
    println!("wrote {}", path);
}

fn render_job(name: &str, scene: &Scene, eye: Vec3, target: Vec3, fov: f64, samples: u32) {
    let mut film = Film::new(WIDTH, HEIGHT);
    let camera = Camera::new(eye, target, Vec3::new(0.0, 1.0, 0.0), fov, film.aspect());
    let start = Instant::now();
    render(&camera, scene, &mut film, &RenderOptions::basic(samples));
    println!("rendered {} in {:.1}s", name, start.elapsed().as_secs_f64());
    save(&film, name);
}

fn run_stage2() {
    let jobs: [(&str, Scene, Vec3, Vec3, f64); 4] = [
        ("1_blinn_phong.png", blinn_phong_scene(), Vec3::new(0.0, 3.0, 9.0), Vec3::new(0.3, 0.6, 0.0), 40.0),
        ("2_lambert.png", lambert_scene(), Vec3::new(5.0, 3.0, 8.0), Vec3::new(0.2, 0.6, 0.0), 40.0),
        ("3_lambert_vs_blinn_phong.png", mixed_scene(), Vec3::new(-3.5, 5.5, 8.0), Vec3::new(0.4, 0.4, 0.0), 40.0),
        ("4_shininess.png", shininess_scene(), Vec3::new(0.0, 3.2, 12.0), Vec3::new(0.0, 0.7, 0.0), 30.0),
    ];
    for (name, scene, eye, target, fov) in jobs {
        render_job(name, &scene, eye, target, fov, SAMPLES_PER_AXIS);
    }
}

fn run_mesh_test() {
    render_job("5_pyramid.png", &pyramid_scene(), Vec3::new(0.0, 3.0, 7.0), Vec3::new(0.0, 0.7, 0.0), 40.0, SAMPLES_PER_AXIS);
    render_job("6_flat_vs_smooth.png", &flat_vs_smooth_scene(), Vec3::new(0.0, 4.5, 6.5), Vec3::new(0.0, 0.3, 0.0), 40.0, SAMPLES_PER_AXIS);
}

/// Render a single .obj model, framed automatically from its bounding box,
/// standing on a ground plane under two lights.
fn run_obj(path: &str, out: &str) {
    println!("loading {}", path);
    let mut scene = Scene::new(SKY, gray(0.06));
    let (lo, hi) = union(add_obj(&mut scene, path).into_iter().map(|(_, b)| b));
    let center = (lo + hi) * 0.5;
    let radius = (hi - lo).length() * 0.5;
    scene.add_shape(Plane::ground(lo.y, Material::lambert(GROUND)));
    scene.add_light(PointLight::new(center + Vec3::new(-2.0, 3.0, 3.0) * radius, Color::new(0.9, 0.88, 0.82)));
    scene.add_light(PointLight::new(center + Vec3::new(3.0, 1.5, 2.0) * radius, Color::new(0.25, 0.28, 0.35)));
    let eye = orbit(center, radius * 3.2, 20.0, 20.0);
    render_job(out, &scene, eye, center, 40.0, MESH_SAMPLES_PER_AXIS);
}

/// Render a modeled scene (vase + table + backdrop exported from
/// Blender/Maya) from three camera angles under four lights.
///
/// Export from Blender with File > Export > Wavefront (.obj), Forward = -Z,
/// Up = Y, "Normals" and "Triangulated Mesh" on, "Materials" on (for colors).
/// The room is assumed to open toward +z (Blender's front view); camera and
/// light placement is relative to the table + vase, so any scale works.
fn run_scene(path: &str, prefix: &str) {
    println!("loading {}", path);
    let mut scene = Scene::new(gray(0.02), gray(0.06));
    let mut boxes = add_obj(&mut scene, path);

    // Frame the "subject" = everything except the biggest object (the
    // backdrop), so the camera fits the table and vase, not the whole room.
    let diag = |b: &(Vec3, Vec3)| (b.1 - b.0).length();
    if boxes.len() > 1 {
        let biggest = (0..boxes.len()).max_by(|&i, &j| diag(&boxes[i].1).total_cmp(&diag(&boxes[j].1))).unwrap();
        println!("  framing everything except '{}'", boxes[biggest].0);
        boxes.remove(biggest);
    }
    let (lo, hi) = union(boxes.iter().map(|(_, b)| *b));
    let size = (hi - lo).length();
    let target = (lo + hi) * 0.5;

    // Key (warm, front-left, high), fill (cool, front-right, low), rim
    // (above and behind the subject), and a faint bounce from the front.
    let at = |x: f64, y: f64, z: f64| target + Vec3::new(x, y, z) * size;
    scene.add_light(PointLight::new(at(-0.9, 1.1, 1.1), Color::new(0.75, 0.69, 0.58)));
    scene.add_light(PointLight::new(at(1.2, 0.25, 0.9), Color::new(0.22, 0.26, 0.34)));
    scene.add_light(PointLight::new(at(0.3, 1.0, -0.45), Color::new(0.30, 0.30, 0.30)));
    scene.add_light(PointLight::new(at(0.0, -0.1, 1.6), Color::new(0.06, 0.05, 0.05)));

    // (name, azimuth, elevation, distance in subject sizes, vertical fov)
    let cams = [("1_front", 0.0, 10.0, 1.9, 35.0), ("2_left", -32.0, 25.0, 1.8, 35.0), ("3_high_right", 32.0, 48.0, 1.9, 35.0)];
    for (name, az, el, dist, fov) in cams {
        let eye = orbit(target, size * dist, az, el);
        render_job(&format!("{}_{}.png", prefix, name), &scene, eye, target, fov, MESH_SAMPLES_PER_AXIS);
    }
}

// ---------------------------------------------------------------------------
// Texture mapping (Option 1: Earth map)
// ---------------------------------------------------------------------------

const EARTH_MAP: &str = "assets/earth-map.jpg";

/// A unit-ish sphere wearing `texture`, spun `spin_deg` about its axis
/// (positive = turns the globe so places further WEST face the camera) and
/// tilted `tilt_deg` about z.
fn globe(scene: &mut Scene, texture: texture::TextureId, center: Vec3, radius: f64, spin_deg: f64, tilt_deg: f64) {
    let t = Transform::new(center, Vec3::new(0.0, spin_deg, tilt_deg), Vec3::new(radius, radius, radius));
    scene.add_shape(Sphere::with_transform(t, Material::textured(texture, gray(0.07), 20.0)));
}

/// Check the mapping with a grid texture before using the real map:
/// left = no spin, viewed from slightly above (white north cap must be at
/// the top, red must grow to the right); right = the same globe seen from
/// the north pole.
fn run_texture_test() {
    let mut scene = Scene::new(gray(0.15), gray(0.25));
    let grid = scene.add_texture(texture::uv_test_texture());
    globe(&mut scene, grid, Vec3::new(0.0, 0.0, 0.0), 1.0, 0.0, 0.0);
    scene.add_light(PointLight::new(Vec3::new(-3.0, 4.0, 8.0), gray(0.8)));
    render_job("8_uv_grid_test.png", &scene, orbit(Vec3::new(0.0, 0.0, 0.0), 4.5, 0.0, 20.0), Vec3::new(0.0, 0.0, 0.0), 35.0, 2);

    // Same globe with the real map and no spin: Africa / Greenwich must face
    // the camera, Europe above it, South America to the LEFT (west).
    let mut scene = Scene::new(gray(0.15), gray(0.25));
    let earth = scene.add_texture(texture::Texture::load(EARTH_MAP).expect("load earth map"));
    globe(&mut scene, earth, Vec3::new(0.0, 0.0, 0.0), 1.0, 0.0, 0.0);
    scene.add_light(PointLight::new(Vec3::new(-3.0, 4.0, 8.0), gray(0.8)));
    render_job("9_earth_check.png", &scene, Vec3::new(0.0, 0.0, 4.5), Vec3::new(0.0, 0.0, 0.0), 35.0, 2);
}

/// Tiny deterministic random numbers (so the starfield is the same every run).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// Part 2: the Earth against a starfield, lit by one point light (the Sun).
fn run_earth() {
    let mut scene = Scene::new(Color::new(0.0, 0.0, 0.0), gray(0.012));
    let earth = scene.add_texture(texture::Texture::load(EARTH_MAP).expect("load earth map"));

    // Turn the Atlantic toward the camera (the Americas on the left, Africa
    // and Europe on the right) and tilt the axis 23.4° like the real Earth.
    globe(&mut scene, earth, Vec3::new(0.0, 0.0, 0.0), 1.0, 50.0, -15.0);

    // Sun: one point light, up and to the left, slightly in front.
    scene.add_light(PointLight::new(Vec3::new(-45.0, 15.0, 14.0), Color::new(1.1, 1.05, 1.0)));

    // Starfield: a few hundred small self-lit spheres far behind the Earth,
    // spread to fill the camera's view at their distance.
    let eye = Vec3::new(0.6, 0.9, 4.6);
    let mut rng = Lcg(116);
    for _ in 0..450 {
        let z = rng.range(-120.0, -40.0);
        let d = eye.z - z;
        let pos = Vec3::new(rng.range(-0.55, 0.55) * d, rng.range(-0.42, 0.42) * d, z);
        let radius = 0.03 * d / 50.0 * rng.range(1.0, 2.8);
        let b = rng.range(0.55, 1.0).powf(2.0);
        let tint = rng.next();
        let color = if tint < 0.15 {
            Color::new(0.75, 0.85, 1.0) * b // a few bluish stars
        } else if tint < 0.25 {
            Color::new(1.0, 0.9, 0.75) * b // a few warm stars
        } else {
            gray(b)
        };
        scene.add_shape(Sphere::new(pos, radius, Material::emissive(color)));
    }

    render_job("earth.png", &scene, eye, Vec3::new(0.0, 0.05, 0.0), 32.0, SAMPLES_PER_AXIS);
}

const USAGE: &str = "\
usage:
  ray_tracer                      stage2 + mesh-test (+ scene assets/scene.obj if it exists)
  ray_tracer stage2               the four sphere/plane images from Stage 2
  ray_tracer mesh-test            hardcoded pyramid + flat-vs-smooth triangle patch
  ray_tracer obj <file.obj> [out.png]
  ray_tracer scene <file.obj> [prefix]   3 camera angles -> renders/<prefix>_*.png
  ray_tracer texture-test         uv grid on a sphere + unspun Earth (orientation check)
  ray_tracer earth                final image: textured Earth + starfield -> renders/earth.png
  ray_tracer ibl                  final project: every image-based lighting render -> renders/ibl_*.png
  ray_tracer ibl-preview          small, fast render of the IBL scene -> renders/ibl_preview.png
  ray_tracer ibl-noise            measurement: error vs samples for cosine, luminance and MIS sampling";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    match arg(0) {
        None => {
            run_stage2();
            run_mesh_test();
            if std::path::Path::new("assets/scene.obj").exists() {
                run_scene("assets/scene.obj", "scene");
            }
        }
        Some("stage2") => run_stage2(),
        Some("texture-test") => run_texture_test(),
        Some("earth") => run_earth(),
        Some("ibl") => ibl_scenes::run_all(),
        Some("ibl-preview") => ibl_scenes::run_preview(),
        Some("ibl-noise") => ibl_scenes::run_noise_measurement(),
        Some("mesh-test") => run_mesh_test(),
        Some("obj") => match arg(1) {
            Some(path) => run_obj(path, arg(2).unwrap_or("7_obj.png")),
            None => eprintln!("{}", USAGE),
        },
        Some("scene") => match arg(1) {
            Some(path) => run_scene(path, arg(2).unwrap_or("scene")),
            None => eprintln!("{}", USAGE),
        },
        _ => eprintln!("{}", USAGE),
    }
}
