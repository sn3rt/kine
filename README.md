# kine

Zero-required-dependency, pure-math Rust motion, analytical spring physics, and visual-effect engine shared across Wayland compositors (`oxin`), terminal multiplexers (`krax`), terminal clear CLIs (`buff`), and GPU Wayland terminals (`forn`).

## Design Principles

- **Zero required dependencies** — core crate uses Rust `std` only (`#![forbid(unsafe_code)]`).
- **Rust 2021, MSRV 1.96.0** — compiles cleanly across `edition = "2021"` and `edition = "2024"` consumers.
- **Renderer-agnostic** — outputs pure math structs, normalized `(u, v)` deformation samples, cell states, pixel quads, optional 5×7 RGBA bitmap atlas bytes, and optional WGSL / GLSL ES 1.00 shader snippets.
- **Frame-rate independent & deterministic** — closed-form physics and explicit seeds ensure identical motion at 60 Hz and 144 Hz and 100% headless unit testability.

## Feature Flags

| Feature | Default | Description |
| --- | --- | --- |
| `atlas` | Yes | Hand-drawn 5×7 Matrix glyph RGBA bitmap atlas and UV lookup (zero deps). |
| `shaders` | No | Paired WGSL (`wgpu`) and GLSL ES 1.00 (`GLES2`) shader snippet `&str` constants (zero deps). |
| `serde` | No | `Serialize` / `Deserialize` derives on config & preset types. |

## Modules

- `kine::hash` — `lowbias32`, `splitmix64`, unit float helpers, atomic `next_seed()`, pure-Rust 2D Simplex & fBm noise.
- `kine::color` — `Rgb8`, `RgbF32`, `RgbaF32`, hex/X11 parsing, interpolation, premultiplication, squared distance, blackbody `ember_ramp`.
- `kine::clock` — `Dir`, `Easing` curves, and reversible mid-flight `Timeline`.
- `kine::spring` — Closed-form `Spring<N>` (underdamped, critically damped, overdamped), `SpringParams`, `RetargetPolicy`, `VelocityTracker<N>`, `Inertia<N>`, and `RectI32` edge-rounding helpers.
- `kine::config` — Shared `AnimStyle`, `SpringPreset`, and `AnimConfig` vocabulary.
- `kine::tui` — Sub-cell terminal quantization helpers (density ramp, vertical/horizontal half-blocks, 2×4 Unicode Braille, cell UVs).
- `kine::effects` — `DeformField` trait & mesh sampler, `rain`, `dissolve`, `fade`, `suction`, `jelly`, `crt`, `origami`, `ember`, `shockwave`, `vortex`, and `cursor`.
- `kine::shaders` *(feature `shaders`)* — `wgsl` and `gles2` snippet constants.

## Development (Nix + direnv)

```bash
direnv allow # or: nix develop
cargo test --no-default-features
cargo test --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo doc --all-features --no-deps
nix flake check
```
