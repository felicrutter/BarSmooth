//! The pinned grid in Start. Folder ids survive a rename, a move and changes to shortcuts.
//!
//! Named groups are called sections here, because `group` puts apps into a folder. The heading of one stands in the same list as
//! the pins, and what follows it up to the next heading belongs to it. Before the first heading are the ungrouped pins.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Vec<Stored>", into = "Vec<Stored>")]
pub struct StartPins(pub Vec<Pin>);

#[derive(Clone, Debug, PartialEq)]
pub enum Pin {
    App(String),
    Folder(Folder),
    Section(Section),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub id: u32,
    pub name: String,
    pub apps: Vec<String>,
}

/// The heading of a named group.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub id: u32,
    pub name: String,
}

/// A pin in the file. An app is still a string, so old lists of ids work as they are. A heading is a folder without apps and
/// with a mark: 0.7.1 does not know the mark, drops the empty folder and keeps every pin.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum Stored {
    App(String),
    Folder {
        id: u32,
        name: String,
        apps: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        section: bool,
    },
}
impl From<Vec<Stored>> for StartPins {
    fn from(all: Vec<Stored>) -> Self {
        let mut pins = vec![];
        for p in all {
            match p {
                Stored::App(a) => pins.push(Pin::App(a)),
                Stored::Folder { id, name, apps, section: false } => pins.push(Pin::Folder(Folder { id, name, apps })),
                // Somebody may have written them into it by hand.
                Stored::Folder { id, name, apps, section: true } => {
                    pins.push(Pin::Section(Section { id, name }));
                    pins.extend(apps.into_iter().map(Pin::App));
                }
            }
        }
        Self(pins)
    }
}
impl From<StartPins> for Vec<Stored> {
    fn from(pins: StartPins) -> Self {
        let stored = |p| match p {
            Pin::App(a) => Stored::App(a),
            Pin::Folder(Folder { id, name, apps }) => Stored::Folder { id, name, apps, section: false },
            Pin::Section(Section { id, name }) => Stored::Folder { id, name, apps: vec![], section: true },
        };
        pins.0.into_iter().map(stored).collect()
    }
}

/// A drag refers to an item, never to its position in a list that may change under the pointer.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Tile {
    App(String),
    Folder(u32),
    /// The heading of a named group. It has a place in the list like the others, but a line of its own.
    Section(u32),
}

/// How many tiles are in each section, beginning with the ungrouped ones. The headings do not count.
pub fn counts(tiles: &[Tile]) -> Vec<usize> {
    tiles.split(|t| matches!(t, Tile::Section(_))).map(<[Tile]>::len).collect()
}

/// A boundary before the given slot, or the shortcut at that slot in the displayed grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Between(usize),
    Over(usize),
}

impl Zone {
    /// Fractions of the cell width and height. Leave the gutters free for insertion.
    pub fn at(slot: usize, x: f32, y: f32) -> Self {
        if (0.25..=0.75).contains(&x) && (0.1..=0.9).contains(&y) {
            Self::Over(slot)
        } else {
            Self::Between(slot + usize::from(x > 0.5))
        }
    }
}

/// Indices in a target refer to the unmodified grid, even while the neighbours slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Cancel,
    Insert,
    Wait(usize),
    Group(usize),
    Out,
}

pub struct Drag {
    pub folder: Option<u32>,
    pub tiles: Vec<Tile>,
    pub from: usize,
    pub gap: usize,
    pub target: Target,
}

impl Drag {
    pub fn new(pins: &StartPins, folder: Option<u32>, pin: &Tile) -> Option<Self> {
        let tiles = pins.tiles(folder)?;
        let from = tiles.iter().position(|t| t == pin)?;
        Some(Self { folder, tiles, from, gap: from, target: Target::Cancel })
    }

    /// The held tile leaves a hole. All intervening tiles move one place towards its old position.
    pub fn position(&self, i: usize) -> usize {
        if i == self.from {
            return self.gap;
        }
        let compact = i - usize::from(i > self.from);
        compact + usize::from(compact >= self.gap)
    }

    /// The tiles in the order they are shown in at the moment.
    pub fn shown(&self) -> Vec<Tile> {
        let mut all = self.tiles.clone();
        crate::layout::move_item(&mut all, self.from, self.gap);
        all
    }

    /// The edges of each cell and the space between cells are insertion points.
    /// Keep a potential group under the pointer until it is armed or the pointer leaves.
    pub fn aim(&mut self, zone: Option<Zone>, outside_folder: bool) {
        let slot = match zone {
            None => {
                self.target = if self.folder.is_some() && outside_folder { Target::Out } else { Target::Cancel };
                self.gap = self.from;
                return;
            }
            Some(Zone::Between(edge)) => edge - usize::from(edge > self.gap),
            Some(Zone::Over(slot)) => {
                if slot != self.gap && slot < self.tiles.len() && self.folder.is_none() && matches!(self.tiles[self.from], Tile::App(_)) {
                    let compact = slot - usize::from(slot > self.gap);
                    let i = compact + usize::from(compact >= self.from);
                    if matches!(self.tiles[i], Tile::Section(_)) {
                        return self.aim(Some(Zone::Between(slot + 1)), outside_folder);
                    }
                    self.target = if matches!(self.tiles[i], Tile::Folder(_)) || self.target == Target::Group(i) { Target::Group(i) } else { Target::Wait(i) };
                    return;
                }
                slot
            }
        };
        self.gap = slot.min(self.tiles.len() - 1);
        self.target = Target::Insert;
    }

    pub fn preview(&self, i: usize) -> Option<&str> {
        match &self.tiles[self.from] {
            Tile::App(id) if self.target == Target::Group(i) => Some(id),
            _ => None,
        }
    }

    pub fn arm(&mut self) {
        if let Target::Wait(i) = self.target {
            self.target = Target::Group(i);
        }
    }

    pub fn finish(self, pins: &mut StartPins, name: &str) -> bool {
        // The app index may have refreshed while the button was down.
        if pins.tiles(self.folder).as_ref() != Some(&self.tiles) {
            return false;
        }
        match self.target {
            Target::Cancel => false,
            Target::Out => match (self.folder, &self.tiles[self.from]) {
                (Some(id), Tile::App(app)) => pins.move_out(id, app),
                _ => false,
            },
            // Whoever lets go at once means the same as one who waits for the preview.
            Target::Group(i) | Target::Wait(i) => pins.group(&self.tiles[self.from], &self.tiles[i], name),
            Target::Insert => pins.shift(self.folder, &self.tiles[self.from], self.gap as isize - self.from as isize),
        }
    }
}

impl Pin {
    fn matches(&self, tile: &Tile) -> bool {
        match (self, tile) {
            (Pin::App(a), Tile::App(b)) => a == b,
            (Pin::Folder(f), Tile::Folder(id)) => f.id == *id,
            (Pin::Section(s), Tile::Section(id)) => s.id == *id,
            _ => false,
        }
    }
}

impl StartPins {
    pub fn from_bar(ids: &[String]) -> Self {
        Self(ids.iter().cloned().map(Pin::App).collect())
    }

    pub fn folder(&self, id: u32) -> Option<&Folder> {
        self.folders().find(|f| f.id == id)
    }

    fn folder_mut(&mut self, id: u32) -> Option<&mut Folder> {
        self.0.iter_mut().find_map(|p| match p {
            Pin::Folder(f) if f.id == id => Some(f),
            _ => None,
        })
    }

    pub fn contains(&self, id: &str) -> bool {
        self.0.iter().any(|p| match p {
            Pin::App(a) => a == id,
            Pin::Folder(f) => f.apps.iter().any(|a| a == id),
            Pin::Section(_) => false,
        })
    }

    pub fn set_pin(&mut self, id: &str, on: bool) {
        if on {
            if !self.contains(id) {
                self.0.insert(self.end(0), Pin::App(id.into()));
            }
        } else {
            self.0.retain_mut(|p| match p {
                Pin::App(a) => a != id,
                Pin::Folder(f) => {
                    f.apps.retain(|a| a != id);
                    true
                }
                Pin::Section(_) => true,
            });
            self.dissolve();
        }
    }

    /// Move a tile by some places, up to the end of the grid.
    pub fn shift(&mut self, folder: Option<u32>, tile: &Tile, by: isize) -> bool {
        let Some((n, from)) = self.tiles(folder).and_then(|t| Some((t.len(), t.iter().position(|t| t == tile)?))) else { return false };
        let to = from.saturating_add_signed(by).min(n - 1);
        match folder.map(|id| self.folder_mut(id)) {
            None => crate::layout::move_item(&mut self.0, from, to),
            Some(Some(f)) => crate::layout::move_item(&mut f.apps, from, to),
            Some(None) => return false,
        }
        from != to
    }
    /// Move a tile up or down by a row. Every section begins a row of its own, so it stays below or above where it was.
    pub fn shift_row(&mut self, folder: Option<u32>, tile: &Tile, down: bool, cols: usize) -> bool {
        let Some(tiles) = self.tiles(folder) else { return false };
        let Some(at) = tiles.iter().position(|t| t == tile && !matches!(t, Tile::Section(_))) else { return false };
        let counts = counts(&tiles);
        // The first tile of its section, and which one that is.
        let (mut first, mut n) = (0, 0);
        while first + counts[n] < at {
            first += counts[n] + 1;
            n += 1;
        }
        let i = at - first;
        let to = if down {
            match counts.get(n + 1) {
                // On the last row. The held one leaves its section, so the next begins one earlier.
                Some(next) if i / cols == (counts[n] - 1) / cols => first + counts[n] + (i % cols).min(*next),
                _ => first + (i + cols).min(counts[n] - 1),
            }
        } else if i >= cols || n == 0 {
            first + i.saturating_sub(cols)
        } else {
            let above = counts[n - 1];
            first - 1 - above + (above.saturating_sub(1) / cols * cols + i).min(above)
        };
        self.shift(folder, tile, to as isize - at as isize)
    }
    /// The app next to this one in the grid, for a folder of the two.
    pub fn neighbour(&self, id: &str) -> Option<&str> {
        let at = self.0.iter().position(|p| p.matches(&Tile::App(id.into())))?;
        [Some(at + 1), at.checked_sub(1)].into_iter().flatten().find_map(|i| match self.0.get(i)? {
            Pin::App(a) => Some(a.as_str()),
            _ => None,
        })
    }
    pub fn folders(&self) -> impl Iterator<Item = &Folder> {
        self.0.iter().filter_map(|p| match p {
            Pin::Folder(f) => Some(f),
            _ => None,
        })
    }
    pub fn sections(&self) -> impl Iterator<Item = &Section> {
        self.0.iter().filter_map(|p| match p {
            Pin::Section(s) => Some(s),
            _ => None,
        })
    }
    pub fn section(&self, id: u32) -> Option<&Section> {
        self.sections().find(|s| s.id == id)
    }
    /// The section that a tile of the grid is in; `Some(None)` is the ungrouped ones.
    pub fn section_of(&self, tile: &Tile) -> Option<Option<u32>> {
        let at = self.0.iter().position(|p| p.matches(tile))?;
        Some(self.0[..=at].iter().rev().find_map(|p| if let Pin::Section(s) = p { Some(s.id) } else { None }))
    }
    /// Where the section ends that `from` is in: at the next heading or with the list.
    fn end(&self, from: usize) -> usize {
        self.0[from..].iter().position(|p| matches!(p, Pin::Section(_))).map_or(self.0.len(), |n| from + n)
    }
    fn free_id(&self) -> u32 {
        let taken: HashSet<u32> = self.folders().map(|f| f.id).chain(self.sections().map(|s| s.id)).collect();
        (1..).find(|id| !taken.contains(id)).unwrap()
    }

    /// A new section below the others, with this tile in it.
    pub fn add_section(&mut self, base: &str, tile: Option<&Tile>) -> u32 {
        let (id, name) = (self.free_id(), free_name(base, |n| self.sections().any(|s| s.name == n)));
        self.0.push(Pin::Section(Section { id, name }));
        if let Some(t) = tile {
            self.put(t, Some(id));
        }
        id
    }
    pub fn rename_section(&mut self, id: u32, name: &str) {
        let name = name.trim();
        for p in self.0.iter_mut().filter(|_| !name.is_empty()) {
            if let Pin::Section(s) = p {
                if s.id == id {
                    s.name = name.into();
                }
            }
        }
    }
    /// Put an app or a folder at the end of a section, or of the ungrouped ones.
    pub fn put(&mut self, tile: &Tile, section: Option<u32>) -> bool {
        let known = section.is_none_or(|id| self.section(id).is_some());
        if !known || matches!(tile, Tile::Section(_)) || self.section_of(tile).is_none_or(|now| now == section) {
            return false;
        }
        let Some(from) = self.0.iter().position(|p| p.matches(tile)) else { return false };
        let pin = self.0.remove(from);
        let first = section.and_then(|id| self.0.iter().position(|p| p.matches(&Tile::Section(id)))).map_or(0, |i| i + 1);
        self.0.insert(self.end(first), pin);
        true
    }
    /// Move a section with all that is in it past others. The ungrouped ones stay on top.
    pub fn move_section(&mut self, id: u32, by: isize) -> bool {
        let Some(from) = self.sections().position(|s| s.id == id) else { return false };
        let to = from.saturating_add_signed(by).min(self.sections().count() - 1);
        let mut parts: Vec<Vec<Pin>> = vec![];
        for p in self.0.split_off(self.end(0)) {
            match (p, parts.last_mut()) {
                (p @ Pin::Section(_), _) | (p, None) => parts.push(vec![p]),
                (p, Some(part)) => part.push(p),
            }
        }
        crate::layout::move_item(&mut parts, from, to);
        self.0.extend(parts.into_iter().flatten());
        from != to
    }
    /// Only the heading goes. What was below it comes after the ungrouped ones.
    pub fn remove_section(&mut self, id: u32) {
        let Some(at) = self.0.iter().position(|p| p.matches(&Tile::Section(id))) else { return };
        let end = self.end(at + 1);
        let pins: Vec<Pin> = self.0.drain(at..end).skip(1).collect();
        let to = self.end(0);
        self.0.splice(to..to, pins);
    }

    /// A folder with a single app in it is only in the way, and one with none even more.
    fn dissolve(&mut self) {
        for p in &mut self.0 {
            if let Pin::Folder(f) = p {
                if f.apps.len() == 1 {
                    *p = Pin::App(f.apps.remove(0));
                }
            }
        }
        self.0.retain(|p| !matches!(p, Pin::Folder(f) if f.apps.is_empty()));
    }

    pub fn tiles(&self, folder: Option<u32>) -> Option<Vec<Tile>> {
        Some(if let Some(id) = folder {
            self.folder(id)?.apps.iter().cloned().map(Tile::App).collect()
        } else {
            self.0
                .iter()
                .map(|p| match p {
                    Pin::App(a) => Tile::App(a.clone()),
                    Pin::Folder(f) => Tile::Folder(f.id),
                    Pin::Section(s) => Tile::Section(s.id),
                })
                .collect()
        })
    }

    /// Use the same available name in the preview and on release.
    pub fn folder_name(&self, base: &str) -> String {
        free_name(base, |n| self.folders().any(|f| f.name == n))
    }

    /// Keep the destination's place. The hovered shortcut is the first child.
    pub fn group(&mut self, from: &Tile, to: &Tile, name: &str) -> bool {
        let Tile::App(app) = from else { return false };
        let index = |t| self.0.iter().position(|p| p.matches(t));
        let (Some(i), Some(j)) = (index(from), index(to)) else { return false };
        if i == j {
            return false;
        }
        match &mut self.0[j] {
            Pin::Folder(f) => f.apps.push(app.clone()),
            Pin::App(other) => {
                let apps = vec![other.clone(), app.clone()];
                let id = self.free_id();
                self.0[j] = Pin::Folder(Folder { id, name: self.folder_name(name), apps });
            }
            Pin::Section(_) => return false,
        }
        self.0.remove(i);
        true
    }

    pub fn rename(&mut self, id: u32, name: &str) {
        if let Some(f) = self.folder_mut(id).filter(|_| !name.trim().is_empty()) {
            f.name = name.trim().into();
        }
    }

    pub fn ungroup(&mut self, id: u32) {
        let Some(i) = self.0.iter().position(|p| p.matches(&Tile::Folder(id))) else { return };
        if let Pin::Folder(f) = self.0.remove(i) {
            self.0.splice(i..i, f.apps.into_iter().map(Pin::App));
        }
    }

    pub fn move_out(&mut self, folder: u32, app: &str) -> bool {
        let Some(i) = self.0.iter().position(|p| p.matches(&Tile::Folder(folder))) else { return false };
        let Pin::Folder(f) = &mut self.0[i] else { return false };
        let Some(j) = f.apps.iter().position(|a| a == app) else { return false };
        let id = f.apps.remove(j);
        self.0.insert(i + 1, Pin::App(id));
        self.dissolve();
        true
    }

    pub fn mend(&mut self, mut resolve: impl FnMut(&str) -> String) {
        for p in &mut self.0 {
            match p {
                Pin::App(a) => *a = resolve(a),
                Pin::Folder(f) => {
                    for a in &mut f.apps {
                        *a = resolve(a);
                    }
                }
                Pin::Section(_) => {}
            }
        }
        self.repair();
    }

    /// A shortcut and a program can turn out to refer to the same app.
    pub fn repair(&mut self) {
        let mut apps = HashSet::new();
        let mut ids = HashSet::new();
        let mut own = |id: &mut u32| {
            if !ids.insert(*id) {
                *id = (1..).find(|id| ids.insert(*id)).unwrap();
            }
        };
        self.0.retain_mut(|p| match p {
            Pin::App(a) => apps.insert(a.clone()),
            Pin::Folder(f) => {
                own(&mut f.id);
                f.apps.retain(|a| apps.insert(a.clone()));
                true
            }
            Pin::Section(s) => {
                own(&mut s.id);
                // Without a name there would be nothing to see and to click on.
                s.name = Some(s.name.trim()).filter(|n| !n.is_empty()).map_or_else(|| s.id.to_string(), str::to_string);
                true
            }
        });
        self.dissolve();
    }
}

fn free_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_owned();
    let mut suffix = 2;
    while taken(&name) {
        name = format!("{base} ({suffix})");
        suffix += 1;
    }
    name
}

/// A pin in the layout Windows writes: an app by its id, or the file of a shortcut.
#[derive(Clone, Debug, PartialEq)]
pub enum Exported {
    App(String),
    Link(String),
}

/// The pins in what `Export-StartLayout` writes, in their order. It puts the apps of a folder in a row and does not tell
/// that there was one. `None`: this is something else, such as the layout of Windows 10.
pub fn exported(json: &str) -> Option<Vec<Exported>> {
    let root: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    let text = |pin: &serde_json::Value, key: &str| pin.get(key)?.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let pin = |p| text(p, "desktopAppLink").map(Exported::Link).or_else(|| text(p, "packagedAppId").or_else(|| text(p, "desktopAppId")).map(Exported::App));
    Some(root.get("pinnedList")?.as_array()?.iter().filter_map(pin).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn app(s: &str) -> Tile {
        Tile::App(s.into())
    }

    fn pins() -> StartPins {
        StartPins::from_bar(&["a".into(), "b".into(), "c".into()])
    }

    #[test]
    fn moving_between_rows_does_not_arm_a_folder() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("a")).unwrap();
        d.aim(Some(Zone::at(1, 0.5, 0.5)), false);
        assert_eq!(d.target, Target::Wait(1));
        d.aim(Some(Zone::at(1, 0.5, 0.98)), false);
        d.arm();
        assert_eq!(d.target, Target::Insert);
        d.aim(Some(Zone::at(5, 0.5, 0.5)), false);
        assert_eq!(d.gap, 2);
        assert!(d.finish(&mut p, "Folder"));
        assert_eq!(p.tiles(None).unwrap(), ["b", "c", "a"].map(app));
    }

    #[test]
    fn moves_the_gap_in_both_directions_then_inserts() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("a")).unwrap();
        d.aim(Some(Zone::at(1, 0.95, 0.5)), false);
        assert_eq!([0, 1, 2].map(|i| d.position(i)), [1, 0, 2]);
        d.aim(Some(Zone::at(2, 0.05, 0.5)), false);
        assert_eq!(d.gap, 1);
        d.aim(Some(Zone::at(2, 0.95, 0.5)), false);
        assert!(d.finish(&mut p, "Folder"));
        assert_eq!(p.tiles(None).unwrap(), ["b", "c", "a"].map(app));
        let mut d = Drag::new(&p, None, &app("a")).unwrap();
        d.aim(Some(Zone::at(0, 0.0, 0.5)), false);
        assert!(d.finish(&mut p, "Folder"));
        assert_eq!(p, pins());
    }

    #[test]
    fn only_a_sustained_hover_groups_and_a_changed_grid_cancels() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("c")).unwrap();
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        assert_eq!(d.target, Target::Wait(0));
        d.arm();
        d.aim(Some(Zone::at(0, 0.52, 0.5)), false);
        assert_eq!(d.target, Target::Group(0));
        d.aim(Some(Zone::at(1, 0.5, 0.5)), false);
        assert_eq!(d.target, Target::Wait(1));
        d.aim(None, false);
        d.arm();
        assert!(!d.finish(&mut p, "Folder"));
        assert_eq!(p, pins());
        let mut d = Drag::new(&p, None, &app("c")).unwrap();
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        d.arm();
        p.set_pin("a", false);
        assert!(!d.finish(&mut p, "Folder"));
        assert!(p.folder(1).is_none());
    }

    #[test]
    fn hover_on_a_shifted_app_uses_the_visible_target() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("a")).unwrap();
        d.aim(Some(Zone::at(2, 0.98, 0.5)), false);
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        d.arm();
        assert!(d.finish(&mut p, "Tools"));
        assert_eq!(p.folder(1).unwrap().apps, ["b", "a"]);
        let mut d = Drag::new(&p, None, &app("c")).unwrap();
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        assert_eq!(d.target, Target::Group(0));
        assert!(d.finish(&mut p, "Tools"));
        let mut d = Drag::new(&p, Some(1), &app("c")).unwrap();
        d.aim(Some(Zone::at(0, 0.5, 0.5)), false);
        d.arm();
        assert!(d.finish(&mut p, "Tools"));
        assert_eq!(p.folder(1).unwrap().apps, ["c", "b", "a"]);
        let mut d = Drag::new(&p, Some(1), &app("b")).unwrap();
        d.aim(None, true);
        assert!(d.finish(&mut p, "Tools"));
        p.ungroup(1);
        assert_eq!(p.tiles(None).unwrap(), ["c", "a", "b"].map(app));
    }

    #[test]
    fn reads_the_layout_windows_writes() {
        let json = r#"{"pinnedList":[{"desktopAppLink":"%APPDATA%\\Editor.lnk"},{"packagedAppId":"One!App"},{"secondaryTile":{}},{"desktopAppId":" MSEdge "},{"desktopAppId":""},null]}"#;
        let pins = [Exported::Link(r"%APPDATA%\Editor.lnk".into()), Exported::App("One!App".into()), Exported::App("MSEdge".into())];
        assert_eq!(exported(&format!("\u{feff}{json}")), Some(pins.into()));
        assert!(["", "{}", "<LayoutModificationTemplate/>", r#"{"pinnedList":1}"#].iter().all(|s| exported(s).is_none()));
    }
    #[test]
    fn letting_go_over_an_app_makes_a_folder_at_once() {
        let mut p = pins();
        let mut d = Drag::new(&p, None, &app("c")).unwrap();
        d.aim(Some(Zone::Over(0)), false);
        assert!(d.finish(&mut p, "Tools"));
        assert_eq!((p.tiles(None).unwrap(), &p.folder(1).unwrap().apps[..]), (vec![Tile::Folder(1), app("b")], &["a".to_string(), "c".into()][..]));
    }

    #[test]
    fn a_folder_with_one_app_left_is_that_app() {
        let folder = || {
            let mut p = pins();
            assert!(p.group(&app("b"), &app("a"), "Work"));
            p
        };
        let mut p = folder();
        assert!(p.move_out(1, "a"));
        assert_eq!(p.tiles(None).unwrap(), ["b", "a", "c"].map(app));
        let mut p = folder();
        p.set_pin("a", false);
        assert_eq!(p.tiles(None).unwrap(), ["b", "c"].map(app));
        // Both turn out to be one app, or the file was changed by hand.
        let mut p = folder();
        p.mend(|_| "x".into());
        assert_eq!(p.tiles(None).unwrap(), [app("x")]);
        let c = Config::parse("[bar]\nstart_pins = ['a', { id = 1, name = 'Work', apps = [] }, { id = 2, name = 'Play', apps = ['b'] }]");
        assert_eq!(c.bar.start_pins.unwrap().tiles(None).unwrap(), ["a", "b"].map(app));
    }

    #[test]
    fn the_keyboard_can_do_it_too() {
        let mut p = pins();
        assert_eq!([p.neighbour("a"), p.neighbour("c"), p.neighbour("d")], [Some("b"), Some("b"), None]);
        assert!(p.shift(None, &app("a"), 1) && p.shift(None, &app("a"), 6) && !p.shift(None, &app("a"), 1));
        assert_eq!(p.tiles(None).unwrap(), ["b", "c", "a"].map(app));
        assert!(p.shift(None, &app("a"), -6) && !p.shift(None, &app("d"), -1) && !p.shift(Some(3), &app("a"), 1));
        assert_eq!(p, pins());
        p.group(&app("b"), &app("a"), "Work");
        assert!(p.shift(Some(1), &app("b"), -1));
        assert_eq!((&p.folder(1).unwrap().apps[..], p.neighbour("c")), (&["b".to_string(), "a".into()][..], None));
    }

    #[test]
    fn unique_names_and_no_nested_folders() {
        let mut p = pins();
        p.set_pin("d", true);
        assert!(p.group(&app("a"), &app("c"), "Folder"));
        assert!(p.group(&app("d"), &app("b"), "Folder"));
        assert_eq!(p.folder(2).unwrap().name, "Folder (2)");
        assert!(!p.group(&Tile::Folder(2), &Tile::Folder(1), "Folder"));
        let mut d = Drag::new(&p, None, &Tile::Folder(2)).unwrap();
        d.aim(Some(Zone::at(1, 0.5, 0.5)), false);
        d.arm();
        assert!(d.finish(&mut p, "Folder"));
        assert_eq!(p.tiles(None).unwrap(), [Tile::Folder(1), Tile::Folder(2)]);
    }

    #[test]
    fn pins_are_unique_across_folders_and_can_be_removed_from_search() {
        let mut p = pins();
        p.group(&app("a"), &app("b"), "Work");
        p.set_pin("a", true);
        p.mend(|s| if s == "c" { "a".into() } else { s.into() });
        assert_eq!(p.0.len(), 1);
        p.set_pin("a", false);
        assert!(!p.contains("a") && p.contains("b"));
        p.set_pin("b", false);
        assert!(p.0.is_empty());
    }

    /// `a | Work: b c | Play: d`, where Work is 1 and Play is 2.
    fn grouped() -> StartPins {
        let mut p = StartPins::from_bar(&["a", "b", "c", "d"].map(String::from));
        let work = p.add_section("Work", Some(&app("b")));
        assert!(p.put(&app("c"), Some(work)));
        p.add_section("Play", Some(&app("d")));
        p
    }
    /// The same, written like that.
    fn told(p: &StartPins) -> String {
        let one = |p: &Pin| match p {
            Pin::App(a) => a.clone(),
            Pin::Folder(f) => format!("[{}]", f.apps.join(" ")),
            Pin::Section(s) => format!("| {}:", s.name),
        };
        p.0.iter().map(one).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn pins_move_between_sections_and_none_is_lost() {
        let mut p = grouped();
        assert_eq!(told(&p), "a | Work: b c | Play: d");
        assert_eq!([app("a"), app("c"), app("x")].map(|t| p.section_of(&t)), [Some(None), Some(Some(1)), None]);
        p.set_pin("e", true);
        assert_eq!(told(&p), "a e | Work: b c | Play: d", "a new pin is ungrouped");
        assert!(p.put(&app("b"), Some(2)) && p.put(&app("d"), None));
        assert!(!p.put(&app("d"), None) && !p.put(&app("d"), Some(9)) && !p.put(&app("x"), Some(1)) && !p.put(&Tile::Section(1), Some(2)));
        assert_eq!(told(&p), "a e d | Work: c | Play: b");
        assert!(p.group(&app("a"), &app("c"), "Folder"), "a folder in a section");
        assert!(p.put(&Tile::Folder(3), Some(2)));
        assert_eq!(told(&p), "e d | Work: | Play: b [c a]");
        assert!(p.move_out(3, "a"));
        assert_eq!(told(&p), "e d | Work: | Play: b c a", "an empty section stays");
        p.set_pin("b", false);
        assert_eq!((told(&p).as_str(), p.neighbour("c"), p.neighbour("e")), ("e d | Work: | Play: c a", Some("a"), Some("d")));
    }

    #[test]
    fn sections_are_named_moved_and_removed() {
        let mut p = grouped();
        assert_eq!(p.add_section("Work", None), 3);
        p.rename_section(1, "  Office ");
        p.rename_section(2, " ");
        assert_eq!(told(&p), "a | Office: b c | Play: d | Work (2):");
        assert!(p.move_section(1, 1) && !p.move_section(9, 1));
        assert_eq!(told(&p), "a | Play: d | Office: b c | Work (2):");
        assert!(p.move_section(3, -9) && !p.move_section(3, -1), "never above the ungrouped ones");
        assert_eq!(told(&p), "a | Work (2): | Play: d | Office: b c");
        p.remove_section(1);
        assert_eq!(told(&p), "a b c | Work (2): | Play: d");
        p.remove_section(3);
        p.remove_section(2);
        p.remove_section(2);
        assert_eq!(told(&p), "a b c d");
    }

    #[test]
    fn a_drag_goes_from_one_section_to_another() {
        // 0 a, 1 Work, 2 b, 3 c, 4 Play, 5 d
        let drop = |held: &str, zone| {
            let mut p = grouped();
            let mut d = Drag::new(&p, None, &app(held)).unwrap();
            d.aim(Some(zone), false);
            let shown = d.shown();
            assert!((0..6).all(|i| shown[d.position(i)] == d.tiles[i]));
            let moved = d.finish(&mut p, "Folder");
            assert!(!moved || p.tiles(None).unwrap() == shown || told(&p).contains('['));
            told(&p)
        };
        assert_eq!(drop("a", Zone::Between(2)), "| Work: a b c | Play: d");
        assert_eq!(drop("a", Zone::Between(1)), "a | Work: b c | Play: d");
        assert_eq!(drop("a", Zone::Between(4)), "| Work: b c a | Play: d", "the end of a section");
        assert_eq!(drop("a", Zone::Between(6)), "| Work: b c | Play: d a");
        assert_eq!(drop("d", Zone::Between(1)), "a d | Work: b c | Play:");
        assert_eq!(drop("d", Zone::Between(4)), "a | Work: b c d | Play:");
        assert_eq!(drop("d", Zone::Between(0)), "d a | Work: b c | Play:");
        assert_eq!(drop("d", Zone::Over(1)), "a | Work: d b c | Play:", "a heading is not put into a folder");
        assert_eq!(drop("d", Zone::Over(2)), "a | Work: [b d] c | Play:");
        assert_eq!(counts(&grouped().tiles(None).unwrap()), [1, 2, 1]);
        assert_eq!(counts(&[]), [0]);
    }

    #[test]
    fn the_keyboard_goes_through_the_sections_too() {
        let mut p = StartPins::from_bar(&["a", "b", "c", "d", "e", "f"].map(String::from));
        p.add_section("One", Some(&app("d")));
        p.put(&app("e"), Some(1));
        p.put(&app("f"), Some(1));
        p.add_section("Two", None);
        let mut go = |id: &str, down| {
            let moved = p.shift_row(None, &app(id), down, 2);
            (moved, told(&p))
        };
        assert_eq!(go("b", true).1, "a c b | One: d e f | Two:", "to the end of the next row, as without sections");
        assert_eq!(go("b", true).1, "a c | One: b d e f | Two:");
        assert_eq!(go("d", true).1, "a c | One: b e f d | Two:");
        assert_eq!(go("d", true).1, "a c | One: b e f | Two: d");
        assert_eq!(go("d", true), (false, "a c | One: b e f | Two: d".into()));
        assert_eq!(go("d", false).1, "a c | One: b e d f | Two:");
        assert_eq!(go("e", false).1, "a e c | One: b d f | Two:");
        assert_eq!(go("a", false), (false, "a e c | One: b d f | Two:".into()));
        assert!(!p.shift_row(None, &Tile::Section(2), true, 2), "a heading goes with its section");
        assert!(p.shift(None, &app("c"), 1) && p.section_of(&app("c")) == Some(Some(1)), "to the right past the heading");
        // Without sections it is what it was: a move by as many places as there are columns.
        for (i, down) in (0..5).flat_map(|i| [(i, false), (i, true)]) {
            let ids = ["a", "b", "c", "d", "e"].map(String::from);
            let (mut rows, mut places) = (StartPins::from_bar(&ids), StartPins::from_bar(&ids));
            assert_eq!(rows.shift_row(None, &app(&ids[i]), down, 3), places.shift(None, &app(&ids[i]), if down { 3 } else { -3 }));
            assert_eq!(rows, places);
        }
    }

    #[test]
    fn sections_are_kept_in_the_file_and_mended() {
        let mut cfg = Config::default();
        let mut p = grouped();
        p.group(&app("b"), &app("c"), "Folder");
        cfg.bar.start_pins = Some(p.clone());
        let file = toml::to_string_pretty(&cfg).unwrap();
        assert_eq!(Config::parse(&file), cfg);
        // What 0.7.1 reads: strings, and folders with these three keys. It drops those without apps, so every pin is still there.
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Old {
            App(String),
            Folder { id: u32, name: String, apps: Vec<String> },
        }
        let t: toml::Table = file.parse().unwrap();
        let old: Vec<Old> = t["bar"]["start_pins"].clone().try_into().unwrap();
        let kept: Vec<String> = old
            .into_iter()
            .flat_map(|p| match p {
                Old::App(a) => vec![a],
                Old::Folder { id, name, apps } => {
                    assert!(id > 0 && !name.is_empty());
                    apps
                }
            })
            .collect();
        assert_eq!(kept, ["a", "c", "b", "d"]);
        // Written by hand: apps inside, the same number and the same app twice, no name, and things that are not pins.
        let c = Config::parse(
            "[bar]\nstart_pins = ['a', { id = 1, name = 'Work', apps = ['b', 'a'], section = true }, 5, { name = 'x', section = true }, { id = 1, name = ' ', apps = [], section = true }, 'b', 'c']",
        );
        let p = c.bar.start_pins.unwrap();
        assert_eq!(told(&p), "a | Work: b | 2: c");
        assert_eq!(p.tiles(None).unwrap()[3], Tile::Section(2));
    }

    #[test]
    fn old_lists_and_folders_round_trip_in_toml() {
        let mut cfg = Config::parse(
            r#"[bar]
start_pins = ["a", "b", "c"]"#,
        );
        assert_eq!(cfg.bar.start_pins, Some(pins()));
        let p = cfg.bar.start_pins.as_mut().unwrap();
        p.group(&app("a"), &app("b"), "Work");
        p.rename(1, "  Работа  ");
        p.rename(1, " ");
        assert_eq!(p.folder(1).unwrap().name, "Работа");
        assert_eq!(Config::parse(&toml::to_string_pretty(&cfg).unwrap()), cfg);
        let p = cfg.bar.start_pins.as_mut().unwrap();
        p.group(&app("c"), &Tile::Folder(1), "Work");
        assert_eq!(Config::parse(&toml::to_string_pretty(&cfg).unwrap()), cfg);
        cfg.bar.start_pins.as_mut().unwrap().ungroup(1);
        assert_eq!(Config::parse(&toml::to_string_pretty(&cfg).unwrap()), cfg);
    }
}
