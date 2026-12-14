//! Scene: the list of shapes and lights, plus closest-hit and shadow queries.

use crate::envmap::EnvMap;
use crate::film::Color;
use crate::light::PointLight;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};
use crate::texture::{Texture, TextureId};
use crate::vec3::Vec3;

/// Offset used to start secondary rays just off a surface so they don't
/// re-hit the surface they left ("shadow acne").
pub const SURFACE_EPS: f64 = 1e-4;

pub struct Scene {
    pub shapes: Vec<Box<dyn Shape>>,
    pub lights: Vec<PointLight>,
    pub background: Color,
    /// Ambient light intensity I_a.
    pub ambient: Color,
    /// Images used by textured materials (`Material::texture` indexes this).
    pub textures: Vec<Texture>,
    /// HDR environment map. When set, a ray that misses everything returns
    /// the light from the map in its direction instead of `background`, and
    /// diffuse surfaces gather light from it (image-based lighting).
    pub environment: Option<EnvMap>,
    /// Largest value one diffuse bounce may bring back, per channel
    /// (`f64::INFINITY` = off). See `render::clamp_firefly`.
    pub firefly_clamp: f64,
    /// How diffuse surfaces pick directions to gather light from the map.
    pub env_sampling: EnvSampling,
}

/// Two ways to estimate the light a diffuse surface receives from the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnvSampling {
    /// One cosine-weighted random direction; if it misses everything it
    /// returns the map. Simple, but the small bright sun is found rarely:
    /// noisy, with fireflies, and soft-edged sun shadows only after many samples.
    Cosine,
    /// Next event estimation: one direction picked by the map's luminance
    /// (so mostly toward the sun and bright sky) with a shadow ray, PLUS one
    /// cosine direction for light bounced off other surfaces. That cosine
    /// ray no longer counts the map when it misses, or the map would be
    /// counted twice.
    Luminance,
    /// Both samples, each weighted by multiple importance sampling so the
    /// map's light is counted once and each direction is mostly trusted to
    /// the strategy better at finding it (`render::balance_heuristic`).
    Mis,
}

impl Scene {
    pub fn new(background: Color, ambient: Color) -> Scene {
        Scene {
            shapes: Vec::new(),
            lights: Vec::new(),
            background,
            ambient,
            textures: Vec::new(),
            environment: None,
            firefly_clamp: f64::INFINITY,
            env_sampling: EnvSampling::Cosine,
        }
    }

    /// The miss case: light arriving along `dir` from beyond every shape.
    pub fn background_radiance(&self, dir: Vec3) -> Color {
        match &self.environment {
            Some(env) => env.radiance(dir),
            None => self.background,
        }
    }

    pub fn add_shape<S: Shape + 'static>(&mut self, shape: S) {
        self.shapes.push(Box::new(shape));
    }

    /// Store a texture and return the id a material uses to refer to it.
    pub fn add_texture(&mut self, texture: Texture) -> TextureId {
        self.textures.push(texture);
        TextureId(self.textures.len() - 1)
    }

    pub fn add_light(&mut self, light: PointLight) {
        self.lights.push(light);
    }

    /// Closest hit in front of the ray origin.
    pub fn hit(&self, ray: &Ray) -> Option<HitRecord> {
        self.hit_within(ray, SURFACE_EPS, f64::INFINITY)
    }

    /// Closest hit in (t_min, t_max). Each hit shrinks `closest`, so a farther
    /// shape can never replace a nearer one — this is the depth sort.
    pub fn hit_within(&self, ray: &Ray, t_min: f64, t_max: f64) -> Option<HitRecord> {
        let mut closest = t_max;
        let mut result = None;
        for shape in &self.shapes {
            if let Some(hit) = shape.hit(ray, t_min, closest) {
                closest = hit.t;
                result = Some(hit);
            }
        }
        result
    }

    /// True if any shape blocks the ray before `max_t` (glass included: a
    /// shadow ray cannot bend, so light through glass reaches the floor only
    /// along random diffuse paths, as caustics).
    pub fn is_blocked(&self, ray: &Ray, max_t: f64) -> bool {
        self.shapes.iter().any(|s| s.hit(ray, SURFACE_EPS, max_t).is_some())
    }

    /// True if any shape lies between the hit point and the light.
    pub fn is_shadowed(&self, hit: &HitRecord, light_pos: Vec3) -> bool {
        let origin = hit.point + hit.normal * SURFACE_EPS;
        let to_light = light_pos - origin;
        let distance = to_light.length();
        let shadow_ray = Ray::new(origin, to_light / distance);
        self.shapes.iter().any(|s| s.hit(&shadow_ray, SURFACE_EPS, distance).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::Material;
    use crate::plane::Plane;
    use crate::sphere::Sphere;

    const RED: Color = Color { x: 1.0, y: 0.0, z: 0.0 };
    const BLUE: Color = Color { x: 0.0, y: 0.0, z: 1.0 };
    const BLACK: Color = Color { x: 0.0, y: 0.0, z: 0.0 };

    #[test]
    fn nearest_shape_wins_regardless_of_order() {
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        for far_first in [false, true] {
            let mut scene = Scene::new(BLACK, BLACK);
            let near = Sphere::new(Vec3::new(0.0, 0.0, -3.0), 1.0, Material::lambert(RED));
            let far = Sphere::new(Vec3::new(0.0, 0.0, -8.0), 2.0, Material::lambert(BLUE));
            if far_first {
                scene.add_shape(far);
                scene.add_shape(near);
            } else {
                scene.add_shape(near);
                scene.add_shape(far);
            }
            let hit = scene.hit(&ray).unwrap();
            assert_eq!(hit.material.diffuse, RED);
            assert!((hit.t - 2.0).abs() < 1e-9);
        }
    }

    #[test]
    fn mixed_shapes_sphere_in_front_of_plane() {
        let mut scene = Scene::new(BLACK, BLACK);
        scene.add_shape(Plane::ground(0.0, Material::lambert(BLUE)));
        scene.add_shape(Sphere::new(Vec3::new(0.0, 1.0, 0.0), 1.0, Material::lambert(RED)));
        let ray = Ray::new(Vec3::new(0.0, 5.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
        let hit = scene.hit(&ray).unwrap();
        assert_eq!(hit.material.diffuse, RED);
        assert!((hit.point - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-9);
    }

    #[test]
    fn empty_scene_has_no_hit() {
        let scene = Scene::new(BLACK, BLACK);
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        assert!(scene.hit(&ray).is_none());
    }

    fn ground_hit_at_origin(scene: &Scene) -> HitRecord {
        let ray = Ray::new(Vec3::new(0.0, 0.5, 2.0), Vec3::new(0.0, -0.5, -2.0).normalize());
        scene.hit(&ray).unwrap()
    }

    #[test]
    fn point_is_shadowed_when_sphere_blocks_light() {
        let mut scene = Scene::new(BLACK, BLACK);
        scene.add_shape(Plane::ground(0.0, Material::lambert(BLUE)));
        scene.add_shape(Sphere::new(Vec3::new(0.0, 3.0, 0.0), 1.0, Material::lambert(RED)));
        let hit = ground_hit_at_origin(&scene);
        assert!(scene.is_shadowed(&hit, Vec3::new(0.0, 10.0, 0.0)));
    }

    #[test]
    fn point_is_lit_when_blocker_is_beyond_light() {
        let mut scene = Scene::new(BLACK, BLACK);
        scene.add_shape(Plane::ground(0.0, Material::lambert(BLUE)));
        scene.add_shape(Sphere::new(Vec3::new(0.0, 12.0, 0.0), 1.0, Material::lambert(RED)));
        let hit = ground_hit_at_origin(&scene);
        assert!(!scene.is_shadowed(&hit, Vec3::new(0.0, 10.0, 0.0)));
    }

    #[test]
    fn surface_does_not_shadow_itself() {
        let mut scene = Scene::new(BLACK, BLACK);
        scene.add_shape(Plane::ground(0.0, Material::lambert(BLUE)));
        let hit = ground_hit_at_origin(&scene);
        assert!(!scene.is_shadowed(&hit, Vec3::new(3.0, 5.0, 1.0)));
    }
}
