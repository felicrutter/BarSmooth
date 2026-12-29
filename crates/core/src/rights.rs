//! With whose rights something is opened. What a program starts gets its rights, and when Smooth has those of an administrator,
//! they are only for what was asked to have them.

#[derive(Debug, PartialEq, Eq)]
pub enum Way<T> {
    /// We start it ourselves.
    Ours,
    /// The desktop starts it, with the ordinary rights it has.
    Desktop(T),
    /// Nobody could start it without the rights of an administrator, so it is not started.
    Nobody,
}

/// `admin`: it was asked to run as administrator. `raised`: we do. `desktop`: how to reach the desktop, and whether that runs
/// as administrator too.
pub fn way<T>(admin: bool, raised: bool, desktop: impl FnOnce() -> Option<(T, bool)>) -> Way<T> {
    if admin || !raised {
        return Way::Ours;
    }
    match desktop() {
        Some((d, false)) => Way::Desktop(d),
        _ => Way::Nobody,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_desktop_is_only_asked_when_our_rights_are_too_high() {
        let never = || -> Option<((), bool)> { panic!("nobody has to be asked") };
        assert_eq!(way(false, false, never), Way::Ours);
        assert_eq!(way(true, false, never), Way::Ours);
        assert_eq!(way(true, true, never), Way::Ours, "Run as administrator");
        assert_eq!(way(false, true, || Some((1, false))), Way::Desktop(1));
    }
    #[test]
    fn nothing_gets_the_rights_of_an_administrator_by_accident() {
        assert_eq!(way(false, true, || None::<((), bool)>), Way::Nobody, "Explorer does not run, or hangs");
        assert_eq!(way(false, true, || Some(((), true))), Way::Nobody, "Explorer runs as administrator itself");
    }
}
