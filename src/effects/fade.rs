//! Fade + centered zoom open/close animation with exact `oxin` parity.

use std::time::Instant;

use crate::clock::{Dir, Easing, Timeline};

/// Default starting/ending scale for opening/closing windows in `oxin`.
pub const DEFAULT_MIN_ZOOM: f64 = 0.9;

/// Opacity and centered zoom factor for a window/panel fade transition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadeZoom {
    pub alpha: f32,
    pub zoom: f64,
}

impl FadeZoom {
    /// Opening look at eased progress `eased_t` in `0.0..=1.0`.
    #[inline]
    pub fn open(eased_t: f64, min_zoom: f64) -> Self {
        let e = if eased_t.is_finite() {
            eased_t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            alpha: e as f32,
            zoom: min_zoom + (1.0 - min_zoom) * e,
        }
    }

    /// Closing look at eased progress `eased_t` in `0.0..=1.0`.
    #[inline]
    pub fn close(eased_t: f64, min_zoom: f64) -> Self {
        let e = if eased_t.is_finite() {
            eased_t.clamp(0.0, 1.0)
        } else {
            1.0
        };
        Self {
            alpha: (1.0 - e) as f32,
            zoom: 1.0 - (1.0 - min_zoom) * e,
        }
    }

    /// Evaluate directly from a [`Timeline`] using `oxin`'s `EaseOutCubic` curve.
    pub fn from_timeline(timeline: &Timeline, now: Instant, min_zoom: f64) -> Self {
        let e = timeline.eased(now, Easing::EaseOutCubic);
        match timeline.dir {
            Dir::In => Self::open(e, min_zoom),
            Dir::Out => Self::close(e, min_zoom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn open_and_close_match_oxin() {
        assert_eq!(
            FadeZoom::open(0.0, DEFAULT_MIN_ZOOM),
            FadeZoom {
                alpha: 0.0,
                zoom: 0.9
            }
        );
        assert_eq!(
            FadeZoom::open(1.0, DEFAULT_MIN_ZOOM),
            FadeZoom {
                alpha: 1.0,
                zoom: 1.0
            }
        );
        assert_eq!(
            FadeZoom::close(0.0, DEFAULT_MIN_ZOOM),
            FadeZoom {
                alpha: 1.0,
                zoom: 1.0
            }
        );
        assert_eq!(
            FadeZoom::close(1.0, DEFAULT_MIN_ZOOM),
            FadeZoom {
                alpha: 0.0,
                zoom: 0.9
            }
        );

        let t0 = Instant::now();
        let tl = Timeline::with_seed(Dir::In, 200, 1, t0);
        let mid = FadeZoom::from_timeline(&tl, t0 + Duration::from_millis(100), DEFAULT_MIN_ZOOM);
        assert!(mid.alpha > 0.8 && mid.alpha < 1.0);
        assert!(mid.zoom > 0.98 && mid.zoom < 1.0);
        assert_eq!(FadeZoom::open(f64::NAN, DEFAULT_MIN_ZOOM).alpha, 0.0);
        assert_eq!(FadeZoom::close(f64::NAN, DEFAULT_MIN_ZOOM).alpha, 0.0);
    }
}
