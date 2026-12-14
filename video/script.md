# Video script: Lit by a Photograph

The narration script used for `final_project_video.mp4`. Each scene lists what is on screen (SHOW),
what is done while talking (DO), and the narration (SAY).

## Before recording

- Run once: `cargo run --release -- ibl`
- Run once: `cargo run --release -- ibl-noise`
- Open in order: `renders/ibl_hero.png`, `renders/ibl_tonemap_gamma_only.png`,
  `renders/ibl_after_environment_map.png`, `poster/images/glass_detail.png`,
  `poster/images/fireflies_bug.png`, `poster/images/noise_{cosine,luminance,mis}.png`,
  `poster/images/fireflies_fix.png`, `renders/ibl_before_point_light.png`, `poster/poster.pdf`
- Editor open: `src/envmap.rs` (`direction_to_uv`), `src/render.rs` (`shade_glass`)

## 1. Hook

SHOW: `ibl_hero.png`, full screen. DO: slowly zoom toward the glass ball.

> All the light in this picture comes from one photo. There are no lamps. This is image-based
> lighting in my Rust ray tracer.

## 2. The key idea

SHOW: poster, Introduction column. DO: point at the sky, then the chrome ball, then the floor.

> An environment map stores light from every direction. When a ray misses, we see the sky.
> A mirror reflects it. And a matte surface uses it as light.

## 3. Demo running

SHOW: terminal. DO: run `cargo run --release -- ibl-preview`, open `renders/ibl_preview.png`,
then run `ls renders/ibl_*`.

> Here is the demo running. The preview takes under a second. The full hero image takes about
> 32 seconds.

## 4. Lookup and tone mapping

SHOW: `envmap.rs`, `direction_to_uv`. DO: highlight the `let u =` line, then the `let v =` line.

> This function turns a direction into a spot in the photo. u goes around, v goes down from the top.

SHOW: `ibl_tonemap_gamma_only.png`. DO: switch to `ibl_after_environment_map.png` on "keeps its colors".

> The sun is much brighter than a screen can show, so the sky turns white. Reinhard tone mapping
> fixes it, and the sunset keeps its colors.

## 5. Glass

SHOW: `glass_detail.png`. DO: point at the upside-down city, then the bright rim.

> Glass bends light with Snell's law. Fresnel makes the edges reflect more.

SHOW: `render.rs`, `shade_glass`. DO: highlight `hit.point + n * SURFACE_EPS`, then
`hit.point - n * SURFACE_EPS`, then point at the green ball in the hero image.

> The refracted ray starts just inside the surface, the reflected ray just outside. The green ball
> absorbs light, so thick parts look darker.

## 6. Firefly bug and fix

SHOW: `fireflies_bug.png`. DO: point at the white specks.

> This was my bug. The sun is tiny, so random rays rarely hit it. When one does, the pixel turns
> white. These are called fireflies.

SHOW: `noise_cosine / luminance / mis` side by side. DO: switch to `fireflies_fix.png` on "no fireflies".

> The fix: also aim rays at the bright parts of the photo, and mix both methods with MIS.
> Same samples, no fireflies.

## 7. Measurement

SHOW: poster, Measurement chart. DO: trace the navy MIS line, then point at the orange line on "worse".

> At 16 samples, MIS has 31 percent less error. Aiming only at bright parts was worse, because the
> sun is very low in the sky.

## 8. Before and after

SHOW: `ibl_before_point_light.png`. DO: switch to `ibl_after_environment_map.png` on "After".

> Before: one point light. After: lit only by the photo. Same camera.

## 9. Wrap-up

SHOW: whole poster, then zoom to Key References.

> One photo lights the whole scene. My references are on the poster. Thanks for watching.
