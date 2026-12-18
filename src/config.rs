//! Shared animation style, spring preset, and configuration vocabulary across
//! `oxin`, `krax`, `buff`, and `forn`.

use crate::color::Rgb8;
use crate::spring::SpringParams;

/// Behavioral category of an [`AnimStyle`].
///
/// Open/close transitions follow the canonical rule: `t = 0.0` is intact and
/// `t = 1.0` is gone, with opening playing in reverse via [`crate::clock::Timeline::t_out`]
/// (except [`AnimStyle::Rain`], which uses [`crate::effects::rain::Rain::from_timeline`]).
/// Pulse effects start and end with the target untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum AnimKind {
    /// Open/close transition (`t = 0.0` intact → `t = 1.0` gone).
    Transition,
    /// Transient effect that starts and ends intact (e.g. visual bell / focus ping).
    Pulse,
}

/// Native rendering primitive required by a GPU compositor/renderer for an [`AnimStyle`].
///
/// Terminal renderers (`krax`, `buff`) can draw every style where
/// [`AnimStyle::supports_deform_field`] is `true` directly on a cell grid via
/// [`crate::effects::DeformField`] + [`crate::tui::uv_to_cell`], in addition to
/// [`AnimStyle::Rain`], [`AnimStyle::Dissolve`], and [`AnimStyle::Fade`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum RenderKind {
    /// Whole-window transform (scale and alpha): `Fade`.
    Transform,
    /// Cell masks, lifted sub-rectangles, and glyph overlays: `Rain`, `Dissolve`.
    Cells,
    /// Per-pixel fragment shader (UV warp + alpha/heat/glow): `Crt`, `Ember`, `Shockwave`.
    Shader,
    /// Subdivided 2D triangle mesh (`DeformField::sample_mesh` / `Mesh2D`): `Suction`, `Origami`, `Vortex`.
    Mesh,
}

/// Visual animation style shared across compositors, terminals, and TUIs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum AnimStyle {
    #[default]
    Rain,
    Dissolve,
    Fade,
    Suction,
    Crt,
    Origami,
    Ember,
    Shockwave,
    Vortex,
}

impl AnimStyle {
    /// Every defined [`AnimStyle`].
    pub const ALL: [Self; 9] = [
        Self::Rain,
        Self::Dissolve,
        Self::Fade,
        Self::Suction,
        Self::Crt,
        Self::Origami,
        Self::Ember,
        Self::Shockwave,
        Self::Vortex,
    ];

    /// Every open/close transition style (`AnimKind::Transition`, excluding pulse-only `Shockwave`).
    pub const TRANSITIONS: [Self; 8] = [
        Self::Rain,
        Self::Dissolve,
        Self::Fade,
        Self::Suction,
        Self::Crt,
        Self::Origami,
        Self::Ember,
        Self::Vortex,
    ];

    /// Parse a style name (case-insensitive).
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "rain" => Some(Self::Rain),
            "dissolve" => Some(Self::Dissolve),
            "fade" => Some(Self::Fade),
            "suction" => Some(Self::Suction),
            "crt" => Some(Self::Crt),
            "origami" => Some(Self::Origami),
            "ember" => Some(Self::Ember),
            "shockwave" => Some(Self::Shockwave),
            "vortex" => Some(Self::Vortex),
            _ => None,
        }
    }

    /// Canonical lowercase name of this style.
    pub const fn as_name(&self) -> &'static str {
        match self {
            Self::Rain => "rain",
            Self::Dissolve => "dissolve",
            Self::Fade => "fade",
            Self::Suction => "suction",
            Self::Crt => "crt",
            Self::Origami => "origami",
            Self::Ember => "ember",
            Self::Shockwave => "shockwave",
            Self::Vortex => "vortex",
        }
    }

    /// Whether this style is an open/close transition or a transient pulse.
    pub const fn kind(self) -> AnimKind {
        match self {
            Self::Shockwave => AnimKind::Pulse,
            Self::Rain
            | Self::Dissolve
            | Self::Fade
            | Self::Suction
            | Self::Crt
            | Self::Origami
            | Self::Ember
            | Self::Vortex => AnimKind::Transition,
        }
    }

    /// `true` if this style can be used as an open/close window or float transition.
    pub const fn is_transition(self) -> bool {
        matches!(self.kind(), AnimKind::Transition)
    }

    /// Native GPU/compositor rendering primitive required to draw this style.
    pub const fn render_kind(self) -> RenderKind {
        match self {
            Self::Fade => RenderKind::Transform,
            Self::Rain | Self::Dissolve => RenderKind::Cells,
            Self::Crt | Self::Ember | Self::Shockwave => RenderKind::Shader,
            Self::Suction | Self::Origami | Self::Vortex => RenderKind::Mesh,
        }
    }

    /// `true` if the GLSL ES 1.00 fragment shader for this style requires `highp float`
    /// (`mod289` Simplex noise overflows 16-bit `mediump` on GPUs like Mali-400).
    pub const fn needs_highp_shader(self) -> bool {
        matches!(self, Self::Ember)
    }

    /// `true` if this style is backed by a [`crate::effects::DeformField`]
    /// (constructible via [`crate::effects::DeformEffect::from_style`]).
    pub const fn supports_deform_field(self) -> bool {
        matches!(
            self,
            Self::Suction
                | Self::Crt
                | Self::Origami
                | Self::Ember
                | Self::Shockwave
                | Self::Vortex
        )
    }
}

/// Named spring physics presets (plus a custom stiffness/damping variant).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum SpringPreset {
    /// Critically damped over `duration_ms` (`oxin` default).
    #[default]
    Smooth,
    Snappy,
    Jelly,
    Gentle,
    Cursor,
    Custom {
        stiffness: f64,
        damping: f64,
    },
}

impl SpringPreset {
    /// Parse a named preset (case-insensitive; `"custom"` requires parameters).
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "smooth" => Some(Self::Smooth),
            "snappy" => Some(Self::Snappy),
            "jelly" => Some(Self::Jelly),
            "gentle" => Some(Self::Gentle),
            "cursor" => Some(Self::Cursor),
            _ => None,
        }
    }

    /// Canonical lowercase name of this preset.
    pub const fn as_name(&self) -> &'static str {
        match self {
            Self::Smooth => "smooth",
            Self::Snappy => "snappy",
            Self::Jelly => "jelly",
            Self::Gentle => "gentle",
            Self::Cursor => "cursor",
            Self::Custom { .. } => "custom",
        }
    }

    /// Resolve this preset into concrete [`SpringParams`] for `duration_ms`.
    pub fn to_params(self, duration_ms: u32) -> SpringParams {
        match self {
            Self::Smooth => SpringParams::critically_damped_ms(duration_ms),
            Self::Snappy => SpringParams::SNAPPY,
            Self::Jelly => SpringParams::JELLY,
            Self::Gentle => SpringParams::GENTLE,
            Self::Cursor => SpringParams::CURSOR,
            Self::Custom { stiffness, damping } => {
                SpringParams::from_stiffness_damping(stiffness, damping)
            }
        }
    }
}

/// Shared animation configuration bundle.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AnimConfig {
    pub style: AnimStyle,
    pub preset: SpringPreset,
    pub open_ms: u32,
    pub close_ms: u32,
    pub layout_ms: u32,
    pub colors: Vec<Rgb8>,
}

impl Default for AnimConfig {
    fn default() -> Self {
        Self {
            style: AnimStyle::Rain,
            preset: SpringPreset::Smooth,
            open_ms: 360,
            close_ms: 380,
            layout_ms: 200,
            colors: vec![[0, 255, 102]],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_metadata_and_preset_names_roundtrip() {
        for s in AnimStyle::ALL {
            assert_eq!(AnimStyle::from_name(s.as_name()), Some(s));
        }
        assert_eq!(AnimStyle::from_name("unknown"), None);

        assert_eq!(AnimStyle::TRANSITIONS.len(), 8);
        for s in AnimStyle::TRANSITIONS {
            assert!(s.is_transition(), "{s:?} should be a transition");
            assert_eq!(s.kind(), AnimKind::Transition);
        }
        assert!(!AnimStyle::Shockwave.is_transition());
        assert_eq!(AnimStyle::Shockwave.kind(), AnimKind::Pulse);

        assert_eq!(AnimStyle::Fade.render_kind(), RenderKind::Transform);
        assert_eq!(AnimStyle::Rain.render_kind(), RenderKind::Cells);
        assert_eq!(AnimStyle::Dissolve.render_kind(), RenderKind::Cells);
        assert_eq!(AnimStyle::Crt.render_kind(), RenderKind::Shader);
        assert_eq!(AnimStyle::Ember.render_kind(), RenderKind::Shader);
        assert_eq!(AnimStyle::Shockwave.render_kind(), RenderKind::Shader);
        assert_eq!(AnimStyle::Suction.render_kind(), RenderKind::Mesh);
        assert_eq!(AnimStyle::Origami.render_kind(), RenderKind::Mesh);
        assert_eq!(AnimStyle::Vortex.render_kind(), RenderKind::Mesh);

        assert!(AnimStyle::Ember.needs_highp_shader());
        assert!(!AnimStyle::Crt.needs_highp_shader());
        assert!(!AnimStyle::Shockwave.needs_highp_shader());

        assert!(AnimStyle::Ember.supports_deform_field());
        assert!(!AnimStyle::Rain.supports_deform_field());
        assert!(!AnimStyle::Dissolve.supports_deform_field());
        assert!(!AnimStyle::Fade.supports_deform_field());

        let presets = [
            SpringPreset::Smooth,
            SpringPreset::Snappy,
            SpringPreset::Jelly,
            SpringPreset::Gentle,
            SpringPreset::Cursor,
        ];
        for p in presets {
            assert_eq!(SpringPreset::from_name(p.as_name()), Some(p));
            let params = p.to_params(200);
            assert!(params.stiffness > 0.0 && params.damping > 0.0);
        }
        let custom = SpringPreset::Custom {
            stiffness: 300.0,
            damping: 25.0,
        };
        assert_eq!(custom.as_name(), "custom");
        assert_eq!(custom.to_params(200).stiffness, 300.0);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn config_types_implement_serde() {
        fn assert_serde<T: serde::Serialize + serde::de::DeserializeOwned>() {}
        assert_serde::<AnimKind>();
        assert_serde::<RenderKind>();
        assert_serde::<AnimStyle>();
        assert_serde::<SpringPreset>();
        assert_serde::<AnimConfig>();
    }
}
