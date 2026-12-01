use std::time::{Duration, Instant};

/// Counts up, pauses, resumes, or jumps to an arbitrary duration.
/// `elapsed()` is computed on read so nothing needs polling to stay
/// correct; the UI just redraws periodically to show it ticking.
pub struct Timer {
    start: Instant,
    accumulated: Duration,
    running: bool,
}

impl Timer {
    pub fn new() -> Self {
        Timer { start: Instant::now(), accumulated: Duration::ZERO, running: true }
    }

    pub fn elapsed(&self) -> Duration {
        if self.running {
            self.accumulated + self.start.elapsed()
        } else {
            self.accumulated
        }
    }

    pub fn reset(&mut self) {
        self.accumulated = Duration::ZERO;
        self.start = Instant::now();
    }

    pub fn set(&mut self, duration: Duration) {
        self.accumulated = duration;
        self.start = Instant::now();
    }

    pub fn pause(&mut self) {
        if self.running {
            self.accumulated += self.start.elapsed();
            self.running = false;
        }
    }

    pub fn resume(&mut self) {
        if !self.running {
            self.start = Instant::now();
            self.running = true;
        }
    }

    pub fn toggle(&mut self) {
        if self.running {
            self.pause();
        } else {
            self.resume();
        }
    }

    pub fn format(&self) -> String {
        let secs = self.elapsed().as_secs();
        let mark = if self.running { ' ' } else { '*' };
        format!("{:02}:{:02}{}", secs / 60, secs % 60, mark)
    }
}

/// Parses "MM:SS" or a bare seconds count, for `:timer set`.
pub fn parse_duration(text: &str) -> Option<Duration> {
    if let Some((mins, secs)) = text.split_once(':') {
        let mins: u64 = mins.parse().ok()?;
        let secs: u64 = secs.parse().ok()?;
        Some(Duration::from_secs(mins * 60 + secs))
    } else {
        text.parse::<u64>().ok().map(Duration::from_secs)
    }
}
