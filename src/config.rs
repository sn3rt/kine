//! Shared animation style, spring preset, and configuration vocabulary across
//! `oxin`, `krax`, `buff`, and `forn`.

use crate::color::Rgb8;
use crate::spring::SpringParams;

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
    fn style_and_preset_names_roundtrip() {
        let styles = [
            AnimStyle::Rain,
            AnimStyle::Dissolve,
            AnimStyle::Fade,
            AnimStyle::Suction,
            AnimStyle::Crt,
            AnimStyle::Origami,
            AnimStyle::Ember,
            AnimStyle::Shockwave,
            AnimStyle::Vortex,
        ];
        for s in styles {
            assert_eq!(AnimStyle::from_name(s.as_name()), Some(s));
        }
        assert_eq!(AnimStyle::from_name("unknown"), None);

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
        assert_serde::<AnimStyle>();
        assert_serde::<SpringPreset>();
        assert_serde::<AnimConfig>();
    }
}
