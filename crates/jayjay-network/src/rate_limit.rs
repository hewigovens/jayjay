use std::sync::Mutex;
use std::time::Duration;

use web_time::Instant;

use crate::Response;

/// A caller-owned cooldown. Share one instance across requests that consume the same quota.
#[derive(Default)]
pub struct RateLimit {
    until: Mutex<Option<Instant>>,
}

impl RateLimit {
    pub const fn new() -> Self {
        Self {
            until: Mutex::new(None),
        }
    }

    pub fn is_active(&self) -> bool {
        self.until
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|until| until > Instant::now())
    }

    /// Concurrent responses can extend an existing pause, never shorten it.
    pub fn pause_for(&self, delay: Duration) {
        let deadline = Instant::now().checked_add(delay);
        let mut until = self.until.lock().unwrap_or_else(|e| e.into_inner());
        *until = (*until).max(deadline);
    }
}

impl Response {
    /// Retry-After in delay-seconds. HTTP dates are ignored.
    pub fn retry_after(&self) -> Option<Duration> {
        self.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case("retry-after"))?
            .value
            .trim()
            .parse()
            .ok()
            .map(Duration::from_secs)
    }

    /// Suggested cooldown for HTTP 429. The caller decides whether to enforce it.
    pub fn rate_limit_delay(&self) -> Option<Duration> {
        (self.status == 429).then(|| {
            self.retry_after()
                .unwrap_or(Duration::from_secs(60))
                .max(Duration::from_secs(1))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Header;

    #[test]
    fn shorter_retry_after_cannot_clear_an_active_pause() {
        let mut response = Response::new(429, "");
        response.headers.push(Header::new("Retry-After", "120"));
        let delay = response.rate_limit_delay().unwrap();
        assert_eq!(delay, Duration::from_secs(120));
        let limit = RateLimit::new();
        limit.pause_for(delay);
        limit.pause_for(Duration::ZERO);
        assert!(limit.is_active());
    }
}
