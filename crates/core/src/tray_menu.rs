//! Focus transitions while an app shows a menu for its tray icon.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuFocus {
    #[default]
    Waiting,
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foreground {
    Panel,
    Owner,
    /// A window of the owner that is there to stay, and no menu: the click has opened the program itself.
    Window,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    KeepWaiting,
    TrackOwner,
    WaitForExit,
    Clear,
    Close,
    Restore,
}

impl MenuFocus {
    pub fn change(self, foreground: Foreground, settled: bool, owner_alive: bool) -> Action {
        match (self, foreground, settled) {
            (_, Foreground::Owner, _) => Action::TrackOwner,
            (Self::App, Foreground::Panel, _) | (_, Foreground::Panel, true) => Action::Clear,
            (Self::Waiting, _, false) => Action::KeepWaiting,
            // The menu of a program can belong to its main window, which comes to the front first.
            (Self::App, Foreground::Elsewhere | Foreground::Window, false) => Action::WaitForExit,
            (Self::App, Foreground::Elsewhere, true) if !owner_alive => Action::Restore,
            (_, Foreground::Elsewhere | Foreground::Window, true) => Action::Close,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_activation_during_a_second_click_does_not_cancel_the_handoff() {
        assert_eq!(MenuFocus::Waiting.change(Foreground::Panel, false, true), Action::KeepWaiting);
        assert_eq!(MenuFocus::Waiting.change(Foreground::Owner, false, true), Action::TrackOwner);
        assert_eq!(MenuFocus::App.change(Foreground::Panel, false, true), Action::Clear);
    }

    #[test]
    fn the_panel_goes_once_the_program_itself_is_open() {
        assert_eq!(MenuFocus::Waiting.change(Foreground::Window, false, true), Action::KeepWaiting, "its menu may follow");
        assert_eq!(MenuFocus::Waiting.change(Foreground::Window, true, true), Action::Close);
        assert_eq!(MenuFocus::App.change(Foreground::Window, false, true), Action::WaitForExit, "picked from the menu");
        assert_eq!(MenuFocus::App.change(Foreground::Window, true, true), Action::Close);
    }

    #[test]
    fn a_slow_menu_is_waited_for() {
        assert_eq!(MenuFocus::Waiting.change(Foreground::Panel, false, true), Action::KeepWaiting);
        assert_eq!(MenuFocus::Waiting.change(Foreground::Panel, true, true), Action::Clear, "none has come, and the panel stays");
    }

    #[test]
    fn exit_returns_to_the_tray_but_switching_away_dismisses_it() {
        assert_eq!(MenuFocus::App.change(Foreground::Elsewhere, false, true), Action::WaitForExit);
        assert_eq!(MenuFocus::App.change(Foreground::Elsewhere, true, false), Action::Restore);
        assert_eq!(MenuFocus::App.change(Foreground::Elsewhere, true, true), Action::Close);
        assert_eq!(MenuFocus::Waiting.change(Foreground::Elsewhere, true, false), Action::Close);
    }
}
