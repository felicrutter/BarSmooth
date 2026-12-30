//! Cards: islands of one's own that show what stands in a file or behind an address. A card is a folder with a
//! `plugin.toml`; nothing of it is ever run. Everything here comes from strangers: whatever they write, it can at worst
//! show a wrong text.
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The file that describes a card.
pub const FILE: &str = "plugin.toml";
/// How many cards there can be; the others are not looked at.
pub const CARDS: usize = 32;
/// Bytes of a `plugin.toml`, and of what a source says.
pub const FILE_MAX: usize = 32 << 10;
pub const DATA_MAX: usize = 1 << 20;
/// Characters of what stands on the bar, and of a name, a title and the line below that.
pub const TEXT: usize = 40;
const NAME: usize = 40;
const TITLE: usize = 80;
const SUB: usize = 160;
/// Rows of a panel, numbers of a chart, values, and hosts for links.
pub const ROWS: usize = 50;
const POINTS: usize = 240;
const VALUES: usize = 64;
const LINKS: usize = 8;
/// Characters of all these hosts together: the user has to see every one of them before saying yes.
const LINKS_LONG: usize = 400;
/// Characters of a text with places for values, and of an address.
const TEMPLATE: usize = 400;
const ADDRESS: usize = 2048;
/// The same for a path, which the user has to be able to read before saying yes.
const PATH: usize = 260;
/// Minutes between two questions to an address.
pub const EVERY_MIN: u32 = 5;
const EVERY_MAX: u32 = 7 * 24 * 60;
const STALE_MAX: u32 = 366 * 24 * 60;

/// The folder of a card, which is also its name in the settings. A number, so that an island stays small enough to be
/// copied everywhere. Windows does not tell large letters from small ones, and neither does this.
/// The idea is from the pull request #341 by Alby7503.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(u16);

static NAMES: Mutex<Vec<&'static str>> = Mutex::new(vec![]);
/// Names are kept until the end, so there must not be any number of them.
const NAMES_MAX: usize = 512;
const PREFIX: &str = "plugin:";

impl Id {
    pub const LENGTH: usize = 40;
    pub fn new(name: &str) -> Option<Id> {
        let fits = (1..=Self::LENGTH).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
        if !fits || device(name) {
            return None;
        }
        let name = name.to_ascii_lowercase();
        let mut all = NAMES.lock().unwrap_or_else(|e| e.into_inner());
        let at = all.iter().position(|n| *n == name).or_else(|| {
            (all.len() < NAMES_MAX).then(|| {
                all.push(name.leak());
                all.len() - 1
            })
        })?;
        Some(Id(at as u16))
    }
    pub fn name(self) -> &'static str {
        NAMES.lock().unwrap_or_else(|e| e.into_inner())[self.0 as usize]
    }
    pub fn number(self) -> usize {
        self.0 as usize
    }
    /// The one with that number, if there is one.
    pub fn at(n: usize) -> Option<Id> {
        (n < NAMES.lock().unwrap_or_else(|e| e.into_inner()).len()).then_some(Id(n as u16))
    }
}
impl Serialize for Id {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&format_args!("{PREFIX}{}", self.name()))
    }
}
impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Id, D::Error> {
        let s = String::deserialize(d)?;
        s.strip_prefix(PREFIX).and_then(Id::new).ok_or_else(|| serde::de::Error::custom("not a card"))
    }
}

/// Names that Windows takes for a device, whatever comes after a dot.
fn device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered = |p: &str| stem.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)));
    ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "CLOCK$"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT")
}

/// Characters that are not seen but change how the others look, or the direction they are read in.
fn unseen(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{61C}' | '\u{180E}' | '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E0FFF}')
}
/// One line of text that can be shown: no more than `max` characters, the last a … if there were more.
pub fn clean(s: &str, max: usize) -> String {
    let mut out = String::new();
    let (mut n, mut gap) = (0, false);
    for c in s.chars() {
        if c.is_whitespace() {
            gap = n > 0;
            continue;
        }
        if c.is_control() || unseen(c) {
            continue;
        }
        if n + 1 + gap as usize > max {
            // Never as if a part of a number were all of it.
            if n == max {
                out.pop();
            }
            out.push('…');
            break;
        }
        if std::mem::take(&mut gap) {
            out.push(' ');
            n += 1;
        }
        out.push(c);
        n += 1;
    }
    out
}

/// A glyph of the font for icons, or an emoji. Words are neither.
pub fn icon(s: &str) -> Option<String> {
    let s = clean(s, TEXT);
    let fits = s.chars().count() <= 10 && s.chars().next().is_some_and(|c| !c.is_ascii() && !c.is_alphanumeric()) && !s.contains(' ');
    fits.then_some(s)
}
/// Whether an icon is a glyph of the font for icons.
pub fn glyph(icon: &str) -> Option<char> {
    let mut c = icon.chars();
    c.next().filter(|g| ('\u{E000}'..='\u{F8FF}').contains(g) && c.next().is_none())
}

/// An address that is safe to ask and to open: `https://`, a plain host, and nothing that programs read differently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// In small letters, with the port if it is not the usual one.
    host: String,
    url: String,
}
impl Address {
    pub fn parse(s: &str) -> Option<Address> {
        // A backslash is a slash to some and not to others, and so on.
        let plain = |b: u8| b.is_ascii_graphic() && !b"\\\"<>^`{|}".contains(&b);
        if s.len() > ADDRESS || !s.bytes().all(plain) || !s.get(..8)?.eq_ignore_ascii_case("https://") {
            return None;
        }
        let rest = &s[8..];
        let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let host = host_of(host)?;
        Some(Address { url: format!("https://{host}{path}"), host })
    }
    pub fn host(&self) -> &str {
        &self.host
    }
    pub fn url(&self) -> &str {
        &self.url
    }
    /// Where a server sends one on to, if that is on the same host.
    pub fn redirected(&self, to: &str) -> Option<Address> {
        let to = if to.starts_with('/') && !to.starts_with("//") { Address::parse(&format!("https://{}{to}", self.host)) } else { Address::parse(to) };
        to.filter(|a| a.host == self.host)
    }
}
/// A host as it is compared, letter for letter. No name or password before it, no dot at its end, no other way to write
/// a number, and only letters that cannot be mistaken for others.
fn host_of(s: &str) -> Option<String> {
    let (name, port) = s.split_once(':').map_or((s, None), |(n, p)| (n, Some(p)));
    let port = match port {
        Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => p.parse::<u16>().ok().filter(|p| *p > 0)?,
        Some(_) => return None,
        None => 443,
    };
    let name = name.to_ascii_lowercase();
    let label = |l: &str| (1..=63).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !l.starts_with('-') && !l.ends_with('-');
    if name.len() > 253 || !name.split('.').all(label) {
        return None;
    }
    // 2130706433 and 0x7f.1 are addresses too, which nobody recognises.
    let last = name.rsplit('.').next()?;
    if last.starts_with(|c: char| c.is_ascii_digit()) && name.parse::<std::net::Ipv4Addr>().is_err() {
        return None;
    }
    Some(if port == 443 { name } else { format!("{name}:{port}") })
}

/// The full path of a file on a drive of this computer, with backslashes. No network, no device, no stream of a file.
pub fn local_path(s: &str) -> Option<String> {
    let s = s.replace('/', "\\");
    let b = s.as_bytes();
    if s.len() > PATH || b.len() < 4 || !b[0].is_ascii_alphabetic() || &b[1..3] != b":\\" {
        return None;
    }
    let part = |p: &str| {
        let odd = |c: char| c.is_control() || unseen(c) || "<>:\"|?*".contains(c);
        // Windows drops dots and spaces at the end, so what is opened would not be what was shown.
        !p.is_empty() && !p.ends_with(['.', ' ']) && !p.contains(odd) && !device(p)
    };
    s[3..].split('\\').all(part).then(|| s.clone())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Web(Address),
    File(String),
}
impl Source {
    /// What the user is told: the host, or the whole path.
    pub fn place(&self) -> &str {
        match self {
            Source::Web(a) => a.host(),
            Source::File(p) => p,
        }
    }
}

/// Why a card cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Missing, too long or not a text.
    Unreadable,
    /// Not TOML, in that line.
    Line(usize),
    /// Written for a newer version.
    Newer,
    /// The address of the source is not one that is asked.
    Address,
    /// The source is not a file on this computer.
    Path,
    /// What this says is missing, wrong or unknown.
    Key(String),
}
fn key(k: &str) -> Fault {
    Fault::Key(clean(k, NAME))
}

/// Text with places for values. What is put there is never looked at again.
#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
    Value(usize),
}
type Template = Vec<Part>;
type Names = Vec<(String, String)>;

fn template(s: &str, names: &Names) -> Option<Template> {
    if s.chars().count() > TEMPLATE {
        return None;
    }
    let (mut out, mut rest) = (vec![], s);
    while let Some(from) = rest.find('{') {
        let to = from + rest[from..].find('}')?;
        let at = names.iter().position(|n| n.0 == rest[from + 1..to])?;
        out.extend([Part::Text(rest[..from].into()), Part::Value(at)]);
        rest = &rest[to + 1..];
    }
    out.push(Part::Text(rest.into()));
    Some(out)
}

#[derive(Clone, Debug, PartialEq)]
struct RowPlan {
    title: Template,
    sub: Template,
    chart: Option<(usize, Option<(f64, f64)>)>,
    url: Option<String>,
}

/// What a `plugin.toml` says.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub icon: Option<String>,
    pub source: Source,
    /// Minutes between two questions to an address.
    pub every: u32,
    /// Minutes until what was read is old.
    pub stale_after: u32,
    /// Other hosts that a row can lead to.
    pub links: Vec<String>,
    values: Names,
    /// `None`: the source says itself what to show.
    show: Option<Template>,
    panel: Vec<RowPlan>,
}

/// What a card shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    pub icon: Option<String>,
    /// `None`: the value for it was not there.
    pub text: Option<String>,
    pub panel: Vec<Row>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub title: String,
    pub sub: String,
    /// From 0 to 1: one is a bar, and several, the oldest first, are a line.
    pub chart: Vec<f32>,
    pub url: Option<String>,
    /// A value for this row was not there.
    pub missing: bool,
}

fn text_of(bytes: &[u8]) -> Option<&str> {
    // Notepad and PowerShell like to put a mark before the text.
    std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)).ok()
}

impl Card {
    /// Reads a `plugin.toml`. What is unknown in it is a mistake too, or a typing error would go unnoticed.
    pub fn parse(bytes: &[u8]) -> Result<Card, Fault> {
        let text = text_of(bytes).filter(|_| bytes.len() <= FILE_MAX).ok_or(Fault::Unreadable)?;
        let t: toml::Table = text.parse().map_err(|e: toml::de::Error| {
            let at = e.span().map_or(0, |s| s.start.min(text.len()));
            Fault::Line(1 + text.as_bytes()[..at].iter().filter(|b| **b == b'\n').count())
        })?;
        match t.get("format").and_then(|f| f.as_integer()) {
            Some(1) => {}
            Some(2..) => return Err(Fault::Newer),
            _ => return Err(key("format")),
        }
        known(&t, &["format", "name", "icon", "source", "every", "stale_after", "links", "values", "show", "panel"])?;
        let name = string(&t, "name")?.map(|n| clean(n, NAME)).filter(|n| !n.is_empty()).ok_or_else(|| key("name"))?;
        let icon = string(&t, "icon")?.map(|i| icon(i).ok_or_else(|| key("icon"))).transpose()?;
        let source = string(&t, "source")?.ok_or_else(|| key("source"))?;
        let source = if source.contains("://") { Address::parse(source).map(Source::Web).ok_or(Fault::Address)? } else { local_path(source).map(Source::File).ok_or(Fault::Path)? };
        let minutes = |k: &str, most: u32| match t.get(k) {
            None => Ok(None),
            Some(v) => v.as_integer().map(|n| Some(n.clamp(0, most as i64) as u32)).ok_or_else(|| key(k)),
        };
        let every = minutes("every", EVERY_MAX)?.unwrap_or(30).max(EVERY_MIN);
        // An address may miss an answer or two; a file says itself when it was written.
        let usual = if matches!(source, Source::Web(_)) { every * 3 } else { 24 * 60 };
        let stale_after = minutes("stale_after", STALE_MAX)?.unwrap_or(usual).max(1);
        let links = match t.get("links") {
            None => vec![],
            Some(v) => {
                let all = v.as_array().filter(|a| a.len() <= LINKS).ok_or_else(|| key("links"))?;
                let hosts: Option<Vec<_>> = all.iter().map(|h| h.as_str().and_then(host_of)).collect();
                hosts.filter(|h| h.iter().map(|h| h.len()).sum::<usize>() <= LINKS_LONG).ok_or_else(|| key("links"))?
            }
        };
        let mut values = vec![];
        if let Some(v) = t.get("values") {
            for (k, p) in v.as_table().filter(|v| v.len() <= VALUES).ok_or_else(|| key("values"))? {
                let named = (1..=NAME).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
                let p = p.as_str().filter(|p| named && p.len() <= TEMPLATE && (p.is_empty() || p.starts_with('/'))).ok_or_else(|| key(k))?;
                values.push((k.clone(), p.to_owned()));
            }
        }
        let show = match t.get("show") {
            None => None,
            Some(s) => {
                let s = s.as_table().ok_or_else(|| key("show"))?;
                known(s, &["text"])?;
                Some(string(s, "text")?.and_then(|s| template(s, &values)).ok_or_else(|| key("text"))?)
            }
        };
        let mut card = Card { name, icon, source, every, stale_after, links, values, show, panel: vec![] };
        if let Some(p) = t.get("panel") {
            for row in p.as_array().filter(|p| p.len() <= ROWS).ok_or_else(|| key("panel"))? {
                let row = card.plan(row.as_table().ok_or_else(|| key("panel"))?)?;
                card.panel.push(row);
            }
        }
        if card.show.is_none() && !(card.values.is_empty() && card.panel.is_empty()) {
            return Err(key("show"));
        }
        Ok(card)
    }
    fn plan(&self, t: &toml::Table) -> Result<RowPlan, Fault> {
        known(t, &["title", "sub", "chart", "min", "max", "url"])?;
        let text = |k: &str| string(t, k)?.map_or(Ok(vec![]), |s| template(s, &self.values).ok_or_else(|| key(k)));
        let number = |k: &str| match t.get(k) {
            None => Ok(None),
            Some(v) => v.as_float().or(v.as_integer().map(|n| n as f64)).filter(|n| n.is_finite()).map(Some).ok_or_else(|| key(k)),
        };
        let range = match (number("min")?, number("max")?) {
            (None, None) => None,
            (min, Some(max)) if min.unwrap_or(0.0) < max => Some((min.unwrap_or(0.0), max)),
            _ => return Err(key("max")),
        };
        let chart = match string(t, "chart")? {
            None => None,
            Some(s) => match template(s, &self.values).as_deref() {
                Some([Part::Text(a), Part::Value(n), Part::Text(b)]) if a.is_empty() && b.is_empty() => Some((*n, range)),
                _ => return Err(key("chart")),
            },
        };
        let url = string(t, "url")?.map(|u| self.link(u).ok_or_else(|| key("url"))).transpose()?;
        let row = RowPlan { title: text("title")?, sub: text("sub")?, chart, url };
        if row.title.is_empty() && row.sub.is_empty() && row.chart.is_none() {
            return Err(key("panel"));
        }
        Ok(row)
    }
    /// The address of a row, if it leads to a host that the user has agreed to.
    pub fn link(&self, url: &str) -> Option<String> {
        let a = Address::parse(url)?;
        self.hosts().any(|h| h == a.host).then_some(a.url)
    }
    /// The hosts that a click can lead to.
    pub fn hosts(&self) -> impl Iterator<Item = &str> {
        let own = match &self.source {
            Source::Web(a) => Some(a.host()),
            Source::File(_) => None,
        };
        own.into_iter().chain(self.links.iter().map(|l| l.as_str()))
    }
    /// What to show of what the source has said. `None` if nobody can read that.
    pub fn face(&self, data: &[u8]) -> Option<Face> {
        if data.len() > DATA_MAX {
            return None;
        }
        // It gives up by itself on what is nested too deeply, and there are no endless numbers in JSON.
        let v: Value = serde_json::from_str(text_of(data)?).ok()?;
        let Some(show) = &self.show else { return self.ready(&v) };
        // Each is looked up once and cut there, however often it is used.
        let found: Vec<Option<&Value>> = self.values.iter().map(|(_, p)| v.pointer(p)).collect();
        let words: Vec<Option<String>> = found.iter().map(|v| words(v.as_ref()?)).collect();
        let fill = |t: &Template, max: usize| {
            let mut out = String::new();
            for p in t {
                match p {
                    Part::Text(s) => out.push_str(s),
                    Part::Value(n) => out.push_str(words[*n].as_ref()?),
                }
            }
            Some(clean(&out, max))
        };
        let row = |r: &RowPlan| {
            let (title, sub) = (fill(&r.title, TITLE), fill(&r.sub, SUB));
            let chart = r.chart.map(|(n, range)| found[n].and_then(|v| chart(v, range)));
            let missing = title.is_none() || sub.is_none() || chart == Some(None);
            Row { title: title.unwrap_or_default(), sub: sub.unwrap_or_default(), chart: chart.flatten().unwrap_or_default(), url: r.url.clone(), missing }
        };
        Some(Face { icon: self.icon.clone(), text: fill(show, TEXT).filter(|t| !t.is_empty()), panel: self.panel.iter().map(row).collect() })
    }
    /// The source says itself what to show, in the format of the pull request #341.
    fn ready(&self, v: &Value) -> Option<Face> {
        let v = v.as_object()?;
        let icon = v.get("icon").and_then(|i| icon(i.as_str()?)).or_else(|| self.icon.clone());
        let text = v.get("text").and_then(words);
        // An icon alone can be meant so, but not a text that nobody can read.
        if text.is_none() && (v.contains_key("text") || !v.contains_key("icon")) {
            return None;
        }
        let row = |r: &Value| {
            let part = |k: &str, max: usize| r.get(k).filter(|v| !v.is_null()).map(|v| words(v).map(|w| clean(&w, max)));
            let (title, sub) = (part("title", TITLE), part("sub", SUB));
            let chart = r.get("chart").filter(|v| !v.is_null()).map(|v| chart(v, Some((0.0, 1.0))));
            let missing = title == Some(None) || sub == Some(None) || chart == Some(None) || !r.is_object();
            let url = r.get("url").and_then(|u| self.link(u.as_str()?));
            Row { title: title.flatten().unwrap_or_default(), sub: sub.flatten().unwrap_or_default(), chart: chart.flatten().unwrap_or_default(), url, missing }
        };
        let panel = match v.get("panel") {
            None | Some(Value::Null) => vec![],
            Some(p) => p.as_array()?.iter().take(ROWS).map(row).collect(),
        };
        Some(Face { icon, text: Some(text.map(|t| clean(&t, TEXT)).unwrap_or_default()), panel })
    }
}

fn known(t: &toml::Table, all: &[&str]) -> Result<(), Fault> {
    t.keys().find(|k| !all.contains(&k.as_str())).map_or(Ok(()), |k| Err(key(k)))
}
fn string<'a>(t: &'a toml::Table, k: &str) -> Result<Option<&'a str>, Fault> {
    t.get(k).map(|v| v.as_str().ok_or_else(|| key(k))).transpose()
}
/// A value as plain text. A list is none, and neither is what nobody would see.
fn words(v: &Value) -> Option<String> {
    let s = match v {
        Value::String(s) => clean(s, SUB),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => return None,
    };
    (!s.is_empty()).then_some(s)
}
/// Numbers for the painter, from 0 to 1. Without a range one number is a part of 1, and a line fills the height.
fn chart(v: &Value, range: Option<(f64, f64)>) -> Option<Vec<f32>> {
    // Many write their numbers as texts.
    let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n: &f64| n.is_finite());
    let all: Vec<f64> = match v {
        Value::Array(a) => a[a.len().saturating_sub(POINTS)..].iter().map(number).collect::<Option<_>>()?,
        v => vec![number(v)?],
    };
    let own = || (all.iter().copied().fold(f64::MAX, f64::min), all.iter().copied().fold(f64::MIN, f64::max));
    let (min, max) = range.unwrap_or_else(|| if all.len() > 1 { own() } else { (0.0, 1.0) });
    let part = |n: &f64| if max > min { (n / 2.0 - min / 2.0) / (max / 2.0 - min / 2.0) } else { 0.5 };
    let all: Vec<f32> = all.iter().map(|n| part(n).clamp(0.0, 1.0) as f32).collect();
    (!all.is_empty() && all.iter().all(|n| n.is_finite())).then_some(all)
}

/// Whether what was read at that time, in seconds, still says how things are. The clock can have been set back.
pub fn fresh(sampled: u64, now: u64, stale_after: u32) -> bool {
    now.abs_diff(sampled) <= stale_after as u64 * 60
}
/// Seconds until an address can be asked again.
pub fn wait(asked: Option<u64>, now: u64, every: u32) -> u64 {
    asked.map_or(0, |a| (every.max(EVERY_MIN) as u64 * 60).saturating_sub(now.abs_diff(a)))
}

/// What the user has said to a card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Consent {
    #[default]
    Off,
    On,
    /// Yes, but to another `plugin.toml` than there is now.
    Changed,
}
/// The cards that the user has agreed to, each with the SHA-256 of the `plugin.toml` that was on show then. Not in the
/// settings, where a hand or another program may write a card into the order of the bar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Consents {
    agreed: BTreeMap<String, String>,
}
impl Consents {
    /// A file that is not whole says yes to nothing.
    pub fn parse(bytes: &[u8]) -> Consents {
        let c: Consents = serde_json::from_slice(bytes).unwrap_or_default();
        if c.agreed.values().all(|h| whole(h)) {
            c
        } else {
            Consents::default()
        }
    }
    pub fn of(&self, id: Id, hash: &str) -> Consent {
        match self.agreed.get(id.name()) {
            None => Consent::Off,
            Some(h) if whole(hash) && h == hash => Consent::On,
            Some(_) => Consent::Changed,
        }
    }
    /// Without a hash there is nothing that could be agreed to.
    pub fn agree(&mut self, id: Id, hash: &str) {
        if whole(hash) {
            self.agreed.insert(id.name().into(), hash.into());
        }
    }
    pub fn take_back(&mut self, id: Id) {
        self.agreed.remove(id.name());
    }
}
fn whole(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEB: &str = r#"
format = 1
name = "Fuel"
icon = "⛽"
source = "https://example.com/price.json"
every = 30
stale_after = 120
[values]
price = "/data/0/price"
week = "/week"
[show]
text = "{price} €"
[[panel]]
title = "Unleaded"
sub = "{price} € today"
chart = "{week}"
url = "https://example.com/prices"
"#;
    fn card(s: &str) -> Card {
        Card::parse(s.as_bytes()).unwrap()
    }
    fn fault(s: &str) -> Fault {
        Card::parse(s.as_bytes()).unwrap_err()
    }
    fn with(source: &str, more: &str) -> String {
        format!("format = 1\nname = \"x\"\nsource = '{source}'\n{more}")
    }
    fn ready(source: &str, more: &str, data: &str) -> Option<Face> {
        card(&with(source, more)).face(data.as_bytes())
    }

    #[test]
    fn a_card_shows_what_its_source_says() {
        let c = card(WEB);
        assert_eq!((c.name.as_str(), c.every, c.stale_after, c.source.place()), ("Fuel", 30, 120, "example.com"));
        let f = c.face(br#"{"data":[{"price":1.89}],"week":[1.8,2.0,1.9]}"#).unwrap();
        assert_eq!((f.icon.as_deref(), f.text.as_deref()), (Some("⛽"), Some("1.89 €")));
        let r = &f.panel[0];
        assert_eq!((r.title.as_str(), r.sub.as_str(), r.missing), ("Unleaded", "1.89 € today", false));
        assert_eq!((r.chart[0], r.chart[1], (r.chart[2] - 0.5).abs() < 0.001), (0.0, 1.0, true));
        assert_eq!(r.url.as_deref(), Some("https://example.com/prices"));
        // Windows writes other ends of lines, and a mark before the text.
        assert_eq!(Card::parse(format!("\u{FEFF}{}", WEB.replace('\n', "\r\n")).as_bytes()), Ok(c.clone()));
        assert_eq!(c.face("\u{FEFF}{\"data\":[{\"price\":0}],\"week\":[1]}".as_bytes()).unwrap().text.as_deref(), Some("0 €"));
    }
    #[test]
    fn the_examples_work() {
        let all = [
            (include_str!("../../../docs/cards/temperature/plugin.toml"), include_str!("../../../docs/cards/temperature/temperature.json"), "54 °C"),
            (include_str!("../../../docs/cards/price/plugin.toml"), include_str!("../../../docs/cards/price/fuel.json"), "1.89 €"),
            (include_str!("../../../docs/cards/ready/plugin.toml"), include_str!("../../../docs/cards/ready/status.json"), "62 %"),
        ];
        for (toml, data, text) in all {
            let f = card(toml).face(data.as_bytes()).unwrap();
            assert_eq!(f.text.as_deref(), Some(text));
            assert!(!f.panel.is_empty() && f.panel.iter().all(|r| !r.missing && !r.chart.is_empty()));
        }
    }
    #[test]
    fn a_missing_value_is_no_data_and_not_an_empty_text() {
        let c = card(WEB);
        for data in ["{}", r#"{"data":[]}"#, r#"{"data":[{"price":null}]}"#, r#"{"data":[{"price":[1]}]}"#, r#"{"data":[{"price":" \u202e "}]}"#, "[]", "1"] {
            let f = c.face(data.as_bytes()).unwrap();
            assert_eq!((f.text, f.panel[0].missing), (None, true), "{data}");
        }
        for data in ["", "<html>", "{", "NaN", r#"{"data":[{"price":1e999}]}"#, "\u{0}"] {
            assert_eq!(c.face(data.as_bytes()), None, "{data}");
        }
        assert_eq!(c.face(&[0xFF, 0xFE, 0x7B]), None);
    }
    #[test]
    fn what_a_value_says_is_never_read_again() {
        let c = card(WEB);
        let f = c.face(br#"{"data":[{"price":"{week} {price} \n<b>"}],"week":[1]}"#).unwrap();
        assert_eq!(f.text.as_deref(), Some("{week} {price} <b> €"));
    }
    #[test]
    fn a_source_can_say_everything_itself() {
        let data =
            r#"{"icon":"🔨","text":"2 builds","panel":[{"title":"a","sub":"b","chart":[0.6],"id":"1"},{"title":"c","url":"https://example.com/x"},{"title":"d","url":"https://evil.example/"}]}"#;
        let f = ready("https://example.com/a", "", data).unwrap();
        assert_eq!((f.icon.as_deref(), f.text.as_deref(), f.panel.len()), (Some("🔨"), Some("2 builds"), 3));
        assert_eq!((f.panel[0].chart.clone(), f.panel[1].url.as_deref(), f.panel[2].url.as_deref()), (vec![0.6], Some("https://example.com/x"), None));
        for (data, says) in
            [(r#"{"icon":"🔨"}"#, true), (r#"{"icon":"🔨","text":null}"#, false), ("{}", false), (r#"{"text":""}"#, false), (r#"{"text":0}"#, true), (r#"{"text":"a","panel":1}"#, false)]
        {
            assert_eq!(ready("https://example.com/a", "", data).is_some(), says, "{data}");
        }
    }
    #[test]
    fn mistakes_are_told() {
        let web = |more: &str| fault(&with("https://example.com/a", more));
        assert_eq!(fault("format = 1\nname = \"x\n"), Fault::Line(2));
        assert_eq!(fault("format = 2\nnew = 1"), Fault::Newer);
        assert_eq!(fault("name = \"x\""), key("format"));
        assert_eq!(fault("format = 1\nname = \"\u{202e}\"\nsource = 'C:\\a'"), key("name"));
        assert_eq!(fault("format = 1\nname = \"x\""), key("source"));
        // What starts a program elsewhere is not even skipped.
        assert_eq!(web("run = [\"calc.exe\"]"), key("run"));
        assert_eq!(web("every = \"often\""), key("every"));
        assert_eq!(web("icon = \"abc\""), key("icon"));
        assert_eq!(web("[values]\na = \"b\""), key("a"));
        assert_eq!(web("[show]\ntext = \"{b}\""), key("text"));
        assert_eq!(web("[show]\ntext = \"{\""), key("text"));
        assert_eq!(web("[[panel]]\ntitle = \"a\""), key("show"));
        assert_eq!(web("[show]\ntext = \"a\"\n[[panel]]\ntitle = \"a\"\nmax = nan"), key("max"));
        assert_eq!(web("[show]\ntext = \"a\"\n[[panel]]\ntitle = \"a\"\nmin = 5\nmax = 1"), key("max"));
        assert_eq!(web("[show]\ntext = \"a\"\n[[panel]]\ntitle = \"a\"\nurl = \"https://evil.example/\""), key("url"));
        // The place for a value is no place in an address.
        assert_eq!(fault(&with("https://example.com/{a}", "[values]\na = \"/a\"\n[show]\ntext = \"{a}\"")), Fault::Address);
    }
    #[test]
    fn an_address_is_asked_every_five_minutes_at_most() {
        let every = |n: &str| card(&with("https://example.com/a", &format!("every = {n}"))).every;
        assert_eq!([every("1"), every("0"), every("-9"), every("5"), every("60"), every("999999999999")], [5, 5, 5, 5, 60, EVERY_MAX]);
        assert_eq!((wait(None, 1000, 5), wait(Some(1000), 1000, 5), wait(Some(1000), 1299, 5), wait(Some(1000), 1300, 5)), (0, 300, 1, 0));
        assert_eq!((wait(Some(1000), 1001, 0), wait(Some(1300), 1000, 5)), (299, 0), "a clock that was set back does not stop it");
    }
    #[test]
    fn only_plain_https_is_an_address() {
        for (s, host) in [
            ("https://example.com", "example.com"),
            ("HTTPS://Example.COM/A?b=C#d", "example.com"),
            ("https://example.com:443/", "example.com"),
            ("https://example.com:8443/", "example.com:8443"),
            ("https://192.168.1.20/a", "192.168.1.20"),
            ("https://example.com/@evil.example", "example.com"),
            ("https://xn--rnek-5qa.com/", "xn--rnek-5qa.com"),
        ] {
            assert_eq!(Address::parse(s).as_ref().map(|a| a.host()), Some(host), "{s}");
        }
        for s in [
            "http://example.com/",
            "https:/example.com",
            "https://",
            "https:///a",
            "file:///C:/a",
            "https://example.com@evil.example/",
            "https://name:word@example.com/",
            "https://example.com./",
            "https://example.com\\@evil.example/",
            "https://evil.example\\.example.com/",
            "https://example.com:80:80/",
            "https://example.com:/",
            "https://example.com:99999/",
            "https://example.com:0/",
            "https://exa%6dple.com/",
            "https://exam ple.com/",
            "https://example.com/a b",
            "https://example.com/\"a",
            "https://example.com/\r\nHost:b",
            "https://éxample.com/",
            "https://[::1]/",
            "https://2130706433/",
            "https://0x7f.0.0.1/",
            "https://127.1/",
            "https://-a.com/",
            "https://a..b/",
            " https://example.com/",
            "ms-settings:about",
        ] {
            assert_eq!(Address::parse(s), None, "{s}");
        }
        assert_eq!(Address::parse(&format!("https://example.com/{}", "a".repeat(ADDRESS))), None);
        for (s, f) in [("http://example.com/a", Fault::Address), ("https://a:b@example.com/", Fault::Address), ("file://server/a", Fault::Address), ("ftp://example.com/", Fault::Address)] {
            assert_eq!(fault(&with(s, "")), f, "{s}");
        }
    }
    #[test]
    fn a_server_can_send_on_only_to_itself() {
        let a = Address::parse("https://example.com/a").unwrap();
        let to = |s: &str| a.redirected(s).map(|a| a.url().to_owned());
        assert_eq!(to("/b?c").as_deref(), Some("https://example.com/b?c"));
        assert_eq!(to("https://EXAMPLE.com:443/b").as_deref(), Some("https://example.com/b"));
        for s in [
            "//evil.example/",
            "/\\evil.example/",
            "http://example.com/b",
            "https://evil.example/",
            "https://example.com:444/",
            "https://www.example.com/",
            "https://example.com.evil.example/",
            "https://example.com@evil.example/",
            "",
            "b",
            "file:///C:/a",
        ] {
            assert_eq!(to(s), None, "{s}");
        }
    }
    #[test]
    fn links_lead_only_to_hosts_that_were_agreed_to() {
        let web = card(&with("https://good.example/a", "links = ['More.example', 'other.example:8443']"));
        for s in ["https://good.example/x", "https://GOOD.example", "https://good.example:443/", "https://more.example/", "https://other.example:8443/"] {
            assert!(web.link(s).is_some_and(|u| u.starts_with("https://") && !u.contains("GOOD")), "{s}");
        }
        for s in [
            "https://good.example@evil.example",
            "https://good.example.evil.example",
            "https://evilgood.example",
            "https://sub.good.example",
            "https://good.example.",
            "https://good.example:8443/",
            "https://other.example/",
            "https://evil.example\\@good.example",
            "https://good.example\\.evil.example",
            "http://good.example/",
            "javascript:alert(1)//good.example",
            "file://good.example/a",
            "C:\\Windows\\System32\\calc.exe",
            "calc.exe",
        ] {
            assert_eq!(web.link(s), None, "{s}");
        }
        assert_eq!(card(&with(r"C:\a.json", "")).link("https://good.example/"), None, "a file has no host of its own");
        assert!(card(&with(r"C:\a.json", "links = ['good.example']")).link("https://good.example/").is_some());
        for links in ["'https://a.com'", "'a.com/b'", "'*.a.com'", "'a.com.'", "'a@b.com'", "''", "1"] {
            assert_eq!(fault(&with(r"C:\a.json", &format!("links = [{links}]"))), key("links"), "{links}");
        }
        assert_eq!(fault(&with(r"C:\a.json", &format!("links = [{}]", "'a.com',".repeat(LINKS + 1)))), key("links"));
        // Too many to be read before saying yes.
        let long = format!("'{}.com',", ["a".repeat(60), "b".repeat(60)].join("."));
        assert_eq!(fault(&with(r"C:\a.json", &format!("links = [{}]", long.repeat(4)))), key("links"));
    }
    #[test]
    fn only_a_full_path_on_a_drive_is_a_file() {
        for (s, is) in [(r"C:\a.json", r"C:\a.json"), ("d:/Data/Kids ü/t.1.json", r"d:\Data\Kids ü\t.1.json"), (r"C:\console\nul1.json", r"C:\console\nul1.json")] {
            assert_eq!(local_path(s).as_deref(), Some(is), "{s}");
        }
        for s in [
            r"\\server\share\a",
            "//server/share/a",
            r"\/server\share\a",
            r"\\?\UNC\server\share\a",
            r"\\?\C:\a",
            r"\\.\pipe\a",
            r"\\.\PhysicalDrive0",
            r"\??\C:\a",
            r"\a.json",
            "a.json",
            r".\a.json",
            "C:a.json",
            r"C:\",
            "C:",
            "",
            r"C:\a\..\b.json",
            r"C:\a\.\b.json",
            r"C:\..\a",
            r"C:\a\...\b",
            r"C:\\server\a",
            r"C:\a\",
            r"C:\a.json:stream",
            r"C:\a.json::$DATA",
            r"C:\NUL",
            r"C:\a\con.json",
            r"C:\a\Com1",
            r"C:\a\lpt¹.txt",
            r"C:\nul .txt",
            r"C:\a. ",
            r"C:\a.",
            r"C:\a*.json",
            r"C:\a?.json",
            "C:\\a\u{202e}nosj.exe",
            "C:\\a\0.json",
            "C:\\a\nb",
            r"%USERPROFILE%\a.json",
            "é:\\a",
        ] {
            assert_eq!(local_path(s), None, "{s}");
        }
        assert_eq!(local_path(&format!("C:\\{}", "a".repeat(PATH))), None);
        assert_eq!(fault(&with(r"\\server\share\a", "")), Fault::Path);
    }
    #[test]
    fn folder_names_are_plain() {
        assert_eq!(Id::new("Fuel_2-a").map(|i| i.name()), Some("fuel_2-a"));
        assert_eq!(Id::new("FUEL_2-A"), Id::new("fuel_2-a"), "one folder for Windows");
        for s in ["", "..", "a.b", "a b", "a/b", r"a\b", "ü", "a:b", "con", "NUL", "Com1", "a\0", &"a".repeat(Id::LENGTH + 1)] {
            assert_eq!(Id::new(s), None, "{s}");
        }
        let id = Id::new("fuel_2-a").unwrap();
        assert_eq!((Id::at(id.number()), Id::at(usize::MAX), Id::at(70000)), (Some(id), None, None));
    }
    #[test]
    fn text_is_one_short_line_without_tricks() {
        assert_eq!(clean("  a\r\n\tb\u{7}\u{1b}[0m \u{202e}c\u{2066}\u{200f}\u{feff} ", 40), "a b[0m c");
        assert_eq!((clean("abcde", 5), clean("abcdef", 5), clean("ab cd ef", 5)), ("abcde".into(), "abcd…".into(), "ab c…".into()));
        assert_eq!(clean("👨‍👩‍👧 می‌خواهم", 40), "👨‍👩‍👧 می‌خواهم", "what joins letters is needed");
        for n in 1..12 {
            for s in ["a b c d e f g h", "abcdefghijklm", "a  b\u{202e}  c d e f g"] {
                assert!(clean(s, n).chars().count() <= n, "{s} {n}");
            }
        }
        assert_eq!((icon("⛽").is_some(), icon("\u{E950}").is_some(), icon("👨‍👩‍👧").is_some()), (true, true, true));
        assert_eq!((icon("CPU"), icon(""), icon("Ж"), icon(&"⛽".repeat(20))), (None, None, None, None));
        assert_eq!((glyph("\u{E950}"), glyph("⛽"), glyph("\u{E950}\u{E950}")), (Some('\u{E950}'), None, None));
    }
    #[test]
    fn nothing_can_be_too_long() {
        let c = card(WEB);
        let long = format!(r#"{{"data":[{{"price":"{}"}}],"week":[{}1]}}"#, "9".repeat(500_000), "1,".repeat(100_000));
        let f = c.face(long.as_bytes()).unwrap();
        assert!(f.text.as_ref().unwrap().chars().count() == TEXT && f.text.unwrap().ends_with('…'));
        assert!(f.panel[0].sub.chars().count() == SUB && f.panel[0].chart.len() == POINTS);
        let rows = format!(r#"{{"text":"a","panel":[{}{{}}]}}"#, r#"{"title":"b"},"#.repeat(500));
        assert_eq!(ready(r"C:\a", "", &rows).unwrap().panel.len(), ROWS);
        assert_eq!(c.face(&vec![b' '; DATA_MAX + 1]), None);
        assert_eq!(c.face(&vec![b'['; DATA_MAX]), None, "nested too deeply");
        assert_eq!(c.face("{\"a\":".repeat(100_000).as_bytes()), None);
        // The same in the file of the card.
        assert_eq!(Card::parse(&vec![b' '; FILE_MAX + 1]), Err(Fault::Unreadable));
        assert!(Card::parse(format!("a = {}", "[".repeat(30_000)).as_bytes()).is_err());
        assert!(Card::parse(format!("a = {}", "{a=".repeat(10_000)).as_bytes()).is_err());
        assert!(Card::parse(format!("[{}a]", "a.".repeat(15_000)).as_bytes()).is_err());
        let show = |more: &str| fault(&with(r"C:\a", &format!("[show]\ntext = 'a'\n{more}")));
        assert_eq!(show(&"[[panel]]\ntitle='a'\n".repeat(ROWS + 1)), key("panel"));
        assert_eq!(show(&format!("[values]\n{}", (0..=VALUES).map(|n| format!("a{n}=''\n")).collect::<String>())), key("values"));
        assert_eq!(fault(&with(r"C:\a", &format!("[show]\ntext = '{}'", "a".repeat(TEMPLATE + 1)))), key("text"));
    }
    #[test]
    fn only_real_numbers_reach_the_painter() {
        let of = |s: &str, range| chart(&serde_json::from_str(s).unwrap(), range);
        assert_eq!(of("[-3, 0.5, 1, 72, 1e300]", Some((0.0, 1.0))), Some(vec![0.0, 0.5, 1.0, 1.0, 1.0]));
        assert_eq!(of("[1.7e308, -1.7e308, 0]", None), Some(vec![1.0, 0.0, 0.5]));
        assert_eq!((of("[5, 5]", None), of("0", None), of("50", Some((0.0, 200.0)))), (Some(vec![0.5, 0.5]), Some(vec![0.0]), Some(vec![0.25])));
        assert_eq!(of("[1e-320, 2e-320]", None).map(|v| v.iter().all(|n| (0.0..=1.0).contains(n))), Some(true));
        assert_eq!(of(r#"["1.5", " 2.5 "]"#, None), Some(vec![0.0, 1.0]));
        for s in ["[]", "null", "[null]", "[\"a\"]", "\"NaN\"", "[\"inf\", 1]", "[[1]]", "{}", "true"] {
            assert_eq!(of(s, None), None, "{s}");
        }
    }
    #[test]
    fn freshness_counts_from_when_it_was_read() {
        assert_eq!((fresh(1000, 1000, 1), fresh(1000, 1060, 1), fresh(1000, 1061, 1), fresh(9000, 1000, 1)), (true, true, false, false));
        assert_eq!((card(&with("https://a.com", "")).stale_after, card(&with(r"C:\a", "")).stale_after), (90, 1440));
    }
    #[test]
    fn only_the_very_same_file_was_agreed_to() {
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let (one, two) = (Id::new("consent-one").unwrap(), Id::new("consent-two").unwrap());
        let mut c = Consents::default();
        assert_eq!(c.of(one, &a), Consent::Off);
        c.agree(one, &a);
        assert_eq!((c.of(one, &a), c.of(one, &b), c.of(one, ""), c.of(two, &a)), (Consent::On, Consent::Changed, Consent::Changed, Consent::Off));
        let kept = serde_json::to_string(&c).unwrap();
        assert_eq!(Consents::parse(kept.as_bytes()), c);
        c.take_back(one);
        assert_eq!(c.of(one, &a), Consent::Off);
        // Windows could not say what the hash is: that is no yes to everything.
        c.agree(two, "");
        assert_eq!(c.of(two, ""), Consent::Off);
        for broken in
            [&kept[..kept.len() - 1], "", "null", "[]", "{}", &kept.replace("agreed", "Agreed"), &kept.replace("aaaa", "aaa"), &kept.replace('}', ",\"consent-two\":\"\"}"), &kept.replace('a', "A")]
        {
            assert_eq!(Consents::parse(broken.as_bytes()), Consents::default(), "{broken}");
        }
    }
    #[test]
    fn no_garbage_makes_it_stumble() {
        let data = r#"{"icon":"🔨","text":"2 builds","data":[{"price":1.89}],"week":[1,2],"panel":[{"title":"a","sub":"b","chart":[0.6,1],"url":"https://example.com/"}]}"#;
        let cards = [card(WEB), card(&with("https://example.com/a", ""))];
        let mut seed = 7u32;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) as usize % n
        };
        for _ in 0..20_000 {
            let (mut toml, mut json) = (WEB.as_bytes().to_vec(), data.as_bytes().to_vec());
            for all in [&mut toml, &mut json] {
                for _ in 0..1 + next(4) {
                    let at = next(all.len());
                    match next(3) {
                        0 => all[at] = b"\"{}[],:\\/0e-\n\xE2"[next(14)],
                        1 => all.truncate(at.max(1)),
                        _ => all.extend_from_within(at..),
                    }
                }
            }
            let read = Card::parse(&toml).ok();
            for f in cards.iter().chain(&read).filter_map(|c| c.face(&json)) {
                assert!(f.text.is_none_or(|t| t.chars().count() <= TEXT) && f.panel.len() <= ROWS);
                assert!(f.panel.iter().all(|r| r.chart.iter().all(|n| (0.0..=1.0).contains(n)) && r.chart.len() <= POINTS));
            }
        }
    }
}
