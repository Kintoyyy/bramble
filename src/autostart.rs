//! Starts Bramble at sign-in.
//!
//! Windows goes through its list of start-up programs slowly and one after the other, which
//! can take minutes. A scheduled task that waits for the sign-in starts at once, so that is
//! what is used. The list is only the way out if there can be no task.

use std::path::Path;
use std::sync::Mutex;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, HSTRING, PCWSTR, Result, w};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Bramble");
const TASK: &str = "Bramble keyboard";

/// What was asked for last. Holding it also keeps two changes from getting in each other's way.
static WANTED: Mutex<Option<bool>> = Mutex::new(None);

/// Works in the background, because Windows takes its time to answer.
pub fn set(on: bool, exe: &Path) {
    let exe = exe.to_path_buf();
    std::thread::spawn(move || {
        let mut wanted = WANTED.lock().unwrap_or_else(|e| e.into_inner());
        if wanted.replace(on) == Some(on) {
            return;
        }
        let task = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().and_then(|_| arrange_task(on, &exe)) };
        list(on && task.is_err(), &exe);
    });
}

fn list(on: bool, exe: &Path) {
    let command = HSTRING::from(format!("\"{}\" --startup", exe.display()));
    unsafe {
        if on {
            let bytes = (command.len() as u32 + 1) * 2;
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(command.as_ptr().cast()), bytes);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
        }
    }
}

fn arrange_task(on: bool, exe: &Path) -> Result<()> {
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        service.Connect(&none, &none, &none, &none)?;
        let folder = service.GetFolder(&BSTR::from("\\"))?;
        let name = BSTR::from(TASK);
        let there = folder.GetTask(&name).and_then(|t| t.Xml());
        if !on {
            return if there.is_ok() { folder.DeleteTask(&name, 0) } else { Ok(()) };
        }
        let user = format!(
            "{}\\{}",
            std::env::var("USERDOMAIN").unwrap_or_else(|_| ".".into()),
            std::env::var("USERNAME").unwrap_or_default()
        );
        let wanted = describe(&user, &exe.display().to_string());
        // Windows rewrites the text, so compare what matters.
        if let Ok(there) = there.map(|x| x.to_string())
            && ["Command", "Description"].iter().all(|tag| part(&there, tag) == part(&wanted, tag))
        {
            return Ok(());
        }
        folder.RegisterTask(&name, &BSTR::from(wanted), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none)?;
        Ok(())
    }
}

/// What is between the first <tag> and its end.
fn part<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let from = xml.find(&format!("<{tag}>"))? + tag.len() + 2;
    Some(&xml[from..from + xml[from..].find("</")?])
}

fn describe(user: &str, exe: &str) -> String {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let (user, exe) = (safe(user), safe(exe));
    // Change the version in the description whenever anything else here changes.
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Starts the Bramble keyboard right at sign-in (1)</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>--startup</Arguments>
    </Exec>
  </Actions>
</Task>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_names_do_not_break_the_task() {
        let xml = describe(r"PC\Tom & <Jerry>", r"C:\Users\Tom & Jerry\Bramble.exe");
        assert_eq!(part(&xml, "UserId"), Some(r"PC\Tom &amp; &lt;Jerry&gt;"));
        assert_eq!(part(&xml, "Command"), Some(r"C:\Users\Tom &amp; Jerry\Bramble.exe"));
        assert_eq!(part(&xml, "Nothing"), None);
    }
}
