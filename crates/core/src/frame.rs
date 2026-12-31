//! The settings are a window of their own. What Windows asks about its frame, where it goes on a screen and what the bar makes
//! of it are decided here.
use crate::{rect, Rect};

/// The app id of the settings window. By it the bar and Windows keep it apart from the rest of Smooth.
pub const ID: &str = "Smooth.Settings";

/// What a point of the window is to Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Ours: the pages, their buttons, and the edges, which we stretch ourselves.
    Client,
    /// The strip at the top that moves the window, and whose menu is that of Windows.
    Caption,
    /// Windows offers its layouts on this button.
    Maximize,
}

/// The parts of the window that Windows asks about, in pixels from its corner.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chrome {
    pub size: (f32, f32),
    /// How high the strip at the top is.
    pub caption: f32,
    /// How far in from the edges the window is stretched. Nothing while it fills the screen.
    pub rim: f32,
    /// What lies in the strip and takes clicks of its own: the buttons and the search field.
    pub holes: Vec<Rect>,
    pub maximize: Option<Rect>,
}
impl Chrome {
    pub fn part(&self, x: f32, y: f32) -> Part {
        if self.side(x, y).is_some() {
            return Part::Client;
        }
        if self.maximize.is_some_and(|m| m.contains(x, y)) {
            return Part::Maximize;
        }
        if y < self.caption && !self.holes.iter().any(|o| o.contains(x, y)) {
            return Part::Caption;
        }
        Part::Client
    }
    /// The edge that is taken at this point, or the corner: -1 for left and top, 1 for right and bottom.
    pub fn side(&self, x: f32, y: f32) -> Option<(i8, i8)> {
        let ((w, h), r) = (self.size, self.rim);
        if r <= 0.0 || x < 0.0 || y < 0.0 || x >= w || y >= h {
            return None;
        }
        // How far the nearest edges are, and on which side.
        let near = |at: f32, len: f32| if at < len / 2.0 { (at, -1) } else { (len - at, 1) };
        let ((dx, sx), (dy, sy)) = (near(x, w), near(y, h));
        if dx.min(dy) >= r {
            return None;
        }
        // A corner is easier to take than an edge.
        let corner = r * 3.0;
        Some(match (dx < corner, dy < corner) {
            (true, true) => (sx, sy),
            (true, false) => (sx, 0),
            _ => (0, sy),
        })
    }
}

/// `r` after one of its edges or corners was dragged by that much. The other side stays where it is.
pub fn stretched(r: Rect, side: (i8, i8), by: (f32, f32), least: (f32, f32)) -> Rect {
    let along = |from: f32, len: f32, side: i8, by: f32, least: f32| match side {
        0 => (from, len),
        1.. => (from, (len + by).max(least).round()),
        _ => {
            let to = (len - by).max(least).round();
            (from + len - to, to)
        }
    };
    let (x, w) = along(r.x, r.w, side.0, by.0, least.0);
    let (y, h) = along(r.y, r.h, side.1, by.1, least.1);
    rect(x, y, w, h)
}

/// Where the window goes in the room for windows on a screen: `at` from its corner as it was left there, else in the middle and
/// a little above it. Never larger than that room, and all of it inside.
pub fn placed(size: (f32, f32), at: Option<(f32, f32)>, room: Rect) -> Rect {
    let (w, h) = (size.0.min(room.w).round(), size.1.min(room.h).round());
    let (x, y) = at.unwrap_or(((room.w - w) / 2.0, ((room.h - h) / 2.0 - 12.0).max(0.0)));
    rect(room.x + x.clamp(0.0, room.w - w).round(), room.y + y.clamp(0.0, room.h - h).round(), w, h)
}

/// Where a window that fills the screen goes when its title is dragged away: as large as before, with the same part of the
/// title under the pointer. `grip`: how far across the title it is held, as a part of its width, and how far down.
pub fn restored_under(pointer: (f32, f32), grip: (f32, f32), size: (f32, f32), room: Rect) -> Rect {
    let (w, h) = (size.0.min(room.w).round(), size.1.min(room.h).round());
    let x = (pointer.0 - grip.0 * w).clamp(room.x, room.right() - w);
    let y = (pointer.1 - grip.1).clamp(room.y, room.bottom() - h);
    rect(x.round(), y.round(), w, h)
}

/// The id under which the bar lists a window of Smooth itself. Only the settings are one; the bar, its panels, the windows that
/// hear about the system and the dialogs that belong to the settings stay out.
pub fn listed(aumid: &str) -> Option<&'static str> {
    (aumid == ID).then_some(ID)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chrome(rim: f32) -> Chrome {
        let close = rect(954.0, 0.0, 46.0, 32.0);
        Chrome { size: (1000.0, 700.0), caption: 48.0, rim, holes: vec![rect(300.0, 8.0, 400.0, 32.0), close], maximize: Some(rect(908.0, 0.0, 46.0, 32.0)) }
    }
    #[test]
    fn the_title_moves_the_window_but_not_what_lies_in_it() {
        let c = chrome(7.0);
        assert_eq!(c.part(150.0, 20.0), Part::Caption);
        assert_eq!(c.part(500.0, 20.0), Part::Client, "the search field");
        assert_eq!(c.part(970.0, 20.0), Part::Client, "the close button");
        assert_eq!(c.part(930.0, 20.0), Part::Maximize, "Windows offers its layouts there");
        assert_eq!(c.part(150.0, 60.0), Part::Client, "the pages");
    }
    #[test]
    fn the_edges_are_stretched_unless_the_window_fills_the_screen() {
        let c = chrome(7.0);
        for (x, y) in [(2.0, 300.0), (150.0, 3.0), (930.0, 2.0), (997.0, 699.0)] {
            assert_eq!(c.part(x, y), Part::Client, "{x}, {y}");
        }
        let full = chrome(0.0);
        assert_eq!((full.part(150.0, 0.0), full.part(930.0, 0.0), full.part(999.0, 0.0)), (Part::Caption, Part::Maximize, Part::Client));
    }
    #[test]
    fn a_corner_is_taken_along_more_of_the_edges() {
        let c = chrome(7.0);
        assert_eq!((c.side(2.0, 300.0), c.side(998.0, 300.0), c.side(500.0, 1.0), c.side(500.0, 695.0)), (Some((-1, 0)), Some((1, 0)), Some((0, -1)), Some((0, 1))));
        assert_eq!((c.side(3.0, 15.0), c.side(985.0, 2.0), c.side(1.0, 690.0)), (Some((-1, -1)), Some((1, -1)), Some((-1, 1))));
        assert_eq!((c.side(8.0, 300.0), c.side(-1.0, 300.0), chrome(0.0).side(0.0, 0.0)), (None, None, None), "inside, outside, filling the screen");
    }
    #[test]
    fn an_edge_moves_and_the_other_side_stays() {
        let r = rect(100.0, 50.0, 880.0, 620.0);
        let least = (640.0, 460.0);
        assert_eq!(stretched(r, (1, 0), (40.4, 99.0), least), rect(100.0, 50.0, 920.0, 620.0));
        assert_eq!(stretched(r, (-1, -1), (-20.0, 10.0), least), rect(80.0, 60.0, 900.0, 610.0));
        assert_eq!(stretched(r, (-1, 0), (500.0, 0.0), least), rect(340.0, 50.0, 640.0, 620.0), "not smaller than it may get");
        assert_eq!(stretched(r, (0, 1), (0.0, -300.0), least), rect(100.0, 50.0, 880.0, 460.0));
    }
    #[test]
    fn a_window_comes_back_where_it_was_left_but_always_on_the_screen() {
        let room = rect(0.0, 0.0, 2560.0, 1380.0);
        assert_eq!(placed((880.0, 620.0), None, room), rect(840.0, 368.0, 880.0, 620.0), "in the middle, a little above");
        assert_eq!(placed((880.0, 620.0), Some((100.4, 50.0)), room), rect(100.0, 50.0, 880.0, 620.0));
        assert_eq!(placed((880.0, 620.0), Some((2400.0, -80.0)), room), rect(1680.0, 0.0, 880.0, 620.0), "dragged half off");
        let upper = rect(-440.0, -1440.0, 3440.0, 1390.0);
        assert_eq!(placed((880.0, 620.0), Some((10.0, 20.0)), upper), rect(-430.0, -1420.0, 880.0, 620.0), "from the corner of its own screen");
        assert_eq!(placed((4000.0, 2000.0), Some((10.0, 10.0)), room), rect(0.0, 0.0, 2560.0, 1380.0), "never larger than the screen");
    }
    #[test]
    fn dragging_a_full_window_keeps_its_title_under_the_pointer() {
        let room = rect(0.0, 0.0, 2560.0, 1380.0);
        assert_eq!(restored_under((1280.0, 15.0), (0.5, 15.0), (880.0, 620.0), room), rect(840.0, 0.0, 880.0, 620.0));
        assert_eq!(restored_under((2500.0, 15.0), (0.95, 15.0), (880.0, 620.0), room), rect(1664.0, 0.0, 880.0, 620.0));
        assert_eq!(restored_under((20.0, 15.0), (0.9, 15.0), (880.0, 620.0), room), rect(0.0, 0.0, 880.0, 620.0), "not off the screen");
    }
    #[test]
    fn of_our_own_windows_the_bar_lists_only_the_settings() {
        assert_eq!(listed(ID), Some(ID));
        assert_eq!((listed(""), listed("Smooth"), listed("Microsoft.Windows.Explorer")), (None, None, None));
    }
}
