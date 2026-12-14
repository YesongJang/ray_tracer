//! Reflection and refraction directions and the Fresnel term (Refraction
//! lecture). All directions are unit vectors; `n` is the unit surface normal
//! on the side the ray arrives from (n . d < 0), which is what `HitRecord`
//! stores.

use crate::vec3::Vec3;

/// Mirror direction of `d` about the normal `n`:  r = d - 2 (d . n) n
pub fn reflect(d: Vec3, n: Vec3) -> Vec3 {
    d - n * (2.0 * d.dot(n))
}

/// Refracted direction by Snell's law,  n1 sin(theta_i) = n2 sin(theta_t),
/// with `eta` = n1 / n2 (index we leave / index we enter).
///
/// Writing cos_i = -d . n, the transmitted direction is
///
///   t = eta d + (eta cos_i - cos_t) n,   cos_t = sqrt(1 - eta^2 (1 - cos_i^2))
///
/// When eta^2 (1 - cos_i^2) > 1 there is no real cos_t: the light cannot leave
/// the denser medium at this angle. That is total internal reflection, and
/// the function returns None.
pub fn refract(d: Vec3, n: Vec3, eta: f64) -> Option<Vec3> {
    let cos_i = (-d.dot(n)).min(1.0);
    let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
    if sin2_t > 1.0 {
        return None; // total internal reflection
    }
    let cos_t = (1.0 - sin2_t).sqrt();
    Some(d * eta + n * (eta * cos_i - cos_t))
}

/// Fraction of light reflected at a boundary between indices `n1` (the side
/// the ray comes from) and `n2`, by Schlick's approximation of the Fresnel
/// equations:
///
///   R(theta) = R0 + (1 - R0) (1 - cos theta)^5,   R0 = ((n1 - n2) / (n1 + n2))^2
///
/// Schlick's formula uses the angle on the LESS dense side. Going from glass
/// into air (n1 > n2) that is the transmitted angle theta_t, not theta_i; past
/// the critical angle there is no theta_t and everything reflects (R = 1).
pub fn schlick(cos_i: f64, n1: f64, n2: f64) -> f64 {
    let r0 = ((n1 - n2) / (n1 + n2)).powi(2);
    let cos = if n1 > n2 {
        let eta = n1 / n2;
        let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
        if sin2_t > 1.0 {
            return 1.0; // total internal reflection
        }
        (1.0 - sin2_t).sqrt()
    } else {
        cos_i
    };
    r0 + (1.0 - r0) * (1.0 - cos).powi(5)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;
    const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

    fn assert_vec_eq(a: Vec3, b: Vec3) {
        assert!((a - b).length() < 1e-9, "expected {} got {}", b, a);
    }

    #[test]
    fn reflect_flips_the_normal_component() {
        let d = Vec3::new(1.0, -1.0, 0.0).normalize();
        assert_vec_eq(reflect(d, UP), Vec3::new(1.0, 1.0, 0.0).normalize());
    }

    #[test]
    fn head_on_ray_passes_straight_through() {
        let d = Vec3::new(0.0, -1.0, 0.0);
        assert_vec_eq(refract(d, UP, 1.0 / 1.5).unwrap(), d);
    }

    #[test]
    fn refraction_obeys_snells_law() {
        // Air into glass at 45 degrees: sin(theta_t) = sin(45) / 1.5.
        let d = Vec3::new(1.0, -1.0, 0.0).normalize();
        let t = refract(d, UP, 1.0 / 1.5).unwrap();
        assert!((t.length() - 1.0).abs() < EPS, "unit length");
        let sin_t = t.x; // component along the surface
        assert!((sin_t - 45f64.to_radians().sin() / 1.5).abs() < EPS);
        assert!(t.y < 0.0, "keeps going into the surface");
    }

    #[test]
    fn total_internal_reflection_past_the_critical_angle() {
        // Glass to air: critical angle asin(1 / 1.5) = 41.8 degrees.
        let at = |deg: f64| {
            let a = deg.to_radians();
            Vec3::new(a.sin(), -a.cos(), 0.0)
        };
        assert!(refract(at(40.0), UP, 1.5).is_some());
        assert!(refract(at(45.0), UP, 1.5).is_none());
        assert_eq!(schlick(45f64.to_radians().cos(), 1.5, 1.0), 1.0);
    }

    #[test]
    fn schlick_matches_r0_head_on_and_one_at_grazing() {
        // Glass: R0 = (0.5 / 2.5)^2 = 0.04, the familiar 4%.
        assert!((schlick(1.0, 1.0, 1.5) - 0.04).abs() < EPS);
        assert!((schlick(0.0, 1.0, 1.5) - 1.0).abs() < EPS);
        // Reflectance grows as the ray tilts away from the normal.
        assert!(schlick(0.5, 1.0, 1.5) > schlick(0.9, 1.0, 1.5));
    }

    #[test]
    fn schlick_is_the_same_both_ways_through_a_boundary() {
        // Reciprocity: air->glass at theta_i and glass->air at the matching
        // theta_t reflect the same fraction.
        let theta_i = 50f64.to_radians();
        let theta_t = (theta_i.sin() / 1.5).asin();
        let into = schlick(theta_i.cos(), 1.0, 1.5);
        let out = schlick(theta_t.cos(), 1.5, 1.0);
        assert!((into - out).abs() < EPS);
    }
}
