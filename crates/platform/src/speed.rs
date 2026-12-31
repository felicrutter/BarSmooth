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

/// The same steps as Cloudflare's own test, one after the other: downloads and uploads take turns, from small to large.
/// What it cannot give is left out: more than 50 MB down it refuses.
const STEPS: [(Phase, u64, usize); 11] = [
    (Phase::Download, 100_000, 10),
    (Phase::Download, 1_000_000, 8),
    (Phase::Upload, 100_000, 8),
    (Phase::Download, 10_000_000, 6),
    (Phase::Upload, 1_000_000, 6),
    (Phase::Download, 25_000_000, 4),
    (Phase::Upload, 10_000_000, 4),
    (Phase::Download, 50_000_000, 3),
    (Phase::Upload, 25_000_000, 4),
    (Phase::Upload, 50_000_000, 3),
    (Phase::Download, 50_000_000, 2),
];
/// Once one of them takes that long, the larger ones of that way are not asked: they would say no more.
const ENOUGH: Duration = Duration::from_secs(1);
/// Shorter ones say more about the latency than about the speed.
const SHORTEST: Duration = Duration::from_millis(10);
/// No single question goes on much longer than that.
const LONGEST: Duration = Duration::from_secs(12);
/// As Cloudflare: one to make the connection, then twenty.
const PINGS: usize = 20;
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
        // What the server spent on it is not on the way.
        let took = from.elapsed().saturating_sub(server_time(&r).unwrap_or_default()).as_secs_f32() * 1000.0;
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

    let (mut downs, mut ups) = (vec![], vec![]);
    let (mut down_done, mut up_done) = (false, false);
    let chunk = vec![b'0'; 256 * 1024];
    for (way, size, times) in STEPS {
        let done = if way == Phase::Download { &mut down_done } else { &mut up_done };
        if *done {
            continue;
        }
        t.phase = Some(way);
        t.now = 0.0;
        tell(&t);
        for _ in 0..times {
            let measured = if way == Phase::Download { down(&s, size, &mut t, &mut tell) } else { up(&s, size, ping, &chunk, &mut t, &mut tell) };
            let nothing = downs.is_empty() && ups.is_empty();
            let (rates, best) = if way == Phase::Download { (&mut downs, &mut t.down) } else { (&mut ups, &mut t.up) };
            let (bytes, took, whole) = match measured {
                Ok(m) => m,
                // Without a first answer there is no test.
                Err(e) if stopped(&e) || nothing => return Err(e),
                // What has been measured is enough.
                Err(_) => {
                    *done = true;
                    break;
                }
            };
            if took >= SHORTEST && bytes > 0 {
                rates.push(mbps(bytes, took));
                *best = percentile(rates, 0.9);
            }
            tell(&t);
            if !whole || took >= ENOUGH {
                *done = true;
                break;
            }
        }
    }
    t.phase = None;
    t.now = 0.0;
    tell(&t);
    Ok(t)
}

/// One download: how much came, from its first byte to its last, and whether it came whole.
fn down(s: &Session, size: u64, t: &mut Test, tell: &mut impl FnMut(&Test)) -> Result<(u64, Duration, bool)> {
    let r = s.request("GET", &format!("/__down?bytes={size}"))?;
    s.send(&r, 0)?;
    s.receive(&r)?;
    let (from, mut got, mut told) = (Instant::now(), 0u64, Instant::now());
    let cut = s.drain(&r, |n| {
        got += n;
        if told.elapsed() >= TELL {
            told = Instant::now();
            t.now = mbps(got, from.elapsed());
            tell(t);
        }
        if from.elapsed() > LONGEST {
            return Err(E_FAIL.into());
        }
        Ok(())
    });
    if let Err(e) = &cut {
        if stopped(e) {
            return Err(e.clone());
        }
    }
    Ok((got, from.elapsed(), cut.is_ok()))
}

/// One upload: how much went, in the time the server says it took to take it in.
fn up(s: &Session, size: u64, ping: Duration, chunk: &[u8], t: &mut Test, tell: &mut impl FnMut(&Test)) -> Result<(u64, Duration, bool)> {
    let from = Instant::now();
    let r = s.request("POST", "/__up")?;
    unsafe { WinHttpAddRequestHeaders(r.0, &"Content-Type: text/plain".encode_utf16().collect::<Vec<_>>(), WINHTTP_ADDREQ_FLAG_ADD)? };
    s.send(&r, size as u32)?;
    let (mut sent, mut told) = (0u64, Instant::now());
    while sent < size {
        s.stopped()?;
        if from.elapsed() > LONGEST {
            return Ok((sent, from.elapsed().saturating_sub(ping), false));
        }
        let n = chunk.len().min((size - sent) as usize);
        let mut w = 0;
        unsafe { WinHttpWriteData(r.0, Some(chunk.as_ptr() as _), n as u32, &mut w)? };
        sent += w as u64;
        if told.elapsed() >= TELL {
            told = Instant::now();
            t.now = mbps(sent, from.elapsed());
            tell(t);
        }
    }
    s.receive(&r)?;
    // Without the server's word, the answer comes a ping after the last byte.
    let took = server_time(&r).filter(|d| !d.is_zero()).unwrap_or_else(|| from.elapsed().saturating_sub(ping));
    s.drain(&r, |_| Ok(()))?;
    Ok((sent, took.max(Duration::from_millis(1)), true))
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
/// The value that `p` of them are no more than, between the two nearest, as Cloudflare counts it.
fn percentile(v: &[f32], p: f32) -> Option<f32> {
    let mut v = v.to_vec();
    v.sort_by(f32::total_cmp);
    let at = (v.len().checked_sub(1)? as f32) * p;
    let (lo, hi) = (at.floor() as usize, at.ceil() as usize);
    Some(v[lo] + (v[hi] - v[lo]) * (at - lo as f32))
}
/// What the server says it spent on a question: `Server-Timing: cfSpeedEdge;dur=2, cfSpeedWorker;dur=533`. For an
/// upload, that is how long it took to take in the body.
fn server_time(r: &Handle) -> Option<Duration> {
    let mut most: Option<f32> = None;
    for i in 0..4 {
        let mut b = vec![0u16; 1024];
        let (mut n, mut index) = ((b.len() * 2) as u32, i);
        if unsafe { WinHttpQueryHeaders(r.0, WINHTTP_QUERY_CUSTOM, &HSTRING::from("Server-Timing"), Some(b.as_mut_ptr() as _), &mut n, &mut index) }.is_err() {
            break;
        }
        let text = String::from_utf16_lossy(&b[..(n as usize / 2).min(b.len())]);
        if let Some(d) = timing(&text) {
            most = Some(most.map_or(d, |m| m.max(d)));
        }
    }
    most.map(|ms| Duration::from_secs_f32(ms / 1000.0))
}
/// The longest of Cloudflare's own durations in one `Server-Timing` header, in milliseconds.
fn timing(text: &str) -> Option<f32> {
    text.split(',')
        .filter(|e| e.trim_start().starts_with("cfSpeed") || e.trim_start().starts_with("cfRequestDuration"))
        .filter_map(|e| e.split(';').find_map(|p| p.trim().strip_prefix("dur="))?.parse::<f32>().ok())
        .reduce(f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_median_is_in_the_middle() {
        assert_eq!(median(&mut []), None);
        assert_eq!(median(&mut [30.0, 10.0, 20.0]), Some(20.0));
        assert_eq!(median(&mut [40.0, 10.0, 20.0, 30.0]), Some(25.0));
    }
    #[test]
    fn the_quick_ones_say_the_speed() {
        assert_eq!(percentile(&[], 0.9), None);
        assert_eq!(percentile(&[50.0], 0.9), Some(50.0));
        let r = percentile(&[10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0], 0.9).unwrap();
        assert!((r - 100.0).abs() < 0.01, "{r}");
        let r = percentile(&[100.0, 300.0], 0.9).unwrap();
        assert!((r - 280.0).abs() < 0.01, "{r}");
    }
    #[test]
    fn the_server_says_how_long_it_took() {
        assert_eq!(timing("cfSpeedEdge;dur=2, cfSpeedWorker;dur=533"), Some(533.0));
        assert_eq!(timing("cfRequestDuration;dur=12.5"), Some(12.5));
        assert_eq!(timing(r#"cfL4;desc="?proto=TCP&rtt=15311""#), None);
        assert_eq!(timing(""), None);
    }
    #[test]
    fn downloads_and_uploads_take_turns_from_small_to_large() {
        let ways: Vec<_> = STEPS.iter().map(|s| s.0).collect();
        assert_eq!(ways.iter().position(|w| *w == Phase::Upload), Some(2));
        assert!(ways.windows(2).any(|w| w == [Phase::Upload, Phase::Download]), "back to downloading after an upload");
        for way in [Phase::Download, Phase::Upload] {
            let sizes: Vec<_> = STEPS.iter().filter(|s| s.0 == way).map(|s| s.1).collect();
            assert!(sizes.windows(2).all(|w| w[0] <= w[1]), "{sizes:?}");
            assert!(sizes.iter().all(|s| *s <= 50_000_000), "Cloudflare refuses more");
        }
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
                eprintln!("{:?} ping {:?} down {:?} up {:?}", t.phase, t.ping, t.down, t.up);
            }
        });
        let t = t.unwrap();
        eprintln!("done: ping {:?} down {:?} up {:?}", t.ping, t.down, t.up);
    }
}
