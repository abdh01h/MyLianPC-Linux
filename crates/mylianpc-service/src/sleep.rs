//! System suspend detection.
//!
//! `CLOCK_MONOTONIC` stops while the system is suspended and `CLOCK_BOOTTIME`
//! keeps counting, so when the gap between them grows, the machine slept. This
//! needs no D-Bus connection to logind and works under any init system.
//!
//! The service needs to know: during sleep the cooler and the motherboard RGB
//! controller lose power and fall back to their firmware defaults (the built-in
//! coolant-temperature screen, default lighting), while the open USB handles
//! often survive the resume, so nothing else would tell the service to
//! re-initialise them.

use std::time::Duration;

/// A sleep shorter than this is treated as clock jitter.
pub const MIN_SLEEP: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug)]
struct Clocks {
    monotonic: Duration,
    boottime: Duration,
}

pub struct SleepDetector {
    last: Option<Clocks>,
}

impl Default for SleepDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl SleepDetector {
    pub fn new() -> Self {
        Self { last: read_clocks() }
    }

    /// Returns how long the system was suspended since the previous call, if
    /// it was suspended for at least [`MIN_SLEEP`].
    pub fn poll(&mut self) -> Option<Duration> {
        let now = read_clocks()?;
        let previous = self.last.replace(now)?;
        slept_between(previous, now)
    }
}

fn slept_between(previous: Clocks, now: Clocks) -> Option<Duration> {
    let awake = now.monotonic.saturating_sub(previous.monotonic);
    let total = now.boottime.saturating_sub(previous.boottime);
    let slept = total.saturating_sub(awake);
    (slept >= MIN_SLEEP).then_some(slept)
}

fn read_clocks() -> Option<Clocks> {
    Some(Clocks {
        monotonic: clock(libc::CLOCK_MONOTONIC)?,
        boottime: clock(libc::CLOCK_BOOTTIME)?,
    })
}

fn clock(id: libc::clockid_t) -> Option<Duration> {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: clock_gettime only writes into the timespec we pass.
    if unsafe { libc::clock_gettime(id, &mut time) } != 0 {
        return None;
    }
    Some(Duration::new(time.tv_sec as u64, time.tv_nsec as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clocks(monotonic: u64, boottime: u64) -> Clocks {
        Clocks {
            monotonic: Duration::from_millis(monotonic),
            boottime: Duration::from_millis(boottime),
        }
    }

    #[test]
    fn awake_time_is_not_sleep() {
        assert_eq!(slept_between(clocks(1_000, 1_500), clocks(61_000, 61_500)), None);
    }

    #[test]
    fn a_suspend_is_reported_with_its_length() {
        assert_eq!(
            slept_between(clocks(1_000, 1_500), clocks(1_050, 3_601_550)),
            Some(Duration::from_secs(3600))
        );
    }

    #[test]
    fn jitter_below_the_threshold_is_ignored() {
        assert_eq!(slept_between(clocks(0, 0), clocks(50, 1_050)), None);
    }

    #[test]
    fn the_live_clocks_report_no_sleep() {
        let mut detector = SleepDetector::new();
        assert_eq!(detector.poll(), None);
    }
}
