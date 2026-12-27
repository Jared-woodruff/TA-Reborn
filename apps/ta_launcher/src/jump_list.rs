//! What a right click on the launcher's button on the taskbar offers (Windows): the ways straight
//! back into a battle. Each starts the launcher for one (`--go`); one that runs already goes on
//! with it instead (`crate::instance`).
//!
//! Windows keeps the list with the program, running or not. So it names no map: a battle fought,
//! or a day gone by, since the launcher last ran would make it wrong.

use clap::ValueEnum as _;
use ta_ui::i18n::{n, t};

/// A way straight into a battle that the launcher can be started for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, clap::ValueEnum)]
pub enum Go {
    /// The newest saved game, from where it was left.
    Continue,
    /// The skirmish last set up, straight into battle.
    Rematch,
    /// A quick battle on the map of the day.
    MapOfTheDay,
}

impl Go {
    /// Its name on the command line.
    pub fn name(self) -> String {
        self.to_possible_value().map(|value| value.get_name().to_string()).unwrap_or_default()
    }

    /// The one of that name.
    pub fn named(name: &str) -> Option<Go> {
        Go::from_str(name, true).ok()
    }

    /// As the list has it (in the letters of Windows' own lists, not the launcher's capitals).
    #[cfg_attr(not(windows), allow(dead_code))]
    fn title(self) -> &'static str {
        t(match self {
            Go::Continue => n("Continue the last saved game"),
            Go::Rematch => n("Play the last skirmish again"),
            Go::MapOfTheDay => n("Quick battle on the map of the day"),
        })
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    fn tip(self) -> &'static str {
        t(match self {
            Go::Continue => n("Your newest saved game, from where it was left"),
            Go::Rematch => n("The skirmish as you last set it up: straight into battle"),
            Go::MapOfTheDay => n("A quick battle on this map: choose your opponents, and start. Another map each day."),
        })
    }
}

/// The list as Windows has it from this launcher.
#[derive(Default)]
pub struct JumpList {
    /// What it offers, and in which words.
    told: Option<(Vec<Go>, u32)>,
    /// The thread that tells of it.
    #[cfg(windows)]
    telling: Option<std::thread::JoinHandle<()>>,
}

impl JumpList {
    /// Has Windows offer `ways`, where it does not already (told once at every start: the list may
    /// be another version's, or in another language).
    pub fn offer(&mut self, ways: Vec<Go>) {
        let now = Some((ways, ta_ui::i18n::generation()));
        if self.told == now { return; }
        self.told = now;
        #[cfg(windows)]
        {
            let entries = self.told.iter().flat_map(|(ways, _)| ways).map(|&way| Entry::of(way)).collect();
            self.telling = windows_list::tell(entries, self.telling.take());
        }
    }
}

/// A line of the list: its words, and what the launcher is started with.
#[cfg(windows)]
struct Entry {
    title: &'static str,
    tip: &'static str,
    arguments: String,
}

#[cfg(windows)]
impl Entry {
    fn of(way: Go) -> Self {
        Self { title: way.title(), tip: way.tip(), arguments: format!("--go {}", way.name()) }
    }
}

#[cfg(windows)]
mod windows_list {
    use std::thread::JoinHandle;

    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, SHStrDupW, ShellLink};
    use windows::core::{GUID, HSTRING, Interface as _, Result};

    use super::Entry;

    /// System.Title: what a task of the list is called.
    const TITLE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9), pid: 2 };

    /// Gives Windows the list, on a thread of its own: the shell takes its time over it. (After the
    /// one `before` it: the last word is this one.)
    pub fn tell(entries: Vec<Entry>, before: Option<JoinHandle<()>>) -> Option<JoinHandle<()>> {
        let told = std::thread::Builder::new().name("taskbar list".into()).spawn(move || {
            if let Some(before) = before { let _ = before.join(); }
            match on_this_thread(|| commit(&entries, None)) {
                Ok(()) => log::debug!("the list of the button on the taskbar: {} ways", entries.len()),
                Err(e) => log::warn!("no list on the taskbar's button: {e}"),
            }
        });
        told.ok()
    }

    /// COM for as long as `work` takes.
    pub(super) fn on_this_thread<R>(work: impl FnOnce() -> Result<R>) -> Result<R> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        let done = work();
        unsafe { CoUninitialize() };
        done
    }

    /// The list of the program (`app`: of the one that goes by that id instead), as `entries`.
    pub(super) fn commit(entries: &[Entry], app: Option<&HSTRING>) -> Result<()> {
        let launcher = std::env::current_exe()?;
        // (Started in its own folder, as from the Start menu.)
        let folder = launcher.parent().map(|folder| HSTRING::from(folder.as_os_str())).unwrap_or_default();
        let launcher = HSTRING::from(launcher.as_os_str());
        unsafe {
            let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
            if let Some(app) = app { list.SetAppID(app)?; }
            let mut room = 0;
            let _: IObjectArray = list.BeginList(&mut room)?;
            let tasks: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
            for entry in entries {
                let task: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                task.SetPath(&launcher)?;
                task.SetArguments(&HSTRING::from(&entry.arguments))?;
                task.SetWorkingDirectory(&folder)?;
                task.SetDescription(&HSTRING::from(entry.tip))?;
                task.SetIconLocation(&launcher, 0)?;
                let words: IPropertyStore = task.cast()?;
                words.SetValue(&TITLE, &text(entry.title)?)?;
                words.Commit()?;
                tasks.AddObject(&task)?;
            }
            if !entries.is_empty() { list.AddUserTasks(&tasks.cast::<IObjectArray>()?)?; }
            list.CommitList()
        }
    }

    /// Takes the list of the program that goes by `app` away.
    #[cfg(test)]
    pub(super) fn forget(app: &HSTRING) -> Result<()> {
        unsafe {
            let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
            list.DeleteList(app)
        }
    }

    /// `text` as a property (its own copy, freed with it).
    fn text(text: &str) -> Result<PROPVARIANT> {
        let copy = unsafe { SHStrDupW(&HSTRING::from(text)) }?;
        let value = PROPVARIANT_0_0 { vt: VT_LPWSTR, Anonymous: PROPVARIANT_0_0_0 { pwszVal: copy }, ..Default::default() };
        Ok(PROPVARIANT { Anonymous: PROPVARIANT_0 { Anonymous: std::mem::ManuallyDrop::new(value) } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the list starts the launcher with is what the launcher takes.
    #[test]
    fn the_launcher_can_be_started_for_each() {
        use clap::Parser as _;
        for way in Go::value_variants() {
            let args = crate::Args::try_parse_from(["ta-launcher", "--go", &way.name()]).unwrap();
            assert_eq!(args.go, Some(*way));
            assert_eq!(Go::named(&way.name()), Some(*way));
        }
        assert_eq!(Go::named("elsewhere"), None);
        assert_eq!(crate::Args::try_parse_from(["ta-launcher"]).unwrap().go, None);
    }

    /// Windows takes the list, whole and empty, for a program of the test's own, which is forgotten
    /// again: the player's own list is left alone.
    #[cfg(windows)]
    #[test]
    fn windows_takes_the_list() {
        let app = windows::core::HSTRING::from(format!("TA-Reborn-Launcher-test-{}", std::process::id()));
        std::thread::spawn(move || {
            windows_list::on_this_thread(|| {
                for ways in [Go::value_variants(), &[]] {
                    let entries: Vec<Entry> = ways.iter().map(|&way| Entry::of(way)).collect();
                    let told = windows_list::commit(&entries, Some(&app));
                    // (A build server's session may have no taskbar to keep one for.)
                    if let Err(e) = &told { eprintln!("{} ways: {e}", ways.len()); }
                }
                windows_list::forget(&app)
            })
        })
        .join()
        .unwrap()
        .unwrap_or_else(|e| eprintln!("the test's list: {e}"));
    }
}
