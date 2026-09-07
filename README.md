# ray_tracer

A Rust `Ray` struct for a 3D renderer.

## Layout

- [`src/ray.rs`](src/ray.rs) — the `Ray` struct and its methods (the graded
  deliverable). Currently a skeleton with `todo!()` bodies — fill these in
  yourself. Tests live in the `#[cfg(test)] mod tests` block at the bottom
  of this file.
- [`src/vec3.rs`](src/vec3.rs) — supporting `Vec3` type (origin/direction
  storage, basic vector ops).
- [`src/mat4.rs`](src/mat4.rs) — supporting `Mat4` type (used by
  `Ray::transform`).
- [`src/main.rs`](src/main.rs) — tiny demo wiring the three together, useful
  for the video walkthrough.

## Running

```bash
cargo build
cargo run
cargo test
```

## Submission checklist

- [ ] `src/ray.rs` fully implemented (no `todo!()` left) — struct, `new`,
      accessors, `at`, `transform`, `Display`.
- [ ] At least 5 passing `#[test]` functions in `ray.rs`, runnable via
      `cargo test`.
- [ ] [`AI_PROMPTS.md`](AI_PROMPTS.md) updated with every AI prompt used.
- [ ] Repo pushed to GitHub (or similar) and set to **Private**.
- [ ] ≤3 min video: code walkthrough of `ray.rs` + a quick demo (e.g.
      `cargo run`, `cargo test`).
- [ ] Turned in: `ray.rs` source, `AI_PROMPTS.md`, and the video.
