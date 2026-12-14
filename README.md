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

---

# Final project: image-based lighting with an HDR environment map (Project G)

![Hero image: glass, chrome, gold, green glass and white spheres lit only by a photograph of Venice at sunset](renders/ibl_hero.png)

The scene is lit **only** by a high-dynamic-range photograph of Venice at
sunset. There are no point lights. One function, "what light arrives from
direction d?", is the background a camera ray sees when it misses, the
reflection in the chrome and gold balls, the scenery seen through the glass,
and the light on the matte ball and the floor.

**Builds on (second-half lectures):** Image-Based Lighting (environment
lookup, tone mapping), Refraction (Snell's law, Fresnel, total internal
reflection, the epsilon fix), Texture Mapping (equirectangular lookup with
bilinear filtering), Sampling and Distributed Ray Tracing (Monte Carlo
diffuse lighting, importance sampling, multiple importance sampling).

## Run it

```bash
cargo test --release            # 113 tests, including the new optics/envmap/render tests
cargo run --release -- ibl      # every final image -> renders/ibl_*.png (about 45 s on an M4 Pro)
cargo run --release -- ibl-noise   # the measurement -> renders/ibl_noise.csv (about 25 s)
cargo run --release -- ibl-preview # 640x360 quick look -> renders/ibl_preview.png
```

Poster: `python3 poster/make_poster.py` rebuilds [`poster/poster.pptx`](poster/poster.pptx) from the
instructor's template and the renders (needs `python-pptx` and Pillow, and the macOS
Arial Narrow fonts for text measurement). [`poster/poster.pdf`](poster/poster.pdf) is its PDF export.

## Where the technique lives

| What | File | Function |
| --- | --- | --- |
| Load the `.hdr`, direction -> (u, v), bilinear lookup | [`src/envmap.rs`](src/envmap.rs) | `EnvMap::load`, `direction_to_uv`, `sample`, `radiance` |
| Importance sampling the map by luminance | [`src/envmap.rs`](src/envmap.rs) | `LuminanceSampler::new`, `sample_direction`, `pdf` |
| Miss case returns the map | [`src/scene.rs`](src/scene.rs) | `Scene::background_radiance` |
| Recursive tracer: diffuse, mirror, glass | [`src/render.rs`](src/render.rs) | `trace_ray`, `shade_glass` |
| Direct light from the map, MIS weights | [`src/render.rs`](src/render.rs) | `direct_environment`, `balance_heuristic` |
| Snell's law, total internal reflection, Schlick | [`src/optics.rs`](src/optics.rs) | `refract`, `reflect`, `schlick` |
| Beer-Lambert absorption (green glass) | [`src/render.rs`](src/render.rs) | `beer_lambert` |
| Cosine-weighted hemisphere sampling, RNG | [`src/sampling.rs`](src/sampling.rs) | `cosine_direction`, `Rng` |
| Exposure + Reinhard tone mapping | [`src/render.rs`](src/render.rs) | `tone_map` |
| Mirror and glass materials | [`src/material.rs`](src/material.rs) | `Material::mirror`, `Material::glass` |
| The scene, every final image, the measurement | [`src/ibl_scenes.rs`](src/ibl_scenes.rs) | `ibl_scene`, `run_all`, `run_noise_measurement` |

## The core math

- **Lookup.** `u = atan2(d.x, -d.z) / 2pi + 0.5`, `v = acos(d.y) / pi`;
  u = 0.5 is straight ahead (-z), v = 0 is straight up.
- **Glass.** `L = R L_reflected + (1 - R) L_refracted`, with Schlick's
  `R = R0 + (1 - R0)(1 - cos)^5`, `R0 = ((n1 - n2)/(n1 + n2))^2`, using the
  angle on the less dense side. Past the critical angle `refract` returns
  None and all the light reflects. The refracted ray starts at
  `point - n * eps` (it crosses the surface), the reflected one at
  `point + n * eps`.
- **Diffuse light from the map.** `L = (k_d / pi) * integral L_env(w) cos(theta) dw`.
  A cosine-weighted direction makes the estimate `k_d * L(w)`. A direction
  picked by luminance makes it `k_d * L(w) cos(theta) / (pi p_l(w))`. With
  multiple importance sampling each sample is weighted by
  `p_this / (p_this + p_other)`, so the map's light is counted once.
- **Tone mapping.** `c = exposure * c`, then Reinhard `c / (1 + c)`, then `c^(1/2.2)`.

## Images

| | |
| --- | --- |
| **Hero** (1920x1080, 256 spp) | [`renders/ibl_hero.png`](renders/ibl_hero.png) |
| **Before:** the renderer before the project: flat sky color, one point light where the sun is, no mirror or glass (1280x720, 64 spp) | [`renders/ibl_before_point_light.png`](renders/ibl_before_point_light.png) |
| **After:** same camera, lit by the HDR map | [`renders/ibl_after_environment_map.png`](renders/ibl_after_environment_map.png) |
| **Bug: fireflies.** Cosine sampling only; the sun is found by luck and leaves white specks on the floor | [`renders/ibl_bug_fireflies_cosine_sampling.png`](renders/ibl_bug_fireflies_cosine_sampling.png) |
| **Fix:** MIS between luminance and cosine sampling, same samples | [`renders/ibl_fix_mis_sampling.png`](renders/ibl_fix_mis_sampling.png) |
| Tone mapping: the same HDR result with gamma only; the sky clips to white | [`renders/ibl_tonemap_gamma_only.png`](renders/ibl_tonemap_gamma_only.png) |

Known limitation: the map is 1024x512, so the sun is only a few texels wide
and shows as a small blocky square in the background.

## Measurement

Error (RMSE of the displayed image, 0..1) against a 2304-spp MIS reference,
for the three ways of gathering the map's light at a diffuse surface. No
firefly clamp, so all three converge to the same answer.
**Conditions:** 480x270, the hero scene and camera, 5 spheres + 1 plane
(analytic shapes: 0 triangles), 12 threads, Apple M4 Pro, `--release`.
The hero image (1920x1080, 256 spp, same scene) took 31.6 s on the same machine.

| spp | cosine RMSE | luminance RMSE | MIS RMSE | MIS time |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 0.097 | 0.239 | 0.077 | 0.01 s |
| 4 | 0.048 | 0.095 | 0.034 | 0.04 s |
| 16 | 0.026 | 0.038 | 0.018 | 0.15 s |
| 64 | 0.015 | 0.019 | 0.010 | 0.59 s |
| 256 | 0.011 | 0.010 | 0.007 | 2.06 s |

Luminance sampling alone is *worse* here: the Venice sun sits only 3 degrees
above the horizon, so most samples go to the sun, but it strikes the floor at
a grazing angle and adds little, while the large sky that really lights the
floor is undersampled. MIS keeps the better of the two for every direction:
at 16 spp it has 31% less error than cosine sampling, and at equal time
(MIS 64 spp, 0.59 s vs cosine 256 spp, 1.47 s) it is still lower.

## References

1. J. F. Blinn and M. E. Newell, "Texture and reflection in computer generated images," *Communications of the ACM* 19(10), 1976. doi:10.1145/360349.360353. *Used for:* the reflection map, light looked up by direction (`EnvMap::radiance`).
2. P. Debevec, "Rendering synthetic objects into real scenes," *SIGGRAPH* 1998. doi:10.1145/280814.280864. *Used for:* lighting synthetic objects with a measured HDR radiance map, the miss case as the light source.
3. E. Reinhard, M. Stark, P. Shirley and J. Ferwerda, "Photographic tone reproduction for digital images," *ACM TOG* 21(3), 2002. doi:10.1145/566654.566575. *Used for:* the global operator `c / (1 + c)` in `tone_map`.
4. E. Veach and L. J. Guibas, "Optimally combining sampling techniques for Monte Carlo rendering," *SIGGRAPH* 1995. doi:10.1145/218380.218498. *Used for:* the balance heuristic in `balance_heuristic`.
5. M. Pharr, W. Jakob and G. Humphreys, *Physically Based Rendering*, 4th ed., MIT Press, 2023. *Used for:* piecewise-constant 2D sampling of the map and the `sin(theta)` change of density (`LuminanceSampler`, `pdf_of_uv`).
6. C. Schlick, "An inexpensive BRDF model for physically-based rendering," *Computer Graphics Forum* 13(3), 1994. doi:10.1111/1467-8659.1330233. *Used for:* the Fresnel approximation in `schlick`.
7. T. Whitted, "An improved illumination model for shaded display," *Communications of the ACM* 23(6), 1980. doi:10.1145/358876.358882. *Used for:* recursive reflected and refracted rays.

## Assets

`assets/venice_sunset_1k.hdr`: *Venice Sunset* by Greg Zaal, [Poly Haven](https://polyhaven.com/a/venice_sunset), CC0.

`assets/earth-map.jpg` (earlier texture stage): NASA Blue Marble Next Generation, NASA Earth Observatory, public domain.

`assets/teapot.obj` (earlier mesh stage, not used by the final project): the Utah teapot, modeled by
Martin Newell at the University of Utah, 1975. This .obj copy was provided with the CS 116A course materials.

## Video

5-minute video (MP4, 1080p, narrated): [video/final_project_video.mp4](video/final_project_video.mp4),
also submitted on Canvas. The narration script is in [video/script.md](video/script.md).
