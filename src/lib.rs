//! `kine` — zero-required-dependency, pure-math Rust motion, analytical spring
//! physics, and visual-effect engine.
//!
//! Designed to be shared across Wayland compositors (`oxin`), terminal
//! multiplexers (`krax`), terminal clear CLIs (`buff`), and GPU Wayland
//! terminals (`forn`) without pulling graphics or terminal crates into the
//! core dependency graph.
//!
//! Every spring, inertia curve, timeline, and effect is a deterministic,
//! closed-form function of time and an explicit seed, ensuring identical motion
//! at any refresh rate and 100% headless unit testability.

#![forbid(unsafe_code)]

pub mod clock;
pub mod color;
pub mod config;
pub mod effects;
pub mod hash;
#[cfg(feature = "shaders")]
pub mod shaders;
pub mod spring;
pub mod tui;

/// Common types and traits re-exported for ergonomic imports.
pub mod prelude {
    pub use crate::clock::{Dir, Easing, Timeline};
    pub use crate::color::{Rgb8, RgbF32, RgbaF32};
    pub use crate::config::{AnimConfig, AnimKind, AnimStyle, RenderKind, SpringPreset};
    pub use crate::effects::{DeformEffect, DeformField, DeformSample};
    pub use crate::spring::{
        edges_to_rect, rect_to_edges, Inertia, RectI32, RetargetPolicy, Spring, SpringParams,
        VelocityTracker,
    };
}
