use std::time::{Duration, Instant};

/// Simple token bucket per WebSocket connection.
pub struct RateLimiter {
    capacity: u32,
    tokens: f64,
    refill_per_sec: f64,
    last: Instant,
}

impl RateLimiter {
    pub fn new(per_sec: u32) -> Self {
        let capacity = per_sec.max(1);
        Self {
            capacity,
            tokens: f64::from(capacity),
            refill_per_sec: f64::from(capacity),
            last: Instant::now(),
        }
    }

    pub fn try_acquire(&mut self) -> bool {
        self.refill();
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    fn refill(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last).as_secs_f64();
        self.last = now;
        self.tokens = (self.tokens + elapsed * self.refill_per_sec).min(f64::from(self.capacity));
    }

    pub fn retry_after(&self) -> Duration {
        Duration::from_millis(50)
    }
}
