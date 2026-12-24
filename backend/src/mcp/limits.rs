//! Sliding-window rate limit for tool calls.

use std::collections::VecDeque;
use std::sync::Mutex;

const CALLS: usize = 60;
const WINDOW_MS: i64 = 60_000;

#[derive(Default)]
pub struct Limiter {
    calls: Mutex<VecDeque<i64>>,
}

impl Limiter {
    /// Counts the call, or says in how many seconds the next one fits. Refused calls do not count.
    pub fn admit(&self, now_ms: i64) -> Result<(), u64> {
        let mut calls = self.calls.lock().unwrap();
        while calls.front().is_some_and(|&at| now_ms - at >= WINDOW_MS) {
            calls.pop_front();
        }
        match calls.front() {
            Some(&oldest) if calls.len() >= CALLS => Err(((oldest + WINDOW_MS - now_ms) as u64).div_ceil(1000)),
            _ => {
                calls.push_back(now_ms);
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_per_minute_then_rate_limited() {
        let limiter = Limiter::default();
        for at in 0..60 {
            assert_eq!(limiter.admit(at), Ok(()));
        }
        assert_eq!(limiter.admit(30_000), Err(30));
        assert_eq!(limiter.admit(60_000), Ok(()));
        assert_eq!(limiter.admit(60_000), Err(1));
    }
}
