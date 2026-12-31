//! Fetching documents, and new versions of the program.
use smooth_core::cards::{Address, DATA_MAX};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_TOO_LARGE, ERROR_TIMEOUT, E_INVALIDARG};
use windows::Win32::Networking::WinHttp::*;

pub(crate) struct Handle(pub(crate) *mut c_void);
impl Handle {
    pub(crate) fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

pub fn get(url: &str) -> Result<String> {
    get_up_to(url, LIMIT)
}
/// The same for what may be longer.
pub fn get_up_to(url: &str, limit: usize) -> Result<String> {
    fetch(url, limit, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// What is longer than `limit` bytes is an error: a part of it could be taken for the whole. `so_far` hears how many there are.
pub fn fetch(url: &str, limit: usize, so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    match ask(&Target::of(url)?, limit, None, so_far)? {
        Said::All(b) => Ok(b),
        Said::Elsewhere(..) => Err(ERROR_ACCESS_DENIED.into()),
    }
}

/// How long the answer to a card may take, and how often a server can send it on.
const CARD_TIME: Duration = Duration::from_secs(20);
const CARD_HOPS: usize = 3;
/// Nothing has left this computer: there was no network, or nobody knows the host.
pub fn unsent(e: &Error) -> bool {
    e.code() == HRESULT::from_win32(ERROR_WINHTTP_NAME_NOT_RESOLVED)
}
/// What the address of a card says. The user has agreed to one host, so the answer has to come from there, and nothing
/// goes along with the question: no cookie, no name, no password.
pub fn card(a: &Address) -> Result<Vec<u8>> {
    let until = Instant::now() + CARD_TIME;
    follow(a.clone(), |a| {
        let t = Target::of(a.url())?;
        // Windows takes an address apart by itself. It must not come to another host than the one that was on show.
        if a.host() != t.place() {
            return Err(E_INVALIDARG.into());
        }
        ask(&t, DATA_MAX, Some(until), |_| {})
    })
}
/// Goes along with a server that sends one on, but not to another host.
fn follow(mut a: Address, ask: impl Fn(&Address) -> Result<Said>) -> Result<Vec<u8>> {
    for _ in 0..=CARD_HOPS {
        match ask(&a)? {
            Said::All(b) => return Ok(b),
            Said::Elsewhere(to) => a = a.redirected(&to).ok_or(ERROR_ACCESS_DENIED)?,
        }
    }
    Err(ERROR_ACCESS_DENIED.into())
}

struct Target {
    host: HSTRING,
    port: u16,
    path: HSTRING,
    secure: bool,
}
impl Target {
    fn of(url: &str) -> Result<Target> {
        unsafe {
            let wide: Vec<u16> = url.encode_utf16().collect();
            // A length of 0 tells WinHTTP to look for a terminating NUL, which wide does not have.
            if wide.is_empty() {
                return Err(E_INVALIDARG.into());
            }
            let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
            WinHttpCrackUrl(&wide, 0, &mut u)?;
            // Nothing the shell fetches has a reason to travel unencrypted.
            if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
                return Err(E_INVALIDARG.into());
            }
            let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
            // SAFETY: the host pointer lies inside wide, which outlives this block.
            let after = u.lpszHostName.0.offset_from(wide.as_ptr()) as usize + u.dwHostNameLength as usize;
            Ok(Target { host, port: u.nPort, path: HSTRING::from_wide(&request_path(&wide[after..])), secure: true })
        }
    }
    /// The host as an address names it: in small letters, and with its port only if that is not the usual one.
    fn place(&self) -> String {
        let host = self.host.to_string_lossy().to_ascii_lowercase();
        if self.port == 443 {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }
}
enum Said {
    All(Vec<u8>),
    /// The server sends one on to that address.
    Elsewhere(String),
}

/// With an end, `until`, it is a card that asks: it is told where a server sends it instead of going there, and no
/// server can hold it up with one byte after the other.
fn ask(t: &Target, limit: usize, until: Option<Instant>, mut so_far: impl FnMut(usize)) -> Result<Said> {
    unsafe {
        let agent = HSTRING::from(concat!("Smooth/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10000)?;
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &t.host, t.port, 0))?;
        let flags = if t.secure { WINHTTP_FLAG_SECURE } else { Default::default() };
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &t.path, None, None, std::ptr::null(), flags))?;
        if until.is_some() {
            let off = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off.to_ne_bytes()))?;
        }
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if until.is_some() && matches!(code, 301 | 302 | 303 | 307 | 308) {
            // Longer than any address that would be asked.
            let mut to = [0u16; 4096];
            let mut n = size_of_val(&to) as u32;
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_LOCATION, None, Some(to.as_mut_ptr() as _), &mut n, std::ptr::null_mut())?;
            return Ok(Said::Elsewhere(String::from_utf16_lossy(&to[..(n as usize / 2).min(to.len())])));
        }
        if code != 200 {
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut most = b.len() as u32;
            if let Some(until) = until {
                // Reading waits until all that was asked for is there, so it is only asked for what has come.
                WinHttpQueryDataAvailable(r.0, &mut most)?;
                if Instant::now() > until {
                    return Err(ERROR_TIMEOUT.into());
                }
                if most == 0 {
                    break;
                }
            }
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, most.min(b.len() as u32), &mut n)?;
            if n == 0 {
                break;
            }
            if out.len() + n as usize > limit {
                return Err(ERROR_FILE_TOO_LARGE.into());
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
        }
        Ok(Said::All(out))
    }
}

/// What follows the host in a URL, as the path of a request: `:port` is dropped, a missing path
/// becomes `/` (also before a query), and the `#fragment` is never sent.
fn request_path(rest: &[u16]) -> Vec<u16> {
    let rest = rest.strip_prefix(&[b':' as u16]).map_or(rest, |r| {
        let n = r.iter().take_while(|c| (b'0' as u16..=b'9' as u16).contains(c)).count();
        &r[n..]
    });
    let rest = &rest[..rest.iter().position(|c| *c == b'#' as u16).unwrap_or(rest.len())];
    let mut out = vec![];
    if rest.first() != Some(&(b'/' as u16)) {
        out.push(b'/' as u16);
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path(s: &str) -> String {
        String::from_utf16(&request_path(&s.encode_utf16().collect::<Vec<_>>())).unwrap()
    }
    #[test]
    fn a_missing_path_is_the_root() {
        assert_eq!(path(""), "/");
        assert_eq!(path("?ics=1"), "/?ics=1");
        assert_eq!(path(":8443"), "/");
        assert_eq!(path(":8443?x=1#f"), "/?x=1");
    }
    #[test]
    fn paths_stay_and_fragments_go() {
        assert_eq!(path("/a/b?x=1#frag"), "/a/b?x=1");
        assert_eq!(path(":443/cal.ics#top"), "/cal.ics");
    }
    #[test]
    fn only_https_is_fetched() {
        assert!(fetch("http://example.com/a", 10, |_| {}).is_err());
        assert!(fetch("", 10, |_| {}).is_err());
    }
    /// A server that says that once to whoever asks, and hands on the question.
    fn server(answer: Vec<u8>, pause: Duration) -> (Target, std::sync::mpsc::Receiver<String>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let t = Target { host: "127.0.0.1".into(), port: l.local_addr().unwrap().port(), path: "/a".into(), secure: false };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for c in l.incoming() {
                let (mut c, mut b) = (c.unwrap(), [0u8; 4096]);
                let n = c.read(&mut b).unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&b[..n]).into_owned());
                for part in if pause.is_zero() { answer.chunks(65536) } else { answer.chunks(60) } {
                    if c.write_all(part).is_err() {
                        break;
                    }
                    std::thread::sleep(pause);
                }
            }
        });
        (t, rx)
    }
    fn soon() -> Option<Instant> {
        Some(Instant::now() + Duration::from_secs(20))
    }
    #[test]
    fn a_card_is_told_where_it_is_sent_and_others_go_there() {
        let (to, asked) = server(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi".to_vec(), Duration::ZERO);
        let there = format!("http://127.0.0.1:{}/b", to.port);
        for code in [301, 302, 303, 307, 308] {
            let moved = || server(format!("HTTP/1.1 {code} Moved\r\nLocation: {there}\r\nSet-Cookie: a=b\r\nContent-Length: 0\r\n\r\n").into_bytes(), Duration::ZERO);
            assert!(matches!(ask(&moved().0, 10, soon(), |_| {}), Ok(Said::Elsewhere(a)) if a == there), "{code}");
            assert!(asked.try_recv().is_err(), "nobody was there");
            // As ever for all the others.
            assert!(matches!(ask(&moved().0, 10, None, |_| {}), Ok(Said::All(b)) if b == b"hi"), "{code}");
            assert!(asked.recv().unwrap().starts_with("GET /b "));
        }
    }
    #[test]
    fn a_card_follows_only_to_the_same_host() {
        let a = Address::parse("https://example.com/a").unwrap();
        let seen = std::cell::RefCell::new(vec![]);
        let go = |to: &'static str| {
            seen.borrow_mut().clear();
            follow(a.clone(), |a| {
                seen.borrow_mut().push(a.url().to_owned());
                Ok(if a.url().ends_with("/end") { Said::All(b"hi".to_vec()) } else { Said::Elsewhere(to.into()) })
            })
        };
        assert_eq!(go("/end").unwrap(), b"hi");
        for to in ["https://evil.example/end", "http://example.com/end", "//evil.example/end", "https://example.com@evil.example/end", ""] {
            assert!(go(to).is_err(), "{to}");
            assert_eq!(*seen.borrow(), ["https://example.com/a"], "{to}");
        }
        assert!(go("/again").is_err());
        assert_eq!(seen.borrow().len(), 1 + CARD_HOPS, "not for ever");
    }
    #[test]
    fn a_question_of_a_card_says_nothing_about_anybody() {
        let (t, asked) = server(b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Negotiate\r\nWWW-Authenticate: NTLM\r\nContent-Length: 0\r\n\r\n".to_vec(), Duration::ZERO);
        assert!(ask(&t, 10, soon(), |_| {}).is_err());
        let said = asked.recv().unwrap();
        let mut names: Vec<_> = said.lines().skip(1).filter_map(|l| Some(l.split_once(':')?.0.to_ascii_lowercase())).collect();
        names.sort();
        assert_eq!(names, ["connection", "host", "user-agent"], "{said}");
        assert!(said.contains(concat!("Smooth/", env!("CARGO_PKG_VERSION"), "\r\n")));
        assert!(asked.recv_timeout(Duration::from_millis(300)).is_err(), "no second try with the name of the user");
    }
    #[test]
    fn an_answer_that_is_too_long_or_too_slow_is_given_up() {
        // It says that it is short.
        let mut long = b"HTTP/1.1 200 OK\r\n\r\n".to_vec();
        long.resize(300_000, b'a');
        assert_eq!(ask(&server(long, Duration::ZERO).0, 100_000, soon(), |n| assert!(n <= 100_000)).err().map(|e| e.code()), Some(ERROR_FILE_TOO_LARGE.into()));
        let mut slow = b"HTTP/1.1 200 OK\r\nContent-Length: 6000\r\n\r\n".to_vec();
        slow.resize(6000, b'a');
        let from = Instant::now();
        let got = ask(&server(slow, Duration::from_millis(100)).0, 10_000, Some(from + Duration::from_millis(500)), |_| {});
        assert_eq!(got.err().map(|e| e.code()), Some(ERROR_TIMEOUT.into()));
        assert!(from.elapsed() < Duration::from_secs(5));
    }
    #[test]
    fn windows_finds_the_same_host_in_an_address() {
        for s in [
            "https://example.com",
            "https://EXAMPLE.com:8443/a?b=c@d.example#e",
            "https://example.com?a=https://evil.example",
            "https://example.com/@evil.example:80",
            "https://192.168.1.20/a",
            "https://example.com#@evil.example/",
        ] {
            assert_eq!(Address::parse(s).unwrap().host(), Target::of(s).unwrap().place(), "{s}");
        }
    }
}
