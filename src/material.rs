//! Surface material and the Blinn-Phong shader (`shade_pixel`).

use crate::film::Color;
use crate::ray::Ray;
use crate::scene::Scene;
use crate::shape::HitRecord;
use crate::texture::TextureId;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// k_d: fraction of light scattered equally in all directions.
    pub diffuse: Color,
    /// k_s: color/strength of the highlight.
    pub specular: Color,
    /// p: Blinn-Phong exponent. Higher = smaller, sharper highlight.
    pub shininess: f64,
    /// Optional image texture. When set (and the hit has (u, v)), the
    /// texture color times `diffuse` is used as k_d. Keep `diffuse` white
    /// so the picture shows its own colors.
    pub texture: Option<TextureId>,
    /// Light the surface gives off by itself (added unlit, no shadows).
    /// Used for the stars.
    pub emission: Color,
    /// Perfect mirror reflection, per color channel (0 = none). Chrome is a
    /// gray near 1, gold a yellow. Traced in `render::trace`.
    pub mirror: Color,
    /// When set, the surface is a clear dielectric (glass, water): it
    /// reflects and refracts by the Fresnel term and ignores the Blinn-Phong
    /// terms above.
    pub glass: Option<Glass>,
}

/// A transparent material with index of refraction `ior` (air = 1, water =
/// 1.33, glass = 1.5, diamond = 2.42).
///
/// `absorption` is the Beer-Lambert coefficient sigma_a per scene unit, per
/// channel: light that travels a distance s inside keeps exp(-sigma_a s) of
/// itself. Zero is perfectly clear glass; absorbing more red than blue gives
/// a blue-green tint that deepens where the glass is thick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glass {
    pub ior: f64,
    pub absorption: Color,
}

impl Material {
    pub fn blinn_phong(diffuse: Color, specular: Color, shininess: f64) -> Material {
        let black = Color::new(0.0, 0.0, 0.0);
        Material { diffuse, specular, shininess, texture: None, emission: black, mirror: black, glass: None }
    }

    /// Lambert is Blinn-Phong with no specular term.
    pub fn lambert(diffuse: Color) -> Material {
        Material::blinn_phong(diffuse, Color::new(0.0, 0.0, 0.0), 1.0)
    }

    /// Diffuse color comes from an image texture; the specular highlight
    /// stays as it was.
    pub fn textured(texture: TextureId, specular: Color, shininess: f64) -> Material {
        Material { texture: Some(texture), ..Material::blinn_phong(Color::new(1.0, 1.0, 1.0), specular, shininess) }
    }

    /// A self-lit color (e.g. a star): looks the same from every side.
    pub fn emissive(color: Color) -> Material {
        Material { emission: color, ..Material::lambert(Color::new(0.0, 0.0, 0.0)) }
    }

    /// A pure mirror (no diffuse) reflecting `tint` of the incoming light.
    pub fn mirror(tint: Color) -> Material {
        Material { mirror: tint, ..Material::lambert(Color::new(0.0, 0.0, 0.0)) }
    }

    /// Clear or tinted glass (see `Glass`).
    pub fn glass(ior: f64, absorption: Color) -> Material {
        Material { glass: Some(Glass { ior, absorption }), ..Material::lambert(Color::new(0.0, 0.0, 0.0)) }
    }

    /// The same material as the base renderer (before this project) could
    /// draw it: mirror and glass dropped, so a before/after pair can show
    /// what the new code adds.
    pub fn without_reflection_or_refraction(self) -> Material {
        let gray = Color::new(0.5, 0.5, 0.5);
        match self.glass {
            // Glass has no diffuse color; show it as a shiny gray ball.
            Some(_) => Material::blinn_phong(gray * 0.6, gray, 80.0),
            None if self.mirror.length() > 0.0 => Material::blinn_phong(self.mirror * 0.6, gray, 80.0),
            None => self,
        }
    }
}

/// k_d at the hit: the material's diffuse color, times the texture color at
/// (u, v) when the material has a texture.
pub fn diffuse_color(scene: &Scene, hit: &HitRecord) -> Color {
    let m = &hit.material;
    match (m.texture, hit.uv) {
        (Some(id), Some((u, v))) => scene.textures[id.0].sample(u, v) * m.diffuse,
        _ => m.diffuse,
    }
}

/// Blinn-Phong shading with hard shadows at `hit`, seen along `ray`:
///
///   L = emission + k_a * I_a + sum over visible lights of
///         I * (k_d * max(0, n.l) + k_s * max(0, n.h)^p)
///
/// where l points to the light, v points to the eye and h = normalize(l + v).
/// The ambient coefficient k_a is taken to be k_d.
pub fn shade_pixel(scene: &Scene, hit: &HitRecord, ray: &Ray) -> Color {
    let m = &hit.material;
    let n = hit.normal;
    let v = -ray.direction().normalize();

    // Texture lookup: the pixel at (u, v) becomes the diffuse color k_d.
    let kd = diffuse_color(scene, hit);

    let mut color = m.emission + scene.ambient * kd;
    for light in &scene.lights {
        if scene.is_shadowed(hit, light.position) {
            continue;
        }
        let l = (light.position - hit.point).normalize();
        let n_dot_l = n.dot(l);
        if n_dot_l <= 0.0 {
            continue; // light is behind the surface
        }
        let h = (l + v).normalize();
        let spec = n.dot(h).max(0.0).powf(m.shininess);
        color += light.color * (kd * n_dot_l + m.specular * spec);
    }
    color
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::PointLight;
    use crate::plane::Plane;
    use crate::shape::Shape;
    use crate::sphere::Sphere;
    use crate::vec3::Vec3;

    const EPS: f64 = 1e-9;
    const WHITE: Color = Color { x: 1.0, y: 1.0, z: 1.0 };
    const BLACK: Color = Color { x: 0.0, y: 0.0, z: 0.0 };

    fn assert_color_eq(a: Color, b: Color) {
        assert!((a - b).length() < 1e-6, "expected {} got {}", b, a);
    }

    /// Ground plane lit from directly above, viewed from directly above.
    fn ground_scene(material: Material, light_pos: Vec3) -> (Scene, HitRecord, Ray) {
        let mut scene = Scene::new(BLACK, BLACK);
        scene.add_shape(Plane::ground(0.0, material));
        scene.add_light(PointLight::new(light_pos, WHITE));
        let ray = Ray::new(Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        let hit = scene.hit(&ray).unwrap();
        (scene, hit, ray)
    }

    #[test]
    fn lambert_head_on_returns_diffuse_color() {
        let kd = Color::new(0.2, 0.5, 0.8);
        let (scene, hit, ray) = ground_scene(Material::lambert(kd), Vec3::new(0.0, 10.0, 0.0));
        assert_color_eq(shade_pixel(&scene, &hit, &ray), kd);
    }

    #[test]
    fn lambert_follows_cosine_law() {
        // Light at 60° from the normal -> cos = 0.5.
        let kd = Color::new(1.0, 1.0, 1.0);
        let angle = 60f64.to_radians();
        let light = Vec3::new(10.0 * angle.sin(), 10.0 * angle.cos(), 0.0);
        let (scene, hit, ray) = ground_scene(Material::lambert(kd), light);
        assert_color_eq(shade_pixel(&scene, &hit, &ray), Color::new(0.5, 0.5, 0.5));
    }

    #[test]
    fn blinn_phong_peak_highlight_adds_full_specular() {
        // Light and eye both straight above: h = n, so n.h = 1 for any p.
        let m = Material::blinn_phong(Color::new(0.3, 0.0, 0.0), Color::new(0.5, 0.5, 0.5), 100.0);
        let (scene, hit, ray) = ground_scene(m, Vec3::new(0.0, 10.0, 0.0));
        assert_color_eq(shade_pixel(&scene, &hit, &ray), Color::new(0.8, 0.5, 0.5));
    }

    #[test]
    fn higher_shininess_gives_narrower_highlight() {
        // Off-peak highlight: larger p must give a smaller specular term.
        let light = Vec3::new(4.0, 10.0, 0.0);
        let dull = Material::blinn_phong(BLACK, WHITE, 5.0);
        let shiny = Material::blinn_phong(BLACK, WHITE, 200.0);
        let (s1, h1, r1) = ground_scene(dull, light);
        let (s2, h2, r2) = ground_scene(shiny, light);
        assert!(shade_pixel(&s1, &h1, &r1).x > shade_pixel(&s2, &h2, &r2).x);
    }

    #[test]
    fn light_below_surface_contributes_nothing() {
        let (scene, hit, ray) = ground_scene(Material::lambert(WHITE), Vec3::new(0.0, -10.0, 0.0));
        assert_color_eq(shade_pixel(&scene, &hit, &ray), BLACK);
    }

    #[test]
    fn texture_color_is_used_as_diffuse() {
        use crate::texture::Texture;
        // 2 x 1 texture: left pixel red, right pixel blue.
        let mut scene = Scene::new(BLACK, BLACK);
        let tex = scene.add_texture(Texture::from_fn(2, 1, |u, _| if u < 0.5 { Color::new(1.0, 0.0, 0.0) } else { Color::new(0.0, 0.0, 1.0) }));
        scene.add_shape(Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, Material::textured(tex, BLACK, 1.0)));
        scene.add_light(PointLight::new(Vec3::new(0.0, 0.0, 0.0), WHITE));
        // This ray hits the sphere 45° west of its front: u = 0.375, which is
        // a quarter of the way from the red pixel center (0.25) to the blue
        // one (0.75), so bilinear filtering gives 75% red + 25% blue.
        let ray = Ray::new(Vec3::new(-0.5_f64.sqrt(), 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = scene.hit(&ray).unwrap();
        let (u, _) = hit.uv.unwrap();
        assert!((u - 0.375).abs() < 1e-9);
        let c = shade_pixel(&scene, &hit, &ray);
        // Black specular: only the textured diffuse term, red = 3 x blue.
        assert!(c.x > 0.3 && c.y.abs() < 1e-12 && (c.x - 3.0 * c.z).abs() < 1e-9, "{}", c);
    }

    #[test]
    fn emissive_surface_glows_without_light() {
        let mut scene = Scene::new(BLACK, BLACK);
        scene.add_shape(Sphere::new(Vec3::new(0.0, 0.0, -5.0), 1.0, Material::emissive(WHITE)));
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        let hit = scene.hit(&ray).unwrap();
        assert_color_eq(shade_pixel(&scene, &hit, &ray), WHITE);
    }

    #[test]
    fn shadowed_point_gets_only_ambient() {
        let kd = Color::new(0.5, 0.5, 0.5);
        let ambient = Color::new(0.1, 0.1, 0.1);
        let mut scene = Scene::new(BLACK, ambient);
        scene.add_shape(Plane::ground(0.0, Material::lambert(kd)));
        // Blocker sphere between the ground point and the light.
        scene.add_shape(Sphere::new(Vec3::new(0.0, 3.0, 0.0), 1.0, Material::lambert(kd)));
        scene.add_light(PointLight::new(Vec3::new(0.0, 10.0, 0.0), WHITE));

        let ground = Plane::ground(0.0, Material::lambert(kd));
        let ray = Ray::new(Vec3::new(0.0, 0.5, 3.0), Vec3::new(0.0, -0.5, -3.0).normalize());
        let hit = ground.hit(&ray, 0.0, f64::INFINITY).unwrap();
        assert!(hit.point.length() < EPS);
        assert_color_eq(shade_pixel(&scene, &hit, &ray), ambient * kd);
    }
}
