/// Running numbers of one station. Only finished probes count, so "sent minus received" is always the real loss
/// and never includes a probe that is still on its way.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub received: u32,
    pub lost: u32,
    pub best: f32,
    pub worst: f32,
    /// Result of the latest finished probe; `None` if it was lost.
    pub last: Option<f32>,
    sum: f64,
    previous: Option<f32>,
    steps: f64,
    step_count: u32,
}

impl Stats {
    pub fn reply(&mut self, ms: f32) {
        if self.received == 0 {
            self.best = ms;
            self.worst = ms;
        }
        self.best = self.best.min(ms);
        self.worst = self.worst.max(ms);
        self.received += 1;
        self.sum += f64::from(ms);
        if let Some(previous) = self.previous {
            self.steps += f64::from((ms - previous).abs());
            self.step_count += 1;
        }
        self.previous = Some(ms);
        self.last = Some(ms);
    }

    pub fn loss(&mut self) {
        self.lost += 1;
        self.last = None;
    }

    pub fn sent(&self) -> u32 {
        self.received + self.lost
    }

    pub fn average(&self) -> Option<f32> {
        (self.received > 0).then(|| (self.sum / f64::from(self.received)) as f32)
    }

    /// Mean difference between one answer and the next.
    pub fn jitter(&self) -> Option<f32> {
        (self.step_count > 0).then(|| (self.steps / f64::from(self.step_count)) as f32)
    }

    /// Share of lost probes in percent.
    pub fn loss_percent(&self) -> f32 {
        if self.sent() == 0 {
            return 0.0;
        }
        self.lost as f32 * 100.0 / self.sent() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::Stats;

    #[test]
    fn counts_and_averages() {
        let mut s = Stats::default();
        for ms in [10.0, 14.0, 12.0] {
            s.reply(ms);
        }
        s.loss();
        assert_eq!((s.sent(), s.received, s.lost), (4, 3, 1));
        assert_eq!((s.best, s.worst, s.last), (10.0, 14.0, None));
        assert_eq!(s.average(), Some(12.0));
        assert_eq!(s.jitter(), Some(3.0));
        assert_eq!(s.loss_percent(), 25.0);
    }

    #[test]
    fn says_nothing_without_answers() {
        let mut s = Stats::default();
        assert_eq!((s.average(), s.jitter(), s.loss_percent()), (None, None, 0.0));
        s.loss();
        assert_eq!((s.average(), s.jitter(), s.loss_percent()), (None, None, 100.0));
    }
}
