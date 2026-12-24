//! Fits the video bitrate to what the network takes.

use std::time::{Duration, Instant};

/// Unsent stream time from which the bitrate goes down.
const TOO_MUCH: Duration = Duration::from_millis(500);
/// Unsent stream time that counts as keeping up.
const FINE: Duration = Duration::from_millis(150);
/// Time for a change to show before the next one.
const SETTLE: Duration = Duration::from_secs(2);
/// Time without trouble before trying a higher bitrate again.
const CALM: Duration = Duration::from_secs(12);
const LOWEST_SHARE: f64 = 0.15;
const LOWEST: u32 = 500_000;

pub struct BitrateControl {
    wanted: u32,
    current: u32,
    changed: Option<Instant>,
    calm_since: Option<Instant>,
}

impl BitrateControl {
    pub fn new(wanted: u32) -> Self {
        Self { wanted, current: wanted, changed: None, calm_since: None }
    }

    pub fn current(&self) -> u32 {
        self.current
    }

    /// Looks at how much stream time waits to be sent. Returns a new bitrate when it should change.
    pub fn update(&mut self, now: Instant, unsent: Duration) -> Option<u32> {
        if unsent > FINE {
            self.calm_since = None;
        }
        let since_change = self.changed.map_or(Duration::MAX, |changed| now - changed);
        let next = if unsent > TOO_MUCH && since_change >= SETTLE {
            self.current as f64 * 0.7
        } else if unsent <= FINE && now - *self.calm_since.get_or_insert(now) >= CALM {
            self.current as f64 * 1.15
        } else {
            return None;
        };
        let lowest = LOWEST.max((f64::from(self.wanted) * LOWEST_SHARE) as u32).min(self.wanted);
        let next = (next as u32).clamp(lowest, self.wanted);
        if next == self.current {
            return None;
        }
        self.current = next;
        self.changed = Some(now);
        self.calm_since = None;
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn goes_down_step_by_step_and_stops_at_the_lowest() {
        let start = Instant::now();
        let mut control = BitrateControl::new(6_000_000);
        assert_eq!(control.update(start, SECOND), Some(4_200_000));
        assert_eq!(control.update(start + SECOND, SECOND), None, "the first change needs time to show");
        for step in 1..20 {
            control.update(start + SECOND * 2 * step, SECOND);
        }
        assert_eq!(control.current(), 900_000);
    }

    #[test]
    fn comes_back_slowly_and_never_above_the_choice() {
        let start = Instant::now();
        let mut control = BitrateControl::new(3_000_000);
        control.update(start, SECOND);
        assert_eq!(control.update(start + SECOND * 3, Duration::ZERO), None);
        assert_eq!(control.update(start + SECOND * 10, Duration::ZERO), None);
        assert!(control.update(start + SECOND * 15, Duration::ZERO).is_some());
        for step in 1..100 {
            control.update(start + SECOND * (15 + step), Duration::ZERO);
        }
        assert_eq!(control.current(), 3_000_000);
    }
}
