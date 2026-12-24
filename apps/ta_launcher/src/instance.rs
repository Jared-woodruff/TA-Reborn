//! One launcher at a time (Windows): the first to start makes a named event and waits on it;
//! a second finds the event already there, sets it (letting the first come to the front) and
//! closes, and the first brings its window up. Two launchers saving the same settings file
//! would undo each other's changes. (A claim is made before the log is opened: a second
//! launcher would empty the first's.)
//!
//! A launcher that closes with work in hand ends that first, its window gone, and says so with a
//! second event: one started meanwhile waits for its place, and opens then (called as above, it
//! brought no window up, and none opened).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::time::{Duration, Instant};

/// Whether this launcher is the one to run.
pub enum Claim {
    /// It is: keep this until the launcher closes ([`Instance::listen`] for the others' calls).
    First(Instance),
    /// Another launcher is running, and has been asked to come to the front.
    #[cfg_attr(not(windows), allow(dead_code))] // Produced only by the Windows event backend.
    Another,
}

/// The event stays open as long as the launcher runs (a thread waits on it): the system closes
/// it with the process.
pub struct Instance {
    #[cfg(windows)]
    event: windows::Win32::Foundation::HANDLE,
    /// Why there is no event (for the log, once it is open).
    #[cfg(windows)]
    failed: Option<String>,
    /// Set when another launcher asked for this one's window.
    pub wanted: Arc<AtomicBool>,
}

#[cfg(windows)]
const NAME: &str = "Local\\TA-Reborn-Launcher-Show";
/// There from when a launcher begins to close ([`Instance::leaving`]) until its process ends.
#[cfg(windows)]
const LEAVING: &str = "Local\\TA-Reborn-Launcher-Leaving";
/// How long the place of a launcher that is closing is waited for.
#[cfg(windows)]
const PATIENCE: Duration = Duration::from_secs(60);

/// Claims the launcher's place (see the module documentation).
pub fn claim() -> Claim {
    #[cfg(windows)]
    {
        claim_as(NAME, LEAVING, PATIENCE)
    }
    #[cfg(not(windows))]
    Claim::First(Instance { wanted: Arc::default() })
}

#[cfg(windows)]
fn claim_as(name: &str, leaving: &str, patience: Duration) -> Claim {
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows::Win32::System::Threading::{CreateEventW, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent};
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    let (name, leaving) = (windows::core::HSTRING::from(name), windows::core::HSTRING::from(leaving));
    let since = Instant::now();
    loop {
        // (Auto-reset: each call wakes the first once.)
        let event = match unsafe { CreateEventW(None, false, false, &name) } {
            Ok(event) if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS => event,
            Ok(event) => return Claim::First(Instance { event, failed: None, wanted: Arc::default() }),
            Err(e) => return Claim::First(Instance { event: HANDLE::default(), failed: Some(e.to_string()), wanted: Arc::default() }),
        };
        if since.elapsed() < patience
            && let Ok(closing) = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, &leaving) }
        {
            // (Both let go of between two looks: held here, they would outlast the first.)
            unsafe {
                let _ = CloseHandle(closing);
                let _ = CloseHandle(event);
            }
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        unsafe {
            // (This process was just started by the player, so it may pass on its right
            // to bring a window to the front.)
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let _ = SetEvent(event);
            let _ = CloseHandle(event);
        }
        return Claim::Another;
    }
}

impl Instance {
    /// This launcher closes, its window gone: from here on one that is started waits for its
    /// place. (The event is never let go of: it goes with the process, as the first does.)
    pub fn leaving(&self) {
        #[cfg(windows)]
        if !self.event.is_invalid()
            && let Err(e) = unsafe { windows::Win32::System::Threading::CreateEventW(None, true, false, &windows::core::HSTRING::from(LEAVING)) }
        {
            log::warn!("closing: {e}");
        }
    }

    /// Waits (on a thread of its own) for other launchers' calls: each sets [`Instance::wanted`]
    /// and wakes the window.
    pub fn listen(&self, ctx: egui::Context) {
        #[cfg(windows)]
        {
            if self.event.is_invalid() {
                if let Some(e) = &self.failed {
                    log::warn!("single launcher: {e}");
                }
                return;
            }
            let event = self.event.0 as usize;
            let wanted = self.wanted.clone();
            let _ = std::thread::Builder::new().name("launcher calls".into()).spawn(move || {
                use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
                use windows::Win32::System::Threading::{INFINITE, WaitForSingleObject};
                while unsafe { WaitForSingleObject(HANDLE(event as *mut _), INFINITE) } == WAIT_OBJECT_0 {
                    wanted.store(true, Ordering::SeqCst);
                    ctx.request_repaint();
                }
            });
        }
        #[cfg(not(windows))]
        let _ = ctx;
    }

    /// Whether another launcher asked for this one's window since the last look.
    pub fn take_wanted(&self) -> bool {
        self.wanted.swap(false, Ordering::SeqCst)
    }
}

/// What a launcher is started for beside its own window.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// A mod shown, by its id (`--mod`: the game asks for one a battle needs).
    Mod(String),
    /// A battle gone on with (`--go`: the taskbar button's menu).
    Go(crate::jump_list::Go),
}

/// Before a battle to go on with, in the file: no mod's id has a colon (its folder has its name).
const GO: &str = "go:";

impl Request {
    fn written(&self) -> String {
        match self {
            Request::Mod(id) => id.clone(),
            Request::Go(way) => format!("{GO}{}", way.name()),
        }
    }

    fn read(text: &str) -> Option<Request> {
        let text = text.trim().to_lowercase();
        match text.strip_prefix(GO) {
            Some(way) => crate::jump_list::Go::named(way).map(Request::Go),
            None => (!text.is_empty() && text.len() <= 1024).then_some(Request::Mod(text)),
        }
    }
}

/// Where a second launcher leaves what it was started for, for the first to read when it is called
/// to the front.
fn request_path() -> std::path::PathBuf {
    ta_config::config_dir().join("launcher-request.txt")
}

/// Leaves `request` for the launcher that runs (before calling it: [`claim`]).
pub fn ask(request: &Request) {
    if let Err(e) = std::fs::write(request_path(), request.written()) {
        log::warn!("could not leave the request for the launcher: {e}");
    }
}

/// What another launcher left to be done, taken (one written over a minute ago is left over from
/// a launcher that never called: not done).
pub fn take_request() -> Option<Request> {
    let path = request_path();
    let fresh = std::fs::metadata(&path).ok()?.modified().ok()?.elapsed().is_ok_and(|age| age.as_secs() < 60);
    let text = std::fs::read_to_string(&path).ok();
    let _ = std::fs::remove_file(&path);
    text.filter(|_| fresh).as_deref().and_then(Request::read)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    /// Names of this test's own: the launcher the player may have open is never called.
    fn names(test: &str) -> (String, String) {
        let name = |event: &str| format!("Local\\TA-Reborn-Launcher-test-{test}-{event}-{}", std::process::id());
        (name("show"), name("leaving"))
    }

    fn event(name: &str) -> HANDLE {
        unsafe { CreateEventW(None, false, false, &windows::core::HSTRING::from(name)) }.unwrap()
    }

    /// What a launcher was started for comes through the file as it went in; a mod's id as it always
    /// has (in lower case, as the library keeps them).
    #[test]
    fn a_request_is_read_as_it_was_written() {
        use crate::jump_list::Go;
        for way in [Go::Continue, Go::Rematch, Go::MapOfTheDay] {
            assert_eq!(Request::read(&Request::Go(way).written()), Some(Request::Go(way)));
        }
        assert_eq!(Request::read(&Request::Mod("naval-additions".into()).written()), Some(Request::Mod("naval-additions".into())));
        assert_eq!(Request::read(" TotalMayhem\r\n"), Some(Request::Mod("totalmayhem".into())));
        for nothing in ["", "  \n", "go:", "go:somewhere", &"x".repeat(1025)] {
            assert_eq!(Request::read(nothing), None, "{nothing:.20}");
        }
    }

    /// A launcher started while another runs calls it to the front, and goes.
    #[test]
    fn a_second_launcher_calls_the_first() {
        let (show, leaving) = names("second");
        let first = event(&show);
        assert!(matches!(claim_as(&show, &leaving, Duration::from_secs(30)), Claim::Another));
        assert_eq!(unsafe { WaitForSingleObject(first, 0) }, WAIT_OBJECT_0, "called");
        unsafe { CloseHandle(first) }.unwrap();
        let Claim::First(instance) = claim_as(&show, &leaving, Duration::ZERO) else { panic!("its place is free") };
        unsafe { CloseHandle(instance.event) }.unwrap();
    }

    /// One started while the first is closing (its window gone, its work being ended) waits for
    /// its place and takes it: calling that one brought no window up, and none opened. Not for
    /// ever, though.
    #[test]
    fn a_launcher_started_while_the_first_closes_takes_its_place() {
        let (show, leaving) = names("closing");
        let (first, closing) = (event(&show), event(&leaving));
        assert!(matches!(claim_as(&show, &leaving, Duration::from_millis(120)), Claim::Another), "at last it is called all the same");
        assert_eq!(unsafe { WaitForSingleObject(first, 0) }, WAIT_OBJECT_0);
        let waiting = {
            let (show, leaving) = (show.clone(), leaving.clone());
            std::thread::spawn(move || {
                let claim = claim_as(&show, &leaving, Duration::from_secs(30));
                matches!(&claim, Claim::First(instance) if !instance.event.is_invalid() && unsafe { CloseHandle(instance.event) }.is_ok())
            })
        };
        std::thread::sleep(Duration::from_millis(300));
        assert!(!waiting.is_finished(), "it waits");
        assert_eq!(unsafe { WaitForSingleObject(first, 0) }, WAIT_TIMEOUT, "and does not call the one that is going");
        // (Its process ended: the system closes both.)
        unsafe {
            CloseHandle(closing).unwrap();
            CloseHandle(first).unwrap();
        }
        assert!(waiting.join().unwrap(), "the new one is the first now");
    }
}
