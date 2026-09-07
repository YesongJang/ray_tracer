# AI Prompts Log

Per the assignment's AI policy ("use AI to help answer questions on the
language, but you have to write the code yourself"), this log records what
Claude was asked to do for this project.

## Session 1 — 2026-09-06

**Prompt (paraphrased):** Asked for help setting up the Rust Ray struct
assignment: creating a cargo project, and scaffolding supporting types.

**What Claude did:**
- Created the cargo project (`cargo new ray_tracer --bin`).
- Wrote `src/mat4.rs` (a basic 4x4 matrix type: identity, translation,
  scaling, point/vector transform, matrix multiply) as supporting
  infrastructure — this is not the graded Ray deliverable.
- Wrote `src/vec3.rs` (a basic 3D vector type: `new`, `length`, `+`, `-`,
  scalar `*`, `Display`) as supporting infrastructure.
- Wrote `src/ray.rs` as a **skeleton only**: struct/method signatures,
  detailed doc comments explaining what each method must compute, and
  `todo!()` placeholders for every method body plus 5 stub `#[test]`
  functions with descriptions of what each should assert. No Ray logic or
  test assertions were written by Claude — those were implemented by
  Yesong Jang.
- Explained Rust concepts on request: `impl` blocks, accessor method
  conventions (`&self` returning `Copy` types), operator overload traits
  (`Add`, `Sub`, `Mul<f64>`), `fmt::Display`, and `#[cfg(test)]` /
  `#[test]` module conventions.

<!--
Add further entries below each time you use AI for this assignment —
one entry per session, with the actual questions you asked and a short
note on what help you got (concept explanation vs. code you wrote
yourself based on that explanation).
-->

## Session 2 — 2026-09-06

**Prompt (paraphrased):** Asked Claude to check whether a struct field
attempt was correct, then to help fill in the remaining `todo!()`s in
`ray.rs`.

**What Claude did:**
- Pointed out the `Ray` struct fields should be `origin: Vec3` and
  `direction: Vec3`, not `x, y, z: f64`.
- Initially wrote a full draft implementation directly (constructor,
  accessors, `at`, `transform`, `Display`, and all 5 tests) and confirmed
  it compiled and passed `cargo test`.
- This violated the assignment's AI policy stated at the top of this file
  (AI may explain language concepts, but the student must write the code).
  Once flagged, Claude reverted `src/ray.rs` to the original `todo!()`
  skeleton so Yesong Jang can write the implementation directly.
- Concepts explained (for Yesong Jang to apply when writing the real
  code): struct field shorthand syntax (`Ray { origin, direction }`);
  accessor methods returning a `Copy` type via `&self`; using the `Add`
  and `Mul<f64>` operator overloads from `vec3.rs` to compute
  `origin + direction * t`; why `transform_point` (translation-affecting)
  belongs to origin and `transform_vector` (translation-invariant) belongs
  to direction, and converting between `Vec3` and the `(f64, f64, f64)`
  tuples `Mat4` expects; using `write!` with `{}` in a `Display` impl
  since `Vec3` already implements `Display`; and what each of the 5
  required tests should assert.
