//! Simplified Wavefront .obj reader.
//!
//! Supported:
//!   v  x y z            vertex position
//!   vn x y z            vertex normal
//!   f  a b c            triangle, each corner as `v`, `v//vn`, `v/vt/vn` or `v/vt`
//!                       (texture coordinates are skipped; negative = relative index)
//!   o / g name          start a new object (each becomes its own PolyMesh)
//!   usemtl / mtllib     material name and .mtl file (Kd, Ks, Ns are read)
//!
//! Faces with more than 3 corners are split into a triangle fan, so an
//! untriangulated export still loads. Everything else (vt, s, l, ...) is ignored.
//!
//! OBJ indices are global for the whole file, so each object's PolyMesh gets
//! its own compact vertex / normal arrays and the triangle indices are
//! remapped into them.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::film::Color;
use crate::material::Material;
use crate::polymesh::{PolyMesh, Triangle};
use crate::vec3::Vec3;

/// One object read from the file.
pub struct ObjObject {
    /// `o`/`g` name, plus `/material` if the object switched materials.
    pub name: String,
    #[allow(dead_code)] // also stored inside `mesh`; kept for inspection
    pub material: Material,
    pub mesh: PolyMesh,
}

/// Material used when the file has no .mtl or names an unknown material.
pub fn default_material() -> Material {
    Material::blinn_phong(Color::new(0.7, 0.7, 0.7), Color::new(0.2, 0.2, 0.2), 30.0)
}

/// Read an .obj file (and its .mtl, if any) into one PolyMesh per object.
pub fn load_obj(path: impl AsRef<Path>) -> Result<Vec<ObjObject>, String> {
    let path = path.as_ref();
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    parse_obj(&text, |mtl_name| fs::read_to_string(dir.join(mtl_name)).ok())
}

/// A face corner: index into the file's positions, and optionally its normals.
type Corner = (usize, Option<usize>);

struct Group {
    name: String,
    material: String,
    triangles: Vec<[Corner; 3]>,
}

/// Parse .obj text. `read_mtl` returns the contents of a referenced .mtl
/// file (or None if it can't be found).
pub fn parse_obj(text: &str, read_mtl: impl Fn(&str) -> Option<String>) -> Result<Vec<ObjObject>, String> {
    let mut positions: Vec<Vec3> = Vec::new();
    let mut normals: Vec<Vec3> = Vec::new();
    let mut materials: HashMap<String, Material> = HashMap::new();
    let mut groups: Vec<Group> = vec![Group { name: "default".into(), material: String::new(), triangles: Vec::new() }];

    for (line_no, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap().trim();
        let mut parts = line.split_whitespace();
        let Some(keyword) = parts.next() else { continue };
        let args: Vec<&str> = parts.collect();
        let err = |msg: &str| format!("line {}: {} ({:?})", line_no + 1, msg, raw);

        match keyword {
            "v" => positions.push(parse_vec3(&args).ok_or_else(|| err("bad vertex"))?),
            "vn" => normals.push(parse_vec3(&args).ok_or_else(|| err("bad normal"))?),
            "f" => {
                if args.len() < 3 {
                    return Err(err("face needs at least 3 vertices"));
                }
                let corners: Vec<Corner> = args
                    .iter()
                    .map(|c| parse_corner(c, positions.len(), normals.len()))
                    .collect::<Option<_>>()
                    .ok_or_else(|| err("bad face index"))?;
                let g = groups.last_mut().unwrap();
                for k in 1..corners.len() - 1 {
                    g.triangles.push([corners[0], corners[k], corners[k + 1]]);
                }
            }
            "o" | "g" => {
                let name = args.join(" ");
                let material = groups.last().unwrap().material.clone();
                groups.push(Group { name, material, triangles: Vec::new() });
            }
            "usemtl" => {
                let material = args.join(" ");
                let g = groups.last_mut().unwrap();
                if g.triangles.is_empty() {
                    g.material = material;
                } else {
                    let name = g.name.clone();
                    groups.push(Group { name, material, triangles: Vec::new() });
                }
            }
            "mtllib" => {
                for file in &args {
                    if let Some(mtl) = read_mtl(file) {
                        materials.extend(parse_mtl(&mtl));
                    }
                }
            }
            _ => {} // vt, s, l, ... not needed at this stage
        }
    }

    // Merge groups that share a name + material (e.g. "o" followed by "g").
    let mut merged: Vec<Group> = Vec::new();
    for g in groups.into_iter().filter(|g| !g.triangles.is_empty()) {
        match merged.iter_mut().find(|m| m.name == g.name && m.material == g.material) {
            Some(m) => m.triangles.extend(g.triangles),
            None => merged.push(g),
        }
    }

    Ok(merged
        .into_iter()
        .map(|g| {
            let material = materials.get(&g.material).copied().unwrap_or_else(default_material);
            let name = if g.material.is_empty() { g.name } else { format!("{}/{}", g.name, g.material) };
            let mesh = build_mesh(&positions, &normals, &g.triangles, material);
            ObjObject { name, material, mesh }
        })
        .collect())
}

/// Copy just the vertices / normals this object uses and remap the indices.
/// A face without `vn` on every corner gets `n: None` and is shaded with its
/// flat face normal.
fn build_mesh(positions: &[Vec3], normals: &[Vec3], tris: &[[Corner; 3]], material: Material) -> PolyMesh {
    let mut v_map: HashMap<usize, usize> = HashMap::new();
    let mut n_map: HashMap<usize, usize> = HashMap::new();
    let mut verts = Vec::new();
    let mut norms = Vec::new();
    let mut triangles = Vec::with_capacity(tris.len());

    for tri in tris {
        let v = tri.map(|(vi, _)| {
            *v_map.entry(vi).or_insert_with(|| {
                verts.push(positions[vi]);
                verts.len() - 1
            })
        });
        let n = if tri.iter().all(|(_, ni)| ni.is_some()) {
            Some(tri.map(|(_, ni)| {
                let ni = ni.unwrap();
                *n_map.entry(ni).or_insert_with(|| {
                    norms.push(normals[ni]);
                    norms.len() - 1
                })
            }))
        } else {
            None
        };
        triangles.push(Triangle { v, n });
    }
    PolyMesh::new(verts, norms, triangles, material)
}

fn parse_vec3(args: &[&str]) -> Option<Vec3> {
    if args.len() < 3 {
        return None;
    }
    let f = |s: &str| s.parse::<f64>().ok();
    Some(Vec3::new(f(args[0])?, f(args[1])?, f(args[2])?))
}

/// "v", "v/vt", "v//vn", "v/vt/vn" -> zero-based (v, vn). Indices are
/// 1-based; negative indices count back from the last one defined so far.
fn parse_corner(s: &str, n_positions: usize, n_normals: usize) -> Option<Corner> {
    let mut it = s.split('/');
    let v = resolve_index(it.next()?, n_positions)?;
    let _vt = it.next();
    let vn = match it.next() {
        Some(t) if !t.is_empty() => Some(resolve_index(t, n_normals)?),
        _ => None,
    };
    Some((v, vn))
}

fn resolve_index(s: &str, count: usize) -> Option<usize> {
    let i: i64 = s.parse().ok()?;
    let idx = if i > 0 { i - 1 } else if i < 0 { count as i64 + i } else { return None };
    (idx >= 0 && (idx as usize) < count).then_some(idx as usize)
}

/// Read Kd (diffuse), Ks (specular) and Ns (shininess) from .mtl text.
pub fn parse_mtl(text: &str) -> HashMap<String, Material> {
    let mut out = HashMap::new();
    let mut current: Option<(String, Material)> = None;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap().trim();
        let mut parts = line.split_whitespace();
        let Some(keyword) = parts.next() else { continue };
        let args: Vec<&str> = parts.collect();
        match keyword {
            "newmtl" => {
                if let Some((name, m)) = current.take() {
                    out.insert(name, m);
                }
                current = Some((args.join(" "), default_material()));
            }
            "Kd" | "Ks" | "Ns" => {
                let Some((_, m)) = current.as_mut() else { continue };
                if keyword == "Ns" {
                    if let Some(ns) = args.first().and_then(|s| s.parse::<f64>().ok()) {
                        m.shininess = ns.max(1.0);
                    }
                } else if let Some(c) = parse_vec3(&args) {
                    if keyword == "Kd" { m.diffuse = c } else { m.specular = c }
                }
            }
            _ => {}
        }
    }
    if let Some((name, m)) = current {
        out.insert(name, m);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ray::Ray;
    use crate::shape::Shape;

    fn no_mtl(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn reads_vertices_normals_and_triangles() {
        let text = "\
# a single triangle
v 0 0 0
v 1 0 0
v 0 1 0
vn 0 0 1
f 1//1 2//1 3//1
";
        let objs = parse_obj(text, no_mtl).unwrap();
        assert_eq!(objs.len(), 1);
        let m = &objs[0].mesh;
        assert_eq!(m.vertices.len(), 3);
        assert_eq!(m.normals.len(), 1);
        assert_eq!(m.triangles[0].v, [0, 1, 2]);
        assert_eq!(m.triangles[0].n, Some([0, 0, 0]));
    }

    #[test]
    fn supports_all_corner_formats_and_negative_indices() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvn 0 0 1\n\
                    f 1 2 3\nf 1/1 2/1 3/1\nf 1/1/1 2/1/1 3/1/1\nf -3//-1 -2//-1 -1//-1\n";
        let m = &parse_obj(text, no_mtl).unwrap()[0].mesh;
        assert_eq!(m.triangle_count(), 4);
        assert_eq!(m.triangles[0].n, None);
        assert_eq!(m.triangles[1].n, None);
        assert_eq!(m.triangles[2].n, Some([0, 0, 0]));
        assert_eq!(m.triangles[3].v, [0, 1, 2]);
    }

    #[test]
    fn quad_is_split_into_two_triangles() {
        let text = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n";
        let m = &parse_obj(text, no_mtl).unwrap()[0].mesh;
        assert_eq!(m.triangle_count(), 2);
        assert_eq!(m.triangles[1].v, [0, 2, 3]);
    }

    #[test]
    fn objects_become_separate_meshes_with_remapped_indices() {
        let text = "\
o first
v 0 0 0
v 1 0 0
v 0 1 0
f 1 2 3
o second
v 0 0 5
v 1 0 5
v 0 1 5
f 4 5 6
";
        let objs = parse_obj(text, no_mtl).unwrap();
        assert_eq!(objs.len(), 2);
        assert_eq!(objs[1].name, "second");
        assert_eq!(objs[1].mesh.vertices.len(), 3);
        assert_eq!(objs[1].mesh.triangles[0].v, [0, 1, 2]);
        assert_eq!(objs[1].mesh.vertices[0], Vec3::new(0.0, 0.0, 5.0));
    }

    #[test]
    fn materials_are_read_from_mtl() {
        let obj = "mtllib s.mtl\no vase\nusemtl Blue\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
        let mtl = "newmtl Blue\nKd 0.1 0.2 0.8\nKs 0.5 0.5 0.5\nNs 250\n";
        let objs = parse_obj(obj, |name| (name == "s.mtl").then(|| mtl.to_string())).unwrap();
        assert_eq!(objs[0].name, "vase/Blue");
        assert_eq!(objs[0].material.diffuse, Color::new(0.1, 0.2, 0.8));
        assert_eq!(objs[0].material.shininess, 250.0);
        assert_eq!(*objs[0].mesh.material(), objs[0].material);
    }

    #[test]
    fn bad_input_reports_line_number() {
        let err = parse_obj("v 0 0 0\nf 1 2 3\n", no_mtl).err().unwrap();
        assert!(err.starts_with("line 2"), "{}", err);
        assert!(parse_obj("v 0 0\n", no_mtl).is_err());
    }

    #[test]
    fn loaded_mesh_can_be_hit() {
        let text = "v -1 -1 -4\nv 1 -1 -4\nv 0 1 -4\nf 1 2 3\n";
        let m = &parse_obj(text, no_mtl).unwrap()[0].mesh;
        let ray = Ray::new(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
        assert!((m.hit(&ray, 0.0, f64::INFINITY).unwrap().t - 4.0).abs() < 1e-9);
    }
}
