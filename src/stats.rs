// Compact previews use seven significant digits. Fall back to the
// shortest round-trip representation when rounding hides a difference.
fn number(x: f64, full: bool) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if !(0.001..1e7).contains(&x.abs()) {
        if full {
            return format!("{x:e}");
        }
        let text = format!("{x:.6e}");
        let (mantissa, exponent) = text.split_once('e').unwrap();
        return format!(
            "{}e{exponent}",
            mantissa.trim_end_matches('0').trim_end_matches('.')
        );
    }
    if full {
        return x.to_string();
    }
    let decimals = (6.0 - x.abs().log10().floor()) as usize;
    if decimals == 0 {
        return format!("{x:.0}");
    }
    format!("{x:.decimals$}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

pub struct Stats {
    pub lo: f64,
    pub hi: f64,
    pub bins: [usize; 24],
    running_mean: f64,
    sum: f64,
    correction: f64,
    n: usize,
    missing: usize,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            lo: f64::INFINITY,
            hi: f64::NEG_INFINITY,
            bins: [0; 24],
            running_mean: 0.,
            sum: 0.,
            correction: 0.,
            n: 0,
            missing: 0,
        }
    }
}

impl Stats {
    pub fn labels(&self, exact: bool) -> [String; 3] {
        let values = [self.lo, self.mean(), self.hi];
        let short = values.map(|x| number(x, false));
        if exact || (0..2).any(|i| values[i] != values[i + 1] && short[i] == short[i + 1]) {
            values.map(|x| number(x, true))
        } else {
            short
        }
    }

    pub fn mean(&self) -> f64 {
        let total = self.sum + self.correction;
        if self.n == 0 || !total.is_finite() {
            return self.running_mean;
        }
        (total / self.n as f64).clamp(self.lo, self.hi)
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
        // Keep an online fallback for inputs whose sum would overflow.
        let delta = v - self.running_mean;
        self.running_mean = if delta.is_finite() {
            self.running_mean + delta * f
        } else {
            self.running_mean * (1. - f) + v * f
        };
        // Neumaier summation retains small contributions after cancellation.
        let term = v * count as f64;
        let next = self.sum + term;
        self.correction += if self.sum.abs() >= term.abs() {
            (self.sum - next) + term
        } else {
            (term - next) + self.sum
        };
        self.sum = next;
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
        let [lo, mean, hi] = self.labels(f.alternate());
        write!(
            f,
            "min {}   mean {}   max {}   nonfinite {}",
            lo, mean, hi, self.missing
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mean_survives_cancellation_and_overflow() {
        assert_eq!(Stats::from_values(&[1e16, 1., -1e16]).mean(), 1. / 3.);
        assert_eq!(Stats::from_values(&[f64::MAX, f64::MAX]).mean(), f64::MAX);
    }
    #[test]
    fn close_values_stay_distinct() {
        for (lo, hi) in [
            (1.00001_f64, 1.00002),
            (0.00123, 0.00124),
            (1.0, 1.0 + f64::EPSILON),
            (1.01e-12, 1.02e-12),
        ] {
            let s = Stats::from_values(&[lo, hi]);
            for exact in [false, true] {
                let [min, _, max] = s.labels(exact);
                assert_eq!(min.parse::<f64>().unwrap(), lo);
                assert_eq!(max.parse::<f64>().unwrap(), hi);
            }
        }
    }
    #[test]
    fn exact_labels_round_trip() {
        for x in [
            std::f64::consts::PI,
            -1.2345678901234e-30,
            f64::MAX,
            f64::MIN_POSITIVE,
            0.,
        ] {
            let stats = Stats::from_values(&[x]);
            let text = format!("{stats:#}");
            assert_eq!(
                text.split_whitespace()
                    .nth(1)
                    .unwrap()
                    .parse::<f64>()
                    .unwrap(),
                x
            );
        }
        assert_eq!(number(1_200_000., false), "1200000");
    }
}
