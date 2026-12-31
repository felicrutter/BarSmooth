//! How fast the connection is, measured against the speed test of Cloudflare. It runs only when somebody asks, and
//! sends nothing but empty bytes: no name, no cookie.
use crate::web::Handle;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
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

/// As Ookla and the others: several connections at once, for one connection alone cannot fill a fast line. Not more,
/// for Cloudflare turns away whoever asks too much.
const STREAMS: usize = 4;
/// How long each of the two ways is measured, and how much of the beginning is left out: a connection starts slowly.
const SPELL: Duration = Duration::from_secs(8);
const RAMP: Duration = Duration::from_millis(2000);
/// What one question moves at first. Cloudflare refuses more than 50 MB down, and after much testing it refuses
/// smaller questions too: then each is halved, down to `LEAST`.
const DOWN_SIZE: u64 = 25_000_000;
const UP_SIZE: u64 = 25_000_000;
const LEAST: u64 = 1_000_000;
/// As Cloudflare: one to make the connection, then twenty.
const PINGS: usize = 20;
/// How often the part under way is told, and over how long the speed of that moment is counted.
const TELL: Duration = Duration::from_millis(150);
const MOMENT: Duration = Duration::from_millis(1000);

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
    drop(s);

    // When Cloudflare turns one way away, the other is still measured; only when neither could be is it an error.
    let mut failed = None;
    for way in [Phase::Download, Phase::Upload] {
        t.phase = Some(way);
        t.now = 0.0;
        tell(&t);
        let speed = match measure(stop, way, |now| {
            t.now = now;
            tell(&t);
        }) {
            Ok(speed) => speed,
            Err(e) if stopped(&e) => return Err(e),
            Err(e) => {
                failed.get_or_insert(e);
                None
            }
        };
        if way == Phase::Download {
            t.down = speed;
        } else {
            t.up = speed;
        }
    }
    if let (None, None, Some(e)) = (t.down, t.up, failed) {
        return Err(e);
    }
    t.phase = None;
    t.now = 0.0;
    tell(&t);
    Ok(t)
}

/// One way, over all the connections at once: how much they moved together after the beginning, in megabits a second.
fn measure(stop: &AtomicBool, way: Phase, mut now: impl FnMut(f32)) -> Result<Option<f32>> {
    let moved = AtomicU64::new(0);
    let end = AtomicBool::new(false);
    let failed = Mutex::new(None);
    let alive = AtomicUsize::new(STREAMS);
    let samples = std::thread::scope(|scope| {
        for _ in 0..STREAMS {
            scope.spawn(|| {
                if let Err(e) = stream(&end, way, &moved) {
                    if !stopped(&e) {
                        failed.lock().unwrap().get_or_insert(e);
                    }
                }
                alive.fetch_sub(1, Ordering::Relaxed);
            });
        }
        let begun = Instant::now();
        let mut samples = vec![(Duration::ZERO, 0u64)];
        // Until the time is up, or every connection was turned away: what they moved until then is the answer.
        while begun.elapsed() < SPELL && !stop.load(Ordering::Relaxed) && alive.load(Ordering::Relaxed) > 0 {
            std::thread::sleep(TELL);
            let at = (begun.elapsed(), moved.load(Ordering::Relaxed));
            samples.push(at);
            now(moment(&samples));
        }
        end.store(true, Ordering::Relaxed);
        samples
    });
    if stop.load(Ordering::Relaxed) {
        return Err(ERROR_CANCELLED.into());
    }
    match (after_ramp(&samples), failed.into_inner().unwrap()) {
        (None, Some(e)) => Err(e),
        (speed, _) => Ok(speed),
    }
}

/// One connection, asking again and again until `end`, adding what it moves to `moved`.
fn stream(end: &AtomicBool, way: Phase, moved: &AtomicU64) -> Result<()> {
    let s = Session::open(end)?;
    let chunk = vec![b'0'; 256 * 1024];
    let mut size = if way == Phase::Download { DOWN_SIZE } else { UP_SIZE };
    loop {
        let asked = if way == Phase::Download {
            let r = s.request("GET", &format!("/__down?bytes={size}"))?;
            s.send(&r, 0)?;
            s.receive(&r).and_then(|()| {
                s.drain(&r, |n| {
                    moved.fetch_add(n, Ordering::Relaxed);
                    Ok(())
                })
            })
        } else {
            let r = s.request("POST", "/__up")?;
            unsafe { WinHttpAddRequestHeaders(r.0, &"Content-Type: text/plain".encode_utf16().collect::<Vec<_>>(), WINHTTP_ADDREQ_FLAG_ADD)? };
            s.send(&r, size as u32)?;
            let mut sent = 0u64;
            while sent < size {
                s.stopped()?;
                let n = chunk.len().min((size - sent) as usize);
                let mut w = 0;
                unsafe { WinHttpWriteData(r.0, Some(chunk.as_ptr() as _), n as u32, &mut w)? };
                sent += w as u64;
                moved.fetch_add(w as u64, Ordering::Relaxed);
            }
            s.receive(&r).and_then(|()| s.drain(&r, |_| Ok(())))
        };
        match asked {
            Err(e) if refused(&e) && size > LEAST => size = (size / 2).max(LEAST),
            other => other?,
        }
    }
}

/// Cloudflare turned the question away for its size, or for how much was asked before: 403 or 429.
fn refused(e: &Error) -> bool {
    matches!(e.message().as_str(), "HTTP 403" | "HTTP 429")
}

/// The speed of the last moment, for the gauge.
fn moment(samples: &[(Duration, u64)]) -> f32 {
    let Some(&(at, bytes)) = samples.last() else { return 0.0 };
    let before = samples.iter().rev().find(|s| at - s.0 >= MOMENT).or(samples.first()).copied().unwrap_or_default();
    if at <= before.0 {
        return 0.0;
    }
    mbps(bytes - before.1, at - before.0)
}
/// The speed after the beginning, when the connections have come up to speed. A test that was too short to get
/// there says what it has.
fn after_ramp(samples: &[(Duration, u64)]) -> Option<f32> {
    let &(at, bytes) = samples.last()?;
    let from = samples.iter().find(|s| s.0 >= RAMP).filter(|s| at > s.0).or(samples.first()).copied()?;
    (at > from.0 && bytes > from.1).then(|| mbps(bytes - from.1, at - from.0))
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
    fn the_beginning_is_left_out() {
        let ms = Duration::from_millis;
        assert_eq!(after_ramp(&[]), None);
        assert_eq!(after_ramp(&[(ms(0), 0)]), None);
        // Slow for two seconds, then 100 MB a second.
        let s = [(ms(0), 0), (ms(1000), 1_000_000), (ms(2000), 2_000_000), (ms(3000), 102_000_000), (ms(4000), 202_000_000)];
        let r = after_ramp(&s).unwrap();
        assert!((r - 800.0).abs() < 0.01, "{r}");
        // Stopped early: what there is.
        let r = after_ramp(&s[..2]).unwrap();
        assert!((r - 8.0).abs() < 0.01, "{r}");
        let r = moment(&s);
        assert!((r - 800.0).abs() < 0.01, "{r}");
        assert_eq!(moment(&s[..1]), 0.0);
    }
    #[test]
    fn the_server_says_how_long_it_took() {
        assert_eq!(timing("cfSpeedEdge;dur=2, cfSpeedWorker;dur=533"), Some(533.0));
        assert_eq!(timing("cfRequestDuration;dur=12.5"), Some(12.5));
        assert_eq!(timing(r#"cfL4;desc="?proto=TCP&rtt=15311""#), None);
        assert_eq!(timing(""), None);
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
