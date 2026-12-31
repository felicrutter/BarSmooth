//! How fast the connection is, measured against the speed test of Cloudflare. It runs only when somebody asks, and
//! sends nothing but empty bytes: no name, no cookie.
use crate::web::Handle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::{ERROR_CANCELLED, E_FAIL};
use windows::Win32::Networking::WinHttp::*;

/// The endpoints are documented for measuring: https://developers.cloudflare.com/network-quality/
const HOST: &str = "speed.cloudflare.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Latency,
    Download,
    Upload,
}

/// How far a test has come. Speeds in megabits a second, the latency in milliseconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Test {
    pub phase: Option<Phase>,
    pub ping: Option<f32>,
    pub down: Option<f32>,
    pub up: Option<f32>,
    /// What the part under way measures this moment.
    pub now: f32,
    /// The data centre that answered, as Cloudflare names it: IST, FRA.
    pub place: Option<String>,
}

/// How long each of the two speeds is measured.
const SPELL: Duration = Duration::from_secs(8);
/// No single question goes on much longer than that.
const LONGEST: Duration = Duration::from_secs(12);
const PINGS: usize = 10;
const FIRST: u64 = 100_000;
/// Cloudflare refuses more than that in one go.
const MOST_DOWN: u64 = 50_000_000;
const MOST_UP: u64 = 25_000_000;
/// How often the part under way is told.
const TELL: Duration = Duration::from_millis(150);

/// Measures, telling `tell` how it goes, until it is done or `stop` is set. A stop is an error, `ERROR_CANCELLED`.
pub fn run(stop: &AtomicBool, mut tell: impl FnMut(&Test)) -> Result<Test> {
    let mut t = Test { phase: Some(Phase::Latency), ..Default::default() };
    tell(&t);
    let s = Session::open(stop)?;

    let mut pings = vec![];
    for i in 0..=PINGS {
        let r = s.request("GET", "/__down?bytes=0")?;
        let from = Instant::now();
        s.send(&r, 0)?;
        s.receive(&r)?;
        let took = from.elapsed().as_secs_f32() * 1000.0;
        if t.place.is_none() {
            t.place = header(&r, "colo");
        }
        s.drain(&r, |_| Ok(()))?;
        // The first one also makes the connection.
        if i > 0 {
            pings.push(took);
            t.now = took;
            tell(&t);
        }
    }
    t.ping = median(&mut pings);
    let ping = Duration::from_secs_f32(t.ping.unwrap_or(0.0) / 1000.0);

    t.phase = Some(Phase::Download);
    t.now = 0.0;
    tell(&t);
    let mut done = vec![];
    let (begun, mut size) = (Instant::now(), FIRST);
    while begun.elapsed() < SPELL {
        let asked = s.request("GET", &format!("/__down?bytes={size}")).and_then(|r| {
            s.send(&r, 0)?;
            s.receive(&r)?;
            Ok(r)
        });
        let r = match asked {
            Ok(r) => r,
            Err(e) if done.is_empty() || stopped(&e) => return Err(e),
            // What has been measured is enough.
            Err(_) => break,
        };
        let (from, mut got, mut told) = (Instant::now(), 0u64, Instant::now());
        let cut = s.drain(&r, |n| {
            got += n;
            if told.elapsed() >= TELL {
                told = Instant::now();
                t.now = mbps(got, from.elapsed());
                tell(&t);
            }
            Ok(())
        });
        let took = from.elapsed();
        done.push((got, took));
        if cut.is_err() || took > LONGEST {
            break;
        }
        size = grow(size, took, MOST_DOWN);
    }
    t.down = rate(&done);
    s.stopped()?;

    t.phase = Some(Phase::Upload);
    t.now = 0.0;
    tell(&t);
    let chunk = vec![b'0'; 64 * 1024];
    let mut done = vec![];
    let (begun, mut size) = (Instant::now(), FIRST);
    while begun.elapsed() < SPELL {
        let from = Instant::now();
        let mut sent = 0u64;
        let whole = (|| {
            let r = s.request("POST", "/__up")?;
            unsafe { WinHttpAddRequestHeaders(r.0, &"Content-Type: text/plain".encode_utf16().collect::<Vec<_>>(), WINHTTP_ADDREQ_FLAG_ADD)? };
            s.send(&r, size as u32)?;
            let mut told = Instant::now();
            while sent < size {
                s.stopped()?;
                if from.elapsed() > LONGEST {
                    return Ok(false);
                }
                let n = chunk.len().min((size - sent) as usize);
                let mut w = 0;
                unsafe { WinHttpWriteData(r.0, Some(chunk.as_ptr() as _), n as u32, &mut w)? };
                sent += w as u64;
                if told.elapsed() >= TELL {
                    told = Instant::now();
                    t.now = mbps(sent, from.elapsed());
                    tell(&t);
                }
            }
            s.receive(&r)?;
            s.drain(&r, |_| Ok(()))?;
            Ok(true)
        })();
        let whole = match whole {
            Ok(w) => w,
            Err(e) if done.is_empty() || stopped(&e) => return Err(e),
            Err(_) => false,
        };
        // The answer comes a ping after the last byte.
        let took = from.elapsed().saturating_sub(ping).max(Duration::from_millis(1));
        done.push((sent, took));
        if !whole {
            break;
        }
        size = grow(size, took, MOST_UP);
    }
    t.up = rate(&done);
    t.phase = None;
    t.now = 0.0;
    tell(&t);
    Ok(t)
}

/// The test was stopped by whoever started it.
pub fn stopped(e: &Error) -> bool {
    e.code() == ERROR_CANCELLED.to_hresult()
}

struct Session<'a> {
    _s: Handle,
    c: Handle,
    stop: &'a AtomicBool,
}
impl<'a> Session<'a> {
    fn open(stop: &'a AtomicBool) -> Result<Session<'a>> {
        unsafe {
            let agent = HSTRING::from(concat!("Smooth/", env!("CARGO_PKG_VERSION")));
            let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
            WinHttpSetTimeouts(s.0, 5000, 5000, 10000, 10000)?;
            let c = Handle::new(WinHttpConnect(s.0, &HSTRING::from(HOST), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
            Ok(Session { _s: s, c, stop })
        }
    }
    fn stopped(&self) -> Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            Err(ERROR_CANCELLED.into())
        } else {
            Ok(())
        }
    }
    fn request(&self, verb: &str, path: &str) -> Result<Handle> {
        self.stopped()?;
        unsafe {
            let r = Handle::new(WinHttpOpenRequest(self.c.0, &HSTRING::from(verb), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
            let off = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_REDIRECTS;
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off.to_ne_bytes()))?;
            Ok(r)
        }
    }
    /// Sends the head of the question; a body of `length` bytes is written after it.
    fn send(&self, r: &Handle, length: u32) -> Result<()> {
        unsafe { WinHttpSendRequest(r.0, None, None, 0, length, 0) }
    }
    fn receive(&self, r: &Handle) -> Result<()> {
        unsafe {
            WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
            let (mut code, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
            if code != 200 {
                return Err(Error::new(E_FAIL, format!("HTTP {code}")));
            }
            Ok(())
        }
    }
    /// Reads the answer to its end and lets it go, telling `got` of every piece.
    fn drain(&self, r: &Handle, mut got: impl FnMut(u64) -> Result<()>) -> Result<()> {
        let mut b = vec![0u8; 64 * 1024];
        loop {
            self.stopped()?;
            let mut n = 0;
            unsafe { WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)? };
            if n == 0 {
                return Ok(());
            }
            got(n as u64)?;
        }
    }
}

fn header(r: &Handle, name: &str) -> Option<String> {
    let mut b = [0u16; 64];
    let mut n = size_of_val(&b) as u32;
    unsafe { WinHttpQueryHeaders(r.0, WINHTTP_QUERY_CUSTOM, &HSTRING::from(name), Some(b.as_mut_ptr() as _), &mut n, std::ptr::null_mut()).ok()? };
    let s = String::from_utf16_lossy(&b[..(n as usize / 2).min(b.len())]);
    let s = s.trim();
    // A short name of letters, nothing else is shown.
    (!s.is_empty() && s.len() <= 8 && s.chars().all(|c| c.is_ascii_alphanumeric())).then(|| s.to_ascii_uppercase())
}

fn mbps(bytes: u64, took: Duration) -> f32 {
    (bytes as f64 * 8.0 / took.as_secs_f64().max(1e-3) / 1e6) as f32
}
fn median(v: &mut [f32]) -> Option<f32> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f32::total_cmp);
    let m = v.len() / 2;
    Some(if v.len().is_multiple_of(2) { (v[m - 1] + v[m]) / 2.0 } else { v[m] })
}
/// What comes next after `size` took that long: more, while it was quick.
fn grow(size: u64, took: Duration, most: u64) -> u64 {
    if took < Duration::from_millis(1000) {
        (size * 4).min(most)
    } else {
        size
    }
}
/// The speed from what was moved. Short ones say more about the latency than about the speed, so they only count
/// when there is nothing else.
fn rate(done: &[(u64, Duration)]) -> Option<f32> {
    let long: Vec<_> = done.iter().filter(|d| d.1 >= Duration::from_millis(250)).collect();
    let all: Vec<_> = if long.is_empty() { done.iter().collect() } else { long };
    let bytes: u64 = all.iter().map(|d| d.0).sum();
    let took: Duration = all.iter().map(|d| d.1).sum();
    (bytes > 0 && !took.is_zero()).then(|| mbps(bytes, took))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    #[test]
    fn the_median_is_in_the_middle() {
        assert_eq!(median(&mut []), None);
        assert_eq!(median(&mut [30.0, 10.0, 20.0]), Some(20.0));
        assert_eq!(median(&mut [40.0, 10.0, 20.0, 30.0]), Some(25.0));
    }
    #[test]
    fn questions_grow_while_they_are_quick() {
        assert_eq!(grow(FIRST, ms(20), MOST_DOWN), 400_000);
        assert_eq!(grow(80_000_000, ms(300), MOST_DOWN), MOST_DOWN);
        assert_eq!(grow(25_000_000, ms(1500), MOST_DOWN), 25_000_000);
    }
    #[test]
    fn only_long_questions_tell_the_speed() {
        assert_eq!(rate(&[]), None);
        assert_eq!(rate(&[(0, ms(10))]), None);
        // 1 MB in 10 ms would be 800 Mbps; it is left out beside 10 MB in a second.
        let r = rate(&[(1_000_000, ms(10)), (10_000_000, ms(1000))]).unwrap();
        assert!((r - 80.0).abs() < 0.01, "{r}");
        let r = rate(&[(100_000, ms(100))]).unwrap();
        assert!((r - 8.0).abs() < 0.01, "{r}");
    }
    #[test]
    fn a_stop_is_told_apart() {
        assert!(stopped(&ERROR_CANCELLED.into()));
        assert!(!stopped(&E_FAIL.into()));
        let stop = AtomicBool::new(true);
        let mut heard = 0;
        assert!(run(&stop, |_| heard += 1).is_err_and(|e| stopped(&e)));
        assert_eq!(heard, 1, "nothing was asked");
    }
}
#[cfg(test)]
mod live {
    #[test]
    #[ignore = "measures the real connection"]
    fn measure() {
        let stop = std::sync::atomic::AtomicBool::new(false);
        let mut last = None;
        let t = super::run(&stop, |t| {
            if last != t.phase {
                last = t.phase;
                eprintln!("{t:?}");
            }
        });
        eprintln!("{t:?}");
    }
}
