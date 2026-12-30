//! Cards: finding them, asking the user, and reading their sources. What they are and say is worked out in
//! `smooth_core::cards`, and what may be read in `smooth_platform::cards`.
use crate::app::{App, Tick};
use crate::jobs::{Link, Msg};
use crate::state::*;
use crate::views::topic;
use smooth_core::cards::{fresh, wait, Card, Consent, Consents, Face, Fault, Id, Source, EVERY_MIN};
use smooth_core::config::{Island, Zone};
use smooth_platform::cards as files;
use smooth_platform::files::{watch_below, Watch};
use smooth_platform::util::{data_dir, now, sha256, thread};
use smooth_platform::web;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// What the user has agreed to.
pub const AGREED: &str = "plugins.json";
/// Seconds that a file has to rest, as many write in pieces, and that the network gets after sleep.
const REST: u64 = 2;
const AWAKE: u64 = 8;
/// The second half of a double click on the switch is no answer to the question that the first has brought.
const THINKS: Duration = Duration::from_millis(600);
/// A watch begins on a thread of its own. What is written before that is found by reading after it.
const BEGINS: Duration = Duration::from_millis(50);

/// Where the cards are.
pub fn folder() -> PathBuf {
    data_dir().join("plugins")
}

/// A card that was found.
pub struct Entry {
    pub id: Id,
    /// Of the very bytes that `card` was made from. Empty if there were none.
    pub hash: String,
    pub card: Result<Card, Fault>,
    pub consent: Consent,
    /// What it shows. `None`: there is nothing, or nobody can read it.
    pub face: Option<Face>,
    /// It was read at least once, whatever came of it.
    pub read: bool,
    /// When what it shows was written, or when the address has answered.
    pub sampled: u64,
    pub stale: bool,
    feed: Feed,
}
/// How the source of a card is read.
struct Feed {
    busy: bool,
    /// Since when there is something in the file that was not read.
    news: Option<u64>,
    /// The last question has not left this computer, so it does not count as one.
    unsent: bool,
    watch: Option<Watch>,
}
impl Default for Feed {
    fn default() -> Self {
        Feed { busy: false, news: Some(0), unsent: false, watch: None }
    }
}
impl Entry {
    pub fn new(id: Id, bytes: Option<&[u8]>) -> Entry {
        let (hash, card) = (bytes.map(sha256).unwrap_or_default(), bytes.map_or(Err(Fault::Unreadable), Card::parse));
        Entry { id, hash, card, consent: Consent::Off, face: None, read: false, sampled: 0, stale: false, feed: Feed::default() }
    }
    /// One that was agreed to and has said this, for pictures and tests.
    pub fn sample(name: &str, toml: &str, data: Option<&str>, sampled: u64, now: u64) -> Option<Entry> {
        let mut e = Entry::new(Id::new(name)?, Some(toml.as_bytes()));
        e.consent = Consent::On;
        let face = e.card.as_ref().ok()?.face(data.unwrap_or_default().as_bytes());
        (e.read, e.face, e.sampled) = (true, face, sampled);
        e.age(now);
        Some(e)
    }
    /// The card, if the user has agreed to exactly this one. Nothing else may be read or shown.
    pub fn on(&self) -> Option<&Card> {
        self.card.as_ref().ok().filter(|_| self.consent == Consent::On)
    }
    pub fn name(&self) -> &str {
        self.card.as_ref().map_or(self.id.name(), |c| &c.name)
    }
    /// Seconds until the source is to be read, for a card that somebody can see. `asked`: when its address was asked.
    fn reads_in(&self, now: u64, asked: Option<u64>, pause: u64) -> Option<u64> {
        let card = self.on().filter(|_| !self.feed.busy)?;
        match card.source {
            Source::File(_) => self.feed.news.map(|since| REST.saturating_sub(now.abs_diff(since))),
            Source::Web(_) => {
                let every = if self.feed.unsent { EVERY_MIN } else { card.every };
                Some(wait(asked, now, every).max(pause))
            }
        }
    }
    /// Seconds until what it shows is old, or no longer is.
    fn turns_in(&self, now: u64) -> Option<u64> {
        let card = self.on().filter(|_| self.face.is_some())?;
        if self.stale == fresh(self.sampled, now, card.stale_after) {
            return Some(0);
        }
        (!self.stale).then(|| (self.sampled + card.stale_after as u64 * 60 + 1).saturating_sub(now).max(1))
    }
    fn age(&mut self, now: u64) -> bool {
        let old = self.face.is_some() && self.on().is_some_and(|c| !fresh(self.sampled, now, c.stale_after));
        old != std::mem::replace(&mut self.stale, old)
    }
    /// Take over what was read, if that was for this very card and the user still agrees.
    fn take(&mut self, r: Reading, now: u64) -> bool {
        if r.hash != self.hash {
            return false;
        }
        self.feed.busy = false;
        if self.on().is_none() {
            return false;
        }
        if let Some(w) = r.watch {
            self.feed.watch = w;
        }
        self.read = true;
        self.feed.unsent = matches!(r.got, Got::Nothing { unsent: true });
        // What was there before stays until it is old if only the network is gone.
        if let Got::Face(face, sampled) = r.got {
            (self.face, self.sampled) = (face, sampled);
        }
        self.age(now);
        true
    }
}
/// The entries for what was found now. Those that are still the same keep what they show.
fn merge(was: Vec<Entry>, found: Vec<Entry>, agreed: &Consents) -> Vec<Entry> {
    let mut was: HashMap<Id, Entry> = was.into_iter().map(|e| (e.id, e)).collect();
    let one = |new: Entry| {
        let old = was.remove(&new.id).filter(|o| o.hash == new.hash && o.card == new.card);
        let mut e = old.unwrap_or(new);
        e.consent = agreed.of(e.id, &e.hash);
        e
    };
    found.into_iter().map(one).collect()
}

/// What the program keeps about all cards.
#[derive(Default)]
pub struct Cards {
    /// `None` until there is a folder for cards.
    agreed: Option<Consents>,
    watch: Option<Watch>,
    /// Somebody looks for cards, and has to do so once more.
    looking: bool,
    again: bool,
    /// When an address was asked for a card. Not in the entry, which goes when its folder is moved away for a moment.
    asked: HashMap<(Id, String), u64>,
    awake: u64,
    /// When the question about a card came up.
    questioned: Option<Instant>,
}
impl Cards {
    pub fn agreed(&self) -> Option<&Consents> {
        self.agreed.as_ref()
    }
    fn asked(&self, e: &Entry) -> Option<u64> {
        match &e.card {
            Ok(Card { source: Source::Web(a), .. }) => self.asked.get(&(e.id, a.url().to_owned())).copied(),
            _ => None,
        }
    }
}

/// What was found in the folder; no list if there is no folder.
pub struct Found {
    entries: Option<Vec<Entry>>,
    watch: Option<Watch>,
}
pub struct Reading {
    id: Id,
    hash: String,
    got: Got,
    /// If a new watch was needed, that one, or none if it did not work.
    watch: Option<Option<Watch>>,
}
enum Got {
    Face(Option<Face>, u64),
    /// There was no answer.
    Nothing {
        unsent: bool,
    },
}

/// A folder, and not a link to one.
fn is_folder(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_dir() && !m.is_symlink())
}
fn read(link: &Link, id: Id, card: &Card, watched: bool) -> (Got, Option<Option<Watch>>) {
    match &card.source {
        Source::Web(a) => match web::card(a) {
            Ok(b) => (Got::Face(card.face(&b), now() as u64), None),
            Err(e) => (Got::Nothing { unsent: web::unsent(&e) }, None),
        },
        Source::File(p) => {
            let begin = || {
                let link = link.clone();
                let w = files::watch_beside(p, move || link.send(Msg::CardNews(id)));
                std::thread::sleep(BEGINS);
                w
            };
            let mut watch = (!watched).then(begin);
            let mut said = files::read(p);
            if said.is_err() {
                // Somebody may be replacing it, or even its folder, which ends the watch.
                std::thread::sleep(Duration::from_millis(300));
                watch = Some(begin());
                said = files::read(p);
            }
            let face = said.map_or((None, 0), |s| (card.face(&s.bytes), s.written.min(now() as u64)));
            (Got::Face(face.0, face.1), watch)
        }
    }
}

impl App {
    /// Look for cards. Without a folder for them there is nothing to do and nothing to wait for.
    pub fn look_for_cards(&mut self) {
        let dir = folder();
        if !is_folder(&dir) {
            if self.st.plugins.is_some() {
                self.cards_found(Found { entries: None, watch: None });
            }
            return;
        }
        if std::mem::replace(&mut self.cards.looking, true) {
            self.cards.again = true;
            return;
        }
        let (link, watched) = (self.link.clone(), self.cards.watch.is_some());
        thread("cards", move || {
            let mut watch = None;
            if !watched {
                let link = link.clone();
                watch = watch_below(&dir, move || link.send(Msg::CardsChanged));
                std::thread::sleep(BEGINS);
            }
            // The bytes that are agreed to are those that are used: each file is read once.
            let entries = is_folder(&dir).then(|| files::all(&dir).into_iter().map(|(id, b)| Entry::new(id, b.as_deref())).collect());
            link.send(Msg::Cards(Found { entries, watch }));
        });
    }
    /// The same with a new watch: the folder may be another one by now.
    pub fn look_again_for_cards(&mut self) {
        self.cards.watch = None;
        self.look_for_cards();
    }
    pub fn cards_found(&mut self, f: Found) {
        self.cards.looking = false;
        if f.watch.is_some() || f.entries.is_none() {
            self.cards.watch = f.watch;
        }
        let was = self.st.plugins.take();
        self.st.plugins = f.entries.map(|found| {
            let agreed = self.cards.agreed.get_or_insert_with(|| std::fs::read(crate::app::file(AGREED)).map(|b| Consents::parse(&b)).unwrap_or_default());
            merge(was.unwrap_or_default(), found, agreed)
        });
        self.put_away_cards();
        self.dirty |= topic::CARDS;
        if std::mem::take(&mut self.cards.again) {
            self.look_for_cards();
        }
    }
    /// Close what belongs to a card that is not there or not on any more, and the question about one that has changed.
    fn put_away_cards(&mut self) {
        if let Some(What::Menu(Menu::Agree(id, hash))) = self.shown.menu.as_ref().map(|p| &p.what) {
            if self.st.asks(*id, hash).is_none() {
                self.leave_menu();
            }
        }
        if matches!(self.panel(), Some(What::Widget(Island::Plugin(id))) if self.st.plugin(*id).is_none()) {
            self.close(true);
        }
    }
    pub fn card_question(&mut self) {
        self.cards.questioned = Some(Instant::now());
    }
    /// The user has read what this card does and says yes to that.
    pub fn agree(&mut self, id: Id, hash: &str) {
        if self.cards.questioned.is_none_or(|t| t.elapsed() < THINKS) {
            return;
        }
        let Some(e) = self.st.plugins.iter_mut().flatten().find(|e| e.id == id && e.hash == hash && e.card.is_ok()) else { return };
        let Some(agreed) = &mut self.cards.agreed else { return };
        agreed.agree(id, hash);
        e.consent = agreed.of(id, hash);
        self.consents_changed();
        let i = Island::Plugin(id);
        if self.st.cfg.bar.zone(i).is_none() {
            self.set(|c| c.bar.put(i, Some(Zone::Middle)));
        }
    }
    /// Off again. Its place on the bar is kept.
    pub fn disagree(&mut self, id: Id) {
        if let Some(agreed) = &mut self.cards.agreed {
            agreed.take_back(id);
        }
        if let Some(e) = self.st.plugins.iter_mut().flatten().find(|e| e.id == id) {
            e.consent = Consent::Off;
            (e.feed.watch, e.feed.news) = (None, Some(0));
        }
        self.consents_changed();
        self.put_away_cards();
    }
    fn consents_changed(&mut self) {
        self.unsaved.cards = true;
        self.after(Tick::Save, 400);
        self.dirty |= topic::CARDS;
    }
    /// The computer was asleep, and the network needs a moment.
    pub fn cards_awake(&mut self) {
        self.cards.awake = now() as u64 + AWAKE;
    }
    /// A file that could not be watched, as its folder was not there, is looked at when the user comes back.
    pub fn reread_cards(&mut self, which: impl Fn(Id) -> bool) {
        for e in self.st.plugins.iter_mut().flatten().filter(|e| e.feed.watch.is_none() && which(e.id)) {
            e.feed.news = Some(0);
        }
    }
    pub fn card_news(&mut self, id: Id) {
        if let Some(e) = self.st.plugins.iter_mut().flatten().find(|e| e.id == id) {
            // Counted from the first news, or one that is written all the time would never be read.
            e.feed.news.get_or_insert(now() as u64);
        }
        self.look_at_cards();
    }
    pub fn card_read(&mut self, r: Reading) {
        if let Some(e) = self.st.plugins.iter_mut().flatten().find(|e| e.id == r.id) {
            if e.take(r, now() as u64) {
                self.dirty |= topic::CARDS;
            }
        }
        self.look_at_cards();
    }

    /// Find out when something is to be done for the cards that can be seen. Nothing is done for the others.
    pub fn look_at_cards(&mut self) {
        let Some(all) = self.st.plugins.as_ref().filter(|p| !p.is_empty()) else { return self.cancel(Tick::Cards) };
        let now = now() as u64;
        let pause = self.cards.awake.saturating_sub(now).min(AWAKE);
        let seen = all.iter().filter(|e| e.on().is_some() && self.sees(Island::Plugin(e.id)));
        let next = seen.flat_map(|e| [e.reads_in(now, self.cards.asked(e), pause), e.turns_in(now)]).flatten().min();
        match next {
            Some(secs) => self.later(Tick::Cards, secs * 1000),
            None => self.cancel(Tick::Cards),
        }
    }
    /// Read the sources that are due, each on a thread of its own: one that is slow keeps no other waiting.
    pub fn read_cards(&mut self) {
        let now = now() as u64;
        let pause = self.cards.awake.saturating_sub(now).min(AWAKE);
        for n in 0..self.st.plugins.as_ref().map_or(0, |p| p.len()) {
            let Some(e) = self.st.plugins.as_ref().and_then(|p| p.get(n)).filter(|e| e.on().is_some() && self.sees(Island::Plugin(e.id))) else { continue };
            let due = e.reads_in(now, self.cards.asked(e), pause) == Some(0);
            let Some(e) = self.st.plugins.as_mut().and_then(|p| p.get_mut(n)) else { continue };
            if e.age(now) {
                self.dirty |= topic::CARDS;
            }
            let Some(card) = e.on().filter(|_| due).cloned() else { continue };
            (e.feed.busy, e.feed.news) = (true, None);
            if let Source::Web(a) = &card.source {
                self.cards.asked.insert((e.id, a.url().to_owned()), now);
            }
            let (link, id, hash, watched) = (self.link.clone(), e.id, e.hash.clone(), e.feed.watch.is_some());
            thread("card", move || {
                let (got, watch) = read(&link, id, &card, watched);
                link.send(Msg::CardRead(Reading { id, hash, got, watch }));
            });
        }
        self.look_at_cards();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEB: &str = "format = 1\nname = \"Fuel\"\nsource = \"https://example.com/a.json\"\nevery = 30\nstale_after = 60\n[values]\na = \"/a\"\n[show]\ntext = \"{a}\"";
    const FILE: &str = "format = 1\nname = \"Heat\"\nsource = 'C:\\a.json'";
    const NOW: u64 = 1_000_000;

    fn found(name: &str, toml: &str) -> Entry {
        Entry::new(Id::new(name).unwrap(), Some(toml.as_bytes()))
    }
    /// Found in the folder, after the user has said yes to `yes`.
    fn agreed(name: &str, toml: &str, yes: &str) -> Entry {
        let mut all = Consents::default();
        all.agree(Id::new(name).unwrap(), &sha256(yes.as_bytes()));
        merge(vec![], vec![found(name, toml)], &all).remove(0)
    }
    fn said(e: &Entry, data: &str, at: u64) -> Reading {
        Reading { id: e.id, hash: e.hash.clone(), got: Got::Face(e.card.as_ref().unwrap().face(data.as_bytes()), at), watch: None }
    }
    fn text(e: &Entry) -> Option<&str> {
        e.face.as_ref()?.text.as_deref()
    }

    #[test]
    fn nothing_is_read_before_the_user_agrees() {
        for toml in [WEB, FILE] {
            for e in [found("a", toml), merge(vec![], vec![found("a", toml)], &Consents::default()).remove(0)] {
                assert!(e.on().is_none() && e.consent == Consent::Off);
                assert_eq!((e.reads_in(NOW, None, 0), e.turns_in(NOW)), (None, None));
            }
            let e = agreed("a", toml, toml);
            assert_eq!((e.on().is_some(), e.reads_in(NOW, None, 0)), (true, Some(0)));
        }
    }
    #[test]
    fn any_change_of_the_file_switches_it_off() {
        for changed in [WEB.replace("30", "31"), WEB.replace("example.com", "example.org"), format!("{WEB}\n"), format!("{WEB} # a")] {
            let e = agreed("a", &changed, WEB);
            assert_eq!((e.consent, e.on().is_none(), e.reads_in(NOW, None, 0)), (Consent::Changed, true, None), "{changed}");
        }
        // Yes to one card is not yes to another with the same file.
        let mut all = Consents::default();
        all.agree(Id::new("a").unwrap(), &sha256(WEB.as_bytes()));
        assert_eq!(merge(vec![], vec![found("b", WEB)], &all)[0].consent, Consent::Off);
    }
    #[test]
    fn a_broken_or_missing_file_is_never_read() {
        let mut all = Consents::default();
        all.agree(Id::new("a").unwrap(), &sha256(b"format = 1"));
        all.agree(Id::new("b").unwrap(), "");
        let v = merge(vec![], vec![found("a", "format = 1"), Entry::new(Id::new("b").unwrap(), None)], &all);
        assert!(v.iter().all(|e| e.on().is_none() && e.reads_in(NOW, None, 0).is_none()));
        assert_eq!((v[1].hash.as_str(), &v[1].card), ("", &Err(Fault::Unreadable)));
    }
    #[test]
    fn what_was_read_for_another_file_or_after_the_switch_is_not_shown() {
        let mut e = agreed("a", WEB, WEB);
        let mut r = said(&e, r#"{"a":1}"#, NOW);
        r.hash = sha256(b"other");
        assert!(!e.take(r, NOW) && e.face.is_none());
        let r = said(&e, r#"{"a":1}"#, NOW);
        e.consent = Consent::Off;
        e.feed.busy = true;
        assert!(!e.take(r, NOW) && e.face.is_none() && !e.feed.busy);
    }
    #[test]
    fn a_value_stays_without_the_network_until_it_is_old() {
        let mut e = agreed("a", WEB, WEB);
        let r = said(&e, r#"{"a":0}"#, NOW);
        assert!(e.take(r, NOW));
        assert_eq!((text(&e), e.stale), (Some("0"), false));
        let nothing = |e: &Entry, unsent| Reading { id: e.id, hash: e.hash.clone(), got: Got::Nothing { unsent }, watch: None };
        let r = nothing(&e, false);
        assert!(e.take(r, NOW + 1800));
        assert_eq!((text(&e), e.stale, e.sampled), (Some("0"), false, NOW));
        // It says itself when it is old: nobody has to look all the time.
        let turns = e.turns_in(NOW + 1800).unwrap();
        assert_eq!(turns, 1801);
        assert!(!e.age(NOW + 1800 + turns - 1) && e.age(NOW + 1800 + turns) && e.stale);
        assert_eq!((text(&e), e.turns_in(NOW + 9000)), (Some("0"), None));
        // Something that nobody can read is no data at once.
        let r = said(&e, "<html>", NOW + 9000);
        assert!(e.take(r, NOW + 9000) && e.face.is_none() && e.read && !e.stale);
    }
    #[test]
    fn an_address_is_asked_as_seldom_as_was_agreed() {
        let mut e = agreed("a", WEB, WEB);
        assert_eq!((e.reads_in(NOW, None, 8), e.reads_in(NOW, Some(NOW), 0), e.reads_in(NOW + 1800, Some(NOW), 0)), (Some(8), Some(1800), Some(0)));
        let nothing = |unsent| Reading { id: e.id, hash: e.hash.clone(), got: Got::Nothing { unsent }, watch: None };
        let (refused, unsent) = (nothing(false), nothing(true));
        // Whoever gives no answer has still been asked.
        e.take(refused, NOW);
        assert_eq!(e.reads_in(NOW, Some(NOW), 0), Some(1800));
        // Without a network nobody was.
        e.take(unsent, NOW);
        assert_eq!(e.reads_in(NOW, Some(NOW), 0), Some(300));
        e.feed.busy = true;
        assert_eq!(e.reads_in(NOW + 9000, Some(NOW), 0), None, "one question at a time");
    }
    #[test]
    fn a_file_is_read_when_it_has_changed_and_rested() {
        let mut e = agreed("a", FILE, FILE);
        e.feed.news = None;
        assert_eq!(e.reads_in(NOW, None, 0), None);
        e.feed.news = Some(NOW);
        assert_eq!((e.reads_in(NOW, None, 0), e.reads_in(NOW + 1, None, 0), e.reads_in(NOW + 5, None, 0)), (Some(2), Some(1), Some(0)));
    }
    #[test]
    fn a_card_that_is_still_the_same_keeps_its_value() {
        let mut all = Consents::default();
        all.agree(Id::new("a").unwrap(), &sha256(WEB.as_bytes()));
        let mut e = agreed("a", WEB, WEB);
        let r = said(&e, r#"{"a":7}"#, NOW);
        e.take(r, NOW);
        let v = merge(vec![e], vec![found("a", WEB)], &all);
        assert_eq!(text(&v[0]), Some("7"));
        let other = format!("{WEB}\n");
        all.agree(Id::new("a").unwrap(), &sha256(other.as_bytes()));
        assert_eq!(text(&merge(v, vec![found("a", &other)], &all)[0]), None, "not under what was agreed to anew");
    }
}
