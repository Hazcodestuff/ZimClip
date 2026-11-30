//! Smooth library scrolling. One scroll position (in pixels) glides to its target with an
//! ease-out curve. Pure state and maths, so it is unit tested; the window code only asks for the
//! current value and runs a timer while `animating()` is true.
use std::{sync::Mutex, time::Instant};

/// Glide time. Short: the library must feel responsive to a fast wheel.
pub const DURATION_MS: f32 = 170.;

#[derive(Clone, Copy)]
struct State {
    from: f32,
    target: f32,
    since: Option<Instant>,
}
static STATE: Mutex<State> = Mutex::new(State { from: 0., target: 0., since: None });

fn at(s: &State, ms: f32) -> f32 {
    if s.since.is_none() {
        return s.target;
    }
    s.from + (s.target - s.from) * crate::ease::ease_out(ms / DURATION_MS)
}
fn elapsed(s: &State) -> f32 {
    s.since.map(|t| t.elapsed().as_secs_f32() * 1000.).unwrap_or(DURATION_MS)
}
/// Scroll position now.
pub fn value() -> f32 {
    let s = STATE.lock().unwrap();
    at(&s, elapsed(&s))
}
/// True while a glide is running. A finished glide settles itself on the next call.
pub fn animating() -> bool {
    let mut s = STATE.lock().unwrap();
    if s.since.is_some() && elapsed(&s) >= DURATION_MS {
        s.from = s.target;
        s.since = None;
    }
    s.since.is_some()
}
/// Jump to `px` with no glide.
pub fn settle(px: f32) {
    *STATE.lock().unwrap() = State { from: px, target: px, since: None };
}
/// Glide from the current position to `px`; `animate = false` jumps.
pub fn retarget(px: f32, animate: bool) {
    let mut s = STATE.lock().unwrap();
    if !animate {
        *s = State { from: px, target: px, since: None };
        return;
    }
    let now = at(&s, elapsed(&s));
    *s = State { from: now, target: px, since: Some(Instant::now()) };
}
/// Where the glide is heading.
pub fn target() -> f32 {
    STATE.lock().unwrap().target
}
/// Keep both ends inside [0, max] after the content or window size changed.
pub fn clamp(max: f32) {
    let mut s = STATE.lock().unwrap();
    s.target = s.target.clamp(0., max);
    s.from = s.from.clamp(0., max);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glide_starts_at_from_ends_at_target_and_never_overshoots() {
        let s = State { from: 100., target: 400., since: Some(Instant::now()) };
        assert_eq!(at(&s, 0.), 100.);
        assert_eq!(at(&s, DURATION_MS), 400.);
        assert_eq!(at(&s, DURATION_MS * 3.), 400.);
        let mut last = 100.;
        for i in 0..=100 {
            let v = at(&s, DURATION_MS * i as f32 / 100.);
            assert!(v >= last && v <= 400., "{v}");
            last = v;
        }
        let up = State { from: 400., target: 0., since: Some(Instant::now()) };
        assert!(at(&up, 50.) < 400. && at(&up, 50.) > 0.);
    }
    #[test]
    fn rest_and_jump_have_no_glide() {
        settle(120.);
        assert!(!animating());
        assert_eq!(value(), 120.);
        retarget(300., false);
        assert!(!animating() && value() == 300.);
        retarget(0., true);
        assert!(animating());
        clamp(50.);
        assert!(target() <= 50.);
        settle(0.);
    }
}
