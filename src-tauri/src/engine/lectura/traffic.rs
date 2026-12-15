//! One admission gate for public v1 reads. Status checks never spend a read slot.
use super::{Duration, Failure, Instant};
use std::sync::{Arc, Mutex, OnceLock, TryLockError};

#[derive(Default)]
pub(super) struct Traffic {
    last_start: Option<Instant>,
    limited: Option<(Instant, Option<u64>)>,
}

pub(super) type Gate = Arc<Mutex<Traffic>>;

pub(super) fn production_gate() -> Gate {
    static SHARED: OnceLock<Gate> = OnceLock::new();
    SHARED.get_or_init(Gate::default).clone()
}

// Local pacing, not a claim about a provider rate. A missing Retry-After
// gives us no server deadline, so apply a conservative local pause.
const SPACING: Duration = Duration::from_millis(350);
const LOCAL_PAUSE: u64 = 60;

impl Traffic {
    pub(super) fn limit(&mut self, now: Instant, seconds: Option<u64>) {
        self.limited = Some((now, seconds));
    }

    fn delay(&self, now: Instant) -> Result<Duration, Failure> {
        if let Some((at, seconds)) = self.limited {
            let elapsed = now.saturating_duration_since(at).as_secs();
            if elapsed < seconds.unwrap_or(LOCAL_PAUSE) {
                return Err(Failure::http(429, seconds.map(|s| s - elapsed)));
            }
        }
        Ok(self.last_start.map_or(Duration::ZERO, |at| {
            SPACING.saturating_sub(now.saturating_duration_since(at))
        }))
    }
}

// Hold the permit until the response headers arrive so concurrent analyses
// see any 429 before submitting their next phrase. Charge waiting to the budget.
pub(super) fn admit(
    gate: &Gate,
    timeout: Duration,
) -> Result<(std::sync::MutexGuard<'_, Traffic>, Duration), Failure> {
    let start = Instant::now();
    loop {
        crate::pronunciation::check_work().map_err(|_| Failure::Unavailable)?;
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Err(Failure::Timeout);
        }
        let delay = match gate.try_lock() {
            Ok(mut guard) => {
                let now = Instant::now();
                let wait = guard.delay(now)?;
                // Avoid spending a submission on a request with almost no
                // time left after pacing. An expired budget is not an outage.
                if timeout < Duration::from_secs(4)
                    && remaining.saturating_sub(wait) < Duration::from_millis(200)
                {
                    return Err(Failure::BUDGET_EXHAUSTED);
                }
                if wait.is_zero() {
                    guard.last_start = Some(now);
                    return Ok((guard, remaining));
                }
                wait
            }
            Err(TryLockError::WouldBlock) => Duration::from_millis(10),
            Err(TryLockError::Poisoned(_)) => return Err(Failure::Unavailable),
        };
        std::thread::sleep(delay.min(remaining).min(Duration::from_millis(25)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spacing_and_cooldown_do_not_invent_retry_headers() {
        let now = Instant::now();
        let mut traffic = Traffic {
            last_start: Some(now),
            ..Default::default()
        };
        assert_eq!(traffic.delay(now), Ok(SPACING));
        traffic.limit(now, None);
        assert_eq!(
            traffic.delay(now + Duration::from_secs(59)),
            Err(Failure::http(429, None))
        );
        assert_eq!(
            traffic.delay(now + Duration::from_secs(60)),
            Ok(Duration::ZERO)
        );
        traffic.limit(now, Some(120));
        assert_eq!(
            traffic.delay(now + Duration::from_secs(30)),
            Err(Failure::http(429, Some(90)))
        );
        assert_eq!(
            traffic.delay(now + Duration::from_secs(120)),
            Ok(Duration::ZERO)
        );
        traffic.limit(now, Some(u64::MAX));
        assert!(traffic.delay(now).is_err());
    }
}
