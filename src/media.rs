//! Notices when something plays, so that the action bar can show buttons for it.
//!
//! Windows keeps a list of everything that plays and says when it changes, so this thread sleeps
//! nearly all the time. The buttons themselves send the ordinary media keys.

use bramble::layout::Playing;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::Result;

/// Something that was paused this long ago is not going to be played again.
const FORGET: Duration = Duration::from_secs(180);
/// Changes come in groups: a new song is a new title, a new status and so on.
const SETTLE: Duration = Duration::from_millis(80);
/// Right after signing in Windows may not be ready yet.
const RETRY: Duration = Duration::from_secs(10);

enum Ask {
    /// The same player says something new.
    Look,
    /// Another player is in front now.
    Switch,
    Stop,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub playing: Playing,
    pub title: String,
}

/// Dropping it ends the thread.
pub struct Watcher {
    ask: Sender<Ask>,
    pub news: Receiver<Song>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.ask.send(Ask::Stop);
    }
}

impl Watcher {
    /// `ring` is called from the thread whenever there is news.
    pub fn new(ring: impl Fn() + Send + 'static) -> Self {
        let (ask, asked) = channel();
        let (tell, news) = channel();
        let poke = ask.clone();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let tell = |song| {
                let _ = tell.send(song);
                ring();
            };
            while watch(&poke, &asked, &tell).is_err() {
                if matches!(asked.recv_timeout(RETRY), Ok(Ask::Stop) | Err(RecvTimeoutError::Disconnected)) {
                    break;
                }
            }
        });
        Self { ask, news }
    }
}

/// Keeps watching until it is told to stop.
fn watch(poke: &Sender<Ask>, asked: &Receiver<Ask>, tell: &impl Fn(Song)) -> Result<()> {
    let manager = Manager::RequestAsync()?.join()?;
    let ring = poke.clone();
    manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        let _ = ring.send(Ask::Switch);
        Ok(())
    }))?;
    let mut player = follow(&manager, poke);
    let mut told = Song::default();
    let mut paused_at = None;
    loop {
        let status = player.as_ref().and_then(|p| p.GetPlaybackInfo().ok()?.PlaybackStatus().ok());
        let playing = match status {
            Some(Status::Playing) => Playing::Yes,
            // Between two songs.
            Some(Status::Changing | Status::Opened) => told.playing,
            // Something that was paused all along is of no interest.
            Some(Status::Paused) if told.playing != Playing::Nothing => Playing::Paused,
            _ => Playing::Nothing,
        };
        paused_at = if playing == Playing::Paused { paused_at.or_else(|| Some(Instant::now())) } else { None };
        let left = paused_at.map(|at: Instant| FORGET.saturating_sub(at.elapsed()));
        let playing = if left == Some(Duration::ZERO) { Playing::Nothing } else { playing };
        let title = if playing == Playing::Nothing { String::new() } else { player.as_ref().and_then(title).unwrap_or_default() };
        let song = Song { playing, title };
        if song != told {
            told = song.clone();
            tell(song);
        }

        let wait = left.filter(|l| !l.is_zero()).unwrap_or(Duration::from_secs(86_400));
        let mut ask = match asked.recv_timeout(wait) {
            Ok(ask) => ask,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        std::thread::sleep(SETTLE);
        for more in asked.try_iter() {
            ask = match (ask, more) {
                (Ask::Stop, _) | (_, Ask::Stop) => Ask::Stop,
                (Ask::Switch, _) | (_, Ask::Switch) => Ask::Switch,
                _ => Ask::Look,
            };
        }
        match ask {
            Ask::Look => {}
            Ask::Switch => player = follow(&manager, poke),
            Ask::Stop => return Ok(()),
        }
    }
}

/// The player that is in front, which from now on says when something changes.
fn follow(manager: &Manager, poke: &Sender<Ask>) -> Option<Session> {
    let player = manager.GetCurrentSession().ok()?;
    let (status, song) = (poke.clone(), poke.clone());
    let _ = player.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
        let _ = status.send(Ask::Look);
        Ok(())
    }));
    let _ = player.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
        let _ = song.send(Ask::Look);
        Ok(())
    }));
    Some(player)
}

fn title(player: &Session) -> Option<String> {
    let song = player.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let tidy = |text: Result<windows::core::HSTRING>| text.map(|t| t.to_string().trim().to_string()).unwrap_or_default();
    let (title, artist) = (tidy(song.Title()), tidy(song.Artist()));
    Some(match (title.is_empty(), artist.is_empty()) {
        (false, false) => format!("{title} \u{2013} {artist}"),
        (true, _) => artist,
        _ => title,
    })
}
