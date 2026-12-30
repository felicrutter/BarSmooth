//! What is started from the bar or a panel of one screen opens on that screen. Windows puts a new window where its
//! program asks, often on the screen it was on last or on the main one, so it is carried over once it is there. The shell
//! knows which windows there are and whose they are; which of them to carry, and when to look at them again, is decided here.
use crate::tasks::is_profile;
use std::time::{Duration, Instant};

/// How long the windows of what was started may take to come, a splash screen and the main window after it included.
/// Whatever comes later was opened by somebody.
pub const WAIT: Duration = Duration::from_secs(15);
/// When a window that came, or was carried, is looked at again. Programs put themselves where they were last a moment after
/// they appear, and nothing tells us when they do.
const AGAIN: [Duration; 3] = [Duration::from_millis(300), Duration::from_millis(1000), Duration::from_millis(3000)];
/// A window that goes back more often than this stays where its program wants it.
const TRIES: u8 = 3;

/// A window as the list of windows has it.
#[derive(Clone, Copy, Debug)]
pub struct Seen<'a> {
    pub hwnd: isize,
    /// The app it is on the bar as.
    pub app: &'a str,
    /// The id it gives itself, which may be the one of the app that was started while the bar has it under a pin.
    pub aumid: &'a str,
    pub monitor: isize,
    pub minimized: bool,
}

/// A window that came of it.
#[derive(Debug)]
struct Came {
    hwnd: isize,
    /// Since when it is watched: since it came, or since it was carried the last time.
    since: Instant,
    /// How often it was carried.
    tries: u8,
    /// It stays where it is: Windows does not let it move, or it is something that must not be moved.
    left: bool,
}
impl Came {
    /// Whether it can still go back where its program wants it, and so is worth carrying or looking at.
    fn watched(&self, now: Instant) -> bool {
        !self.left && self.tries < TRIES && now < self.since + AGAIN[AGAIN.len() - 1]
    }
}

/// Something that was started on one screen, while its windows may still come or go back.
#[derive(Debug)]
pub struct Arrival {
    pub app: String,
    pub monitor: isize,
    /// The windows that were open before. They stay where they are.
    known: Vec<isize>,
    at: Instant,
    came: Vec<Came>,
    /// Somebody has moved one of its windows: where they all are is up to them now.
    taken: bool,
}
impl Arrival {
    /// `known`: all the windows there are now, minimised ones included.
    pub fn new(app: &str, monitor: isize, known: Vec<isize>, now: Instant) -> Self {
        Arrival { app: app.into(), monitor, known, at: now, came: vec![], taken: false }
    }
    /// Whether a window is one of the app that was started. A browser says which of its profiles a window is only after
    /// a moment, and one that was started without a profile opens the one used last.
    fn ours(&self, w: &Seen) -> bool {
        [w.app, w.aumid].iter().any(|id| *id == self.app || is_profile(id, &self.app) || is_profile(&self.app, id))
    }
    /// The windows to carry to its screen now, out of all there are.
    pub fn due(&mut self, windows: &[Seen], now: Instant) -> Vec<isize> {
        if self.taken {
            return vec![];
        }
        let new: Vec<&Seen> = windows.iter().filter(|w| !w.minimized && !self.known.contains(&w.hwnd) && self.ours(w)).collect();
        let mut out = vec![];
        for w in new {
            let c = match self.came.iter().position(|c| c.hwnd == w.hwnd) {
                Some(i) => &mut self.came[i],
                None if now >= self.at + WAIT => continue,
                None => {
                    self.came.push(Came { hwnd: w.hwnd, since: now, tries: 0, left: false });
                    self.came.last_mut().unwrap()
                }
            };
            if w.monitor != self.monitor && c.watched(now) {
                (c.tries, c.since) = (c.tries + 1, now);
                out.push(w.hwnd);
            }
        }
        out
    }
    /// It stays where it is, because Windows did not let it move or it must not be moved at all.
    pub fn leave(&mut self, h: isize) {
        if let Some(c) = self.came.iter_mut().find(|c| c.hwnd == h) {
            c.left = true;
        }
    }
    /// Somebody moved window `h` with the mouse or the keys. If it came of this, it is not carried back, nor are the others.
    pub fn moved(&mut self, h: isize) {
        self.taken |= self.came.iter().any(|c| c.hwnd == h);
    }
    /// When to look at the windows again, though nothing may say that one has moved. `None` while there is none to look at:
    /// one that comes is told about.
    pub fn next(&self, now: Instant) -> Option<Instant> {
        let watched = self.came.iter().filter(|c| !self.taken && c.watched(now));
        watched.filter_map(|c| AGAIN.iter().map(|d| c.since + *d).find(|t| *t > now)).min()
    }
    /// Nothing more will come of it.
    pub fn over(&self, now: Instant) -> bool {
        self.taken || now >= self.at + WAIT && !self.came.iter().any(|c| c.watched(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const HERE: isize = 2;
    const THERE: isize = 1;
    fn win(hwnd: isize, app: &str, monitor: isize) -> Seen<'_> {
        Seen { hwnd, app, aumid: "", monitor, minimized: false }
    }
    fn ms(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_new_window_of_the_app_goes_to_the_screen_it_was_started_on() {
        let start = Instant::now();
        let mut a = Arrival::new("chrome", HERE, vec![10, 11], start);
        let before = [win(10, "chrome", THERE), win(11, "code", THERE)];
        assert!(a.due(&before, ms(start, 50)).is_empty(), "what was open before stays");
        let now = [win(12, "notepad", THERE), win(10, "chrome", THERE), win(13, "chrome", THERE), win(11, "code", THERE)];
        assert_eq!(a.due(&now, ms(start, 900)), [13], "only the new one of the app that was started");
        let carried = [win(13, "chrome", HERE)];
        assert!(a.due(&carried, ms(start, 1000)).is_empty(), "there already");
    }
    #[test]
    fn one_that_opens_on_the_right_screen_stays() {
        let start = Instant::now();
        let mut a = Arrival::new("chrome", HERE, vec![], start);
        assert!(a.due(&[win(5, "chrome", HERE)], ms(start, 500)).is_empty());
        // It is still looked at, as its program may put it elsewhere a moment later.
        assert_eq!(a.next(ms(start, 500)), Some(ms(start, 800)));
        assert_eq!(a.due(&[win(5, "chrome", THERE)], ms(start, 800)), [5]);
    }
    #[test]
    fn a_program_that_puts_its_window_back_where_it_was_is_carried_again_but_not_for_ever() {
        let start = Instant::now();
        let mut a = Arrival::new("code", HERE, vec![], start);
        let there = [win(7, "code", THERE)];
        assert_eq!(a.due(&there, ms(start, 100)), [7]);
        assert_eq!(a.next(ms(start, 100)), Some(ms(start, 400)), "looked at again soon");
        assert!(a.due(&[win(7, "code", HERE)], ms(start, 400)).is_empty());
        assert_eq!(a.next(ms(start, 400)), Some(ms(start, 1100)), "and later once more");
        assert_eq!(a.due(&there, ms(start, 700)), [7], "it went back by itself");
        assert_eq!(a.due(&there, ms(start, 1000)), [7]);
        assert!(a.due(&there, ms(start, 1500)).is_empty(), "three times is enough");
        assert_eq!(a.next(ms(start, 1500)), None);
    }
    #[test]
    fn a_window_is_left_alone_once_it_has_settled() {
        let start = Instant::now();
        let mut a = Arrival::new("code", HERE, vec![], start);
        assert_eq!(a.due(&[win(7, "code", THERE)], start), [7]);
        assert_eq!(a.next(ms(start, 2999)), Some(ms(start, 3000)));
        assert_eq!(a.next(ms(start, 3000)), None, "nothing more to look at");
        assert!(a.due(&[win(7, "code", THERE)], ms(start, 3000)).is_empty(), "moved there much later, by somebody");
    }
    #[test]
    fn a_splash_screen_and_the_main_window_after_it_both_go() {
        let start = Instant::now();
        let mut a = Arrival::new("gimp", HERE, vec![], start);
        assert_eq!(a.due(&[win(3, "gimp", THERE)], ms(start, 1000)), [3]);
        assert_eq!(a.due(&[win(4, "gimp", THERE)], ms(start, 13_000)), [4], "the splash screen is gone, the main window comes");
        assert!(a.due(&[win(5, "gimp", THERE)], ms(start, 15_000)).is_empty(), "too late to be part of it");
        assert!(!a.over(ms(start, 15_000)), "the main window is still watched");
        assert!(a.over(ms(start, 16_000)));
    }
    #[test]
    fn nothing_waits_while_no_window_has_come() {
        let start = Instant::now();
        let a = Arrival::new("slow", HERE, vec![], start);
        assert_eq!(a.next(ms(start, 10)), None, "a window that comes is told about");
        assert!(!a.over(ms(start, 14_999)));
        assert!(a.over(ms(start, 15_000)));
    }
    #[test]
    fn a_running_browser_opens_a_window_for_a_profile() {
        let start = Instant::now();
        let mut a = Arrival::new("Chrome.Work", HERE, vec![1], start);
        // The running copy takes over, and its window says which profile it is only after a moment.
        assert_eq!(a.due(&[win(1, "Chrome", THERE), win(2, "Chrome", THERE)], ms(start, 300)), [2]);
        let mut b = Arrival::new("Chrome", HERE, vec![], start);
        assert_eq!(b.due(&[win(3, "Chrome.Work", THERE), win(4, "Chromebook", THERE)], ms(start, 300)), [3], "the profile used last");
    }
    #[test]
    fn the_app_on_the_bar_may_be_a_pin_with_another_id() {
        let start = Instant::now();
        let mut a = Arrival::new("Mozilla.Firefox", HERE, vec![], start);
        let w = Seen { aumid: "Mozilla.Firefox", ..win(6, r"C:\Pins\Firefox.lnk", THERE) };
        assert_eq!(a.due(&[w], ms(start, 300)), [6]);
    }
    #[test]
    fn a_minimised_window_waits_until_it_is_shown() {
        let start = Instant::now();
        let mut a = Arrival::new("app", HERE, vec![], start);
        let hidden = Seen { minimized: true, ..win(8, "app", THERE) };
        assert!(a.due(&[hidden], ms(start, 100)).is_empty());
        assert_eq!(a.next(ms(start, 100)), None);
        assert_eq!(a.due(&[win(8, "app", THERE)], ms(start, 2000)), [8]);
    }
    #[test]
    fn what_windows_will_not_move_is_left_where_it_is() {
        let start = Instant::now();
        let mut a = Arrival::new("admin tool", HERE, vec![], start);
        assert_eq!(a.due(&[win(9, "admin tool", THERE)], ms(start, 100)), [9]);
        a.leave(9);
        assert!(a.due(&[win(9, "admin tool", THERE)], ms(start, 400)).is_empty());
        assert_eq!(a.next(ms(start, 400)), None);
        assert!(a.over(ms(start, 15_000)));
    }
    #[test]
    fn whoever_moves_a_window_that_came_decides_for_all_of_them() {
        let start = Instant::now();
        let mut a = Arrival::new("chrome", HERE, vec![1], start);
        assert_eq!(a.due(&[win(2, "chrome", THERE)], ms(start, 100)), [2]);
        a.moved(1);
        assert!(!a.over(ms(start, 200)), "one that was there before does not count");
        a.moved(2);
        assert!(a.over(ms(start, 200)));
        assert!(a.due(&[win(2, "chrome", THERE), win(3, "chrome", THERE)], ms(start, 300)).is_empty(), "a tab dragged out stays where it was dropped");
        assert_eq!(a.next(ms(start, 300)), None);
    }
}
