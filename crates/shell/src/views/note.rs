//! A notification on a card of its own, in a corner of the screen, and all of one in a panel of the pill.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::i18n::{pair, tr};
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;

const W: f32 = 360.0;
/// Where the words begin, and how wide they may be.
const X: f32 = 66.0;
const WORDS: f32 = W - X - 18.0;
const TOP: f32 = 54.0;
/// Four lines.
const MOST: f32 = 68.0;

/// What it says, and where a click on it leads.
pub fn whole(t: &Toast) -> (String, Act) {
    let act = match &t.to {
        To::Sender | To::Flash | To::Timer(_) | To::Event(_) => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::File(p) if smooth_core::downloads::starts_something(p) => Act::Reveal(p.clone()),
        To::File(p) => Act::Url(p.clone()),
        To::Update => Act::Open(What::Update),
    };
    (pair(t.note.whole_sender(), format!("{}. {}", t.note.title, t.note.body)), act)
}
/// The same in the pill, which has two lines for it: a click first shows all of it.
pub fn told(t: &Toast) -> (String, Act) {
    let (label, act) = whole(t);
    (label, if matches!(t.to, To::Sender | To::Event(_)) { Act::NoteRead(t.note.id) } else { act })
}
/// A right click on it leads to a menu about whoever sent it, if that is not us.
pub fn about(st: &State, n: &Note, flash: bool) -> Option<Act> {
    (!n.aumid.is_empty()).then(|| Act::Open(What::Menu(Menu::Sender(st.sender(n), flash))))
}
/// What else can be done about it: the words on the button, what they mean, and how wide it is.
pub fn extra(sh: &Shared, t: &Toast) -> Option<(String, &'static str, Act, f32)> {
    let (label, name, act) = match &t.to {
        To::Timer(_) => (format!("+5 {}", tr("min")), tr("Five more minutes"), Act::Snooze),
        To::Event(Some(link)) => (tr("Join").into(), tr("Join"), Act::Join(link.clone())),
        _ => return None,
    };
    let w = sh.measure(&label, 13.0, 600, None).0.ceil() + 24.0;
    Some((label, name, act, w))
}
/// Who it is from, or the file or the colour it is about.
pub fn face(ui: &mut Ui, t: &Toast, r: Rect) {
    let n = &t.note;
    if let To::File(p) = &t.to {
        return ui.picture(&IconRef::File(p.clone()), r.center(32.0, 32.0));
    }
    match Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::NAME => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.p.icon(g::BELL, r, 20.0, ui.c.dim),
    }
}

pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let body = st.toast.as_ref().map_or("", |t| &t.note.body);
    let h = if body.is_empty() { 0.0 } else { sh.measure(body, 12.5, 400, Some(WORDS)).1.min(MOST).ceil() + 1.0 };
    (W, TOP + h + 14.0)
}
pub fn draw(ui: &mut Ui) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let Some(t) = &st.toast else { return };
    let n = &t.note;
    let (label, act) = whole(t);
    let s = ui.spot(a, &label, super::radius(st, &What::Note, (a.w, a.h)), act);
    s.take = super::bar::offered(st);
    s.alt = about(st, n, t.to == To::Flash).unwrap_or(Act::None);
    face(ui, t, rect(16.0, 16.0, 36.0, 36.0));
    ui.text(&n.app, rect(X, 13.0, WORDS - 58.0, 17.0), 11.5, 400, c.faint);
    ui.headline(if n.title.is_empty() { &n.app } else { &n.title }, n.source.as_deref(), rect(X, 31.0, WORDS, 20.0), 13.5);
    ui.p.text(&n.body, rect(X, TOP, WORDS, a.h - TOP - 14.0), TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.dim, wrap: true });
    if let Some((label, name, act, w)) = extra(ui.p.shared(), t) {
        ui.button(rect(a.w - w - 14.0, a.h - 42.0, w, 28.0), None, &label, Kind::Normal, act).label = name.into();
    }
    ui.icon_button(rect(a.w - 38.0, 8.0, 28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    if let To::File(p) = &t.to {
        ui.icon_button(rect(a.w - 68.0, 8.0, 28.0, 28.0), g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()));
    }
}

const PAD: f32 = 22.0;
const WIDE: f32 = 440.0;
const HEAD: f32 = 40.0;
const FOOT: f32 = 36.0;
/// What is longer than this scrolls.
const LONG: f32 = 340.0;

/// The title and the text below each other in a column of this width: where they are, and the height of both.
fn column(sh: &Shared, n: &Note, w: f32) -> (Rect, Rect, f32) {
    let high = |s: &str, size, weight| if s.is_empty() { 0.0 } else { sh.measure(s, size, weight, Some(w)).1.ceil() + 1.0 };
    let title = rect(0.0, 0.0, w, high(&n.title, 15.0, 600));
    let gap = if title.h > 0.0 && !n.body.is_empty() { 6.0 } else { 0.0 };
    let body = rect(0.0, title.h + gap, w, high(&n.body, 13.5, 400));
    (title, body, body.bottom())
}
/// Is there somebody to go to? A message of our own has nobody behind it.
fn leads(n: &Note) -> bool {
    n.click.is_some() || n.tray.is_some() || !n.aumid.is_empty()
}
pub fn message_size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let Some(t) = &st.message else { return (WIDE, 2.0 * PAD + HEAD) };
    let w = WIDE.min(ctx.w - 24.0);
    let words = column(sh, &t.note, w - 2.0 * PAD).2.min(LONG);
    let foot = if leads(&t.note) || t.note.id != 0 || extra(sh, t).is_some() { 18.0 + FOOT } else { 0.0 };
    (w, (PAD + HEAD + 14.0 + words + foot + PAD - 4.0).min(ctx.h - 24.0))
}
pub fn message(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.message else { return };
    let n = &t.note;
    let mut a = ui.p.area().inset(PAD, PAD);
    a.h += 4.0;
    let mut head = a.cut_top(HEAD);
    ui.icon_button(rect(head.right() - 26.0, head.y - 4.0, 30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(34.0);
    face(ui, t, head.cut_left(36.0));
    head.cut_left(13.0);
    ui.headline(&n.app, n.source.as_deref(), rect(head.x, head.y + 1.0, head.w, 20.0), 13.5);
    ui.text(&super::home::ago(st, n.at), rect(head.x, head.y + 21.0, head.w, 17.0), 12.0, 400, c.faint);
    a.cut_top(14.0);
    let extra = extra(ui.p.shared(), t);
    if leads(n) || n.id != 0 || extra.is_some() {
        let mut foot = a.cut_bottom(FOOT);
        a.cut_bottom(18.0);
        if leads(n) {
            let label = tr("Open");
            let w = (ui.p.measure(label, 13.0, 600) + 36.0).max(92.0);
            ui.button(foot.cut_right(w), None, label, Kind::Primary, Act::NoteFollow);
            foot.cut_right(6.0);
        }
        if let Some((label, name, act, w)) = extra {
            ui.button(foot.cut_right(w), None, &label, Kind::Normal, act).label = name.into();
            foot.cut_right(6.0);
        }
        if n.id != 0 {
            let label = tr("Remove");
            let w = ui.p.measure(label, 13.0, 600) + 26.0;
            // The words, not the invisible button, line up with what is above.
            foot.x -= 13.0;
            ui.button(foot.cut_left(w), None, label, Kind::Quiet, Act::NoteDismiss(n.id));
        }
    }
    let h = column(ui.p.shared(), n, a.w).2;
    ui.out.body = Some((a, h));
}
pub fn message_body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.message else { return };
    let (title, body, _) = column(ui.p.shared(), &t.note, ui.p.area().w);
    ui.p.text(&t.note.title, title, TextStyle { size: 15.0, weight: 600, align: Align::Left, color: c.text, wrap: true });
    ui.p.text(&t.note.body, body, TextStyle { size: 13.5, weight: 400, align: Align::Left, color: c.text, wrap: true });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use std::time::{Duration, Instant};

    fn told_by(id: u32, aumid: &str, body: &str, to: To) -> Toast {
        let note = Note { id, app: "Mail".into(), aumid: aumid.into(), title: "Hi".into(), body: body.into(), at: 0, face: None, click: None, source: None, tray: None, asks: false };
        Toast { note, until: Instant::now() + Duration::from_secs(60), to }
    }
    fn name(a: &Act) -> String {
        match a {
            Act::NoteRead(id) => format!("read {id}"),
            Act::NoteOpen(id) => format!("open {id}"),
            Act::NoteDismiss(id) => format!("remove {id}"),
            Act::Agent(id) => format!("agent {id}"),
            Act::NoteFollow => "follow".into(),
            Act::Close => "close".into(),
            _ => "another".into(),
        }
    }
    #[test]
    fn a_click_in_the_pill_shows_all_of_it_first() {
        assert_eq!(name(&told(&told_by(7, "Some.App", "", To::Sender)).1), name(&Act::NoteRead(7)));
        assert_eq!(name(&told(&told_by(0, "", "", To::Event(None))).1), name(&Act::NoteRead(0)));
        // These say no more than the pill does, or lead to where the rest is.
        assert_eq!(name(&told(&told_by(0, "Some.App", "", To::Flash)).1), name(&Act::NoteOpen(0)));
        assert_eq!(name(&told(&told_by(0, "", "", To::Thread("a".into()))).1), name(&Act::Agent("a".into())));
        // The card in the corner has room for the words.
        assert_eq!(name(&whole(&told_by(7, "Some.App", "", To::Sender)).1), name(&Act::NoteOpen(7)));
    }
    #[test]
    fn a_message_has_room_for_all_its_words() {
        let easel = Easel::new();
        let (ctx, mut st) = (screen(1080.0), state());
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let mut show = |t: Toast| {
            st.message = Some(t);
            let size = message_size(&st, &sh, ctx);
            let out = easel.draw(&st, ctx, size, message);
            let acts: Vec<_> = out.spots.iter().map(|s| name(&s.act)).collect();
            (size.1, out.body.unwrap(), acts)
        };
        let (low, (list, total), acts) = show(told_by(7, "Some.App", "Short", To::Sender));
        assert!(total <= list.h + 0.5, "{total} in {}", list.h);
        assert!(acts.contains(&name(&Act::NoteFollow)) && acts.contains(&name(&Act::NoteDismiss(7))) && acts.contains(&name(&Act::Close)));
        let (high, (list, total), _) = show(told_by(7, "Some.App", &"many words ".repeat(400), To::Sender));
        assert!(high > low && high < ctx.h && total > list.h, "it scrolls");
        // Nobody is behind a message of our own, and it is in no list.
        let (_, (list, total), acts) = show(told_by(0, "", "Short", To::Sender));
        assert!(acts == [name(&Act::Close)] && total <= list.h + 0.5);
    }
}
