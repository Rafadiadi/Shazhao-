//! Games with a clock. A tempo is written "minutes+seconds per move"; an empty
//! one means no clock. Each side's first move costs no time.

const FREE: usize = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Clock { base: i64, gain: i64 }

impl Clock {
    pub fn parse(tempo: &str) -> Option<Clock> {
        let (minutes, seconds) = tempo.split_once('+')?;
        let (minutes, seconds): (i64, i64) = (minutes.parse().ok()?, seconds.parse().ok()?);
        ((1..=180).contains(&minutes) && (0..=180).contains(&seconds)).then_some(Clock { base: minutes * 60_000, gain: seconds * 1000 })
    }

    /// Less than three minutes for a game of 40 moves.
    pub fn bullet(self) -> bool { self.base + 40 * self.gain < 180_000 }

    /// As PGN writes it.
    pub fn tag(self) -> String { format!("{}+{}", self.base / 1000, self.gain / 1000) }

    /// Milliseconds left for a side after these moves.
    pub fn left(self, spent: &[u32], side: usize) -> i64 {
        self.base + spent.iter().enumerate().skip(FREE).filter(|(i, _)| i % 2 == side).map(|(_, &ms)| self.gain - ms as i64).sum::<i64>()
    }

    /// How long the opponent takes for its next move, in milliseconds: quick in
    /// the opening, never the same twice, and never long enough to bore.
    pub fn pace(self, spent: &[u32], random: f64) -> u64 {
        let left = self.left(spent, spent.len() % 2).max(0) as f64;
        let share = (left / 35.0 + self.gain as f64 * 0.7) * if spent.len() < 10 { 0.4 } else { 1.0 };
        (share * (0.4 + 1.3 * random)).min(4000.0).min(left / 8.0).max(60.0) as u64
    }
}
