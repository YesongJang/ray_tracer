# ray_tracer

A small Rust ray tracer. Stage 2: shape architecture (sphere + plane with
transforms), Blinn-Phong / Lambert shading, and hard shadows from point lights.
Stage 3: indexed triangle meshes (`PolyMesh`) and a simplified `.obj` reader.
Texture mapping: an image (the Earth map) wrapped on a sphere with spherical (u, v).

## Layout

- [`src/shape.rs`](src/shape.rs) — `Shape` trait + `HitRecord` (t, point, normal, material).
  `hit()` moves the ray into object space, calls the shape's `local_intersect`,
  and maps the normal back with the inverse-transpose.
- [`src/transform.rs`](src/transform.rs) — translate / rotate / scale, with inverse and normal matrix.
- [`src/sphere.rs`](src/sphere.rs) — unit sphere in object space.
- [`src/plane.rs`](src/plane.rs) — y = 0 plane in object space.
- [`src/material.rs`](src/material.rs) — `Material { diffuse, specular, shininess }` and
  `shade_pixel` (Blinn-Phong; Lambert = zero specular).
- [`src/polymesh.rs`](src/polymesh.rs) — `PolyMesh`: indexed `vertices`, `normals` and
  `triangles` (3 vertex indices + optional 3 normal indices each, so one vertex can
  carry several normals). `hit` = linear search over all triangles; each triangle hit is
  ray/plane intersection + barycentric (area-ratio) inside test, and the normal is the
  barycentric-weighted average of the vertex normals. Also the hardcoded test meshes
  (`pyramid`, `bump_patch`).
- [`src/obj.rs`](src/obj.rs) — `.obj` reader: `v`, `vn`, `f` (`v`, `v//vn`, `v/vt/vn`),
  `o`/`g` (one PolyMesh per object), `usemtl` + `.mtl` (`Kd`, `Ks`, `Ns`).
- [`tools/make_test_scene.py`](tools/make_test_scene.py) — writes a stand-in
  vase/table/backdrop scene (`assets/scene_test.obj`) for testing before the Blender scene exists.
- [`src/texture.rs`](src/texture.rs) — `Texture`: loads PNG/JPEG (sRGB -> linear), `sample(u, v)`
  with bilinear filtering; u wraps, v is flipped because image files store the top row first.
  Also the `uv_test_texture` grid.
- Texture mapping: `Sphere::local_uv` ([`src/sphere.rs`](src/sphere.rs)) turns an object-space
  hit point into spherical angles alpha = atan2(x, z), theta = acos(y), then
  u = (alpha + pi) / 2pi, v = 1 - theta / pi. `Shape::hit` stores (u, v) in the `HitRecord`, and
  `shade_pixel` ([`src/material.rs`](src/material.rs)) uses the texture color at (u, v) as k_d.
- [`src/light.rs`](src/light.rs) — `PointLight`.
- [`src/scene.rs`](src/scene.rs) — shapes + lights, closest hit, shadow test.
- [`src/render.rs`](src/render.rs) — render loop (16 rays/pixel, gamma correction).
- [`src/camera.rs`](src/camera.rs), [`src/film.rs`](src/film.rs) — from Stage 1.
- [`src/main.rs`](src/main.rs) — scenes and command line.

## Running

```bash
cargo test
cargo run --release -- stage2                    # renders/1_..4_*.png (spheres)
cargo run --release -- mesh-test                 # renders/5_pyramid.png, 6_flat_vs_smooth.png
cargo run --release -- obj model.obj 7_obj.png   # any single .obj, auto-framed
cargo run --release -- scene assets/Scene.obj    # 3 camera angles -> renders/scene_*.png
cargo run --release -- texture-test              # renders/8_uv_grid_test.png, 9_earth_check.png
cargo run --release -- earth                     # final image: renders/earth.png
```

Earth map: NASA Blue Marble Next Generation (NASA Earth Observatory), public domain.

## Exporting the scene from Blender

File > Export > Wavefront (.obj) with Forward **-Z**, Up **Y**, **Normals** on,
**Triangulated Mesh** on, **Materials** on (base color becomes `Kd`).
Save as `assets/scene.obj`. Name the objects e.g. `vase`, `table`, `backdrop`.
The room should open toward Blender's front view (-Y in Blender = +z after export).
Cameras and lights are placed relative to everything except the largest object
(the backdrop). Smooth-shade the vase (Shade Smooth / Shade Auto Smooth) so it
exports shared vertex normals; leave the table flat for hard edges.
Keep the total under ~10k triangles — the hit test is a linear search.

