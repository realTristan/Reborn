use std::collections::HashMap;
use std::sync::Mutex;

struct Window {
    started: u64,
    requests: u32,
}

// Limits how many requests can be sent with the
// same key, such as a bearer or the hash of an address
pub struct RateLimiter {
    max_requests: u32,
    seconds: u64,
    windows: Mutex<HashMap<String, Window>>,
}

impl RateLimiter {
    pub fn new(max_requests: u32, seconds: u64) -> Self {
        return Self {
            max_requests,
            seconds,
            windows: Mutex::default(),
        };
    }

    // Count a request. Returns false if there were too many. The time is in seconds
    pub fn allow(&self, key: &str, time: u64) -> bool {
        // If another thread panicked the data is still valid, so it's safe to keep going
        let mut windows = self.windows.lock().unwrap_or_else(|e| e.into_inner());

        // Remove the old windows so that the storage can't overflow
        windows.retain(|_, window| time.saturating_sub(window.started) < self.seconds);

        let window = windows.entry(key.to_string()).or_insert(Window {
            started: time,
            requests: 0,
        });
        window.requests = window.requests.saturating_add(1);
        return window.requests <= self.max_requests;
    }
}

#[cfg(test)]
mod tests {
    use super::RateLimiter;

    #[test]
    fn limits_every_key_separately() {
        let limiter = RateLimiter::new(2, 60);
        assert!(limiter.allow("a", 100));
        assert!(limiter.allow("a", 101));
        assert!(!limiter.allow("a", 159));
        assert!(limiter.allow("b", 159));

        assert!(limiter.allow("a", 160));
        assert_eq!(limiter.windows.lock().unwrap().len(), 2);
    }
}
