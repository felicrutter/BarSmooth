//! Starting with Windows. The `Run` entry in the registry is what starts Smooth and says whether it is to start at all, but Windows
//! takes its time with those. Who wants it faster gets a task of the Task Scheduler besides, which runs at once.
use crate::removal::split;

/// Behind the program in an entry that has a task besides: whoever comes second leaves without a word. A version that does not know
/// this looks at the first argument only, which is empty, and starts as ever.
pub const QUIET: [&str; 2] = ["", "--logon"];
/// What the task starts. A version that does not know it ends, and the entry starts that one.
pub const TASK: &str = "--logon-task";

/// What the `Run` entry says.
pub fn entry(exe: &str, fast: bool) -> String {
    if fast {
        format!("\"{exe}\" \"{}\" {}", QUIET[0], QUIET[1])
    } else {
        format!("\"{exe}\"")
    }
}
/// Whether there is a task besides this entry.
pub fn fast(entry: &str) -> bool {
    split(entry, |_| true).1 == format!("\"{}\" {}", QUIET[0], QUIET[1])
}
/// The program the task has to start: the one of the entry, if it is still there, not switched off, and to start fast.
pub fn wanted(entry: Option<&str>, off: bool, exists: impl Fn(&str) -> bool) -> Option<String> {
    let entry = entry.filter(|e| !off && fast(e))?;
    Some(split(entry, &exists).0).filter(|p| exists(p))
}
/// What to write instead of an entry whose program is gone, and whether a task has to be made anew for it.
pub fn mended(entry: &str, exe: &str, exists: impl Fn(&str) -> bool) -> Option<(String, bool)> {
    (!exists(&split(entry, &exists).0)).then(|| (self::entry(exe, false), fast(entry)))
}

/// Everybody on the computer has a task of their own, as the names share one list.
pub fn task_name(sid: &str) -> String {
    format!("Smooth at sign-in {sid}")
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}
/// With ordinary rights, when the user with this number signs in, and never at another time. 5 is the priority programs usually have.
pub fn task_xml(sid: &str, exe: &str) -> String {
    let (sid, exe) = (escape(sid), escape(&format!("\"{exe}\"")));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Starts Smooth at sign-in. Made and removed by "Start faster" in its settings.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <UserId>{sid}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>{TASK}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const EXE: &str = r"C:\My Apps\smooth.exe";

    #[test]
    fn an_entry_without_a_task_is_what_it_always_was() {
        assert_eq!(entry(EXE, false), r#""C:\My Apps\smooth.exe""#);
        assert!(!fast(&entry(EXE, false)) && !fast(EXE) && !fast(""));
    }
    /// Versions before this one only look at the first argument, and start when it is empty.
    #[test]
    fn an_older_version_can_start_from_the_entry_of_a_task() {
        let e = entry(EXE, true);
        assert_eq!(e, r#""C:\My Apps\smooth.exe" "" --logon"#);
        assert!(fast(&e));
        assert_eq!(split(&e, |_| true).0, EXE);
    }
    #[test]
    fn the_task_only_starts_what_is_to_start_with_windows() {
        let (plain, both) = (entry(EXE, false), entry(EXE, true));
        assert_eq!(wanted(Some(&both), false, |p| p == EXE).as_deref(), Some(EXE));
        assert_eq!(wanted(Some(&both), true, |_| true), None, "switched off in Task Manager");
        assert_eq!(wanted(Some(&both), false, |_| false), None, "gone");
        assert_eq!(wanted(Some(&plain), false, |_| true), None, "a task that was left behind");
        assert_eq!(wanted(None, false, |_| true), None);
    }
    #[test]
    fn a_program_that_was_moved_gets_its_entry_and_its_task_back() {
        let new = r"D:\smooth.exe";
        // Without the mark until the task is there, so that it is never relied on.
        assert_eq!(mended(&entry(EXE, true), new, |p| p == new), Some((entry(new, false), true)));
        assert_eq!(mended(&entry(EXE, false), new, |p| p == new), Some((entry(new, false), false)));
        assert_eq!(mended(&entry(EXE, true), new, |_| true), None, "another copy that is still there was chosen");
    }
    #[test]
    fn a_path_with_signs_of_xml_stays_a_path() {
        let xml = task_xml("S-1-5-21-1-2-3-1001", r"C:\Tom & Ann's\<new>\smooth.exe");
        assert!(xml.contains(r"<Command>&quot;C:\Tom &amp; Ann&apos;s\&lt;new&gt;\smooth.exe&quot;</Command>"));
        assert!(xml.contains("<Arguments>--logon-task</Arguments>"));
    }
    #[test]
    fn the_task_has_ordinary_rights_and_one_user() {
        let xml = task_xml("S-1-5-21-1-2-3-1001", EXE);
        assert_eq!(xml.matches("<UserId>S-1-5-21-1-2-3-1001</UserId>").count(), 2);
        assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>") && !xml.contains("HighestAvailable"));
        assert_eq!(xml.matches("Trigger>").count(), 2, "nothing but signing in");
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert_ne!(task_name("S-1-5-21-1"), task_name("S-1-5-21-2"));
    }
}
