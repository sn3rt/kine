//! Reversible animation timelines and easing curves.
//!
//! Unifies `krax`'s reversible `Anim` clock and `oxin`'s `Timer` / easing curves.

use std::time::{Duration, Instant};

use crate::hash::{fold_seed, next_seed};

/// Direction of a show/hide or open/close animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// Opening or showing.
    In,
    /// Closing or hiding.
    Out,
}

/// Standard easing curves for timeline evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Easing {
    #[default]
    Linear,
    EaseOutCubic,
    EaseOutQuad,
    EaseInOutQuad,
    EaseInOutCubic,
    EaseInQuad,
    EaseOutExpo,
    EaseOutBack,
}

#[inline]
fn clamp_unit(t: f64) -> f64 {
    if !t.is_finite() {
        return if t.is_sign_positive() && t.is_infinite() {
            1.0
        } else {
            0.0
        };
    }
    t.clamp(0.0, 1.0)
}

/// Cubic ease-out (`oxin` open/close fade): `1 - (1 - t)^3`.
#[inline]
pub fn ease_out_cubic(t: f64) -> f64 {
    let t = clamp_unit(t);
    1.0 - (1.0 - t).powi(3)
}

/// Quadratic ease-out (`oxin` & `krax` rain opening): `1 - (1 - t)^2`.
#[inline]
pub fn ease_out_quad(t: f64) -> f64 {
    let t = clamp_unit(t);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// Quadratic ease-in-out (`oxin` & `krax` rain closing).
#[inline]
pub fn ease_in_out_quad(t: f64) -> f64 {
    let t = clamp_unit(t);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

/// Cubic ease-in-out.
#[inline]
pub fn ease_in_out_cubic(t: f64) -> f64 {
    let t = clamp_unit(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Quadratic ease-in: `t^2`.
#[inline]
pub fn ease_in_quad(t: f64) -> f64 {
    let t = clamp_unit(t);
    t * t
}

/// Exponential ease-out.
#[inline]
pub fn ease_out_expo(t: f64) -> f64 {
    let t = clamp_unit(t);
    if t >= 1.0 {
        1.0
    } else if t <= 0.0 {
        0.0
    } else {
        1.0 - 2.0_f64.powf(-10.0 * t)
    }
}

/// Back ease-out with slight overshoot before settling at `1.0`.
#[inline]
pub fn ease_out_back(t: f64) -> f64 {
    let t = clamp_unit(t);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    const C1: f64 = 1.701_58;
    const C3: f64 = C1 + 1.0;
    let u = t - 1.0;
    1.0 + C3 * u * u * u + C1 * u * u
}

impl Easing {
    /// Evaluate this easing curve at `t` (clamped to `0.0..=1.0`; `NaN` evaluates to `0.0`).
    #[inline]
    pub fn eval(self, t: f64) -> f64 {
        match self {
            Easing::Linear => clamp_unit(t),
            Easing::EaseOutCubic => ease_out_cubic(t),
            Easing::EaseOutQuad => ease_out_quad(t),
            Easing::EaseInOutQuad => ease_in_out_quad(t),
            Easing::EaseInOutCubic => ease_in_out_cubic(t),
            Easing::EaseInQuad => ease_in_quad(t),
            Easing::EaseOutExpo => ease_out_expo(t),
            Easing::EaseOutBack => ease_out_back(t),
        }
    }
}

/// A timed animation run that supports seamless mid-flight direction reversal.
///
/// # Example
///
/// ```
/// use std::time::{Duration, Instant};
/// use kine::clock::{Dir, Timeline};
///
/// let t0 = Instant::now();
/// let tl = Timeline::with_seed(Dir::Out, 500, 7, t0);
/// assert_eq!(tl.t_out(t0), 0.0);
/// assert_eq!(tl.t_out(t0 + Duration::from_millis(500)), 1.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    pub dir: Dir,
    pub start: Instant,
    pub ms: u32,
    pub seed: u64,
}

impl Timeline {
    /// Start a fresh timeline with a newly generated seed.
    ///
    /// A duration of `ms == 0` is immediately finished (`progress == 1.0`).
    pub fn start(dir: Dir, ms: u32, now: Instant) -> Self {
        Self {
            dir,
            start: now,
            ms,
            seed: next_seed(),
        }
    }

    /// Start a timeline with an explicit deterministic `seed`.
    pub const fn with_seed(dir: Dir, ms: u32, seed: u64, now: Instant) -> Self {
        Self {
            dir,
            start: now,
            ms,
            seed,
        }
    }

    /// Start a timeline running in `dir`, seamlessly reversing from `prev` if
    /// `prev` is still active at `now`.
    ///
    /// Preserves `prev.seed` and back-dates `start` so flipping `Dir::Out -> Dir::In`
    /// (or vice versa) continues from the exact same `t_out` frame.
    pub fn begin(dir: Dir, ms: u32, prev: Option<Timeline>, now: Instant) -> Self {
        let active = prev.filter(|p| !p.is_finished(now));
        if ms == 0 {
            return Self {
                dir,
                start: now,
                ms: 0,
                seed: active.map_or_else(next_seed, |p| p.seed),
            };
        }
        let mut start = now;
        let mut seed = None;
        if let Some(p) = active {
            seed = Some(p.seed);
            let p_new = if p.dir == dir {
                p.progress_f64(now)
            } else {
                1.0 - p.progress_f64(now)
            };
            let back = Duration::from_secs_f64(p_new.clamp(0.0, 1.0) * f64::from(ms) / 1000.0);
            start = now.checked_sub(back).unwrap_or(now);
        }
        Self {
            dir,
            start,
            ms,
            seed: seed.unwrap_or_else(next_seed),
        }
    }

    /// Raw linear progress in `0.0..=1.0` (`1.0` if `ms == 0`).
    #[inline]
    pub fn progress(&self, now: Instant) -> f32 {
        self.progress_f64(now) as f32
    }

    /// High-precision linear progress in `0.0..=1.0` (`1.0` if `ms == 0`).
    #[inline]
    pub fn progress_f64(&self, now: Instant) -> f64 {
        if self.ms == 0 {
            return 1.0;
        }
        let elapsed_ms = now.saturating_duration_since(self.start).as_secs_f64() * 1000.0;
        (elapsed_ms / f64::from(self.ms)).clamp(0.0, 1.0)
    }

    /// Progress passed through `easing`.
    #[inline]
    pub fn eased(&self, now: Instant, easing: Easing) -> f64 {
        easing.eval(self.progress_f64(now))
    }

    /// Progress in effect-out coordinates (`0.0` = whole, `1.0` = gone):
    /// `progress` when `Dir::Out`, `1.0 - progress` when `Dir::In`.
    #[inline]
    pub fn t_out(&self, now: Instant) -> f32 {
        let p = self.progress(now);
        match self.dir {
            Dir::Out => p,
            Dir::In => 1.0 - p,
        }
    }

    /// Milliseconds elapsed since `start`, saturated to `u32::MAX`.
    #[inline]
    pub fn elapsed_ms(&self, now: Instant) -> u32 {
        now.saturating_duration_since(self.start)
            .as_millis()
            .min(u128::from(u32::MAX)) as u32
    }

    /// Whether the timeline has reached completion at `now`.
    #[inline]
    pub fn is_finished(&self, now: Instant) -> bool {
        self.progress_f64(now) >= 1.0
    }

    /// Fold the 64-bit `seed` into 32 bits for 32-bit effects (e.g. Rain).
    #[inline]
    pub const fn seed32(&self) -> u32 {
        fold_seed(self.seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_easings_hit_endpoints_and_clamp() {
        let all = [
            Easing::Linear,
            Easing::EaseOutCubic,
            Easing::EaseOutQuad,
            Easing::EaseInOutQuad,
            Easing::EaseInOutCubic,
            Easing::EaseInQuad,
            Easing::EaseOutExpo,
            Easing::EaseOutBack,
        ];
        for e in all {
            assert_eq!(e.eval(0.0), 0.0, "{e:?} at 0");
            assert_eq!(e.eval(1.0), 1.0, "{e:?} at 1");
            assert_eq!(e.eval(-0.5), 0.0, "{e:?} below 0");
            assert_eq!(e.eval(2.0), 1.0, "{e:?} above 1");
            assert_eq!(e.eval(f64::NAN), 0.0, "{e:?} at NaN");
            assert_eq!(e.eval(f64::NEG_INFINITY), 0.0, "{e:?} at -inf");
            assert_eq!(e.eval(f64::INFINITY), 1.0, "{e:?} at +inf");
        }
        assert!(Easing::EaseOutCubic.eval(0.5) > 0.8);
        assert!(Easing::EaseOutQuad.eval(0.5) > 0.5);
        assert!((Easing::EaseInOutQuad.eval(0.5) - 0.5).abs() < 1e-12);
        assert!(Easing::EaseOutBack.eval(0.6) > 1.0);
    }

    #[test]
    fn timeline_zero_ms_is_immediately_finished() {
        let t0 = Instant::now();
        let tl = Timeline::start(Dir::In, 0, t0);
        assert_eq!(tl.progress(t0), 1.0);
        assert!(tl.is_finished(t0));
        assert_eq!(tl.t_out(t0), 0.0);
    }

    #[test]
    fn timeline_begin_reverses_mid_flight_smoothly() {
        let t0 = Instant::now();
        let out = Timeline::with_seed(Dir::Out, 400, 42, t0);
        let now = t0 + Duration::from_millis(100);

        let back = Timeline::begin(Dir::In, 400, Some(out), now);
        assert!((back.t_out(now) - out.t_out(now)).abs() < 1e-4);
        assert_eq!(back.seed, 42);

        let quicker = Timeline::begin(Dir::In, 200, Some(out), now);
        assert!((quicker.t_out(now) - out.t_out(now)).abs() < 1e-4);
        assert_eq!(quicker.seed, 42);

        // Finished timeline starts fresh with a new seed.
        let late = t0 + Duration::from_millis(500);
        let fresh = Timeline::begin(Dir::In, 400, Some(out), late);
        assert_eq!(fresh.t_out(late), 1.0);
        assert_ne!(fresh.seed, 42);
        assert!(fresh.is_finished(late + Duration::from_millis(400)));
    }
}
