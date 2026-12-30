//! Reading the files of cards. They come from strangers and can name any file, so nothing here goes to another computer:
//! Windows would sign in there with the name of the user.
use crate::files::{watch, Watch};
use smooth_core::cards::{local_path, Id, CARDS, DATA_MAX, FILE, FILE_MAX};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::UNIX_EPOCH;
use windows::core::HSTRING;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetFileType, GetFinalPathNameByHandleW, FILE_NAME_NORMALIZED, FILE_TYPE_DISK};

/// What Windows calls the drives of this computer: to be taken out, built in, for discs, and in memory. 4 is the network.
const OWN_DRIVES: [u32; 4] = [2, crate::stats::FIXED, 5, 6];
/// How many entries of the folder are looked at.
const LOOKED_AT: usize = 1000;

/// The cards in a folder by their names, each with the bytes of its `plugin.toml` if that can be read. A link is no card.
pub fn all(dir: &Path) -> Vec<(Id, Option<Vec<u8>>)> {
    let Ok(d) = std::fs::read_dir(dir) else { return vec![] };
    // `file_type` is about the entry itself, not about what it leads to.
    let folders = d.take(LOOKED_AT).flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()));
    let mut v: Vec<_> = folders.filter_map(|e| Some((Id::new(e.file_name().to_str()?)?, e.path().join(FILE)))).collect();
    v.sort_by_key(|(id, _)| id.name());
    v.dedup_by_key(|(id, _)| *id);
    v.truncate(CARDS);
    let read = |p: &Path| {
        let own = std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file());
        own.then(|| up_to(File::open(p).ok()?, FILE_MAX).ok()).flatten()
    };
    v.into_iter().map(|(id, p)| (id, read(&p))).collect()
}

/// What the file of a card says, and when that was written, in seconds since 1970.
pub struct Said {
    pub bytes: Vec<u8>,
    pub written: u64,
}
/// The file of a card. Waits for the drive, so call it on a thread of its own.
pub fn read(path: &str) -> Result<Said> {
    on_this_computer(path)?;
    let f = File::open(path)?;
    // Whatever has happened since: it has to be a file on a drive, and not one of another computer.
    let h = HANDLE(f.as_raw_handle());
    let mut real = vec![0u16; 32768];
    let n = unsafe { GetFinalPathNameByHandleW(h, &mut real, FILE_NAME_NORMALIZED) } as usize;
    let real = String::from_utf16_lossy(real.get(..n).unwrap_or_default());
    if unsafe { GetFileType(h) } != FILE_TYPE_DISK || !on_drive(&real) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let written = f.metadata()?.modified()?.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    Ok(Said { bytes: up_to(f, DATA_MAX)?, written })
}
/// Tells when the file of a card changes; others may be written all the time next to it. The folder is only looked at if
/// the file could be read there.
pub fn watch_beside(path: &str, mut post: impl FnMut() + Send + 'static) -> Option<Watch> {
    let dir = Path::new(path).parent()?;
    on_this_computer(path).ok().filter(|_| dir.is_dir())?;
    let file = path.to_owned();
    let written = move || on_this_computer(&file).ok().and_then(|()| std::fs::symlink_metadata(&file).ok()?.modified().ok());
    let mut last = written();
    watch(dir, move || {
        let now = written();
        if now != std::mem::replace(&mut last, now) {
            post();
        }
    })
}

/// `\\?\C:\` and not `\\?\UNC\`.
fn on_drive(real: &str) -> bool {
    real.strip_prefix(r"\\?\").is_some_and(|r| r.as_bytes().first().is_some_and(|b| b.is_ascii_alphabetic()) && r[1..].starts_with(":\\"))
}
/// A drive with a letter can be a folder of another computer, and so can any folder on the way that is a link. So links
/// are not followed at all, wherever they lead.
fn on_this_computer(path: &str) -> Result<()> {
    let path = local_path(path).ok_or(ErrorKind::InvalidInput)?;
    let kind = unsafe { GetDriveTypeW(&HSTRING::from(&path[..3])) };
    if !OWN_DRIVES.contains(&kind) {
        return Err(Error::new(ErrorKind::PermissionDenied, "not a drive of this computer"));
    }
    // From the drive on, so that none is asked for what lies behind a link.
    let ends = path.match_indices('\\').map(|(n, _)| n).skip(1).chain([path.len()]);
    for end in ends {
        match std::fs::symlink_metadata(&path[..end]) {
            Ok(m) if m.is_symlink() => return Err(Error::new(ErrorKind::PermissionDenied, "a link")),
            // One without the right to look at it is no link that could be followed either.
            Ok(_) => {}
            // The file may still come; its folder has been looked at then.
            Err(e) if end == path.len() && e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
/// All of it, or an error if there is more. What the file says about its length does not count: it can still grow.
fn up_to(f: File, limit: usize) -> Result<Vec<u8>> {
    let mut out = vec![];
    f.take(limit as u64 + 1).read_to_end(&mut out)?;
    if out.len() > limit {
        return Err(ErrorKind::FileTooLarge.into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Dir {
            // The folder for temporary files can itself lie behind a short name or a link.
            let temp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
            let d = PathBuf::from(temp.to_str().unwrap().trim_start_matches(r"\\?\")).join(format!("smooth-cards-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Dir(d)
        }
        fn at(&self, p: &str) -> String {
            self.0.join(p).to_str().unwrap().to_owned()
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    /// A junction, which anybody may make; `false` where that does not work.
    fn junction(at: &str, to: &str) -> bool {
        use std::os::windows::process::CommandExt;
        let line = format!("/d /c mklink /J \"{at}\" \"{to}\"");
        std::process::Command::new("cmd").raw_arg(line).output().is_ok_and(|o| o.status.success())
    }

    #[test]
    fn reads_a_file_and_when_it_was_written() {
        let d = Dir::new("read");
        std::fs::write(d.at("a.json"), "hi").unwrap();
        let s = read(&d.at("a.json")).unwrap();
        assert_eq!(s.bytes, b"hi");
        assert!((crate::util::now() as u64).abs_diff(s.written) < 100);
        assert_eq!(read(&d.at("b.json")).err().map(|e| e.kind()), Some(ErrorKind::NotFound));
        assert!(read(&d.at("")).is_err() && read(d.0.to_str().unwrap()).is_err(), "a folder");
        std::fs::write(d.at("long"), vec![b'a'; DATA_MAX]).unwrap();
        assert_eq!(read(&d.at("long")).unwrap().bytes.len(), DATA_MAX);
        std::fs::write(d.at("long"), vec![b'a'; DATA_MAX + 1]).unwrap();
        assert_eq!(read(&d.at("long")).err().map(|e| e.kind()), Some(ErrorKind::FileTooLarge));
    }
    #[test]
    fn nothing_outside_of_this_computer_is_touched() {
        // The last ones would be answered by the computer itself.
        for p in [
            r"\\localhost\C$\Windows\win.ini",
            "//localhost/C$/Windows/win.ini",
            r"\\?\UNC\localhost\C$\Windows\win.ini",
            r"\\.\pipe\a",
            r"C:\Windows\..\Windows\win.ini",
            r"C:\Windows\win.ini:a",
            "NUL",
            r"C:\NUL",
        ] {
            assert_eq!(read(p).err().map(|e| e.kind()), Some(ErrorKind::InvalidInput), "{p}");
            assert!(watch_beside(p, || {}).is_none(), "{p}");
        }
        assert!(on_drive(r"\\?\C:\a") && !on_drive(r"\\?\UNC\a") && !on_drive(r"\\?\Volume{1}\") && !on_drive(""));
        // A letter that no drive has.
        let free = ('A'..='Z').find(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) } == 1);
        if let Some(l) = free {
            assert_eq!(read(&format!("{l}:\\a.json")).err().map(|e| e.kind()), Some(ErrorKind::PermissionDenied));
        }
    }
    #[test]
    fn links_are_not_followed() {
        let d = Dir::new("links");
        std::fs::create_dir_all(d.at("real")).unwrap();
        std::fs::write(d.at("real\\a.json"), "hi").unwrap();
        std::fs::write(d.at("real\\plugin.toml"), "format = 1").unwrap();
        std::fs::create_dir_all(d.at("plugins\\own")).unwrap();
        std::fs::write(d.at("plugins\\own\\plugin.toml"), "format = 1").unwrap();
        assert!(junction(&d.at("link"), &d.at("real")) && junction(&d.at("plugins\\link"), &d.at("real")));
        assert!(std::fs::read(d.at("link\\a.json")).is_ok(), "the link itself works");
        assert_eq!(read(&d.at("link\\a.json")).err().map(|e| e.kind()), Some(ErrorKind::PermissionDenied));
        assert!(watch_beside(&d.at("link\\a.json"), || {}).is_none() && watch_beside(&d.at("real\\a.json"), || {}).is_some());
        let names: Vec<_> = all(&d.0.join("plugins")).into_iter().map(|(id, b)| (id.name(), b.is_some())).collect();
        assert_eq!(names, [("own", true)]);
        // Not everybody may make links to files.
        if std::os::windows::fs::symlink_file(d.at("real\\a.json"), d.at("file.json")).is_ok() {
            assert!(read(&d.at("file.json")).is_err());
        }
    }
    #[test]
    fn finds_the_cards_of_a_folder() {
        let d = Dir::new("all");
        assert!(all(&d.0.join("none")).is_empty());
        for n in ["Two", "one", "a b", "x.y", "empty"] {
            std::fs::create_dir_all(d.0.join(n)).unwrap();
            if n != "empty" {
                std::fs::write(d.0.join(n).join(FILE), n).unwrap();
            }
        }
        std::fs::write(d.at("file"), "").unwrap();
        std::fs::create_dir_all(d.at("long")).unwrap();
        std::fs::write(d.at("long\\plugin.toml"), vec![b' '; FILE_MAX + 1]).unwrap();
        let v: Vec<_> = all(&d.0).into_iter().map(|(id, b)| (id.name(), b)).collect();
        assert_eq!(v, [("empty", None), ("long", None), ("one", Some(b"one".to_vec())), ("two", Some(b"Two".to_vec()))]);
        for n in 0..CARDS + 5 {
            std::fs::create_dir_all(d.0.join(format!("many-{n}"))).unwrap();
        }
        assert_eq!(all(&d.0).len(), CARDS);
    }
    #[test]
    fn hears_of_its_own_file_only() {
        let d = Dir::new("beside");
        let (tx, rx) = std::sync::mpsc::channel();
        let _watch = watch_beside(&d.at("a.json"), move || tx.send(()).unwrap_or_default()).unwrap();
        let pause = std::time::Duration::from_millis(100);
        let write = |name: &str, n: usize| (0..n).any(|i| std::fs::write(d.at(name), i.to_string()).is_ok() && rx.recv_timeout(pause).is_ok());
        assert!(write("a.json", 100), "it is new");
        while rx.recv_timeout(pause).is_ok() {}
        assert!(!write("b.json", 5), "a neighbour");
        assert!(write("a.json", 5), "the watch is still there");
    }
    #[test]
    fn hears_of_changes_in_the_folder_of_a_card() {
        let d = Dir::new("below");
        std::fs::create_dir_all(d.at("one")).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let _watch = crate::files::watch_below(&d.0, move || tx.send(()).unwrap_or_default());
        let heard = (0..100).any(|i| {
            std::fs::write(d.at("one\\plugin.toml"), i.to_string()).unwrap();
            rx.recv_timeout(std::time::Duration::from_millis(100)).is_ok()
        });
        assert!(heard);
    }
}
