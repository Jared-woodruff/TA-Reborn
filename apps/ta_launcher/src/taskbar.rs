//! The launcher's button on the taskbar (Windows). It fills as what the player waits for gets on
//! (the update, a mod's download, an import), so that they can do something else meanwhile; it
//! stands red once something came to nothing, until they look; and once all of it is done with
//! another window in front, it calls them (on every system: a Mac's Dock hops, for one).
//!
//! Only what the player set going counts. The maps are read and the mods checked unasked, and
//! nobody waits for that.

use std::time::{Duration, Instant};

/// Something the player sets going, and waits for.
#[derive(Clone, PartialEq, Debug)]
pub enum Work {
    Update,
    /// A mod installed or updated (its key in `getmods::Installer::stages`).
    Mod(String),
    /// Maps imported from files.
    Maps,
    /// An import from Supreme Commander: Forged Alliance.
    Supcom(crate::supcom::Tab),
}

/// What the button shows.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Bar {
    #[default]
    Empty,
    /// A light runs along it: nobody knows how far it has got.
    Working,
    /// Filled this far, in hundredths.
    At(u8),
    /// All of it red: something came to nothing.
    Failed,
}

/// How long something goes on before the button says so: what is done at once does not flicker there.
const AFTER: Duration = Duration::from_millis(700);
/// How long it is quiet before all counts as done: one import follows another.
const QUIET: Duration = Duration::from_millis(600);

/// What there is to do after a look at the work ([`Taskbar::follow`]).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Told {
    pub bar: Bar,
    /// The player is called, once.
    pub call: bool,
    /// Another look is due by then, with nothing else going on.
    pub again: Option<Duration>,
}

#[derive(Default)]
pub struct Taskbar {
    /// What is going on and what has ended beside it, each as far as it has got (one that has
    /// ended, all the way): what is done never takes the bar back.
    round: Vec<Part>,
    since: Option<Instant>,
    quiet: Option<Instant>,
    failed: bool,
    calls: bool,
    /// What the button shows now.
    shown: Bar,
    #[cfg(windows)]
    button: button::Button,
}

struct Part {
    work: Work,
    /// How far it has got, where that is known.
    at: Option<f32>,
    ended: bool,
}

impl Taskbar {
    /// A look at the work at `now`: `going` is what goes on, each with how far it has got where
    /// that is known, `failed` whether one that has just ended came to nothing, `front` whether the
    /// player has the window before them, `playing` whether a battle is on (nobody is called out
    /// of one: it waits until they are back).
    pub fn follow(&mut self, going: &[(Work, Option<f32>)], failed: impl Fn(&Work) -> bool, front: bool, playing: bool, now: Instant) -> Told {
        for part in &mut self.round {
            if !part.ended && !going.iter().any(|(work, _)| *work == part.work) {
                (part.at, part.ended) = (Some(1.0), true);
                self.failed |= failed(&part.work);
            }
        }
        for (work, at) in going {
            match self.round.iter_mut().find(|part| part.work == *work) {
                // (Begun again, it counts from there.)
                Some(part) if part.ended => (part.at, part.ended) = (*at, false),
                // (A step that has no figure keeps the last one's.)
                Some(part) => part.at = at.map(|at| at.max(part.at.unwrap_or(0.0))).or(part.at),
                None => self.round.push(Part { work: work.clone(), at: *at, ended: false }),
            }
        }
        let mut again = None;
        if going.is_empty() {
            if let Some(since) = self.since {
                let ended = *self.quiet.get_or_insert(now);
                let quiet = now - ended;
                if quiet >= QUIET {
                    self.calls = ended - since >= AFTER;
                    self.failed &= self.calls;
                    self.round.clear();
                    (self.since, self.quiet) = (None, None);
                } else {
                    again = Some(QUIET - quiet);
                }
            }
        } else {
            self.since.get_or_insert(now);
            (self.quiet, self.calls) = (None, false);
        }
        if front { (self.failed, self.calls) = (false, false); }
        let call = self.calls && !playing;
        if call { self.calls = false; }
        let bar = match self.since {
            Some(since) if now - since >= AFTER => self.share().map_or(Bar::Working, |share| Bar::At((share * 100.0).round() as u8)),
            Some(since) => {
                again.get_or_insert(AFTER - (now - since));
                Bar::Empty
            }
            None if self.failed => Bar::Failed,
            None => Bar::Empty,
        };
        Told { bar, call, again }
    }

    /// How far all of it has got, one with another: not known while none of it has a figure.
    fn share(&self) -> Option<f32> {
        let known = self.round.iter().any(|part| part.at.is_some());
        known.then(|| (self.round.iter().map(|part| part.at.unwrap_or(0.0)).sum::<f32>() / self.round.len() as f32).clamp(0.0, 1.0))
    }

    /// Shows `bar` on the launcher's button, where it is not on it already.
    pub fn show(&mut self, bar: Bar) {
        if std::mem::replace(&mut self.shown, bar) == bar { return; }
        log::debug!("the button on the taskbar: {bar:?}");
        #[cfg(windows)]
        self.button.show(bar);
    }
}

#[cfg(windows)]
mod button {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Shell::{ITaskbarList3, TBPF_ERROR, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL, TaskbarList};
    use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GWL_EXSTYLE, GetWindowLongPtrW, WS_EX_APPWINDOW};
    use windows::core::BOOL;

    use super::Bar;

    /// The taskbar, had once there is something to show on it (within: `None` where it cannot be).
    #[derive(Default)]
    pub struct Button(Option<Option<ITaskbarList3>>);

    impl Button {
        pub fn show(&mut self, bar: Bar) {
            let Some(window) = window() else { return };
            let taskbar = self.0.get_or_insert_with(|| taskbar().inspect_err(|e| log::warn!("no progress on the taskbar: {e}")).ok());
            if let Some(taskbar) = taskbar
                && let Err(e) = paint(taskbar, window, bar)
            {
                log::debug!("the taskbar's button ({bar:?}): {e}");
            }
        }
    }

    /// The launcher's window: of this thread's, the one that stands on the taskbar (winit keeps
    /// others beside it that nobody sees).
    pub(super) fn window() -> Option<HWND> {
        unsafe extern "system" fn look(window: HWND, found: LPARAM) -> BOOL {
            let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
            let it = style as u32 & WS_EX_APPWINDOW.0 != 0;
            if it { unsafe { *(found.0 as *mut Option<HWND>) = Some(window) } }
            BOOL::from(!it)
        }
        let mut found: Option<HWND> = None;
        // (What it returns says whether all of them were looked at.)
        let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(look), LPARAM(&raw mut found as isize)) };
        found
    }

    /// (COM is up on the window's thread: winit starts it for the files dropped on the window.)
    pub(super) fn taskbar() -> windows::core::Result<ITaskbarList3> {
        unsafe {
            let taskbar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
            taskbar.HrInit()?;
            Ok(taskbar)
        }
    }

    pub(super) fn paint(taskbar: &ITaskbarList3, window: HWND, bar: Bar) -> windows::core::Result<()> {
        unsafe {
            match bar {
                Bar::Empty => taskbar.SetProgressState(window, TBPF_NOPROGRESS),
                Bar::Working => taskbar.SetProgressState(window, TBPF_INDETERMINATE),
                // (The state first: a value alone leaves a red bar red.)
                Bar::At(share) => taskbar.SetProgressState(window, TBPF_NORMAL).and_then(|()| taskbar.SetProgressValue(window, share.into(), 100)),
                Bar::Failed => taskbar.SetProgressState(window, TBPF_ERROR).and_then(|()| taskbar.SetProgressValue(window, 100, 100)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A taskbar, and the clock its looks are taken by.
    struct Desk {
        taskbar: Taskbar,
        now: Instant,
        front: bool,
        playing: bool,
        bad: Vec<&'static str>,
    }

    impl Desk {
        fn new() -> Self {
            Self { taskbar: Taskbar::default(), now: Instant::now(), front: false, playing: false, bad: Vec::new() }
        }

        /// A look `after` seconds on.
        fn look(&mut self, after: f64, going: &[(&str, Option<f32>)]) -> Told {
            self.now += Duration::from_secs_f64(after);
            let going: Vec<_> = going.iter().map(|&(id, at)| (Work::Mod(id.into()), at)).collect();
            let failed = |work: &Work| self.bad.iter().any(|&id| *work == Work::Mod(id.into()));
            self.taskbar.follow(&going, failed, self.front, self.playing, self.now)
        }

        fn bar(&mut self, after: f64, going: &[(&str, Option<f32>)]) -> Bar {
            self.look(after, going).bar
        }
    }

    #[test]
    fn it_fills_as_the_work_gets_on_and_empties_at_its_end() {
        let mut desk = Desk::new();
        assert_eq!(desk.look(0.0, &[]), Told { bar: Bar::Empty, call: false, again: None }, "nothing to look at again");
        let first = desk.look(0.0, &[("nota", None)]);
        assert_eq!(first.bar, Bar::Empty, "not in its first moment");
        assert_eq!(first.again, Some(AFTER));
        assert_eq!(desk.bar(1.0, &[("nota", None)]), Bar::Working);
        assert_eq!(desk.bar(1.0, &[("nota", Some(0.25))]), Bar::At(25));
        assert_eq!(desk.bar(1.0, &[("nota", None)]), Bar::At(25), "a step with no figure leaves it where it was");
        assert_eq!(desk.bar(1.0, &[("nota", Some(0.1))]), Bar::At(25), "and it never goes back");
        assert_eq!(desk.bar(1.0, &[("nota", Some(0.9))]), Bar::At(90));
        let quiet = desk.look(1.0, &[]);
        assert_eq!((quiet.bar, quiet.call), (Bar::At(100), false), "another may follow");
        let again = quiet.again.expect("looked at again though nothing moves");
        assert_eq!(desk.look(again.as_secs_f64(), &[]), Told { bar: Bar::Empty, call: true, again: None });
        assert!(!desk.look(1.0, &[]).call, "once");
    }

    #[test]
    fn several_fill_it_together_and_one_done_does_not_take_it_back() {
        let mut desk = Desk::new();
        desk.look(0.0, &[("a", None), ("b", None)]);
        assert_eq!(desk.bar(1.0, &[("a", Some(0.8)), ("b", Some(0.2))]), Bar::At(50));
        assert_eq!(desk.bar(1.0, &[("b", Some(0.2))]), Bar::At(60), "the one that is done counts whole");
        assert_eq!(desk.bar(1.0, &[("b", None), ("c", None)]), Bar::At(40), "one that has come in since, not at all yet");
        assert_eq!(desk.bar(0.1, &[]), Bar::At(100));
        assert_eq!(desk.bar(0.1, &[("d", Some(0.0))]), Bar::At(75), "one that follows at once is of the same round");
        assert!(!desk.look(0.1, &[]).call);
        assert!(desk.look(1.0, &[]).call);
        // The same one again, later: from its start.
        desk.look(5.0, &[("a", Some(0.0))]);
        assert_eq!(desk.bar(1.0, &[("a", Some(0.1))]), Bar::At(10));
    }

    #[test]
    fn what_is_done_at_once_is_not_told() {
        let mut desk = Desk::new();
        desk.look(0.0, &[("skin", None)]);
        assert_eq!(desk.bar(0.2, &[("skin", Some(0.5))]), Bar::Empty);
        assert_eq!(desk.look(0.1, &[]).bar, Bar::Empty);
        assert_eq!(desk.look(5.0, &[]), Told { bar: Bar::Empty, call: false, again: None });
        desk.bad.push("skin");
        desk.look(0.0, &[("skin", None)]);
        desk.look(0.1, &[]);
        assert_eq!(desk.bar(1.0, &[]), Bar::Empty, "nor that it failed, as at once: its page and its notice say so");
    }

    #[test]
    fn what_came_to_nothing_stands_red_until_it_is_looked_at() {
        let mut desk = Desk::new();
        desk.bad.push("nota");
        desk.look(0.0, &[("nota", Some(0.1)), ("other", Some(0.1))]);
        desk.look(1.0, &[("other", Some(0.5))]);
        desk.look(1.0, &[]);
        assert_eq!(desk.look(1.0, &[]), Told { bar: Bar::Failed, call: true, again: None });
        assert_eq!(desk.look(60.0, &[]), Told { bar: Bar::Failed, call: false, again: None });
        desk.front = true;
        assert_eq!(desk.bar(0.1, &[]), Bar::Empty);
        desk.front = false;
        assert_eq!(desk.bar(0.1, &[]), Bar::Empty, "seen is seen");
        // With the window before the player it is told there, and there alone.
        desk.front = true;
        desk.look(0.0, &[("nota", Some(0.1))]);
        assert_eq!(desk.bar(1.0, &[("nota", Some(0.2))]), Bar::At(20), "(the bar fills all the same)");
        desk.look(1.0, &[]);
        assert_eq!(desk.look(1.0, &[]), Told { bar: Bar::Empty, call: false, again: None });
    }

    #[test]
    fn nobody_is_called_out_of_a_battle() {
        let mut desk = Desk::new();
        desk.playing = true;
        desk.look(0.0, &[("nota", Some(0.1))]);
        desk.look(5.0, &[]);
        assert!(!desk.look(5.0, &[]).call);
        assert!(!desk.look(600.0, &[]).call);
        desk.playing = false;
        assert!(desk.look(0.1, &[]).call, "once it is over");
        // The launcher come up as it ended: they see it there.
        desk.playing = true;
        desk.look(0.0, &[("nota", Some(0.1))]);
        desk.look(5.0, &[]);
        desk.look(5.0, &[]);
        (desk.playing, desk.front) = (false, true);
        assert!(!desk.look(0.1, &[]).call);
        desk.front = false;
        assert!(!desk.look(0.1, &[]).call);
    }

    /// Windows' own part, on windows of the test's own that are never shown: the one that stands on
    /// the taskbar is found beside one that does not, and the taskbar takes every state for it.
    #[cfg(windows)]
    #[test]
    fn windows_takes_every_state() {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW};
        use windows::core::w;
        std::thread::spawn(|| unsafe {
            assert_eq!(button::window(), None, "none of this thread's");
            let window = |style: WINDOW_EX_STYLE| CreateWindowExW(style, w!("STATIC"), w!("ta-reborn test"), WS_OVERLAPPEDWINDOW, 0, 0, 100, 100, None, None, None, None).unwrap();
            let (other, own) = (window(WS_EX_TOOLWINDOW), window(WS_EX_APPWINDOW));
            assert_eq!(button::window(), Some(own));
            // (A session with no taskbar, as a build server's: nothing to show, and no harm done.)
            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() {
                if let Ok(taskbar) = button::taskbar() {
                    for bar in [Bar::Working, Bar::At(40), Bar::Failed, Bar::At(100), Bar::Empty] {
                        if let Err(e) = button::paint(&taskbar, own, bar) { eprintln!("{bar:?}: {e}"); }
                    }
                }
                CoUninitialize();
            }
            DestroyWindow(own).unwrap();
            DestroyWindow(other).unwrap();
        })
        .join()
        .unwrap();
    }
}
