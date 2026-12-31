//! What there is to see of a card: its island, its panel, and the question before it is read for the first time.
use super::widgets::{title, PAD};
use crate::cards::Entry;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::cards::{glyph, Fault, Id, Row, Source};
use smooth_core::color::Color;
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{span, together, tr};
use smooth_core::{rect, Rect};
use smooth_platform::util::to_local;

/// What the island says, and whether that is a value.
pub fn text(e: &Entry) -> (&str, bool) {
    match &e.face {
        Some(f) => f.text.as_ref().map_or((tr("No data"), false), |t| (t, true)),
        None if e.read => (tr("No data"), false),
        None => ("…", false),
    }
}
/// The icon that the source names, or else that of the card.
pub fn icon(e: &Entry) -> Option<&str> {
    e.face.as_ref().and_then(|f| f.icon.as_deref()).or(e.card.as_ref().ok()?.icon.as_deref())
}
pub fn draw_icon(ui: &Ui, icon: Option<&str>, r: Rect, size: f32, col: Color) {
    match icon.map(|i| (i, glyph(i))) {
        Some((i, None)) => ui.center(i, r, size, 400, col),
        Some((_, Some(g))) => ui.p.icon(g, r, size, col),
        None => ui.p.icon(g::ISLANDS, r, size, col),
    }
}
/// The colour of a value: what is old is faded.
pub fn colour(ui_c: &smooth_core::color::Palette, e: &Entry, fresh: Color) -> Color {
    if e.stale {
        ui_c.faint
    } else {
        fresh
    }
}
/// When what it shows was written.
fn since(st: &State, e: &Entry) -> String {
    if e.face.is_none() || e.sampled == 0 {
        return String::new();
    }
    let at = to_local(e.sampled as i64);
    let (day, clock) = (Date::of(at), st.clock(minutes(at)));
    if day == st.today() {
        clock
    } else {
        format!("{} {clock}", st.long_date(day))
    }
}
/// The same as `text` for those who cannot see that it is faded.
pub fn spoken(st: &State, e: &Entry) -> String {
    let (says, _) = text(e);
    let when = if e.stale { since(st, e) } else { String::new() };
    [says, &when].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

const W: f32 = 340.0;
const HEAD: f32 = 30.0;
const NOTHING: f32 = 110.0;

fn tall(r: &Row) -> f32 {
    let chart = match r.chart.len() {
        0 => 0.0,
        1 => 17.0,
        _ => 56.0,
    };
    20.0 + 18.0 + if r.sub.is_empty() && !r.missing { 0.0 } else { 17.0 } + chart + 6.0
}
fn rows(st: &State, id: Id) -> &[Row] {
    st.plugin(id).and_then(|e| e.face.as_ref()).map_or(&[], |f| &f.panel)
}
fn all(rows: &[Row]) -> f32 {
    if rows.is_empty() {
        NOTHING
    } else {
        rows.iter().map(tall).sum::<f32>() - 6.0
    }
}
pub fn size(st: &State, id: Id, max: f32) -> (f32, f32) {
    (W, (PAD * 2.0 + HEAD + all(rows(st, id))).min(max))
}
pub fn draw(ui: &mut Ui, mut a: Rect, id: Id) {
    let Some(e) = ui.st.plugin(id) else { return };
    title(ui, &mut a, e.name(), &since(ui.st, e));
    let rows = rows(ui.st, id);
    if rows.is_empty() {
        let col = if text(e).1 { colour(&ui.c, e, ui.c.text) } else { ui.c.dim };
        let r = a.center(a.w, 70.0);
        draw_icon(ui, icon(e), rect(r.x, r.y, r.w, 34.0), 26.0, colour(&ui.c, e, ui.c.dim));
        ui.center(text(e).0, rect(r.x, r.y + 42.0, r.w, 24.0), 16.0, 600, col);
        ui.spot(a, &spoken(ui.st, e), 0.0, Act::None).glow = None;
        return;
    }
    ui.out.body = Some((a, all(rows)));
}
pub fn body(ui: &mut Ui, id: Id) {
    let (mut a, c) = (ui.p.area(), ui.c);
    let Some(e) = ui.st.plugin(id) else { return };
    let faded = |col| colour(&c, e, col);
    for row in rows(ui.st, id) {
        let mut r = a.cut_top(tall(row));
        r.h -= 6.0;
        ui.card(r);
        let sub = if row.missing { tr("No data") } else { &row.sub };
        let s = match &row.url {
            Some(u) => ui.spot(r, &row.title, 16.0, Act::Url(u.clone())),
            None => ui.spot(r, &row.title, 16.0, Act::None),
        };
        s.detail = sub.into();
        match &row.url {
            // Where it leads is to be seen before the click.
            Some(u) => s.tip = smooth_core::cards::Address::parse(u).map(|a| a.host().into()),
            None => s.glow = None,
        }
        let mut q = r.inset(14.0, 10.0);
        let mut head = q.cut_top(18.0);
        if row.url.is_some() {
            ui.p.icon(g::RIGHT, head.cut_right(12.0), 9.0, c.dim);
            head.cut_right(6.0);
        }
        ui.text(&row.title, head, 13.0, 600, faded(c.text));
        if !sub.is_empty() {
            ui.text(sub, q.cut_top(17.0), 12.0, 400, faded(c.dim));
        }
        match row.chart[..] {
            [] => {}
            [v] => {
                let b = rect(q.x, q.bottom() - 7.0, q.w, 7.0);
                ui.p.fill(b, 3.5, c.track);
                if v > 0.0 {
                    ui.p.fill(rect(b.x, b.y, (b.w * v).max(b.h), b.h), 3.5, faded(c.accent));
                }
            }
            _ => ui.p.chart(rect(q.x, q.bottom() - 47.0, q.w, 46.0), &row.chart, 2.0, faded(c.accent), true),
        }
    }
}

/// Why a card cannot be used.
pub fn fault(f: &Fault) -> String {
    match f {
        Fault::Unreadable => tr("plugin.toml cannot be read").into(),
        Fault::Line(n) => tr("Mistake in line {} of plugin.toml").replace("{}", &n.to_string()),
        Fault::Newer => tr("Made for a newer version of BarSmooth").into(),
        Fault::Address => tr("Only plain https:// addresses are allowed").into(),
        Fault::Path => tr("Only files on this computer with their full path are allowed").into(),
        Fault::Key(k) => tr("Missing or wrong in plugin.toml: {}").replace("{}", k),
    }
}

/// What the user says yes to: all of it, as this is the only time that it is told. The `bool` marks what stands out.
fn terms(st: &State, id: Id, hash: &str) -> Option<Vec<(String, bool)>> {
    let card = st.asks(id, hash)?.card.as_ref().ok()?;
    let mut v = match &card.source {
        Source::Web(a) => vec![
            (tr("Asks this address, at most once in {}:").replace("{}", &span(card.every as i64 * 60)), false),
            (together(a.host().into()), true),
            (tr("Its owner sees your IP address and when BarSmooth is running.").into(), false),
        ],
        Source::File(p) => vec![(tr("Reads this file whenever it changes:").into(), false), (together(p.clone()), true)],
    };
    let mut hosts: Vec<&str> = vec![];
    for h in card.hosts() {
        if !hosts.contains(&h) {
            hosts.push(h);
        }
    }
    if !hosts.is_empty() {
        v.push((tr("Its links can lead to: {}").replace("{}", "").trim().into(), false));
        v.push((together(hosts.join(", ")), true));
    }
    Some(v)
}
fn asks(st: &State, id: Id, hash: &str) -> String {
    tr("Switch on {}?").replace("{}", st.asks(id, hash).map_or(id.name(), |e| e.name()))
}
/// The whole question, for those who cannot see it.
pub fn question(st: &State, id: Id, hash: &str) -> String {
    let all = terms(st, id, hash).unwrap_or_default();
    [asks(st, id, hash)].into_iter().chain(all.into_iter().map(|t| t.0)).collect::<Vec<_>>().join(" ")
}
/// With places where a line can end, or the painter would cut a long name of a folder or host and put a … there.
fn breakable(s: &str) -> String {
    let mut out = String::new();
    for (n, c) in s.chars().enumerate() {
        if n > 0 && n % 4 == 0 && (c.is_ascii_graphic() || c.is_alphanumeric()) {
            out.push('\u{200B}');
        }
        out.push(c);
    }
    out
}
/// The same as `terms`, as it is drawn.
fn lines(st: &State, id: Id, hash: &str) -> Vec<(String, bool)> {
    let named = |s: String, strong: bool| if strong { breakable(&s) } else { s };
    terms(st, id, hash).unwrap_or_default().into_iter().map(|(s, strong)| (named(s, strong), strong)).collect()
}
const ASKS: f32 = 380.0;
const SIDE: f32 = 18.0;
const BETWEEN: f32 = 8.0;
const KEYS: f32 = 34.0;
const BIG: f32 = 13.5;
fn size_of(strong: bool) -> f32 {
    if strong {
        13.0
    } else {
        12.5
    }
}
pub fn consent_size(st: &State, sh: &Shared, id: Id, hash: &str) -> (f32, f32) {
    let high = |s: &str, size: f32| sh.measure(s, size, 400, Some(ASKS - SIDE * 2.0)).1.ceil() + BETWEEN;
    let all: f32 = lines(st, id, hash).iter().map(|(s, strong)| high(s, size_of(*strong))).sum();
    (ASKS, SIDE * 2.0 + high(&asks(st, id, hash), BIG) + all + 6.0 + KEYS)
}
/// Nothing in it is cut off or has to be scrolled to.
pub fn consent(ui: &mut Ui, id: Id, hash: &str) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(SIDE, SIDE);
    let all = lines(st, id, hash);
    if all.is_empty() {
        return;
    }
    let keys = a.cut_bottom(KEYS);
    let h = ui.para(&asks(st, id, hash), a, BIG, c.text);
    a.cut_top(h.ceil() + BETWEEN);
    for (s, strong) in all {
        let h = ui.para(&s, a, size_of(strong), if strong { c.text } else { c.dim });
        a.cut_top(h.ceil() + BETWEEN);
    }
    let [no, yes]: [Rect; 2] = keys.columns(2, 10.0).try_into().unwrap_or([keys; 2]);
    ui.button(no, None, tr("Cancel"), Kind::Normal, Act::None);
    ui.button(yes, None, tr("Switch on"), Kind::Primary, Act::Agree(id, hash.into()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use smooth_core::cards::Consent;
    use smooth_core::config::{Edge, Island};

    const NOW: u64 = 1_800_000_000;
    const LONG: &str = r"C:\Folder with a very long name that goes on\and one more with a name as long as that\and yet another one below that to fill it\status-of-the-machine-in-the-cellar.json";

    fn with(toml: &str, data: Option<&str>, sampled: u64) -> (State, Id) {
        let mut st = state();
        let e = Entry::sample("one", toml, data, sampled, NOW).unwrap();
        let id = e.id;
        st.plugins = Some(vec![e]);
        (st, id)
    }
    fn file(more: &str) -> String {
        format!("format = 1\nname = \"One\"\nsource = '{LONG}'\n{more}")
    }

    #[test]
    fn the_question_names_all_that_the_user_agrees_to() {
        let easel = Easel::new();
        let web = "format = 1\nname = \"One\"\nsource = \"https://api.example.com/a.json?b=1\"\nevery = 1\nlinks = [\"example.org\", \"api.example.com\"]";
        for (toml, has) in [(web, vec!["api.example.com", "example.org", "IP", &*span(300)]), (&file(""), vec![LONG])] {
            let (mut st, id) = with(toml, None, 0);
            let e = &mut st.plugins.as_mut().unwrap()[0];
            let hash = e.hash.clone();
            assert!(st.asks(id, &hash).is_none(), "it is on already");
            for c in [Consent::Off, Consent::Changed] {
                st.plugins.as_mut().unwrap()[0].consent = c;
                let q = question(&st, id, &hash);
                assert!(has.iter().all(|h| q.contains(h)), "{q}");
                let sh = smooth_compose::Gfx::fonts().unwrap();
                let size = consent_size(&st, &sh, id, &hash);
                let out = easel.draw(&st, screen(1080.0), size, |ui| consent(ui, id, &hash));
                assert!(out.spots.iter().any(|s| matches!(&s.act, Act::Agree(i, h) if *h == hash && i.number() == id.number())));
                // Everything is there without scrolling, however long the path is.
                assert!(out.body.is_none() && out.spots.iter().all(|s| s.r.bottom() <= size.1));
            }
            // The file is another one by now: there is nothing to say yes to.
            assert!(st.asks(id, &smooth_platform::util::sha256(b"other")).is_none());
        }
    }
    #[test]
    fn a_long_name_is_not_cut_in_the_question() {
        let sh = smooth_compose::Gfx::fonts().unwrap();
        for s in ["W".repeat(250), "Ж".repeat(250), "_".repeat(250), "a.".repeat(125)] {
            let b = breakable(&s);
            assert_eq!(b.replace('\u{200B}', ""), s);
            // No piece is wider than the line it has to fit into.
            assert!(b.split('\u{200B}').all(|p| sh.measure(p, size_of(true), 400, None).0 < 100.0));
            let one = sh.measure(&s, size_of(true), 400, None).0;
            let (w, lines) = (ASKS - SIDE * 2.0, sh.measure("W", size_of(true), 400, None).1);
            assert!(sh.measure(&b, size_of(true), 400, Some(w)).1 >= (one / w).ceil() * lines * 0.9);
        }
    }
    #[test]
    fn one_that_is_off_takes_no_room_on_the_bar() {
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let (mut st, id) = with(&file(""), Some(r#"{"text":"1234567890 1234567890"}"#), NOW);
        let i = Island::Plugin(id);
        for edge in [Edge::Bottom, Edge::Left] {
            st.cfg.bar.edge = edge;
            let (w, h) = super::super::bar::size(&st, &sh, screen(1080.0), i);
            assert!(w > 0.0 && h > 0.0 && (edge == Edge::Bottom || w == super::super::bar::H), "{edge:?} {w} {h}");
        }
        st.cfg.bar.edge = Edge::Bottom;
        for c in [Consent::Off, Consent::Changed] {
            st.plugins.as_mut().unwrap()[0].consent = c;
            assert_eq!(super::super::bar::size(&st, &sh, screen(1080.0), i).0, 0.0);
        }
        st.plugins = None;
        assert_eq!(super::super::bar::size(&st, &sh, screen(1080.0), i).0, 0.0);
    }
    #[test]
    fn old_and_missing_values_say_so() {
        let (st, id) = with(&file("stale_after = 10"), Some(r#"{"text":"0"}"#), NOW - 601);
        let e = st.plugin(id).unwrap();
        assert_eq!((text(e), e.stale), (("0", true), true));
        assert!(spoken(&st, e).starts_with("0 · "));
        let (st, id) = with(&file(""), Some(r#"{"text":"0"}"#), NOW);
        assert_eq!(spoken(&st, st.plugin(id).unwrap()), "0");
        let (st, id) = with(&file(""), Some("{"), NOW);
        assert_eq!(text(st.plugin(id).unwrap()), ("No data", false));
    }
    #[test]
    fn a_hostile_panel_is_drawn_and_leads_nowhere_else() {
        let easel = Easel::new();
        let row = r#"{"title":"a","sub":"b","chart":[1e308,-1e308,0,5],"url":"https://example.com@evil.example/"},{"title":"c","chart":-7,"url":"https://example.com/a"},{},7"#;
        let data = format!(r#"{{"icon":"x","text":"t","panel":[{}]}}"#, [row; 40].join(","));
        let (st, id) = with(&file("links = [\"example.com\"]"), Some(&data), NOW);
        let (w, h) = size(&st, id, 700.0);
        assert!(h <= 700.0);
        let out = easel.draw(&st, screen(1080.0), (w, h), |ui| draw(ui, ui.p.area().inset(PAD, PAD), id));
        let (_, tall) = out.body.unwrap();
        assert!(tall.is_finite() && tall < 50.0 * 130.0);
        let out = easel.draw(&st, screen(1080.0), (w - PAD * 2.0, tall), |ui| body(ui, id));
        let links: Vec<_> = out.spots.iter().filter_map(|s| if let Act::Url(u) = &s.act { Some(u.as_str()) } else { None }).collect();
        assert!(!links.is_empty() && links.iter().all(|u| *u == "https://example.com/a"));
    }
}
