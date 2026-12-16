//! Closed-form analytical spring physics, velocity tracking, inertial decay,
//! and independent-edge rectangle helpers.
//!
//! Preserves `oxin`'s exact critically damped `Motion<N>` and `Held` math while
//! generalizing to underdamped, critically damped, and overdamped `Spring<N>`
//! solvers plus exponential `Inertia<N>` scrollback decay.

use std::f64::consts::TAU;
use std::time::{Duration, Instant};

/// How velocity is handled when a spring is retargeted mid-flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetargetPolicy {
    /// `oxin`'s exact tiling behavior: drop velocity moving away from the
    /// target, and cap velocity moving toward the target at `rate * |offset|`
    /// so retargeting never overshoots.
    CapNoOvershoot,
    /// Preserve the full velocity vector across retargets (natural for elastic
    /// UI, cursor tracking, and Jelly wobble).
    PreserveMomentum,
}

/// Physical parameters of a unit-mass (`m = 1.0`) damped harmonic spring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringParams {
    /// Spring stiffness `k` (unit mass = 1.0).
    pub stiffness: f64,
    /// Damping coefficient `c`.
    pub damping: f64,
    /// Hard safety timeout in milliseconds so a spring can never redraw forever.
    pub max_ms: u32,
    /// Velocity handling on retargeting.
    pub retarget: RetargetPolicy,
}

impl SpringParams {
    /// Crisp, responsive UI feel.
    pub const SNAPPY: Self = Self {
        stiffness: 420.0,
        damping: 38.0,
        max_ms: 1200,
        retarget: RetargetPolicy::PreserveMomentum,
    };

    /// Playful underdamped elastic overshoot.
    pub const JELLY: Self = Self {
        stiffness: 260.0,
        damping: 16.0,
        max_ms: 2000,
        retarget: RetargetPolicy::PreserveMomentum,
    };

    /// Smooth, slightly overdamped glide with zero overshoot.
    pub const GENTLE: Self = Self {
        stiffness: 180.0,
        damping: 28.0,
        max_ms: 2000,
        retarget: RetargetPolicy::PreserveMomentum,
    };

    /// Fast, tight cursor tracking for GPU terminals (`forn`).
    pub const CURSOR: Self = Self {
        stiffness: 650.0,
        damping: 46.0,
        max_ms: 800,
        retarget: RetargetPolicy::PreserveMomentum,
    };

    /// Exact `oxin` critically damped spring reaching ~99.5% of the target in `ms` milliseconds.
    ///
    /// When `ms == 0`, `max_ms` is `0` and any [`Spring`] constructed with these
    /// params immediately reports `arrived() == true` and `at() == (to, [0.0; N])`.
    pub fn critically_damped_ms(ms: u32) -> Self {
        let rate = 7.43 * 1000.0 / f64::from(ms.max(1));
        Self {
            stiffness: rate * rate,
            damping: 2.0 * rate,
            max_ms: ms.saturating_mul(4),
            retarget: RetargetPolicy::CapNoOvershoot,
        }
    }

    /// Construct from raw stiffness `k` and damping `c` with `PreserveMomentum`
    /// and a 2000 ms safety timeout.
    pub const fn from_stiffness_damping(stiffness: f64, damping: f64) -> Self {
        Self {
            stiffness,
            damping,
            max_ms: 2000,
            retarget: RetargetPolicy::PreserveMomentum,
        }
    }

    /// Intuitive Apple/SwiftUI-style parameterization from `response_secs`
    /// (approximate undamped period) and `damping_ratio` (`< 1` underdamped,
    /// `= 1` critically damped, `> 1` overdamped).
    pub fn from_response_damping_ratio(response_secs: f64, damping_ratio: f64) -> Self {
        let response = response_secs.max(1e-4);
        let zeta = damping_ratio.max(0.0);
        let omega = TAU / response;
        Self {
            stiffness: omega * omega,
            damping: 2.0 * zeta * omega,
            max_ms: ((response * 1000.0 * 6.0).round() as u32).clamp(200, 10_000),
            retarget: RetargetPolicy::PreserveMomentum,
        }
    }
}

/// Analytical closed-form `N`-dimensional spring solver.
///
/// Supports underdamped, critically damped, and overdamped regimes with zero
/// numerical integration drift at any frame rate.
#[derive(Clone, Copy, Debug)]
pub struct Spring<const N: usize> {
    to: [f64; N],
    offset: [f64; N],
    vel: [f64; N],
    start: Instant,
    params: SpringParams,
}

impl<const N: usize> Spring<N> {
    /// Start a spring from `from` with initial velocity `vel` toward `to` at `start`.
    pub fn new(
        from: [f64; N],
        vel: [f64; N],
        to: [f64; N],
        start: Instant,
        params: SpringParams,
    ) -> Self {
        if params.max_ms == 0
            || !params.stiffness.is_finite()
            || params.stiffness <= 0.0
            || !params.damping.is_finite()
        {
            return Self {
                to,
                offset: [0.0; N],
                vel: [0.0; N],
                start,
                params,
            };
        }

        let rate = params.stiffness.sqrt();
        let mut offset = [0.0; N];
        let mut init_vel = [0.0; N];

        for i in 0..N {
            offset[i] = from[i] - to[i];
            init_vel[i] = match params.retarget {
                RetargetPolicy::CapNoOvershoot => {
                    if offset[i] * vel[i] < 0.0 {
                        let most = rate * offset[i].abs();
                        vel[i].clamp(-most, most)
                    } else {
                        0.0
                    }
                }
                RetargetPolicy::PreserveMomentum => vel[i],
            };
        }

        Self {
            to,
            offset,
            vel: init_vel,
            start,
            params,
        }
    }

    /// Evaluate `(position, velocity)` at wall-clock `now`.
    #[inline]
    pub fn at(&self, now: Instant) -> ([f64; N], [f64; N]) {
        if self.params.max_ms == 0 || self.params.stiffness <= 0.0 {
            return (self.to, [0.0; N]);
        }
        let t = now.saturating_duration_since(self.start).as_secs_f64();
        self.at_secs(t)
    }

    /// Evaluate `(position, velocity)` at `t_secs` seconds after start.
    pub fn at_secs(&self, t_secs: f64) -> ([f64; N], [f64; N]) {
        if self.params.max_ms == 0
            || !self.params.stiffness.is_finite()
            || self.params.stiffness <= 0.0
            || !self.params.damping.is_finite()
            || !t_secs.is_finite()
        {
            return (self.to, [0.0; N]);
        }
        let t = t_secs.max(0.0);
        let k = self.params.stiffness;
        let c = self.params.damping.max(0.0);
        let omega0 = k.sqrt();
        let zeta = c / (2.0 * omega0);

        let mut pos = self.to;
        let mut vel = [0.0; N];

        if (zeta - 1.0).abs() < 1e-6 {
            // Critically damped: exact oxin formula.
            let decay = (-omega0 * t).exp();
            for i in 0..N {
                let (d, v) = (self.offset[i], self.vel[i]);
                let b = v + omega0 * d;
                pos[i] += (d + b * t) * decay;
                vel[i] = (v - omega0 * b * t) * decay;
            }
        } else if zeta < 1.0 {
            // Underdamped harmonic oscillation.
            let alpha = zeta * omega0;
            let omega_d = omega0 * (1.0 - zeta * zeta).sqrt();
            let decay = (-alpha * t).exp();
            let (sin, cos) = (omega_d * t).sin_cos();
            for i in 0..N {
                let a = self.offset[i];
                let b = (self.vel[i] + alpha * a) / omega_d;
                pos[i] += decay * (a * cos + b * sin);
                vel[i] =
                    decay * ((b * omega_d - a * alpha) * cos - (a * omega_d + b * alpha) * sin);
            }
        } else {
            // Overdamped dual exponential decay.
            let alpha = zeta * omega0;
            let gamma = omega0 * (zeta * zeta - 1.0).sqrt();
            let r1 = -alpha + gamma;
            let r2 = -alpha - gamma;
            let e1 = (r1 * t).exp();
            let e2 = (r2 * t).exp();
            let inv_2g = 1.0 / (2.0 * gamma);
            for i in 0..N {
                let (d, v) = (self.offset[i], self.vel[i]);
                let c1 = (v - r2 * d) * inv_2g;
                let c2 = (r1 * d - v) * inv_2g;
                pos[i] += c1 * e1 + c2 * e2;
                vel[i] = c1 * r1 * e1 + c2 * r2 * e2;
            }
        }

        (pos, vel)
    }

    /// Retarget the spring toward a new `to` at `now`, carrying current
    /// position and velocity according to `params.retarget`.
    pub fn retarget(&self, to: [f64; N], now: Instant, params: SpringParams) -> Self {
        let (pos, vel) = self.at(now);
        Self::new(pos, vel, to, now, params)
    }

    /// Whether the spring has settled within `pos_eps` and `vel_eps` on every
    /// axis, or has reached its `max_ms` safety timeout.
    pub fn arrived(&self, now: Instant, pos_eps: f64, vel_eps: f64) -> bool {
        let longest = Duration::from_millis(u64::from(self.params.max_ms));
        if now.saturating_duration_since(self.start) >= longest {
            return true;
        }
        let (pos, vel) = self.at(now);
        (0..N).all(|i| (pos[i] - self.to[i]).abs() < pos_eps && vel[i].abs() < vel_eps)
    }

    /// Convenience arrival check using `oxin`'s pixel thresholds
    /// (`pos_eps = 0.5`, `vel_eps = 30.0`).
    #[inline]
    pub fn arrived_px(&self, now: Instant) -> bool {
        self.arrived(now, 0.5, 30.0)
    }

    /// Current target position.
    #[inline]
    pub const fn target(&self) -> [f64; N] {
        self.to
    }

    /// Active spring parameters.
    #[inline]
    pub const fn params(&self) -> SpringParams {
        self.params
    }
}

/// Exponentially smoothed pointer / touchpad gesture velocity tracker.
///
/// Generalizes `oxin`'s `Held` tracker to `N` dimensions.
#[derive(Clone, Copy, Debug)]
pub struct VelocityTracker<const N: usize> {
    pos: [f64; N],
    at: Instant,
    vel: [f64; N],
    smooth_secs: f64,
    still_timeout: Duration,
}

impl<const N: usize> VelocityTracker<N> {
    /// Default smoothing time constant (30 ms), matching `oxin`.
    pub const DEFAULT_SMOOTH_SECS: f64 = 0.03;
    /// Default inactivity cutoff (100 ms), matching `oxin`.
    pub const DEFAULT_STILL_TIMEOUT: Duration = Duration::from_millis(100);

    /// Start tracking at `pos` and `now` with default tuning.
    pub const fn new(pos: [f64; N], now: Instant) -> Self {
        Self::with_tuning(
            pos,
            now,
            Self::DEFAULT_SMOOTH_SECS,
            Self::DEFAULT_STILL_TIMEOUT,
        )
    }

    /// Start tracking with explicit smoothing time constant and inactivity timeout.
    pub const fn with_tuning(
        pos: [f64; N],
        now: Instant,
        smooth_secs: f64,
        still_timeout: Duration,
    ) -> Self {
        Self {
            pos,
            at: now,
            vel: [0.0; N],
            smooth_secs,
            still_timeout,
        }
    }

    /// Record a new sample at `pos` and `now`.
    pub fn follow(&mut self, pos: [f64; N], now: Instant) {
        let dt = now.saturating_duration_since(self.at).as_secs_f64();
        if dt > 0.0 {
            let tau = self.smooth_secs.max(1e-6);
            let k = 1.0 - (-dt / tau).exp();
            for ((vel, to), from) in self.vel.iter_mut().zip(pos).zip(self.pos) {
                let inst = (to - from) / dt;
                *vel += k * (inst - *vel);
            }
            self.at = now;
        }
        self.pos = pos;
    }

    /// Most recently recorded position.
    #[inline]
    pub const fn position(&self) -> [f64; N] {
        self.pos
    }

    /// Smoothed velocity at `now`, or zeros if idle longer than `still_timeout`.
    #[inline]
    pub fn velocity_at(&self, now: Instant) -> [f64; N] {
        if now.saturating_duration_since(self.at) > self.still_timeout {
            [0.0; N]
        } else {
            self.vel
        }
    }
}

/// Analytical exponential friction decay for flick/scrollback momentum.
///
/// Follows:
/// - `x(t) = x0 + (v0 / friction) * (1 - exp(-friction * t))`
/// - `v(t) = v0 * exp(-friction * t)`
#[derive(Clone, Copy, Debug)]
pub struct Inertia<const N: usize> {
    from: [f64; N],
    vel: [f64; N],
    start: Instant,
    friction: f64,
}

impl<const N: usize> Inertia<N> {
    /// Start inertial motion from `from` with velocity `vel` and decay rate `friction`
    /// (typical values: `6.0..=10.0`).
    pub fn new(from: [f64; N], vel: [f64; N], start: Instant, friction: f64) -> Self {
        let friction = if friction.is_finite() {
            friction.max(1e-6)
        } else {
            1.0
        };
        Self {
            from,
            vel,
            start,
            friction,
        }
    }

    /// Evaluate `(position, velocity)` at wall-clock `now`.
    #[inline]
    pub fn at(&self, now: Instant) -> ([f64; N], [f64; N]) {
        let t = now.saturating_duration_since(self.start).as_secs_f64();
        self.at_secs(t)
    }

    /// Evaluate `(position, velocity)` at `t_secs` seconds after start.
    pub fn at_secs(&self, t_secs: f64) -> ([f64; N], [f64; N]) {
        if !t_secs.is_finite() {
            return (self.final_position(), [0.0; N]);
        }
        let t = t_secs.max(0.0);
        let decay = (-self.friction * t).exp();
        let factor = (1.0 - decay) / self.friction;
        let mut pos = [0.0; N];
        let mut vel = [0.0; N];
        for i in 0..N {
            pos[i] = self.from[i] + self.vel[i] * factor;
            vel[i] = self.vel[i] * decay;
        }
        (pos, vel)
    }

    /// Asymptotic resting position as `t -> +inf` (useful for scroll-line snapping).
    pub fn final_position(&self) -> [f64; N] {
        let mut pos = [0.0; N];
        for ((out, from), vel) in pos.iter_mut().zip(self.from).zip(self.vel) {
            *out = from + vel / self.friction;
        }
        pos
    }

    /// Whether speed on all axes has decayed below `vel_eps`.
    pub fn is_settled(&self, now: Instant, vel_eps: f64) -> bool {
        let (_, vel) = self.at(now);
        vel.iter().all(|v| v.abs() < vel_eps)
    }
}

/// Integer pixel rectangle (`x, y, w, h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RectI32 {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectI32 {
    /// Construct a rectangle.
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
}

/// Convert a rectangle into `[left, top, right, bottom]` edge coordinates.
#[inline]
pub fn rect_to_edges(r: RectI32) -> [f64; 4] {
    [
        f64::from(r.x),
        f64::from(r.y),
        f64::from(r.x + r.w),
        f64::from(r.y + r.h),
    ]
}

/// Round `[left, top, right, bottom]` edges independently into a [`RectI32`]
/// with minimum `1x1` size, avoiding width/height rounding wobble.
#[inline]
pub fn edges_to_rect(edges: [f64; 4]) -> RectI32 {
    let [x1, y1, x2, y2] = edges.map(|v| v.round() as i32);
    RectI32 {
        x: x1,
        y: y1,
        w: (x2 - x1).max(1),
        h: (y2 - y1).max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: RectI32 = RectI32::new(0, 0, 100, 50);
    const B: RectI32 = RectI32::new(200, 100, 300, 150);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn part(a: f64, b: f64, v: f64) -> f64 {
        (v - a) / (b - a)
    }

    #[test]
    fn edges_round_independently() {
        assert_eq!(rect_to_edges(B), [200.0, 100.0, 500.0, 250.0]);
        assert_eq!(edges_to_rect(rect_to_edges(A)), A);
        assert_eq!(edges_to_rect(rect_to_edges(B)), B);
        assert_eq!(
            edges_to_rect([10.4, 0.0, 110.6, 50.0]),
            RectI32::new(10, 0, 101, 50)
        );
    }

    #[test]
    fn critically_damped_matches_oxin_settle_curve() {
        let start = Instant::now();
        let params = SpringParams::critically_damped_ms(200);
        let s = Spring::new(rect_to_edges(A), [0.0; 4], rect_to_edges(B), start, params);

        assert_eq!(edges_to_rect(s.at(start).0), A);
        assert!(!s.arrived_px(start));

        let x = |t: u64| part(0.0, 200.0, s.at(start + ms(t)).0[0]);
        assert!(x(17) > 0.05 && x(17) < 0.15, "t=17ms: {}", x(17));
        assert!(x(33) - x(17) > x(17));
        assert!(x(45) > 0.45 && x(45) < 0.55, "t=45ms: {}", x(45));
        assert!(x(105) > 0.85 && x(105) < 0.95, "t=105ms: {}", x(105));
        assert!((x(200) - 0.995).abs() < 0.001, "t=200ms: {}", x(200));

        for t in 0..1000 {
            assert!(x(t) <= 1.0, "overshoot at {t}ms: {}", x(t));
        }

        let gone = (200..800).find(|&t| s.arrived_px(start + ms(t))).unwrap();
        assert!(gone < 320, "arrived at {gone}ms");
        assert_eq!(edges_to_rect(s.at(start + ms(gone)).0), B);
    }

    #[test]
    fn cap_no_overshoot_retargeting_and_extreme_speed() {
        let start = Instant::now();
        let params = SpringParams::critically_damped_ms(200);
        let s = Spring::new(rect_to_edges(A), [0.0; 4], rect_to_edges(B), start, params);
        let now = start + ms(50);
        let (here, speed) = s.at(now);

        // Further in same direction preserves velocity.
        let further = RectI32 { x: 400, ..B };
        let next = s.retarget(rect_to_edges(further), now, params);
        let (there, going) = next.at(now);
        assert!((0..4).all(|i| (there[i] - here[i]).abs() < 1e-6));
        assert!((going[0] - speed[0]).abs() < 1e-6);
        assert!(going[0] > 0.0);

        // Backward drops opposing velocity and never overshoots.
        let back = s.retarget(rect_to_edges(A), now, params);
        assert!((0..4).all(|i| (back.at(now).0[i] - here[i]).abs() < 1e-6));
        assert_eq!(back.at(now).1, [0.0; 4]);
        for t in 1..1000 {
            let x = back.at(now + ms(t)).0[0];
            assert!(x <= here[0] + 1e-6 && x >= 0.0, "{x} at {t}ms");
        }

        // Extreme incoming velocity toward target is capped and never crosses target.
        let fast = Spring::new([0.0], [100_000.0], [10.0], start, params);
        for t in 0..1000 {
            let x = fast.at(start + ms(t)).0[0];
            assert!(x <= 10.0 + 1e-9, "{x} at {t}ms");
        }
        assert!(fast.arrived_px(start + ms(300)));
    }

    #[test]
    fn max_ms_guard_and_zero_ms() {
        let start = Instant::now();
        let params = SpringParams::critically_damped_ms(100);
        let extreme = Spring::new([0.0], [0.0], [1e12], start, params);
        assert!(!extreme.arrived_px(start + ms(399)));
        assert!(extreme.arrived_px(start + ms(400)));

        let instant = Spring::new(
            rect_to_edges(A),
            [500.0; 4],
            rect_to_edges(B),
            start,
            SpringParams::critically_damped_ms(0),
        );
        assert!(instant.arrived_px(start));
        assert_eq!(instant.at(start), (rect_to_edges(B), [0.0; 4]));
    }

    #[test]
    fn underdamped_jelly_overshoots_and_settles() {
        let start = Instant::now();
        let s = Spring::new([0.0], [0.0], [1.0], start, SpringParams::JELLY);
        let mut max_pos = 0.0f64;
        for step in 0..1000 {
            let (p, _) = s.at_secs(step as f64 * 0.002);
            max_pos = max_pos.max(p[0]);
        }
        assert!(max_pos > 1.02, "expected overshoot, got max {max_pos}");
        let (end_p, end_v) = s.at_secs(1.8);
        assert!((end_p[0] - 1.0).abs() < 1e-3 && end_v[0].abs() < 1e-2);
    }

    #[test]
    fn overdamped_gentle_is_monotonic_without_overshoot() {
        let start = Instant::now();
        let s = Spring::new([0.0], [0.0], [1.0], start, SpringParams::GENTLE);
        let mut prev = -1.0;
        for step in 0..1000 {
            let (p, _) = s.at_secs(step as f64 * 0.002);
            assert!(p[0] >= prev - 1e-12, "not monotonic at step {step}");
            assert!(p[0] <= 1.0 + 1e-12, "overshoot at step {step}: {}", p[0]);
            prev = p[0];
        }
        assert!((prev - 1.0).abs() < 1e-3);
    }

    #[test]
    fn frame_rate_independent_60hz_vs_144hz() {
        let start = Instant::now();
        for params in [
            SpringParams::critically_damped_ms(200),
            SpringParams::JELLY,
            SpringParams::GENTLE,
        ] {
            let s = Spring::new([0.0, 50.0], [10.0, -20.0], [300.0, 10.0], start, params);
            // Common timestamp: 1/12s = 5 frames at 60Hz = 12 frames at 144Hz.
            let t_60 = 5.0 / 60.0;
            let t_144 = 12.0 / 144.0;
            let a = s.at_secs(t_60);
            let b = s.at_secs(t_144);
            assert!((a.0[0] - b.0[0]).abs() < 1e-12);
            assert!((a.0[1] - b.0[1]).abs() < 1e-12);
            assert!((a.1[0] - b.1[0]).abs() < 1e-12);
            assert!((a.1[1] - b.1[1]).abs() < 1e-12);
        }
    }

    #[test]
    fn velocity_tracker_matches_oxin_drag_and_timeout() {
        let start = Instant::now();
        let mut tracker = VelocityTracker::new([1000.0, 0.0], start);
        for i in 1..=20u32 {
            let d = f64::from(i) * 10.0;
            tracker.follow([1000.0 - d, -d], start + ms(u64::from(i) * 10));
        }
        let now = start + ms(200);
        let v = tracker.velocity_at(now);
        assert!(
            (v[0] + 1000.0).abs() < 10.0 && (v[1] + 1000.0).abs() < 10.0,
            "{v:?}"
        );
        assert_eq!(tracker.velocity_at(now + ms(150)), [0.0; 2]);
    }

    #[test]
    fn inertia_converges_monotonically_to_final_position() {
        let start = Instant::now();
        let inertia = Inertia::new([100.0], [800.0], start, 8.0);
        let target = inertia.final_position()[0];
        assert!((target - 200.0).abs() < 1e-9);

        let mut prev = 100.0;
        for step in 1..=200 {
            let (p, v) = inertia.at_secs(step as f64 * 0.01);
            assert!(p[0] >= prev && p[0] <= target + 1e-9);
            assert!(v[0] >= 0.0);
            prev = p[0];
        }
        assert!(inertia.is_settled(start + ms(1500), 0.1));
        assert_eq!(inertia.at_secs(f64::NAN), (inertia.final_position(), [0.0]));

        let sp = Spring::new([0.0], [0.0], [10.0], start, SpringParams::SNAPPY);
        assert_eq!(sp.at_secs(f64::NAN), ([10.0], [0.0]));
    }
}
