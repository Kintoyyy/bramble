//! Asks other programs and Windows for help, on threads of its own because answers take a while.
//!
//! One looks at the text box being typed into: what kind it is, and whether the text in front of
//! the cursor is what the keyboard thinks it is. The other asks the Windows spelling dictionary.
//! Nothing they read is kept.

#![allow(non_upper_case_globals)] // Windows' own constant names, used in patterns

use bramble::apps::{Group, is_verbatim};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Interface, PWSTR, Ref, Result, implement, w};

/// Posted to the keyboard window when there is `News`.
pub const WM_NEWS: u32 = WM_APP + 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Not something to type into.
    #[default]
    Nothing,
    Text,
    /// A password box: never read, learned from or corrected.
    Secret,
    /// Terminals, remote sessions and code editors, where a "correction" could do harm.
    Verbatim,
}

pub enum News {
    /// `tapped`: this answers `look`, and the box is where the finger was.
    /// `left`: something that is not for typing has focus, and not just for a moment like a menu.
    /// `group`: the kind of program, if someone is really working in it.
    Field { kind: Kind, group: Option<Group>, tapped: bool, answers_tap: bool, left: bool },
    Spelling { id: u32, known: bool, words: Vec<String> },
}

/// For the thread that looks at text boxes.
enum Job {
    Focus,
    Look,
    Check { typed: String, reply: Sender<Option<bool>> },
}

/// For the thread with the dictionary.
enum Ask {
    Spell { id: u32, word: String },
    Knows { word: String, reply: Sender<bool> },
}

pub struct Helper {
    jobs: Sender<Job>,
    asks: Sender<Ask>,
    pub news: Receiver<News>,
}

/// Hands news to the keyboard's own thread.
#[derive(Clone)]
struct Outbox(Sender<News>, isize);

impl Outbox {
    fn tell(&self, news: News) {
        let _ = self.0.send(news);
        let _ = unsafe { PostMessageW(Some(HWND(self.1 as *mut _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
    }
}

impl Helper {
    pub fn start(window: HWND) -> Self {
        let (jobs, job_inbox) = channel();
        let (asks, ask_inbox) = channel();
        let (outbox, news) = channel();
        let (own, outbox) = (jobs.clone(), Outbox(outbox, window.0 as isize));
        let also = outbox.clone();
        // Without them the keyboard still types; it just cannot help.
        std::thread::spawn(move || drop(watch_boxes(own, &job_inbox, &outbox)));
        std::thread::spawn(move || drop(look_up(&ask_inbox, &also)));
        Self { jobs, asks, news }
    }

    /// Someone tapped somewhere: is there a text box under the finger?
    pub fn look(&self) {
        let _ = self.jobs.send(Job::Look);
    }

    /// The answer comes as `News::Spelling`, unless a newer question makes it pointless.
    pub fn spell(&self, id: u32, word: String) {
        let _ = self.asks.send(Ask::Spell { id, word });
    }

    /// Whether the dictionary has this word; None if there is no telling in time.
    pub fn knows(&self, word: String, patience: Duration) -> Option<bool> {
        let (reply, answer) = channel();
        let _ = self.asks.send(Ask::Knows { word, reply });
        answer.recv_timeout(patience).ok()
    }

    /// Whether `typed` is what stands right before the cursor; None if there is no telling.
    pub fn in_place(&self, typed: String, patience: Duration) -> Option<bool> {
        let (reply, answer) = channel();
        let _ = self.jobs.send(Job::Check { typed, reply });
        answer.recv_timeout(patience).ok().flatten()
    }
}

#[implement(IUIAutomationFocusChangedEventHandler)]
struct OnFocus(Sender<Job>);

impl IUIAutomationFocusChangedEventHandler_Impl for OnFocus_Impl {
    fn HandleFocusChangedEvent(&self, _: Ref<IUIAutomationElement>) -> Result<()> {
        let _ = self.0.send(Job::Focus);
        Ok(())
    }
}

fn watch_boxes(own: Sender<Job>, inbox: &Receiver<Job>, outbox: &Outbox) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        if let Ok(patient) = uia.cast::<IUIAutomation2>() {
            // A hung program must not take the help away from all others.
            let _ = patient.SetConnectionTimeout(700);
            let _ = patient.SetTransactionTimeout(700);
        }
        let handler: IUIAutomationFocusChangedEventHandler = OnFocus(own).into();
        uia.AddFocusChangedEventHandler(None, &handler)?;

        // Everything there is to know about a box in one go: each question to another program
        // waits for that program.
        let wanted = uia.CreateCacheRequest()?;
        for property in [
            UIA_ControlTypePropertyId,
            UIA_ClassNamePropertyId,
            UIA_NamePropertyId,
            UIA_IsPasswordPropertyId,
            UIA_ProcessIdPropertyId,
            UIA_IsEnabledPropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_ValueIsReadOnlyPropertyId,
        ] {
            wanted.AddProperty(property)?;
        }
        wanted.AddPattern(UIA_ValuePatternId)?;
        wanted.AddPattern(UIA_TextPatternId)?;
        let focused = || uia.GetFocusedElementBuildCache(&wanted);
        let look = |answers_tap| {
            let found = focused().and_then(|e| {
                let (kind, group) = classify(&e)?;
                let menu = is_menu(&e);
                Ok((kind, group.filter(|_| !menu), under_pointer(&e), kind == Kind::Nothing && !menu))
            });
            let (kind, group, tapped, left) = found.unwrap_or_default();
            outbox.tell(News::Field { kind, group, tapped, answers_tap, left });
        };
        look(false);
        while let Ok(mut job) = inbox.recv() {
            // Only the latest focus change is still interesting.
            while matches!(job, Job::Focus) {
                let Ok(next) = inbox.try_recv() else { break };
                if !matches!(next, Job::Focus) {
                    look(false);
                }
                job = next;
            }
            match job {
                Job::Focus => look(false),
                Job::Look => look(true),
                Job::Check { typed, reply } => {
                    let _ = reply.send(focused().ok().and_then(|e| in_place(&e, &typed)));
                }
            }
        }
    }
    Ok(())
}

// ---- what has focus ------------------------------------------------------

fn program(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut path = [0u16; 512];
        let mut n = path.len() as u32;
        let got = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut n);
        let _ = CloseHandle(process);
        got.ok()?;
        let path = String::from_utf16_lossy(&path[..n as usize]).to_lowercase();
        Some(path.rsplit('\\').next()?.trim_end_matches(".exe").to_string())
    }
}

/// What the box is for, and what kind of program it is in.
fn classify(e: &IUIAutomationElement) -> Result<(Kind, Option<Group>)> {
    unsafe {
        let app = program(e.CachedProcessId()? as u32).unwrap_or_default();
        let group = Group::of(&app);
        let control = e.CachedControlType()?;
        let class = e.CachedClassName().unwrap_or_default().to_string().to_lowercase();
        let name = e.CachedName().unwrap_or_default().to_string().to_lowercase();
        if e.CachedIsPassword()?.as_bool() {
            return Ok((Kind::Secret, group));
        }
        // Terminals and code editors inside web pages and Electron apps.
        let terminal = class.contains("xterm") || name.contains("terminal");
        if terminal || is_verbatim(&app) || class.contains("inputarea") || class.contains("monaco") {
            // A console in a web page is one all the same, but a remote session stays that.
            let inside = terminal && group.is_some_and(|g| g != Group::Remote);
            return Ok((Kind::Verbatim, if inside { Some(Group::Terminal) } else { group }));
        }
        let value: Result<IUIAutomationValuePattern> = e.GetCachedPatternAs(UIA_ValuePatternId);
        let read_only = value.and_then(|v| v.CachedIsReadOnly()).map(BOOL::as_bool);
        let editable = match control {
            _ if !e.CachedIsEnabled()?.as_bool() => false,
            UIA_EditControlTypeId => !read_only.unwrap_or(false),
            // Web pages are documents too, but read-only ones.
            UIA_DocumentControlTypeId | UIA_ComboBoxControlTypeId | UIA_GroupControlTypeId => !read_only.unwrap_or(true),
            _ => false,
        };
        Ok((if editable { Kind::Text } else { Kind::Nothing }, group))
    }
}

/// Menus take focus for a moment, "Paste" for example, and give it back.
fn is_menu(e: &IUIAutomationElement) -> bool {
    matches!(
        unsafe { e.CachedControlType() },
        Ok(UIA_MenuControlTypeId | UIA_MenuItemControlTypeId | UIA_MenuBarControlTypeId | UIA_ToolTipControlTypeId)
    )
}

fn under_pointer(e: &IUIAutomationElement) -> bool {
    let mut p = POINT::default();
    unsafe {
        let Ok(r) = e.CachedBoundingRectangle() else { return false };
        GetCursorPos(&mut p).is_ok() && (r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y)
    }
}

/// Whether the text right before the cursor is `typed`, at the start of a word.
fn in_place(e: &IUIAutomationElement, typed: &str) -> Option<bool> {
    unsafe {
        if classify(e).ok()?.0 != Kind::Text {
            return Some(false);
        }
        let text: IUIAutomationTextPattern = e.GetCachedPatternAs(UIA_TextPatternId).ok()?;
        let selection = text.GetSelection().ok()?;
        if selection.Length().ok()? != 1 {
            return Some(false);
        }
        let range = selection.GetElement(0).ok()?;
        // If something is selected it ends up in `before` as well, which then does not match.
        let n = typed.chars().count() as i32;
        range.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -(n + 1)).ok()?;
        let before = range.GetText(n + 4).ok()?.to_string();
        let start = before.strip_suffix(typed);
        Some(start.is_some_and(|s| !s.ends_with(|c: char| c.is_alphanumeric())))
    }
}

// ---- spelling ------------------------------------------------------------

fn speller() -> Result<ISpellChecker> {
    unsafe {
        let factory: ISpellCheckerFactory = CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)?;
        factory.CreateSpellChecker(w!("en-US"))
    }
}

/// Answers questions about words until the keyboard exits. Without a dictionary it never
/// answers, and then nothing is corrected.
fn look_up(inbox: &Receiver<Ask>, outbox: &Outbox) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let speller = speller()?;
    while let Ok(mut ask) = inbox.recv() {
        // Finding similar words is slow, so only do it for the latest half-typed word, and
        // after the quick questions that someone is waiting for.
        let mut latest = None;
        loop {
            match ask {
                Ask::Spell { id, word } => latest = Some((id, word)),
                Ask::Knows { word, reply } => {
                    let _ = reply.send(knows(&speller, &word));
                }
            }
            match inbox.try_recv() {
                Ok(next) => ask = next,
                Err(_) => break,
            }
        }
        if let Some((id, word)) = latest {
            let known = knows(&speller, &word);
            let words = if known { Vec::new() } else { similar(&speller, &word) };
            outbox.tell(News::Spelling { id, known, words });
        }
    }
    Ok(())
}

fn knows(speller: &ISpellChecker, word: &str) -> bool {
    let mut error = None;
    unsafe { speller.Check(&HSTRING::from(word)).is_ok_and(|e| e.Next(&mut error) == S_FALSE) }
}

fn similar(speller: &ISpellChecker, word: &str) -> Vec<String> {
    let mut words = Vec::new();
    unsafe {
        let Ok(list) = speller.Suggest(&HSTRING::from(word)) else { return words };
        let mut one = [PWSTR::null()];
        while words.len() < 12 && list.Next(&mut one, None) == S_OK {
            words.extend(one[0].to_string());
            CoTaskMemFree(Some(one[0].0.cast()));
        }
    }
    words
}
