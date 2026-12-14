//! Point light source.

use crate::film::Color;
use crate::vec3::Vec3;

#[derive(Debug, Clone, Copy)]
pub struct PointLight {
    pub position: Vec3,
    /// Light color times intensity.
    pub color: Color,
}

impl PointLight {
    pub fn new(position: Vec3, color: Color) -> PointLight {
        PointLight { position, color }
    }
}
