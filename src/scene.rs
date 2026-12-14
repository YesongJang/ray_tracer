//! Scene: the list of shapes and lights, plus closest-hit and shadow queries.

use crate::film::Color;
use crate::light::PointLight;
use crate::ray::Ray;
use crate::shape::{HitRecord, Shape};
use crate::texture::{Texture, TextureId};
use crate::vec3::Vec3;

/// Offset used to start secondary rays just off a surface so they don't
/// re-hit the surface they left ("shadow acne").
const SURFACE_EPS: f64 = 1e-4;

pub struct Scene {
    pub shapes: Vec<Box<dyn Shape>>,
    pub lights: Vec<PointLight>,
    pub background: Color,
    /// Ambient light intensity I_a.
    pub ambient: Color,
    /// Images used by textured materials (`Material::texture` indexes this).
    pub textures: Vec<Texture>,
}

impl Scene {
    pub fn new(background: Color, ambient: Color) -> Scene {
        Scene { shapes: Vec::new(), lights: Vec::new(), background, ambient, textures: Vec::new() }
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
