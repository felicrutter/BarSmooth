//! Where the islands of one screen go.
use crate::state::{Pill, State, What};
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{AtRest, Bar, ChangesAt, Corner, Edge, Island, Zone};
use smooth_core::layout::{fit_apps, grow, make_room, rows, Item, Placed, Seat};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
/// How far panels stay from the edges of the screen at least.
const MARGIN: f32 = 8.0;
/// How far the windows stay from the bar. One that is right at the edge of the screen touches them too.
fn air(st: &State) -> f32 {
    st.cfg.bar.distance.min(4.0)
}
/// How deep the strip is that is kept free for the bar.
pub fn strip(st: &State) -> f32 {
    st.cfg.bar.distance + bar::PILL_H + air(st)
}

/// Are there apps the bar of a screen has no room for?
pub fn more_apps(st: &State, sh: &Shared, mut ctx: Ctx) -> bool {
    islands(st, sh, &mut ctx, None);
    st.tasks_on(ctx.monitor).len() > ctx.apps
}
/// How far the islands move towards the edge to lie in the middle of the strip, when that is one piece of glass.
pub fn sink(st: &State) -> f32 {
    ((st.cfg.bar.distance - air(st)) / 2.0).round()
}

/// Whether the islands go from right to left, as the taskbar of Windows does in such a language. An upright bar stays on the
/// side where the user has put it.
pub fn mirrored(st: &State) -> bool {
    st.rtl && !st.cfg.bar.edge.upright()
}

/// Which end of the bar an island is at. In packed rows none is at an end.
fn zone(st: &State, i: Island) -> Option<Zone> {
    st.cfg.bar.zone(i).map(|z| if st.cfg.bar.packed { Zone::Middle } else { z })
}

/// Places in units of the interface, on a screen of `w`×`h` such units, in the order one reads, or from top to bottom. Fills
/// in `ctx.apps`. `grown`: an island that has turned into a panel of that size; the others make room for it. Beside an
/// upright bar there is room enough without that.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    for cell in [&st.cramped, &st.inward] {
        if cell.get() == Some(ctx.monitor) {
            cell.set(None);
        }
    }
    let mut places = lay_out(st, sh, ctx, grown);
    // Next to the pill there may be no room on the bar's line, as between islands or at the edge of the screen. Then it is
    // told inside the pill, at the end that was chosen, rather than anywhere away from it.
    let side = st.changes_at();
    if matches!(side, ChangesAt::Left | ChangesAt::Right) && !st.cfg.bar.edge.upright() && st.apart(ctx.monitor, false).is_some() {
        if let Some(pill) = places.iter().find(|p| p.0 == Island::Pill).map(|p| p.1) {
            if next_to_pill(st, *ctx, &places, pill, bar::moment_size(st, sh), side == ChangesAt::Right).is_none() {
                st.inward.set(Some(ctx.monitor));
                places = lay_out(st, sh, ctx, grown);
            }
        }
    }
    // Nobody makes room for what has just changed inside the pill, for a moment only: it grows into the free part of its
    // place and towards the next island, as far as there is room. A row that would move over for it, as in the middle, or
    // lose an island or an app, stays as it is, and the pill says it itself.
    if st.inside(ctx.monitor).is_none() {
        return places;
    }
    let apps = ctx.apps;
    st.cramped.set(Some(ctx.monitor));
    let rest = lay_out(st, sh, ctx, grown);
    let others = |v: &[(Island, Rect)]| v.iter().filter(|p| p.0 != Island::Pill).copied().collect::<Vec<_>>();
    if (others(&places), apps) != (others(&rest), ctx.apps) {
        return rest;
    }
    st.cramped.set(None);
    ctx.apps = apps;
    places
}
fn lay_out(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let bar = &st.cfg.bar;
    let (edge, margin) = (bar.edge, bar.distance);
    let (width, grown) = (edge.turn((ctx.w, ctx.h)).0, grown.filter(|_| !edge.upright()));
    let order: Vec<_> = st.islands_on(ctx.monitor).collect();
    let at = |i: Island| order.iter().position(|o| *o == i).unwrap_or(0);
    let from_pill = |i: Island| at(i).abs_diff(at(Island::Pill));
    let long = |ctx: Ctx, i: Island| match i {
        Island::Pill if edge.upright() => bar::pill_slot(st, sh),
        _ => edge.turn(bar::size(st, sh, ctx, i)).0,
    };
    // At an end of the bar the pill has a place of one size. It grows and shrinks in there, and is out of sight in there too.
    let pill = long(*ctx, Island::Pill);
    let kept = bar::pill_kept(st, *ctx).map(|w| w.max(pill));
    let mut items: Vec<_> = order
        .iter()
        .map(|i| Item {
            kind: *i,
            w: match i {
                Island::Apps => 0.0,
                Island::Pill => kept.unwrap_or(pill),
                i => long(*ctx, *i),
            },
            tight: false,
        })
        .collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Plugin(_)) || i.w > 0.0);
    // A panel that grows out of the pill brings it back while it is open.
    let away = (st.pill_away(ctx.monitor) && grown.is_none_or(|g| g.0 != Island::Pill)) || tells_beside(st, ctx.monitor);
    if away && kept.is_none() {
        items.retain(|i| i.kind != Island::Pill);
    }
    // The apps take what the others leave.
    let always = if bar.recycle_bin { 2.0 } else { 1.0 } * bar::SLOT;
    let owner = grown.map(|(i, _)| i);
    let (n, titles) = (st.tasks_on(ctx.monitor).len(), bar::titles(st, *ctx).1);
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + always, width - margin * 2.0 - others - titles);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first. What only is to be
        // clicked goes after all that is to be read.
        let rank = |i: Island| (!matches!(i, Island::Tray | Island::Desktops | Island::ShowDesktop), from_pill(i));
        // Keep the island showing an open panel even if its button would no longer fit.
        let Some(out) = items.iter().map(|i| i.kind).filter(|i| !i.fixed() && Some(*i) != owner).max_by_key(|i| rank(*i)) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = long(*ctx, Island::Apps);
    }
    for n in 1..items.len() {
        items[n].tight = one_piece(st, items[n - 1].kind, items[n].kind);
    }
    let [left, middle, right] = Bar::ZONES.map(|z| items.iter().filter(|i| bar.zone(i.kind) == Some(z)).copied().collect::<Vec<_>>());
    let mut placed = rows([&left, &middle, &right], width, GAP, margin, bar.packed);
    if kept.is_some() {
        if let Some(n) = placed.iter().position(|p| p.kind == Island::Pill) {
            // It stays at its end, and the free part of its place is towards the middle, or away from what is one piece with it.
            // Between two of them it takes all of its place. Whatever it says, nobody else moves.
            let (before, after) = (placed[n].tight, placed.get(n + 1).is_some_and(|p| p.tight));
            if !(before && after) {
                let at_the_end = if zone(st, Island::Pill) == Some(Zone::Right) { !before } else { after };
                placed[n].x += if at_the_end { placed[n].w - pill } else { 0.0 };
                placed[n].w = pill;
            }
        }
        placed.retain(|p| p.kind != Island::Pill || !away);
        for n in 0..placed.len() {
            placed[n].tight = n > 0 && one_piece(st, placed[n - 1].kind, placed[n].kind);
        }
    }
    if let Some((i, s)) = grown {
        // A panel stays over its island. At an end of the bar it opens towards the middle, and next to the pill away from that.
        let hold = match zone(st, i) {
            Some(Zone::Left) => 0.0,
            Some(Zone::Right) => 1.0,
            _ if zone(st, Island::Pill) != Some(Zone::Middle) => 0.5,
            _ => match at(i).cmp(&at(Island::Pill)) {
                Ordering::Less => 1.0,
                Ordering::Equal => 0.5,
                Ordering::Greater => 0.0,
            },
        };
        placed = grow(&placed, i, s.0, hold, width, GAP, margin);
    }
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let deep = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill && !edge.upright() => bar::pill_height(st, ctx.monitor),
            _ => rest,
        };
        // Panels grow away from the edge.
        (p.kind, edge.place((ctx.w, ctx.h), Seat { at: p.x, len: p.w, off: margin + (bar::PILL_H - rest) / 2.0, deep }))
    };
    let mut out: Vec<_> = placed.into_iter().map(place).collect();
    if edge.upright() && !st.pill_away(ctx.monitor) {
        lay_pill(st, sh, *ctx, &mut out);
    }
    if mirrored(st) {
        // Up to here all counts from where the bar begins, which is the right end.
        out.iter_mut().for_each(|p| p.1 = p.1.mirror(ctx.w));
    }
    out
}
/// Whether two neighbours are one piece. The pill of an upright bar lies across it, so it is always on its own there.
fn one_piece(st: &State, a: Island, b: Island) -> bool {
    st.cfg.bar.together(a, b) && !(st.cfg.bar.edge.upright() && (a == Island::Pill || b == Island::Pill))
}
/// The pieces that several islands of a screen make up, and where they are. `open`: one that is a panel now and stands alone.
pub fn pieces(st: &State, places: &[(Island, Rect)], open: Option<Island>) -> Vec<(Vec<Island>, Rect)> {
    let alone = |i: Island| Some(i) == open;
    let runs = places.chunk_by(|a, b| !alone(a.0) && !alone(b.0) && one_piece(st, a.0, b.0)).filter(|r| r.len() > 1);
    runs.map(|r| (r.iter().map(|p| p.0).collect(), r[1..].iter().fold(r[0].1, |all, p| around(all, p.1)))).collect()
}
/// The smallest place that has both in it.
pub fn around(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}
/// Whether the pill tells something next to an upright bar that has no place for it at rest.
fn tells_beside(st: &State, monitor: isize) -> bool {
    st.cfg.pill.at_rest == AtRest::Nothing && st.pill_rest() == Pill::Idle && st.pill_lies(monitor)
}
/// The pill of an upright bar reaches over the windows as far as it needs to, around its place in the column. So nothing
/// that it tells moves the others.
fn lay_pill(st: &State, sh: &Shared, ctx: Ctx, all: &mut Vec<(Island, Rect)>) {
    let (edge, screen, margin) = (st.cfg.bar.edge, (ctx.w, ctx.h), st.cfg.bar.distance);
    let (len, deep) = edge.turn(bar::size(st, sh, ctx, Island::Pill));
    match all.iter_mut().find(|p| p.0 == Island::Pill) {
        Some((_, r)) => {
            let most = (edge.turn(screen).0 - margin - len).max(margin);
            let at = (edge.seat(screen, *r).middle() - len / 2.0).round().clamp(margin, most);
            *r = edge.place(screen, Seat { at, len, off: margin, deep });
        }
        None if tells_beside(st, ctx.monitor) => all.push((Island::Pill, edge.place(screen, Seat { at: alone(st, ctx, len), len, off: strip(st), deep }))),
        None => {}
    }
}

/// How far from the edge a floating panel starts. Keeps the whole row clear, even when a notification makes the pill taller.
fn inset(st: &State, monitor: isize) -> f32 {
    let pill = if st.cfg.bar.edge.upright() { bar::PILL_H } else { bar::pill_height(st, monitor) };
    st.cfg.bar.distance + pill + if st.cfg.bar.magnify { 16.0 } else { 10.0 }
}
/// How tall a panel of an island can be.
pub fn room(st: &State, ctx: Ctx) -> f32 {
    // Beside an upright bar it has all of the height.
    let over_the_bar = st.cfg.bar.pill_floats() && !st.cfg.bar.edge.upright();
    ctx.h - if over_the_bar { inset(st, ctx.monitor) + MARGIN } else { 24.0 }
}
/// The same island expands in place or anchors the floating widget.
pub fn widget_owner(what: &What) -> Option<Island> {
    match what {
        What::Weather | What::Calendar => Some(Island::Status),
        // More apps belongs to the overflow button. Keep the app icons available.
        What::Widget(i) if *i != Island::Apps => Some(*i),
        _ => None,
    }
}
/// Opening one panel closes the one before, which can move its island.
pub fn anchored(what: &What, from: Rect, places: &[(Island, Rect)]) -> Rect {
    let Some(island) = widget_owner(what) else { return from };
    places.iter().find(|p| p.0 == island).map_or(from, |p| p.1)
}

/// Islands that are switched on and find no room on a screen.
pub fn no_room(st: &State, sh: &Shared, mut ctx: Ctx) -> Vec<Island> {
    let there = islands(st, sh, &mut ctx, None);
    let empty_tray = st.cfg.bar.edge.turn(bar::size(st, sh, ctx, Island::Tray)).0 == 0.0;
    let idle_pill = st.pill_away(ctx.monitor);
    // A card with nothing to say has no place either.
    let empty_card = |i: Island| matches!(i, Island::Plugin(_)) && st.cfg.bar.edge.turn(bar::size(st, sh, ctx, i)).0 == 0.0;
    smooth_core::layout::missing_islands(st.islands_on(ctx.monitor).filter(|i| !empty_card(*i)), |i| there.iter().any(|t| t.0 == i), empty_tray, idle_pill)
}
/// Where along the bar a pill of that length goes when it comes out without the others: into the middle, or to its end.
pub fn alone(st: &State, ctx: Ctx, len: f32) -> f32 {
    let whole = st.cfg.bar.edge.turn((ctx.w, ctx.h)).0;
    let far = (whole - st.cfg.bar.distance - len).floor();
    match zone(st, Island::Pill) {
        Some(Zone::Left) => {
            if mirrored(st) {
                far
            } else {
                st.cfg.bar.distance
            }
        }
        Some(Zone::Right) => {
            if mirrored(st) {
                st.cfg.bar.distance
            } else {
                far
            }
        }
        _ => ((whole - len) / 2.0).round(),
    }
}
/// Keep an open panel where it is although its row has become wider or narrower.
pub fn hold(st: &State, ctx: Ctx, places: &mut Vec<(Island, Rect)>, i: Island, x: f32) {
    // From where the row begins, and back again.
    let from = |x: f32, w: f32| if mirrored(st) { ctx.w - x - w } else { x };
    let Some(dx) = places.iter().find(|p| p.0 == i).map(|p| from(x, p.1.w) - from(p.1.x, p.1.w)).filter(|dx| *dx != 0.0) else { return };
    let mut row: Vec<_> = places.iter().map(|(k, r)| Placed { kind: *k, x: from(r.x, r.w) + if zone(st, *k) == zone(st, i) { dx } else { 0.0 }, w: r.w, tight: false }).collect();
    for n in 1..row.len() {
        row[n].tight = one_piece(st, row[n - 1].kind, row[n].kind);
    }
    let Some(panel) = row.iter().find(|p| p.kind == i) else { return };
    let row = make_room(&row, *panel, ctx.w, GAP, st.cfg.bar.distance);
    places.retain_mut(|(k, r)| row.iter().find(|p| p.kind == *k).map(|p| r.x = from(p.x, r.w)).is_some());
}

/// As close to that place as the edges of the screen allow.
fn within(ctx: Ctx, r: Rect) -> Rect {
    let near = |at: f32, room: f32| at.clamp(MARGIN, (room - MARGIN).max(MARGIN));
    rect(near(r.x, ctx.w - r.w), near(r.y, ctx.h - r.h), r.w, r.h)
}
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    popover_at(st, ctx, from.center_point(), size)
}
/// A floating panel centred on the screen along the bar.
pub fn popover_middle(st: &State, ctx: Ctx, size: (f32, f32)) -> Rect {
    popover_at(st, ctx, (ctx.w / 2.0, ctx.h / 2.0), size)
}
fn popover_at(st: &State, ctx: Ctx, from: (f32, f32), size: (f32, f32)) -> Rect {
    let (edge, inset) = (st.cfg.bar.edge, inset(st, ctx.monitor));
    let ((width, height), (len, deep)) = (edge.turn((ctx.w, ctx.h)), edge.turn(size));
    let len = len.min((width - 2.0 * MARGIN).max(1.0));
    let deep = deep.min((height - inset - MARGIN).max(1.0));
    let at = (edge.turn(from).0 - len / 2.0).clamp(MARGIN, (width - len - MARGIN).max(MARGIN));
    edge.place((ctx.w, ctx.h), Seat { at, len, off: inset, deep })
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let (edge, screen) = (st.cfg.bar.edge, (ctx.w, ctx.h));
    let (from, (len, deep)) = (edge.seat(screen, from), edge.turn(s));
    let off = from.far().max(st.cfg.bar.distance + bar::PILL_H - 3.0) + gap;
    within(ctx, edge.place(screen, Seat { at: from.middle() - len / 2.0, len, off, deep }))
}
/// What has just changed, told over the pill, on the side where its panels open. A bar without the pill has it where the
/// pill would come out alone.
pub fn beside_pill(st: &State, ctx: Ctx, pill: Option<Rect>, s: (f32, f32)) -> Rect {
    let (edge, screen) = (st.cfg.bar.edge, (ctx.w, ctx.h));
    let len = edge.turn(s).0;
    let pill = pill.unwrap_or_else(|| edge.place(screen, Seat { at: alone(st, ctx, len), len, off: st.cfg.bar.distance, deep: bar::PILL_H }));
    above(st, ctx, pill, s, 10.0)
}
/// Where the panel of its own that tells what has just changed goes among the islands of a screen, and in which place it
/// ended up. Next to the pill it is on the bar's line, on the side that was chosen, else on the other one if that one has
/// room, else over the pill. A bar without the pill has it over the place where the pill would come out alone.
pub fn moment_at(st: &State, ctx: Ctx, places: &[(Island, Rect)], s: (f32, f32)) -> (ChangesAt, Rect) {
    let pill = places.iter().find(|p| p.0 == Island::Pill).map(|p| p.1);
    let sides = match st.changes_at() {
        ChangesAt::Middle => return (ChangesAt::Middle, against_the_middle(st, ctx, s)),
        ChangesAt::Left => [ChangesAt::Left, ChangesAt::Right],
        ChangesAt::Right => [ChangesAt::Right, ChangesAt::Left],
        _ => [ChangesAt::Above; 2],
    };
    let beside = |side: ChangesAt| next_to_pill(st, ctx, places, pill?, s, side == ChangesAt::Right);
    sides.into_iter().filter(|s| *s != ChangesAt::Above).find_map(|side| Some((side, beside(side)?))).unwrap_or_else(|| (ChangesAt::Above, beside_pill(st, ctx, pill, s)))
}
/// On the bar's line beside the pill, as far from it as the islands are from each other: before it, or `after` it. Only if
/// it is all on the screen and lies on no other island.
fn next_to_pill(st: &State, ctx: Ctx, places: &[(Island, Rect)], pill: Rect, s: (f32, f32), after: bool) -> Option<Rect> {
    let (edge, screen) = (st.cfg.bar.edge, (ctx.w, ctx.h));
    let (p, (len, deep)) = (edge.seat(screen, pill), edge.turn(s));
    let at = if after { p.end() + GAP } else { p.at - GAP - len };
    let r = edge.place(screen, Seat { at, len, off: p.off, deep });
    // Not up against another island either.
    let wide = edge.place(screen, Seat { at: at - GAP / 2.0, len: len + GAP, off: p.off, deep });
    let free = places.iter().filter(|o| o.0 != Island::Pill).all(|o| !overlap(wide, o.1));
    (at >= MARGIN && at + len <= edge.turn(screen).0 - MARGIN && free).then_some(r)
}
fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}
/// In the middle of the screen against the bar, as far from it as panels are from the pill, as Windows tells the volume.
fn against_the_middle(st: &State, ctx: Ctx, s: (f32, f32)) -> Rect {
    let (edge, screen) = (st.cfg.bar.edge, (ctx.w, ctx.h));
    let len = edge.turn(s).0;
    let bar = edge.place(screen, Seat { at: ((edge.turn(screen).0 - len) / 2.0).round(), len, off: st.cfg.bar.distance, deep: bar::PILL_H });
    above(st, ctx, bar, s, 10.0)
}
/// A menu at a point: beside the pointer, where one reads on, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let (edge, screen) = (st.cfg.bar.edge, (ctx.w, ctx.h));
    let point = edge.seat(screen, rect(x, y, 0.0, 0.0));
    if point.off < strip(st) {
        return above(st, ctx, edge.place(screen, Seat { off: strip(st), ..point }), s, 4.0);
    }
    within(ctx, rect(if st.rtl { x - s.0 } else { x }, if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y }, s.0, s.1))
}
/// The same place on an island that slides back because the panel next to it closes.
pub fn follow_island(edge: Edge, at: (f32, f32), was: Rect, is: Rect) -> (f32, f32) {
    let ((x, y), (was, is), (len, _)) = (edge.turn(at), (edge.turn((was.x, was.y)).0, edge.turn((is.x, is.y)).0), edge.turn((is.w, is.h)));
    edge.turn((is + (x - was).clamp(0.0, len), y))
}
/// A corner of the screen, clear of the bar.
pub fn corner(st: &State, ctx: Ctx, c: Corner, s: (f32, f32)) -> Rect {
    let left = matches!(c, Corner::TopLeft | Corner::BottomLeft);
    let top = matches!(c, Corner::TopLeft | Corner::TopRight);
    let far = |edge: Edge| if st.cfg.bar.edge == edge { strip(st) + MARGIN } else { MARGIN };
    let x = if left { far(Edge::Left) } else { ctx.w - s.0 - far(Edge::Right) };
    rect(x, if top { far(Edge::Top) } else { ctx.h - s.1 - far(Edge::Bottom) }, s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    use smooth_core::config::DiskShows;
    use smooth_platform::power::Battery;
    use smooth_platform::stats::{Disk, Stats};
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    /// All of it, and not at the very edge.
    fn on_screen(ctx: Ctx, r: Rect) -> bool {
        r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() <= ctx.h - MARGIN
    }
    fn apart(a: Rect, b: Rect) -> bool {
        a.x >= b.right() || b.x >= a.right() || a.y >= b.bottom() || b.y >= a.bottom()
    }
    #[test]
    fn the_pill_can_rest_in_other_ways() {
        use smooth_core::config::AtRest;
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let width = |st: &State| bar::size(st, &sh, ctx, Island::Pill).0;
        let greeting = width(&st);
        // Without words of one's own it still greets, and long ones end somewhere.
        st.cfg.pill.at_rest = AtRest::Words;
        assert_eq!(width(&st), greeting);
        st.cfg.pill.words = "Hi".into();
        assert!(width(&st) < greeting);
        st.cfg.pill.words = "word ".repeat(200);
        assert!(width(&st) < 400.0);
        // Until there is a forecast, the date.
        st.cfg.pill.at_rest = AtRest::Date;
        let date = width(&st);
        st.cfg.pill.at_rest = AtRest::Weather;
        assert_eq!(width(&st), date);
        st.cfg.pill.at_rest = AtRest::Dot;
        assert_eq!(width(&st), bar::PILL_H);

        st.cfg.pill.at_rest = AtRest::Nothing;
        let mut shown = |st: &State, grown| islands(st, &sh, &mut ctx, grown).iter().any(|i| i.0 == Island::Pill);
        assert!(!shown(&st, None));
        assert!(!shown(&st, Some((Island::Status, (384.0, 500.0)))));
        assert!(shown(&st, Some((Island::Pill, (456.0, 700.0)))));
        st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
        assert!(shown(&st, None));
    }
    #[test]
    fn from_right_to_left_the_bar_begins_on_the_right() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.arrange(smooth_core::config::Layout::Windows);
        let pill = Some((Island::Pill, (456.0, 700.0)));
        for edge in Edge::ALL.iter().copied() {
            st.cfg.bar.edge = edge;
            for grown in [None, pill] {
                st.rtl = false;
                let there = islands(&st, &sh, &mut ctx, grown);
                let alone_there = alone(&st, ctx, 100.0);
                st.rtl = true;
                let here = islands(&st, &sh, &mut ctx, grown);
                assert_eq!(here.len(), there.len());
                for ((i, a), (k, b)) in here.iter().zip(&there) {
                    // An upright bar stays where it is.
                    let b = if edge.upright() { *b } else { b.mirror(ctx.w) };
                    assert!(i == k && (a.x - b.x).abs() < 0.01 && (a.y, a.w, a.h) == (b.y, b.w, b.h), "{edge:?} {i:?}: {a:?} {b:?}");
                }
                let end = if edge.upright() { alone_there } else { ctx.w - alone_there - 100.0 };
                assert!((alone(&st, ctx, 100.0) - end).abs() <= 1.0, "{edge:?}");
            }
        }
        // A panel that is open stays although its row changes.
        st.cfg.bar.edge = Edge::Bottom;
        let mut places = islands(&st, &sh, &mut ctx, pill);
        let at = |all: &[(Island, Rect)]| all.iter().find(|p| p.0 == Island::Pill).unwrap().1.x;
        let x = at(&places) - 30.0;
        hold(&st, ctx, &mut places, Island::Pill, x);
        assert!((at(&places) - x).abs() < 0.01);
        assert!(places.iter().all(|a| places.iter().all(|b| a.0 == b.0 || apart(a.1, b.1))));
        // A menu opens to the left of the pointer, and still fits.
        assert_eq!(super::at(&st, ctx, 900.0, 400.0, (200.0, 300.0)), rect(700.0, 400.0, 200.0, 300.0));
        assert!(on_screen(ctx, super::at(&st, ctx, 60.0, 400.0, (200.0, 300.0))));
    }
    #[test]
    fn a_card_in_a_corner_is_clear_of_the_bar() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        for edge in Edge::ALL.iter().copied() {
            st.cfg.bar.edge = edge;
            for c in [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight] {
                let r = corner(&st, ctx, c, (360.0, 90.0));
                assert!(on_screen(ctx, r) && edge.seat((ctx.w, ctx.h), r).off >= strip(&st) + MARGIN, "{edge:?} {c:?} {r:?}");
            }
        }
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        // A program can give the same number to all of its icons, one window each: one pin shows them all.
        let one = bar::size(&st, &sh, ctx, Island::Tray).0;
        st.tray.push(st.tray[0].clone());
        assert!(bar::size(&st, &sh, ctx, Island::Tray).0 > one);
        st.tray.pop();
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
        // The arrow has the rest: what has no room and what is not pinned, but nothing that is hidden.
        st.cfg.bar.tray_arrow = true;
        st.cfg.bar.toggle_tray_pin("app:chat:2");
        let others = bar::other_tray(&st, ctx);
        assert!(!others.contains(&0) && others.contains(&1) && others.contains(&29));
        st.cfg.bar.tray_pins.clear();
        assert_eq!(bar::other_tray(&st, ctx).len(), 30);
        assert!(bar::size(&st, &sh, ctx, Island::Tray).0 > 0.0);
        for i in 1..=30 {
            st.cfg.bar.toggle_tray_hidden(&format!("app:chat:{i}"));
        }
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_every_edge() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for (edge, distance) in Edge::ALL.iter().flat_map(|e| [(*e, 0.0), (*e, 8.0), (*e, 24.0)]) {
                (st.cfg.bar.edge, st.cfg.bar.distance) = (edge, distance);
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(on_screen(ctx, r), "{r:?} on {w}x{h}");
                        let seat = |r: Rect| edge.seat((w, h), r);
                        assert!(row.iter().all(|(_, island)| seat(r).off >= seat(*island).far() + 9.99), "{edge:?}: {r:?} {row:?}");
                        // Next to its island, as far as the ends of the screen allow.
                        let (panel, island) = (seat(r), seat(*from));
                        let end = edge.turn((w, h)).0 - MARGIN;
                        assert!((panel.middle() - island.middle()).abs() < 0.01 || panel.at == MARGIN || (panel.end() - end).abs() < 0.01, "{edge:?}: {r:?} {from:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.put(Island::ShowDesktop, Some(Zone::Right));
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Without room to stand apart it follows the others.
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    /// Start and the apps on the left, what tells something on the right, the pill in between.
    fn spread(st: &mut State) {
        st.cfg.bar.order = vec![Island::Pill];
        st.cfg.bar.left = vec![Island::Apps];
        st.cfg.bar.right = vec![Island::Disk, Island::Memory, Island::Cpu, Island::Status, Island::ShowDesktop];
        st.tasks = (0..12).map(|i| smooth_core::tasks::Task { id: i.to_string(), pinned: true, ..Default::default() }).collect();
    }
    #[test]
    fn islands_keep_to_their_ends_on_every_screen() {
        let sh = shared();
        for (w, h) in [(2560.0, 1440.0), (1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (960.0, 540.0), (720.0, 1280.0)] {
            for edge in Edge::ALL.iter().copied() {
                let (mut ctx, mut st) = screen(w, h);
                spread(&mut st);
                st.cfg.bar.edge = edge;
                for grown in [None, Some((Island::Status, (384.0, 500.0))), Some((Island::Pill, (456.0, 500.0))), Some((Island::Apps, (600.0, 500.0)))] {
                    let v = islands(&st, &sh, &mut ctx, grown);
                    let (seat, whole) = (|n: usize| edge.seat((w, h), v[n].1), edge.turn((w, h)).0);
                    let all: Vec<_> = (0..v.len()).map(seat).collect();
                    assert!(all.windows(2).all(|p| p[0].end() + GAP <= p[1].at + 0.01), "{edge:?}: {v:?} on {w}");
                    assert!(all.iter().all(|s| s.at >= MARGIN && s.end() <= whole - MARGIN) && v.iter().all(|(_, r)| r.y >= 0.0 && r.bottom() <= h), "{edge:?}: {v:?} on {w}");
                    if grown.is_none() || edge.upright() {
                        assert_eq!((v[0].0, all[0].at), (Island::Apps, MARGIN));
                        assert_eq!(all.last().unwrap().end(), whole - MARGIN);
                        for must in [Island::Pill, Island::Status, Island::Apps] {
                            assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
                        }
                    }
                }
                // Here is room enough, so the pill is in the middle and a panel at one end moves nobody.
                if edge.turn((w, h)).0 >= 1440.0 {
                    let rest = islands(&st, &sh, &mut ctx, None);
                    let middle = edge.turn(rest[1].1.center_point()).0;
                    assert!((middle - edge.turn((w, h)).0 / 2.0).abs() <= 1.0, "{edge:?}: {rest:?}");
                    let open = islands(&st, &sh, &mut ctx, Some((Island::Status, (384.0, 500.0))));
                    assert_eq!(open[..2], rest[..2]);
                }
            }
        }
    }
    #[test]
    fn islands_keep_together_on_every_screen() {
        let sh = shared();
        for (w, h) in [(2560.0, 1440.0), (1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (960.0, 540.0), (720.0, 1280.0)] {
            for edge in Edge::ALL.iter().copied() {
                let (mut ctx, mut st) = screen(w, h);
                spread(&mut st);
                (st.cfg.bar.edge, st.cfg.bar.packed) = (edge, true);
                let whole = edge.turn((w, h)).0;
                let seats = |v: &[(Island, Rect)]| v.iter().map(|p| edge.seat((w, h), p.1)).collect::<Vec<_>>();
                let rest = islands(&st, &sh, &mut ctx, None);
                let all = seats(&rest);
                // The pill of an upright bar lies in its place and may be shorter than that.
                let even = |p: &[Seat]| (p[1].at - p[0].end() - GAP).abs() < 0.01;
                assert!(edge.upright() || all.windows(2).all(even), "{edge:?}: {rest:?} on {w}");
                assert!(all.windows(2).all(|p| p[0].end() + GAP <= p[1].at + 0.01), "{edge:?}: {rest:?} on {w}");
                assert!((all[0].at - (whole - all.last().unwrap().end())).abs() <= 1.0 && all[0].at >= MARGIN, "{edge:?}: {rest:?} on {w}");
                // The same islands find room as without it.
                st.cfg.bar.packed = false;
                assert!(islands(&st, &sh, &mut ctx, None).iter().map(|p| p.0).eq(rest.iter().map(|p| p.0)));
                st.cfg.bar.packed = true;
                // The pill comes out alone where the row is, and a panel stays over its island if there is room.
                assert_eq!(alone(&st, ctx, 100.0), ((whole - 100.0) / 2.0).round());
                for (i, s) in [(Island::Status, (384.0, 500.0)), (Island::Pill, (456.0, 500.0)), (Island::Apps, (600.0, 500.0))] {
                    let v = islands(&st, &sh, &mut ctx, Some((i, s)));
                    let open = seats(&v);
                    assert!(open.windows(2).all(|p| p[0].end() + GAP <= p[1].at + 0.01), "{edge:?}: {v:?} on {w}");
                    assert!(open.iter().all(|s| s.at >= MARGIN && s.end() <= whole - MARGIN), "{edge:?}: {v:?} on {w}");
                    if whole >= 1920.0 && !edge.upright() {
                        let pill = |v: &[(Island, Rect)]| v.iter().find(|p| p.0 == Island::Pill).unwrap().1.cx();
                        assert!((pill(&v) - pill(&rest)).abs() <= 1.0, "{i:?} moves the pill: {v:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn what_is_one_piece_lies_without_a_gap_on_every_edge() {
        use Island::*;
        let sh = shared();
        for (w, h) in [(2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for (edge, language) in Edge::ALL.iter().flat_map(|e| [(*e, "en"), (*e, "ar")]) {
                let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language, accent: None };
                let (mut ctx, mut st) = (screen(w, h).0, State::new(Default::default(), look));
                spread(&mut st);
                st.cfg.bar.edge = edge;
                // Few enough for all of it to find room.
                st.tasks.truncate(4);
                (st.cfg.bar.order, st.cfg.bar.left, st.cfg.bar.right) = (vec![Apps, Status], vec![], vec![Memory, Pill, ShowDesktop]);
                let apart = islands(&st, &sh, &mut ctx, None);
                assert!(pieces(&st, &apart, None).is_empty());
                st.cfg.bar.join(Status, Apps, Some(Apps));
                st.cfg.bar.join(Memory, Pill, None);
                let v = islands(&st, &sh, &mut ctx, None);
                let place = |v: &[(Island, Rect)], i| edge.seat((w, h), v.iter().find(|p| p.0 == i).unwrap().1);
                let space = |v: &[(Island, Rect)], a, b| {
                    let (a, b) = (place(v, a), place(v, b));
                    (b.at - a.end()).max(a.at - b.end())
                };
                assert!(space(&v, Apps, Status).abs() < 0.01, "{edge:?} {language}: {v:?}");
                let all = pieces(&st, &v, None);
                // The pill of an upright bar lies across it and stays on its own.
                assert_eq!(all.len(), if edge.upright() { 1 } else { 2 }, "{edge:?} {language}: {v:?}");
                assert!(all.iter().all(|(of, r)| v.iter().filter(|p| of.contains(&p.0)).all(|p| around(*r, p.1) == *r)));
                // Whatever the pill says, it touches what is one piece with it.
                st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
                let told = islands(&st, &sh, &mut ctx, None);
                if !edge.upright() {
                    assert!(space(&v, Memory, Pill).abs() < 0.01 && space(&told, Memory, Pill).abs() < 0.01, "{edge:?} {language}: {told:?}");
                }
                assert_eq!((place(&told, Apps), place(&told, ShowDesktop)), (place(&v, Apps), place(&v, ShowDesktop)));
                st.volume_until = None;
                if edge.upright() {
                    // Panels open beside it.
                    continue;
                }
                // A panel stands alone, and the piece is whole again after it.
                let open = islands(&st, &sh, &mut ctx, Some((Status, (384.0, 500.0))));
                assert!(space(&open, Apps, Status) >= GAP - 0.01, "{edge:?} {language}: {open:?}");
                assert!(pieces(&st, &open, Some(Status)).iter().all(|p| !p.0.contains(&Status)));
                assert_eq!(islands(&st, &sh, &mut ctx, None), v);
            }
        }
    }
    #[test]
    fn what_is_one_piece_with_a_pill_at_an_end_stays_where_it_is() {
        use Island::*;
        let sh = shared();
        for language in ["en", "ar"] {
            for end in [Zone::Left, Zone::Right] {
                for row in [vec![Memory, Pill], vec![Pill, Memory], vec![Memory, Pill, Cpu]] {
                    for at_rest in [AtRest::Greeting, AtRest::Nothing] {
                        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language, accent: None };
                        let (mut ctx, mut st) = (screen(2560.0, 1440.0).0, State::new(Default::default(), look));
                        st.cfg.pill.at_rest = at_rest;
                        st.cfg.bar.order = vec![Apps, Status];
                        (st.cfg.bar.left, st.cfg.bar.right) = if end == Zone::Left { (row.clone(), vec![]) } else { (vec![], row.clone()) };
                        st.cfg.bar.joined = vec![row.clone()];
                        let rest = islands(&st, &sh, &mut ctx, None);
                        st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
                        let told = islands(&st, &sh, &mut ctx, None);
                        let others = |v: &[(Island, Rect)]| v.iter().filter(|p| p.0 != Pill).copied().collect::<Vec<_>>();
                        assert_eq!(others(&told), others(&rest), "{language} {end:?} {row:?}");
                        for v in [&rest, &told] {
                            let Some(pill) = v.iter().find(|p| p.0 == Pill) else { continue };
                            for o in v.iter().filter(|p| matches!(p.0, Memory | Cpu)) {
                                assert!((o.1.right() - pill.1.x).abs() < 0.01 || (pill.1.right() - o.1.x).abs() < 0.01, "{language} {end:?} {row:?}: {v:?}");
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn what_is_clicked_stays_longer_than_what_is_read() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1000.0, 900.0);
        spread(&mut st);
        let v = islands(&st, &sh, &mut ctx, None);
        let on = |i| v.iter().any(|x| x.0 == i);
        assert!(on(Island::ShowDesktop) && !on(Island::Cpu), "{v:?}");
    }
    #[test]
    fn an_open_panel_stays_where_it_is_when_its_row_grows() {
        let sh = shared();
        for (right, packed) in [(false, false), (true, false), (true, true)] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            if right {
                spread(&mut st);
            }
            st.cfg.bar.packed = packed;
            let open = Some((Island::Status, (384.0, 500.0)));
            let was = islands(&st, &sh, &mut ctx, open);
            let x = was.iter().find(|p| p.0 == Island::Status).unwrap().1.x;
            st.cfg.bar.put(Island::Network, Some(if right { Zone::Right } else { Zone::Middle }));
            let mut now = islands(&st, &sh, &mut ctx, open);
            hold(&st, ctx, &mut now, Island::Status, x);
            assert_eq!(now.iter().find(|p| p.0 == Island::Status).unwrap().1.x, x);
            assert!(now.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 0.01), "{now:?}");
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for (edge, w) in Edge::ALL.iter().flat_map(|e| [1920.0, 1366.0, 1080.0, 800.0].map(|w| (*e, w))) {
            st.cfg.bar.edge = edge;
            let size = edge.turn((w, 900.0));
            let mut ctx = screen(size.0, size.1).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (edge.seat(size, v[0].1), edge.seat(size, v[v.len() - 1].1));
            assert!(first.at >= MARGIN && (first.at - (w - last.end())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn an_open_widget_survives_a_tighter_bar() {
        let sh = shared();
        for i in [Island::Cpu, Island::Ai, Island::Wallpaper] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.order = vec![Island::Apps, Island::Pill, i, Island::Status];
            let row = islands(&st, &sh, &mut ctx, None);
            // Just too narrow for the button at rest.
            let margin = st.cfg.bar.distance;
            ctx.w = row.last().unwrap().1.right() - row[0].1.x + 2.0 * margin - 1.0;
            assert!(no_room(&st, &sh, ctx).contains(&i));
            let size = crate::views::widgets::size(&st, ctx, &What::Widget(i));
            let open = islands(&st, &sh, &mut ctx, Some((i, size)));
            let panel = open.iter().find(|p| p.0 == i).unwrap().1;
            assert_eq!((panel.w, panel.h), size);
            assert!(panel.x >= margin && panel.right() <= ctx.w - margin);
        }
    }
    #[test]
    fn titles_stand_next_to_the_icons_while_there_is_room() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        (st.cfg.bar.several, st.cfg.bar.titles) = (smooth_core::config::Several::Apart, true);
        let mut wide = |n: isize, on| {
            st.tasks = vec![smooth_core::tasks::Task { id: "a".into(), windows: (1..=n).collect(), pinned: true }];
            st.cfg.bar.titles = on;
            let all = islands(&st, &sh, &mut ctx, None);
            (all.iter().find(|i| i.0 == Island::Apps).unwrap().1.w, ctx.apps)
        };
        assert_eq!((wide(3, true).0 - wide(3, false).0, wide(3, true).1), (390.0, 3));
        assert!(wide(9, true).0 > wide(9, false).0 + 300.0, "narrower ones");
        assert_eq!(wide(16, true), wide(16, false), "too many to read any");
    }
    #[test]
    fn knows_when_there_are_more_apps() {
        let sh = shared();
        let (ctx, mut st) = screen(1366.0, 768.0);
        let task = |n: usize| smooth_core::tasks::Task { id: n.to_string(), windows: vec![n as isize], pinned: false };
        st.tasks = (1..40).map(task).collect();
        assert!(more_apps(&st, &sh, ctx));
        // Their windows were closed while the panel with the rest was open.
        st.tasks.truncate(4);
        assert!(!more_apps(&st, &sh, ctx));
    }
    #[test]
    fn panels_follow_their_island() {
        let sh = shared();
        let (mut ctx, st) = screen(1920.0, 1080.0);
        let open = islands(&st, &sh, &mut ctx, Some((Island::Pill, (640.0, 615.0))));
        let rest = islands(&st, &sh, &mut ctx, None);
        let at = |places: &[(Island, Rect)], i| places.iter().find(|p| p.0 == i).unwrap().1;
        for (what, i) in [(What::Weather, Island::Status), (What::Widget(Island::Cpu), Island::Cpu)] {
            let (old, new) = (at(&open, i), at(&rest, i));
            assert_ne!(old, new, "an open panel moves its neighbours");
            assert_eq!(anchored(&what, old, &rest), new);
            assert_eq!(anchored(&what, old, &[]), old);
        }
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        assert_eq!(anchored(&What::Widget(Island::Apps), button, &rest), button);
    }

    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, mut st) = screen(1366.0, 768.0);
        let screen = (ctx.w, ctx.h);
        for edge in Edge::ALL.iter().copied() {
            st.cfg.bar.edge = edge;
            for part in [0.0, 0.5, 1.0] {
                let along = edge.turn(screen).0 * part;
                let button = edge.place(screen, Seat { at: along, len: 40.0, off: 8.0, deep: 40.0 });
                let r = above(&st, ctx, button, (400.0, 600.0), 10.0);
                assert!(on_screen(ctx, r) && edge.seat(screen, r).off >= 58.0, "{edge:?}: {r:?} at {button:?}");
                let point = edge.place(screen, Seat { at: along, off: 1.0, ..Default::default() });
                let r = at(&st, ctx, point.x, point.y, (200.0, 300.0));
                assert!(on_screen(ctx, r) && edge.seat(screen, r).off >= strip(&st), "{edge:?}: {r:?} at {point:?}");
                // Away from the bar it is where the pointer is.
                assert!(on_screen(ctx, at(&st, ctx, 1366.0 * part, 384.0, (200.0, 300.0))));
            }
        }
    }
    #[test]
    fn what_has_just_changed_is_told_beside_the_pill_on_every_edge() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let (screen, size) = ((ctx.w, ctx.h), (240.0, bar::PILL_H));
        for edge in Edge::ALL.iter().copied() {
            st.cfg.bar.edge = edge;
            let pill = islands(&st, &sh, &mut ctx, None).into_iter().find(|p| p.0 == Island::Pill).unwrap().1;
            let r = beside_pill(&st, ctx, Some(pill), size);
            // Above a bar at the bottom, below one at the top, beside an upright one: where the panels of the pill open.
            let clear = match edge {
                Edge::Bottom => r.bottom() <= pill.y - 9.99,
                Edge::Top => r.y >= pill.bottom() + 9.99,
                Edge::Left => r.x >= pill.right() + 9.99,
                Edge::Right => r.right() <= pill.x - 9.99,
            };
            let (panel, island) = (edge.seat(screen, r), edge.seat(screen, pill));
            assert!(on_screen(ctx, r) && clear && (panel.middle() - island.middle()).abs() < 0.01, "{edge:?}: {r:?} beside {pill:?}");
            // A bar without the pill has it where the pill would come out alone, as far from the edge.
            let len = edge.turn(size).0;
            let none = edge.seat(screen, beside_pill(&st, ctx, None, size));
            assert!((none.middle() - alone(&st, ctx, len) - len / 2.0).abs() < 0.01 && (none.off - panel.off).abs() < 0.01, "{edge:?}: {none:?}");
        }
    }
    /// A bar like the one on the main screen: the pill at its left end, the apps and the clock in the middle, music playing.
    fn pill_at_the_end(w: f32) -> (Ctx, State) {
        let (ctx, mut st) = screen(w, 1080.0);
        (st.cfg.bar.left, st.cfg.bar.order) = (vec![Island::Pill], vec![Island::Apps, Island::Status]);
        st.track = Some(crate::state::tests::track("player", true));
        st.moment_on = Some(ctx.monitor);
        (ctx, st)
    }
    fn soon() -> Option<std::time::Instant> {
        Some(std::time::Instant::now() + std::time::Duration::from_secs(60))
    }
    #[test]
    fn the_pill_at_an_end_grows_by_what_has_just_changed_while_nobody_moves() {
        let sh = shared();
        let pill = |v: &[(Island, Rect)]| v.iter().find(|i| i.0 == Island::Pill).unwrap().1;
        let others = |v: &[(Island, Rect)]| v.iter().filter(|i| i.0 != Island::Pill).copied().collect::<Vec<_>>();
        for w in [2560.0, 1920.0, 1536.0] {
            for at in [ChangesAt::InsideLeft, ChangesAt::InsideRight] {
                let (mut ctx, mut st) = pill_at_the_end(w);
                st.cfg.pill.changes_at = at;
                let rest = islands(&st, &sh, &mut ctx, None);
                let apps = ctx.apps;
                st.volume_until = soon();
                let told = islands(&st, &sh, &mut ctx, None);
                let part = bar::inside_width(&st, &sh, ctx);
                // It keeps to its end and grows towards the middle by the part, which is short; the others stay.
                assert!((110.0..=150.0).contains(&part), "{part}");
                assert_eq!((others(&told), ctx.apps, pill(&told).x, st.cramped.get()), (others(&rest), apps, pill(&rest).x, None), "{at:?} on {w}");
                assert!((pill(&told).w - pill(&rest).w - part).abs() <= 1.0, "{:?} {:?}", pill(&told), pill(&rest));
                // The pill of another screen goes on as it was.
                let mut other = Ctx { monitor: 7, ..ctx };
                assert_eq!(pill(&islands(&st, &sh, &mut other, None)), pill(&rest));
                // Without room for it, as on a bar full of programs, the song's title gives way to it, and still nobody moves.
                st.tasks = (0..60).map(|i| smooth_core::tasks::Task { id: i.to_string(), pinned: true, ..Default::default() }).collect();
                st.volume_until = None;
                let full = islands(&st, &sh, &mut ctx, None);
                let apps = ctx.apps;
                st.volume_until = soon();
                let told = islands(&st, &sh, &mut ctx, None);
                assert_eq!((others(&told), ctx.apps, st.cramped.get()), (others(&full), apps, Some(ctx.monitor)), "{at:?} on {w}");
                assert_eq!((st.pill(ctx.monitor), st.inside(ctx.monitor), pill(&told).x), (Pill::Media, Some(Pill::Volume), pill(&full).x));
                assert!((pill(&told).w - pill(&full).w).abs() <= 1.0, "{:?} {:?}", pill(&told), pill(&full));
                // Once it is over, the pill has room again.
                st.volume_until = None;
                islands(&st, &sh, &mut ctx, None);
                assert_eq!((st.cramped.get(), st.pill(ctx.monitor)), (None, Pill::Media));
            }
        }
    }
    #[test]
    fn the_pill_in_the_middle_makes_room_in_itself_so_that_its_row_does_not_jump() {
        let sh = shared();
        let pill = |v: &[(Island, Rect)]| v.iter().find(|i| i.0 == Island::Pill).unwrap().1;
        let others = |v: &[(Island, Rect)]| v.iter().filter(|i| i.0 != Island::Pill).copied().collect::<Vec<_>>();
        for tasks in [3, 60] {
            for at in [ChangesAt::InsideLeft, ChangesAt::InsideRight] {
                let (mut ctx, mut st) = screen(1920.0, 1080.0);
                (st.cfg.bar.order, st.cfg.pill.changes_at) = (vec![Island::Pill, Island::Apps, Island::Status], at);
                (st.track, st.moment_on) = (Some(crate::state::tests::track("player", true)), Some(ctx.monitor));
                st.tasks = (0..tasks).map(|i| smooth_core::tasks::Task { id: i.to_string(), pinned: true, ..Default::default() }).collect();
                let rest = islands(&st, &sh, &mut ctx, None);
                let apps = ctx.apps;
                st.volume_until = soon();
                let told = islands(&st, &sh, &mut ctx, None);
                // Growing would move the whole row, on every press of a key; it stays, and the volume is in the pill beside the
                // music, whose title is shorter for it.
                let is = (st.pill(ctx.monitor), st.inside(ctx.monitor));
                assert_eq!((others(&told), ctx.apps, st.cramped.get(), is), (others(&rest), apps, Some(ctx.monitor), (Pill::Media, Some(Pill::Volume))), "{at:?} {tasks}");
                assert!((pill(&told).w - pill(&rest).w).abs() <= 1.0 && pill(&told).x == pill(&rest).x, "{:?} {:?}", pill(&told), pill(&rest));
            }
        }
    }
    /// Every way the islands can lie, joined or not: what is told inside the pill moves nobody, and what is told beside it is
    /// on the side that was chosen, wherever the screen goes on that way.
    #[test]
    fn what_has_just_changed_keeps_to_its_place_however_the_bar_is_laid_out() {
        let sh = shared();
        let others = |v: &[(Island, Rect)]| v.iter().filter(|i| i.0 != Island::Pill).copied().collect::<Vec<_>>();
        for w in [2560.0, 1920.0] {
            for zone in [Zone::Left, Zone::Middle, Zone::Right] {
                for joined in [false, true] {
                    let (mut ctx, mut st) = screen(w, 1080.0);
                    (st.track, st.moment_on) = (Some(crate::state::tests::track("player", true)), Some(ctx.monitor));
                    st.tasks = (0..6).map(|i| smooth_core::tasks::Task { id: i.to_string(), pinned: true, ..Default::default() }).collect();
                    st.cfg.bar.put(Island::Pill, Some(zone));
                    st.cfg.bar.joined = if joined { vec![vec![Island::Apps, Island::Pill, Island::Status, Island::Tray]] } else { vec![] };
                    let case = format!("{w} {zone:?} joined={joined}");
                    for at in [ChangesAt::InsideLeft, ChangesAt::InsideRight] {
                        st.cfg.pill.changes_at = at;
                        st.volume_until = None;
                        let rest = islands(&st, &sh, &mut ctx, None);
                        let apps = ctx.apps;
                        st.volume_until = soon();
                        let told = islands(&st, &sh, &mut ctx, None);
                        assert_eq!((others(&told), ctx.apps), (others(&rest), apps), "{at:?} {case}");
                    }
                    for at in [ChangesAt::Left, ChangesAt::Right] {
                        st.cfg.pill.changes_at = at;
                        st.volume_until = None;
                        let rest = islands(&st, &sh, &mut ctx, None);
                        let apps = ctx.apps;
                        st.volume_until = soon();
                        let v = islands(&st, &sh, &mut ctx, None);
                        let pill = v.iter().find(|i| i.0 == Island::Pill).unwrap().1;
                        assert_eq!((others(&v), ctx.apps), (others(&rest), apps), "{at:?} {case}");
                        if st.inward.get() == Some(ctx.monitor) {
                            // No room on the bar's line on that side: inside the pill at that end, and no panel of its own.
                            assert_eq!((st.inside_left(ctx.monitor), st.inside(ctx.monitor), st.apart(ctx.monitor, false)), (Some(at == ChangesAt::Left), Some(Pill::Volume), None), "{at:?} {case}");
                            continue;
                        }
                        // Else on the bar's line on the side that was chosen, clear of every island.
                        let (is, r) = moment_at(&st, ctx, &v, bar::moment_size(&st, &sh));
                        let side = if is == ChangesAt::Right { r.x >= pill.right() } else { r.right() <= pill.x };
                        assert!(is == at && side && (r.y, r.h) == (pill.y, pill.h), "{at:?} {case}: {is:?} {r:?} beside {pill:?}");
                        assert!(on_screen(ctx, r) && v.iter().all(|o| apart(o.1, r)), "{at:?} {case}: {r:?} over {v:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn what_has_just_changed_is_told_next_to_the_pill_where_there_is_room() {
        let sh = shared();
        let size = (150.0, bar::PILL_H);
        let place = |st: &mut State, ctx: &mut Ctx, at: ChangesAt| {
            st.cfg.pill.changes_at = at;
            let v = islands(st, &sh, ctx, None);
            let pill = v.iter().find(|i| i.0 == Island::Pill).map(|i| i.1);
            let (is, r) = moment_at(st, *ctx, &v, size);
            assert!(on_screen(*ctx, r) && v.iter().all(|o| apart(o.1, r)), "{at:?}: {r:?} over {v:?}");
            (is, r, pill)
        };
        for edge in [Edge::Bottom, Edge::Top] {
            for end in [Zone::Left, Zone::Right] {
                let (mut ctx, mut st) = pill_at_the_end(1920.0);
                st.cfg.bar.edge = edge;
                if end == Zone::Right {
                    (st.cfg.bar.left, st.cfg.bar.right) = (vec![], vec![Island::Pill]);
                }
                let (near, far) = if end == Zone::Left { (ChangesAt::Right, ChangesAt::Left) } else { (ChangesAt::Left, ChangesAt::Right) };
                // On the bar's line as deep as the pill, as far from it as the islands are from each other.
                let (is, r, pill) = place(&mut st, &mut ctx, near);
                let pill = pill.unwrap();
                let gap = if near == ChangesAt::Right { r.x - pill.right() } else { pill.x - r.right() };
                assert!(is == near && (gap - GAP).abs() < 0.01 && (r.y, r.h) == (pill.y, pill.h), "{edge:?} {end:?}: {r:?} beside {pill:?}");
                // Between the pill and the edge of the screen there is no room: it goes to the other side.
                let (is, again, _) = place(&mut st, &mut ctx, far);
                assert_eq!((is, again), (near, r), "{edge:?} {end:?}");
            }
            // Among other islands there is room on neither side, and a panel of this size goes over the pill. (What has just
            // changed goes inside the pill there, see `what_has_just_changed_keeps_to_its_place_however_the_bar_is_laid_out`.)
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            st.moment_on = Some(ctx.monitor);
            for at in [ChangesAt::Left, ChangesAt::Right, ChangesAt::Above] {
                let (is, r, pill) = place(&mut st, &mut ctx, at);
                assert_eq!((is, r), (ChangesAt::Above, beside_pill(&st, ctx, pill, size)), "{edge:?} {at:?}");
            }
            // And a bar without the pill has it over the place where the pill would come out alone.
            st.cfg.pill.at_rest = AtRest::Nothing;
            let (is, r, pill) = place(&mut st, &mut ctx, ChangesAt::Right);
            assert_eq!((is, r, pill), (ChangesAt::Above, beside_pill(&st, ctx, None, size), None));
        }
        // Beside an upright bar it is before the pill or after it, as wide as the bar.
        for edge in [Edge::Left, Edge::Right] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            spread(&mut st);
            st.tasks.truncate(3);
            (st.cfg.bar.edge, st.moment_on) = (edge, Some(ctx.monitor));
            let screen = (ctx.w, ctx.h);
            let sign = (46.0, 46.0);
            for (at, after) in [(ChangesAt::Left, false), (ChangesAt::Right, true)] {
                st.cfg.pill.changes_at = at;
                let v = islands(&st, &sh, &mut ctx, None);
                let pill = edge.seat(screen, v.iter().find(|i| i.0 == Island::Pill).unwrap().1);
                let (is, r) = moment_at(&st, ctx, &v, sign);
                let s = edge.seat(screen, r);
                let gap = if after { s.at - pill.end() } else { pill.at - s.end() };
                assert!(is == at && (gap - GAP).abs() < 0.01 && s.off == pill.off && v.iter().all(|o| apart(o.1, r)), "{edge:?} {at:?}: {s:?} beside {pill:?}");
            }
        }
    }
    #[test]
    fn what_has_just_changed_can_be_told_in_the_middle_of_the_screen() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1080.0, 1920.0)] {
            for edge in Edge::ALL.iter().copied() {
                let (mut ctx, mut st) = screen(w, h);
                (st.cfg.bar.edge, st.cfg.pill.changes_at) = (edge, ChangesAt::Middle);
                let size = if edge.upright() { (46.0, 160.0) } else { (240.0, bar::PILL_H) };
                let v = islands(&st, &sh, &mut ctx, None);
                let (is, r) = moment_at(&st, ctx, &v, size);
                let (screen, s) = ((w, h), edge.seat((w, h), r));
                // Along the middle of the bar's edge, just off the bar, whatever is where.
                let off = st.cfg.bar.distance + bar::PILL_H + 10.0;
                assert!(is == ChangesAt::Middle && (s.middle() - edge.turn(screen).0 / 2.0).abs() <= 0.5 && (s.off - off).abs() < 0.01, "{edge:?}: {s:?}");
                assert!(on_screen(ctx, r) && v.iter().all(|o| apart(o.1, r)), "{edge:?}: {r:?}");
            }
        }
    }
    #[test]
    fn what_the_pill_of_an_upright_bar_tells_moves_nobody() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for edge in [Edge::Left, Edge::Right] {
                for place in [Zone::Left, Zone::Middle, Zone::Right] {
                    let (mut ctx, mut st) = screen(w, h);
                    spread(&mut st);
                    st.cfg.bar.put(Island::Pill, Some(place));
                    st.cfg.bar.edge = edge;
                    // Whatever little it says at rest.
                    st.cfg.pill.at_rest = AtRest::Dot;
                    let rest = islands(&st, &sh, &mut ctx, None);
                    st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
                    let told = islands(&st, &sh, &mut ctx, None);
                    let pill = |v: &[(Island, Rect)]| v.iter().find(|i| i.0 == Island::Pill).unwrap().1;
                    let others = |v: &[(Island, Rect)]| v.iter().filter(|i| i.0 != Island::Pill).copied().collect::<Vec<_>>();
                    assert_eq!(others(&told), others(&rest), "{edge:?} {place:?}");
                    let (short, long) = (edge.seat((w, h), pill(&rest)), edge.seat((w, h), pill(&told)));
                    assert!(long.deep > 150.0 && short.deep == bar::PILL_H && long.off == short.off, "{short:?} {long:?}");
                    assert!((long.middle() - short.middle()).abs() <= 1.0 && others(&told).iter().all(|o| apart(o.1, pill(&told))), "{edge:?} {place:?}");
                    // Where a panel is open in that place it says less, and still nobody moves.
                    st.no_place.set(Some(ctx.monitor));
                    let kept = islands(&st, &sh, &mut ctx, None);
                    assert_eq!((others(&kept), pill(&kept).w), (others(&rest), bar::PILL_H));
                }
            }
        }
    }
    #[test]
    fn what_a_pill_at_an_end_tells_moves_nobody() {
        use crate::state::{To, Toast};
        let sh = shared();
        let long = "A title that is far too long to be shown as a whole on any bar ".repeat(3);
        let song = |title: &str| smooth_platform::media::Track {
            app: String::new(),
            title: title.into(),
            artist: title.into(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            source: None,
            sources: 1,
        };
        for w in [2560.0, 2048.0, 1920.0, 1536.0, 1366.0] {
            for (end, order) in [(Zone::Left, vec![Island::Pill]), (Zone::Right, vec![Island::Pill, Island::ShowDesktop])] {
                for at_rest in [AtRest::Greeting, AtRest::Nothing] {
                    let (mut ctx, mut st) = screen(w, 1080.0);
                    st.cfg.pill.at_rest = at_rest;
                    st.cfg.bar.order = vec![Island::Apps, Island::Status];
                    (st.cfg.bar.left, st.cfg.bar.right) = if end == Zone::Left { (order.clone(), vec![]) } else { (vec![], order.clone()) };
                    // More programs than fit, so there is no room to spare.
                    st.tasks = (0..60).map(|i| smooth_core::tasks::Task { id: i.to_string(), pinned: true, ..Default::default() }).collect();
                    let mut row = |st: &State| {
                        let v = islands(st, &sh, &mut ctx, None);
                        assert!(v.iter().all(|a| v.iter().all(|b| a.0 == b.0 || apart(a.1, b.1))), "{v:?}");
                        let (pill, others): (Vec<_>, Vec<_>) = v.into_iter().partition(|i| i.0 == Island::Pill);
                        (pill.first().map(|p| p.1), others, ctx.apps)
                    };
                    let (rest, others, apps) = row(&st);
                    assert_eq!(rest.is_none(), at_rest == AtRest::Nothing);
                    let mut told = vec![];
                    let mut tells = |st: &State| {
                        let (pill, now, n) = row(st);
                        assert_eq!((now, n), (others.clone(), apps), "{end:?} on {w}");
                        told.push(pill.unwrap());
                    };
                    st.track = Some(song("Hm"));
                    tells(&st);
                    st.track = Some(song(&long));
                    tells(&st);
                    st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
                    tells(&st);
                    st.volume_until = None;
                    let note = smooth_platform::notify::Note {
                        id: 1,
                        app: "Chat".into(),
                        aumid: String::new(),
                        title: long.clone(),
                        body: long.clone(),
                        at: 0,
                        face: None,
                        click: None,
                        source: None,
                        tray: None,
                        asks: false,
                    };
                    st.toast = Some(Toast { note, to: To::Sender, until: std::time::Instant::now() + std::time::Duration::from_secs(60) });
                    tells(&st);
                    // It says each of them at the same end, and with a width of its own.
                    let outer = |r: &Rect| if end == Zone::Left { r.x } else { r.right() };
                    assert!(told.iter().chain(&rest).all(|r| (outer(r) - outer(&told[0])).abs() < 0.01), "{told:?}");
                    // A short title and a long one take as much room, so that a new song moves nothing.
                    assert!((told[0].w - told[1].w).abs() < 0.01 && told[3].h > told[1].h, "{told:?}");
                }
            }
        }
    }
    #[test]
    fn a_pill_without_a_place_tells_beside_an_upright_bar() {
        let sh = shared();
        for edge in [Edge::Left, Edge::Right] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            (st.cfg.bar.edge, st.cfg.pill.at_rest) = (edge, AtRest::Nothing);
            let rest = islands(&st, &sh, &mut ctx, None);
            assert!(rest.iter().all(|i| i.0 != Island::Pill));
            st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
            let told = islands(&st, &sh, &mut ctx, None);
            assert_eq!(told[..rest.len()], rest[..]);
            let pill = told.last().unwrap();
            assert!(pill.0 == Island::Pill && on_screen(ctx, pill.1) && rest.iter().all(|o| apart(o.1, pill.1)), "{told:?}");
        }
    }
    #[test]
    fn a_full_load_moves_nothing() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order = vec![Island::Memory, Island::Cpu, Island::Disk, Island::Status, Island::Pill];
        st.cfg.bar.disk = DiskShows::Activity;
        let mut row = |percent: u8| {
            let v = percent as f32 / 100.0;
            st.stats = Stats { cpu: v, mem_used: percent as u64, mem_total: 100, disks: vec![Disk { busy: v, ..Default::default() }], ..Default::default() };
            st.battery = Some(Battery { percent, charging: false, plugged: true, saver: false, minutes: None });
            islands(&st, &sh, &mut ctx, None)
        };
        let before = row(99);
        assert_eq!(before.len(), 5);
        assert_eq!(row(100), before);
    }
    #[test]
    fn menu_follows_an_island_when_a_panel_closes() {
        let sh = shared();
        for order in [[Island::Status, Island::Pill, Island::Apps], [Island::Apps, Island::Pill, Island::Status]] {
            let (mut ctx, mut st) = screen(2560.0, 1440.0);
            st.cfg.bar.order = order.to_vec();
            let open = islands(&st, &sh, &mut ctx, Some((Island::Pill, (640.0, 615.0))));
            let rest = islands(&st, &sh, &mut ctx, None);
            let old = open.iter().find(|(i, _)| *i == Island::Apps).unwrap().1;
            let new = rest.iter().find(|(i, _)| *i == Island::Apps).unwrap().1;
            assert_ne!(old.x, new.x);
            assert_eq!(follow_island(Edge::Bottom, (old.x + 24.0, 1400.0), old, new), (new.x + 24.0, 1400.0));
            assert_eq!(follow_island(Edge::Bottom, (new.x + 24.0, 1400.0), new, new), (new.x + 24.0, 1400.0));
            let (old, new) = (rect(8.0, 100.0, 40.0, 90.0), rect(8.0, 300.0, 40.0, 90.0));
            assert_eq!(follow_island(Edge::Left, (20.0, 130.0), old, new), (20.0, 330.0), "up and down on an upright bar");
        }
    }
    #[test]
    fn what_finds_no_room_is_told() {
        let sh = shared();
        let (ctx, mut st) = screen(2560.0, 1440.0);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(no_room(&st, &sh, ctx), [], "an empty group of tray icons does not count");
        st.cfg.bar.order = Island::ALL.to_vec();
        let lost = no_room(&st, &sh, screen(800.0, 600.0).0);
        assert!(lost.contains(&Island::Github) && lost.iter().all(|i| !i.fixed() && *i != Island::Tray), "{lost:?}");
    }
    #[test]
    fn an_idle_hidden_pill_does_not_raise_a_space_warning() {
        let sh = shared();
        let (mut ctx, mut st) = screen(2560.0, 1440.0);
        st.cfg.pill.at_rest = AtRest::Nothing;
        for edge in Edge::ALL.iter().copied() {
            st.cfg.bar.edge = edge;
            assert!(st.pill_away(ctx.monitor));
            assert!(!islands(&st, &sh, &mut ctx, None).iter().any(|i| i.0 == Island::Pill));
            assert!(!no_room(&st, &sh, ctx).contains(&Island::Pill));
        }
        st.cfg.pill.at_rest = AtRest::Greeting;
        assert!(!st.pill_away(ctx.monitor));
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|i| i.0 == Island::Pill));
        assert!(!no_room(&st, &sh, ctx).contains(&Island::Pill));
    }

    #[test]
    fn the_bar_keeps_its_distance() {
        let sh = shared();
        for distance in [0.0, 8.0, 24.0] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.arrange(smooth_core::config::Layout::Windows);
            st.cfg.bar.distance = distance;
            for edge in Edge::ALL.iter().copied() {
                st.cfg.bar.edge = edge;
                let v = islands(&st, &sh, &mut ctx, None);
                let seat = |r: Rect| edge.seat((ctx.w, ctx.h), r);
                let pill = seat(v.iter().find(|i| i.0 == Island::Pill).unwrap().1);
                let last = edge.turn((ctx.w, ctx.h)).0 - seat(v[v.len() - 1].1).end();
                assert_eq!((pill.off, seat(v[0].1).at, last), (distance, distance, distance), "{edge:?}");
                assert_eq!(strip(&st) - pill.far(), if distance == 0.0 { 0.0 } else { 4.0 }, "the windows end just above it");
                assert!(sink(&st) >= 0.0, "it never leaves the edge");
            }
        }
    }
}
