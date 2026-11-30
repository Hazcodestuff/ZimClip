//! Automatic restart after the capture stops by itself (never after a pause or a manual stop).
//! Pure decisions only, so they can be unit tested on any host. The supervisor loop in main.rs
//! owns the state and does the restart through the same path as the Restart button.

use std::time::Duration;

/// Wait before each consecutive automatic attempt. After the last one the app stops trying and
/// leaves the Restart button, so a permanent fault cannot loop forever.
pub const DELAYS_S: [u64; 6] = [2, 5, 10, 20, 40, 60];
/// Capture that stays healthy this long counts as recovered: the attempt counter starts over.
pub const STABLE_S: u64 = 60;

/// Delay before attempt number `tries + 1`, or None when the attempts are used up.
pub fn next_delay(tries: u32) -> Option<Duration> {
    DELAYS_S.get(tries as usize).map(|s| Duration::from_secs(*s))
}

/// Attempt counter after the capture has been healthy for `healthy_s` seconds.
pub fn tries_after_healthy(tries: u32, healthy_s: u64) -> u32 {
    if healthy_s >= STABLE_S { 0 } else { tries }
}

/// Whether the scheduled restart should be started now. A pause is a decision by the user and is
/// never overridden; a save in progress is never interrupted.
pub fn should_fire(failed: bool, paused: bool, saving: bool, due: bool) -> bool {
    failed && !paused && !saving && due
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_grow_then_run_out() {
        let all: Vec<u64> = (0..6).map(|t| next_delay(t).unwrap().as_secs()).collect();
        assert_eq!(all, vec![2, 5, 10, 20, 40, 60]);
        assert!(next_delay(6).is_none());
        assert!(next_delay(100).is_none());
    }

    #[test]
    fn counter_resets_only_after_a_stable_minute() {
        assert_eq!(tries_after_healthy(4, 10), 4);
        assert_eq!(tries_after_healthy(4, STABLE_S - 1), 4);
        assert_eq!(tries_after_healthy(4, STABLE_S), 0);
    }

    #[test]
    fn never_fires_while_paused_saving_or_before_due() {
        assert!(should_fire(true, false, false, true));
        assert!(!should_fire(true, true, false, true), "deliberate pause must stay paused");
        assert!(!should_fire(true, false, true, true), "do not interrupt a save");
        assert!(!should_fire(true, false, false, false), "not due yet");
        assert!(!should_fire(false, false, false, true), "capture is not failed");
    }

    #[test]
    fn a_permanent_failure_stops_after_six_attempts() {
        // Simulates: every restart fails again right away (no stable minute in between).
        let mut tries = 0u32;
        let mut attempts = 0;
        while let Some(_d) = next_delay(tries) {
            tries += 1;
            attempts += 1;
            tries = tries_after_healthy(tries, 3);
        }
        assert_eq!(attempts, 6);
    }
}
