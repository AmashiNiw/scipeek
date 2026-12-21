use crate::number;

pub struct Stats {
    pub lo: f64,
    pub hi: f64,
    pub bins: [usize; 24],
    mean: f64,
    n: usize,
    missing: usize,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            lo: f64::INFINITY,
            hi: f64::NEG_INFINITY,
            bins: [0; 24],
            mean: 0.,
            n: 0,
            missing: 0,
        }
    }
}

impl Stats {
    pub fn mean(&self) -> f64 {
        self.mean
    }
    pub fn record(&mut self, v: f64, count: usize) {
        if count == 0 {
            return;
        }
        if !v.is_finite() {
            self.missing += count;
            return;
        }
        self.lo = self.lo.min(v);
        self.hi = self.hi.max(v);
        self.n += count;
        let f = count as f64 / self.n as f64;
        let delta = v - self.mean;
        self.mean = if delta.is_finite() {
            self.mean + delta * f
        } else {
            self.mean * (1. - f) + v * f
        };
    }
    pub fn scale(&self, v: f64) -> f64 {
        if !v.is_finite() {
            return f64::NAN;
        }
        if self.lo == self.hi {
            return 0.5;
        }
        let span = self.hi - self.lo;
        let t = if span.is_finite() {
            (v - self.lo) / span
        } else {
            (v * 0.5 - self.lo * 0.5) / (self.hi * 0.5 - self.lo * 0.5)
        };
        t.clamp(0., 1.)
    }
    pub fn bin(&mut self, v: f64, count: usize) {
        if v.is_finite() {
            let index = ((self.scale(v) * 24.) as usize).min(23);
            self.bins[index] += count;
        }
    }
    pub fn from_values(values: &[f64]) -> Self {
        let mut s = Self::default();
        for &v in values {
            s.record(v, 1)
        }
        for &v in values {
            s.bin(v, 1)
        }
        s
    }
}

impl std::fmt::Display for Stats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.n == 0 {
            return write!(f, "no finite values   nonfinite {}", self.missing);
        }
        write!(
            f,
            "min {}   mean {}   max {}   nonfinite {}",
            number(self.lo),
            number(self.mean),
            number(self.hi),
            self.missing
        )
    }
}
