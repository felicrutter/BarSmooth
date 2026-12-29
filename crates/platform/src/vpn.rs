//! The VPN connections that are set up in Windows: which there are, and connecting them.
//!
//! `Windows.Networking.Vpn` knows those of apps from the Store, but leaves out others that the settings of Windows show, without an error
//! (#1745). Those are in the phone books of RAS.
use crate::util::text;
pub use smooth_core::vpn::Vpn;
use smooth_core::vpn::{join, Has, Login};
use std::mem::size_of;
use std::ptr::{addr_of_mut, null_mut};
use std::time::Duration;
use windows::core::{Interface, Result, BOOL, PCWSTR};
use windows::Networking::Vpn::*;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows::Win32::NetworkManagement::Rras::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};

pub const PAGE: &str = "ms-settings:network-vpn";

fn profiles() -> Result<(VpnManagementAgent, Vec<IVpnProfile>)> {
    let a = VpnManagementAgent::new()?;
    let all = a.GetProfilesAsync()?.join()?.into_iter().collect();
    Ok((a, all))
}
pub fn list() -> Vec<Vpn> {
    let one = |p: &IVpnProfile| {
        // Those of apps from the Store have a type of their own.
        let state = p.cast::<VpnNativeProfile>().and_then(|p| p.ConnectionStatus()).or_else(|_| p.cast::<VpnPlugInProfile>()?.ConnectionStatus());
        Some(Vpn { name: p.ProfileName().ok()?.to_string(), connected: state == Ok(VpnManagementConnectionStatus::Connected) })
    };
    let known = profiles().map_or(vec![], |(_, all)| all.iter().filter_map(one).collect());
    let up: Vec<String> = connections().iter().filter(|c| connected(c.hrasconn)).map(|c| text(&c.szEntryName)).collect();
    let book = entries().into_iter().map(|e| text(&e.szEntryName)).map(|name| Vpn { connected: up.contains(&name), name });
    join(known, book)
}
/// Whether that worked. It can take long, and somebody may have to approve it on a phone.
pub fn switch(name: &str, on: bool) -> bool {
    let known = profiles().ok().and_then(|(a, all)| {
        let p = all.into_iter().find(|p| p.ProfileName().is_ok_and(|n| n == name))?;
        let a = if on { a.ConnectProfileAsync(&p) } else { a.DisconnectProfileAsync(&p) };
        Some(a.and_then(|a| a.join()) == Ok(VpnManagementErrorStatus::Ok))
    });
    match on {
        true => known.unwrap_or_else(|| dial(name)),
        // Another one of the same name can still be there. If there is none and never was, it has ended by itself.
        false => hang_up(name).unwrap_or(known != Some(false)),
    }
}
/// `changed` hears of every connection of RAS that begins or ends, until it says `false`. `false` from here: there is nothing to hear.
pub fn watch(changed: impl Fn() -> bool + Send + 'static) -> bool {
    let Ok(event) = (unsafe { CreateEventW(None, false, false, None) }) else { return false };
    if unsafe { RasConnectionNotificationW(HRASCONN(INVALID_HANDLE_VALUE.0), event, RASCN_Connection | RASCN_Disconnection) } != 0 {
        let _ = unsafe { CloseHandle(event) };
        return false;
    }
    let event = event.0 as isize;
    // RAS keeps the event, so it stays open.
    crate::util::thread("vpn-watch", move || while unsafe { WaitForSingleObject(HANDLE(event as _), INFINITE) } == WAIT_OBJECT_0 && changed() {});
    true
}

/// Everything RAS lists; it says how much room that takes. `first` carries the size of one.
fn rows<T: Clone>(first: T, read: impl Fn(*mut T, &mut u32, &mut u32) -> u32) -> Vec<T> {
    let mut v = vec![first.clone()];
    // More can be added between two calls, but not for ever.
    for _ in 0..4 {
        let (mut bytes, mut n) = ((v.len() * size_of::<T>()) as u32, 0);
        match read(v.as_mut_ptr(), &mut bytes, &mut n) {
            0 => {
                v.truncate(n as usize);
                return v;
            }
            ERROR_BUFFER_TOO_SMALL => v.resize((bytes as usize).div_ceil(size_of::<T>()).max(v.len() + 1), first.clone()),
            _ => break,
        }
    }
    vec![]
}
/// The VPNs in the phone books of this user and of all users.
fn entries() -> Vec<RASENTRYNAMEW> {
    let first = RASENTRYNAMEW { dwSize: size_of::<RASENTRYNAMEW>() as u32, ..Default::default() };
    let mut all = rows(first, |p, bytes, n| unsafe { RasEnumEntriesW(PCWSTR::null(), PCWSTR::null(), Some(p), bytes, n) });
    // Modems and PPPoE are in the same books.
    all.retain(|e| properties(e).is_some_and(|p| p.dwType == RASET_Vpn));
    all
}
fn properties(e: &RASENTRYNAMEW) -> Option<RASENTRYW> {
    let (book, name) = (PCWSTR(e.szPhonebookPath.as_ptr()), PCWSTR(e.szEntryName.as_ptr()));
    let mut bytes = 0;
    unsafe { RasGetEntryPropertiesW(book, name, None, &mut bytes, None, None) };
    // It can be longer than the structure, with other numbers to dial behind it.
    let mut room = vec![RASENTRYW::default(); (bytes as usize).div_ceil(size_of::<RASENTRYW>()).max(1)];
    room[0].dwSize = size_of::<RASENTRYW>() as u32;
    let mut bytes = (room.len() * size_of::<RASENTRYW>()) as u32;
    (unsafe { RasGetEntryPropertiesW(book, name, Some(room.as_mut_ptr()), &mut bytes, None, None) } == 0).then(|| room[0])
}
fn connections() -> Vec<RASCONNW> {
    let first = RASCONNW { dwSize: size_of::<RASCONNW>() as u32, ..Default::default() };
    rows(first, |p, bytes, n| unsafe { RasEnumConnectionsW(Some(p), bytes, n) })
}
fn named(name: &str) -> Vec<HRASCONN> {
    connections().iter().filter(|c| text(&c.szEntryName) == name).map(|c| c.hrasconn).collect()
}
/// `None` when it is gone.
fn state(c: HRASCONN) -> Option<RASCONNSTATE> {
    let mut s = RASCONNSTATUSW { dwSize: size_of::<RASCONNSTATUSW>() as u32, ..Default::default() };
    (unsafe { RasGetConnectStatusW(c, &mut s) } == 0).then_some(s.rasconnstate)
}
fn connected(c: HRASCONN) -> bool {
    state(c) == Some(RASCS_Connected)
}

/// Who EAP says we are. Secrets can be in it, so it goes as soon as it was used.
struct Identity(*mut RASEAPUSERIDENTITYW);
impl Drop for Identity {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { RasFreeEapUserIdentityW(self.0) };
        }
    }
}
/// With what Windows has saved. Whatever else it needs to know, its settings ask for. Waits until it is done, which can take a minute.
fn dial(name: &str) -> bool {
    // RAS would count us as a second user of it, and hanging up once would not end it any more.
    if named(name).into_iter().any(connected) {
        return true;
    }
    // Of two with the same name that of this user.
    let Some(e) = entries().into_iter().filter(|e| text(&e.szEntryName) == name).min_by_key(|e| e.dwFlags != REN_User) else { return false };
    let Some(p) = properties(&e) else { return false };
    let book = PCWSTR(e.szPhonebookPath.as_ptr());
    // The password comes as a handle, never as text.
    let mut who = RASDIALPARAMSW { dwSize: size_of::<RASDIALPARAMSW>() as u32, szEntryName: e.szEntryName, ..Default::default() };
    let mut password = BOOL::default();
    if unsafe { RasGetEntryDialParamsW(book, &mut who, &mut password) } != 0 {
        return false;
    }
    let mut eap = Identity(null_mut());
    let asked = unsafe { RasGetEapUserIdentityW(book, PCWSTR(e.szEntryName.as_ptr()), RASEAPF_NonInteractive, HWND::default(), &mut eap.0) };
    if !matches!(asked, 0 | ERROR_INVALID_FUNCTION_FOR_ENTRY) {
        return false;
    }
    let has = Has {
        one_time: p.dwfOptions2 & RASEO2_AuthTypeIsOtp != 0,
        identity: asked == 0 && !eap.0.is_null(),
        windows: p.dwfOptions & RASEO_UseLogonCredentials != 0,
        // Any other protocol it may fall back to wants a login.
        certificate: p.dwfOptions2 & RASEO2_RequireMachineCertificates != 0 && p.dwVpnStrategy == VS_Ikev2Only,
        password: password.as_bool(),
    };
    let mut more = RASDIALEXTENSIONS { dwSize: size_of::<RASDIALEXTENSIONS>() as u32, ..Default::default() };
    match has.login() {
        None => return false,
        Some(Login::Identity) => unsafe {
            who.szUserName = (*eap.0).szUserName;
            more.RasEapInfo = RASEAPINFO { dwSizeofEapInfo: (*eap.0).dwSizeofEapInfo, pbEapInfo: addr_of_mut!((*eap.0).pbEapInfo).cast() };
        },
        Some(Login::Windows) => (who.szUserName, who.szPassword) = ([0; 257], [0; 257]),
        Some(Login::Certificate | Login::Saved) => {}
    }
    let mut c = HRASCONN::default();
    // Without somebody to notify it returns when it is done.
    let error = unsafe { RasDialW(Some(&more), book, &who, 0, None, &mut c) };
    // What failed still has to be let go, or it stays half open. What somebody else is dialling is not ours.
    if !matches!(error, 0 | ERROR_DIAL_ALREADY_IN_PROGRESS) && !c.is_invalid() {
        end(c);
    }
    error == 0
}
/// `None` when there is no such connection.
fn hang_up(name: &str) -> Option<bool> {
    named(name).into_iter().map(end).reduce(|a, b| a && b)
}
/// Windows only starts to hang up, and wants to be left alone until the connection is gone. Asking for it is the way it describes.
fn end(c: HRASCONN) -> bool {
    if unsafe { RasHangUpW(c) } != 0 {
        return state(c).is_none();
    }
    (0..100).any(|_| {
        let gone = state(c).is_none();
        if !gone {
            std::thread::sleep(Duration::from_millis(100));
        }
        gone
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_ask_again_when_there_is_too_little_room() {
        let read = |have: u32| {
            move |p: *mut u32, bytes: &mut u32, n: &mut u32| {
                let room = *bytes / 4;
                (*bytes, *n) = (have * 4, have);
                if room < have {
                    return ERROR_BUFFER_TOO_SMALL;
                }
                (0..have).for_each(|i| unsafe { *p.add(i as usize) = i });
                0
            }
        };
        assert_eq!(rows(9, read(3)), [0, 1, 2]);
        assert!(rows(9, read(0)).is_empty());
        assert!(rows(9, |_, _, _| 5).is_empty());
        assert!(rows(9, |_, _, _| ERROR_BUFFER_TOO_SMALL).is_empty());
    }
    /// RAS refuses a structure of another size. These are the ones of `ras.h` for Windows 10 and later.
    #[test]
    fn the_structures_are_as_long_as_those_of_windows() {
        let sizes = [size_of::<RASENTRYNAMEW>(), size_of::<RASENTRYW>(), size_of::<RASCONNW>(), size_of::<RASCONNSTATUSW>(), size_of::<RASDIALPARAMSW>(), size_of::<RASDIALEXTENSIONS>()];
        assert_eq!(sizes, [1048, 6724, 1388, 608, 2120, 60]);
        assert_eq!(std::mem::offset_of!(RASEAPUSERIDENTITYW, pbEapInfo), 520);
    }
}
