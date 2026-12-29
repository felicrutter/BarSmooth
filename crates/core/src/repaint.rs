//! When to paint again after it failed.

/// How often it is tried, with twice the time in between each time: a minute in all. After that it waits for something that
/// has everything painted.
const TRIES: u32 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Repaint {
    failed: u32,
}

impl Repaint {
    /// Something could not be painted. Returns in how many milliseconds to try again.
    pub fn failed(&mut self) -> Option<u64> {
        let wait = (self.failed < TRIES).then(|| 250 << self.failed);
        self.failed = (self.failed + 1).min(TRIES);
        wait
    }
    /// Everything is painted.
    pub fn done(&mut self) {
        self.failed = 0;
    }
    /// The screen is back. What failed while it was off says nothing about now: returns whether to try at once, and the
    /// waiting starts from the beginning.
    pub fn woke(&mut self) -> bool {
        std::mem::take(&mut self.failed) > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gives_up_after_a_minute() {
        let mut r = Repaint::default();
        let waits: Vec<_> = std::iter::from_fn(|| r.failed()).collect();
        assert_eq!((waits[0], waits[7], waits.len(), waits.iter().sum::<u64>()), (250, 32_000, 8, 63_750));
        assert_eq!(r.failed(), None);
        r.done();
        assert_eq!(r.failed(), Some(250));
    }

    #[test]
    fn a_night_of_failures_does_not_keep_the_morning_waiting() {
        let mut r = Repaint::default();
        assert!(!r.woke(), "nothing to make up for");
        while r.failed().is_some() {}
        assert!(r.woke());
        assert_eq!(r.failed(), Some(250), "and the tries are there again");
    }
}
