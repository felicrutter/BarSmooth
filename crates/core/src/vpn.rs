//! The VPN connections of Windows: one list out of the two places that know them, and what dialling one takes.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vpn {
    pub name: String,
    pub connected: bool,
}

/// Each name once: a VPN for all users can be called like one of this user, and both places can know the same one.
pub fn join(known: Vec<Vpn>, book: impl IntoIterator<Item = Vpn>) -> Vec<Vpn> {
    let mut all: Vec<Vpn> = vec![];
    for v in known.into_iter().chain(book) {
        match all.iter_mut().find(|a| a.name == v.name) {
            Some(a) => a.connected |= v.connected,
            None => all.push(v),
        }
    }
    all
}

/// What a VPN accepts, and what Windows has for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Has {
    /// Every connection takes a new code.
    pub one_time: bool,
    /// EAP can say who it is without a question.
    pub identity: bool,
    /// It was set up to use the login of Windows.
    pub windows: bool,
    /// The certificate of this computer is enough.
    pub certificate: bool,
    /// A password is saved.
    pub password: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Login {
    Identity,
    /// Without a name and a password RAS takes the login of Windows.
    Windows,
    Certificate,
    Saved,
}
impl Has {
    /// `None`: somebody has to be asked. It must not be dialled then, as RAS would send the login of Windows to the server.
    pub fn login(self) -> Option<Login> {
        match self {
            Has { one_time: true, .. } => None,
            Has { identity: true, .. } => Some(Login::Identity),
            Has { windows: true, .. } => Some(Login::Windows),
            Has { certificate: true, .. } => Some(Login::Certificate),
            Has { password: true, .. } => Some(Login::Saved),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_listed_once_and_connected_if_one_of_them_is() {
        let v = |name: &str, connected| Vpn { name: name.into(), connected };
        let all = join(vec![v("Store", true), v("Work", false)], [v("Store", false), v("Office", false), v("Office", true), v("Work", true), v("Home", false)]);
        assert_eq!(all, [v("Store", true), v("Work", true), v("Office", true), v("Home", false)]);
    }
    #[test]
    fn nothing_is_dialled_that_has_to_ask() {
        let none = Has::default();
        assert_eq!(none.login(), None);
        assert_eq!(Has { password: true, ..none }.login(), Some(Login::Saved));
        assert_eq!(Has { password: true, one_time: true, ..none }.login(), None, "the saved code is an old one");
        assert_eq!(Has { password: true, windows: true, ..none }.login(), Some(Login::Windows));
        assert_eq!(Has { identity: true, password: true, ..none }.login(), Some(Login::Identity));
        assert_eq!(Has { certificate: true, ..none }.login(), Some(Login::Certificate));
    }
}
