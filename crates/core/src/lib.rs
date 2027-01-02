//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod applist;
pub mod arrival;
pub mod banner;
pub mod blink;
pub mod bluetooth;
pub mod bubble;
pub mod calc;
pub mod calendars;
pub mod cards;
pub mod codes;
pub mod config;
pub mod copilot;
pub mod counters;
pub mod date;
pub mod downloads;
pub mod edit;
pub mod feeds;
pub mod finger;
pub mod flow;
pub mod frame;
pub mod gpu;
pub mod habits;
pub mod hush;
pub mod i18n;
pub mod icons;
pub mod ics;
pub mod jumps;
pub mod keyboard;
pub mod layout;
pub mod logon;
pub mod looks;
pub mod lyrics;
pub mod night;
pub mod qr;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod repaint;
pub mod search;
pub mod secrets;
pub mod start;
pub mod stash;
pub mod stats;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod tray_refresh;
pub mod usage;
pub mod vpn;
pub mod wheel;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The internal name, kept from Smooth, which BarSmooth is a fork of. Everything that already exists on a user's
/// computer or that one copy uses to find another hangs on it: the data folder `%LOCALAPPDATA%\Smooth`, the `Run`
/// and Task Manager entries, the *Installed apps* key, the `--version` line that older copies check after an update
/// (`Smooth X.Y.Z-bar.N`) and the window that a second copy talks to. Changing it would lose the user's settings,
/// their start with Windows and their updates, so it stays. What a person sees is [`NAME`].
pub const APP: &str = "Smooth";
/// The name a person sees: titles, Installed apps, the Start menu, notifications, texts.
pub const NAME: &str = "BarSmooth";
