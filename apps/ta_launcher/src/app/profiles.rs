//! Local profile selector and the settings/data handover between commanders.
use ta_ui::tooltip::TooltipExt as _;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use egui::{Align, Layout, Rect, RichText, Ui, UiBuilder, pos2, vec2};
use ta_config::profiles::{Career, Problem, Profile, ProfileStore, Unreadable};
use ta_ui::i18n::{grouped, n, t, tf};
use ta_ui::profiles::{CampaignSummary, CareerData, CareerView, ProfileDraft, ProfileEditor};
use ta_ui::panel::{Exit, Panel};
use crate::persist::ConfigStore;
use crate::theme::*;
use super::LauncherApp;

/// The parts of the Profile page: the service record's tabs and the commanders of this device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ProfileTab { #[default] Overview, Achievements, Campaign, History, Commanders }

/// What the Profile page loads off the interface's thread: the active commander's record, and
/// the careers of every commander of this device (their ranks, in the Commanders tab; those
/// that cannot be read apart).
#[derive(Default)]
pub(super) struct Details {
    pub record: CareerData,
    pub careers: std::collections::BTreeMap<String, Career>,
    pub unreadable: std::collections::BTreeSet<String>,
    /// The campaigns there are to play, once they are read (after the rest: [`DetailsRead`]).
    campaigns: Option<Campaigns>,
    /// What was amiss with the record's own files.
    amiss: Option<String>,
    /// Which reading of it this is ([`Details::read`]).
    read: u64,
}

/// The campaigns of the game with the mods that are on, or why they could not be read.
pub(super) type Campaigns = Result<Vec<CampaignSummary>, String>;

impl Details {
    pub fn new(record: CareerData, careers: std::collections::BTreeMap<String, Career>, unreadable: std::collections::BTreeSet<String>) -> Details {
        Details { amiss: record.warning.clone(), record, careers, unreadable, campaigns: None, read: Details::another() }
    }

    /// The number of a reading: another each time one comes in.
    fn another() -> u64 {
        static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
    }

    /// Which reading of the record this is: another once it, or its campaigns, are read again. What is made
    /// from it is kept by it.
    pub fn read(&self) -> u64 { self.read }

    /// Whether the campaigns are read: until then the CAMPAIGN tab has none to show.
    pub fn campaigns_read(&self) -> bool { self.campaigns.is_some() }

    /// The campaigns come in (or why they do not), for the CAMPAIGN tab.
    fn take_campaigns(&mut self, campaigns: Campaigns) {
        self.record.campaigns = campaigns.as_ref().map_or_else(|_| Vec::new(), Clone::clone);
        self.record.warning = campaigns.as_ref().err().or(self.amiss.as_ref()).cloned();
        self.campaigns = Some(campaigns);
        self.read = Details::another();
    }
}

/// What the reader of the record sends: the record as soon as it is read, then the campaigns
/// (the game is mounted with its mods for them: a second or more); or why it cannot be read.
pub(super) enum DetailsRead { Record(Box<Details>), Campaigns(Campaigns), Failed(DetailsFailed) }

/// Why the Profile page's record could not be read: the commander's career (`career`), or
/// another of their files; the file's or the system's own words.
pub(super) struct DetailsFailed {
    pub career: bool,
    pub error: String,
}

/// What is known of the active commander's career, their service record (`career.toml`): it is
/// read off the interface's thread, and may be unreadable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum CareerFile {
    /// Not read yet: being read.
    #[default]
    Unknown,
    /// Read: [`Profiles::career`] is it.
    Read,
    /// It cannot be read: why, in the file's or the system's own words. No battle is started
    /// until it is put right (the Profile page offers a fresh career, the damaged one kept).
    Damaged(String),
}

/// A career read: it, and the achievements it had met that were unlocked as it was read.
type CareerRead = Result<(Career, Vec<String>), String>;

pub(super) struct Profiles {
    pub store: Option<ProfileStore>,
    pub active: Option<Profile>,
    pub(super) list: Vec<Profile>,
    /// Where each of those has its picture ([`Profiles::picture`]): the store reads a profile to tell.
    pictures: BTreeMap<String, PathBuf>,
    /// This device's profiles that cannot be read: listed apart, with their folders, to be put
    /// right or removed. They never disable a healthy commander, nor keep a name from one.
    pub(super) unreadable: Vec<Unreadable>,
    /// The active commander's career as last read, and what is known of its file.
    pub(super) career: Career,
    pub(super) career_file: CareerFile,
    /// The career is to be read again, off the interface's thread; and on opening a profile, with
    /// what its play has met unlocked first (an update having brought it), their notices shown
    /// when `notify_unlocks`.
    career_stale: bool,
    unlock_due: bool,
    notify_unlocks: bool,
    /// The read under way: whose career, and where it comes.
    career_pending: Option<(String, Receiver<CareerRead>)>,
    pub error: Option<String>,
    /// The profiles' folder could not be listed.
    pub(super) list_error: Option<String>,
    editor: Option<ProfileEditor>,
    editing: bool,
    pub required: bool,
    /// A save from the editor failed: from then on it may be closed, whatever else is required (a
    /// way out where no commander can be made: a disk full, a folder out of reach).
    save_failed: bool,
    /// The editor was left with changes in it: asked about, over it.
    confirm_leave: bool,
    /// The Profile page's tab, and a page asked to be shown (`--show`, the menu).
    pub(super) tab: ProfileTab,
    pub(super) open_page: Option<ProfileTab>,
    pub(super) view: CareerView,
    pub(super) details: Option<Details>,
    /// The record on show is to be read again (a battle may have been added, the mods changed):
    /// it stays on show until the new one has come.
    pub(super) details_stale: bool,
    pub(super) details_pending: Option<Receiver<DetailsRead>>,
    pub(super) details_error: Option<String>,
    /// Every commander's career (and whose could not be read) as the last record had them: shown from
    /// a switch until the new commander's record has come.
    pub(super) known: (BTreeMap<String, Career>, BTreeSet<String>),
    /// A commander whose profile is to be deleted, once asked.
    pub(super) confirm_delete: Option<String>,
    /// A fresh career, the damaged one set aside: once asked.
    pub(super) confirm_fresh: bool,
    /// The Profile page is laid out at its own height in a page that scrolls whole (a short
    /// window, a large interface), its tabs without scrolls of their own.
    pub(super) natural: bool,
    open_menu: bool,
    /// Notices of achievements the commander's earlier play has earned (an update having
    /// brought them), shown on opening the profile.
    pub toasts: ta_ui::profiles::CareerNotices,
}

impl Profiles {
    pub fn open(root: PathBuf, required: bool) -> Self {
        let mut state = Self { store: None, active: None, list: Vec::new(), pictures: BTreeMap::new(), unreadable: Vec::new(), career: Career::default(),
            career_file: CareerFile::Unknown, career_stale: false, unlock_due: false, notify_unlocks: false, career_pending: None,
            error: None, list_error: None, editor: None, editing: false, required, save_failed: false, confirm_leave: false, tab: ProfileTab::Overview, open_page: None,
            view: CareerView::default(), details: None, details_stale: false, details_pending: None, details_error: None, known: Default::default(),
            confirm_delete: None, confirm_fresh: false, natural: false, open_menu: false, toasts: Default::default() };
        let result = (|| -> std::io::Result<()> {
            let store = ProfileStore::open(root.clone())?;
            state.store = Some(store.clone());
            state.active = if cfg!(test) { store.active()? } else { ta_config::profiles::initialize(root, None)? };
            state.store = Some(store);
            Ok(())
        })();
        if let Err(error) = result { state.error = Some(error.to_string()); }
        // (The career is read off the interface's thread from the first frame: what its play
        // has met unlocked first, with notices unless captured.)
        state.begin_career(required);
        state.refresh_list();
        state
    }
    pub(super) fn dialog_open(&self) -> bool { self.editor.is_some() || self.confirm_delete.is_some() || self.confirm_fresh }
    pub(super) fn unsaved_edits(&self) -> bool { self.editor.as_ref().is_some_and(ProfileEditor::changed) }

    /// A commander's career to be read anew (on opening their profile): nothing known of it yet,
    /// what its play has met to be unlocked as it is read, with notices when `notify`.
    fn begin_career(&mut self, notify: bool) {
        self.career = Career::default();
        self.career_file = CareerFile::Unknown;
        self.career_pending = None;
        self.career_stale = false;
        self.unlock_due = self.active.is_some();
        self.notify_unlocks = notify;
    }

    /// The career from a read under way, and another begun when one is due, off the interface's
    /// thread (`page_reads`: the Profile page reads the record, and the career with it).
    pub(super) fn poll_career(&mut self, ctx: &egui::Context, page_reads: bool) {
        if let Some((id, receiver)) = &self.career_pending {
            let read = match receiver.try_recv() {
                Ok(read) => read,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err(t("Could not load profile.").to_string()),
            };
            let id = id.clone();
            self.career_pending = None;
            self.take_career(&id, read);
        }
        if self.unlock_due || (self.career_stale && !page_reads) {
            self.read_career(Some(ctx.clone()));
        }
    }

    /// Reads the active commander's career on a thread of its own (`ctx` asked to draw again when
    /// it comes).
    fn read_career(&mut self, ctx: Option<egui::Context>) {
        self.career_stale = false;
        let unlock = std::mem::take(&mut self.unlock_due);
        let (Some(store), Some(id)) = (self.store.clone(), self.active.as_ref().map(|p| p.id.clone())) else { return };
        let (send, receive) = std::sync::mpsc::channel();
        let reader = { let id = id.clone(); move || {
            let _ = send.send(read_career(&store, &id, unlock));
            if let Some(ctx) = ctx { ctx.request_repaint(); }
        } };
        match std::thread::Builder::new().name("career".into()).spawn(reader) {
            Ok(_) => self.career_pending = Some((id, receive)),
            Err(error) => {
                log::warn!("could not read the career off the interface's thread: {error}");
                self.unlock_due = unlock;
                self.settle_career();
            }
        }
    }

    /// A career read taken in, if it is still the active commander's.
    fn take_career(&mut self, id: &str, read: CareerRead) {
        if self.active.as_ref().is_none_or(|p| p.id != id) { return; }
        match read {
            Ok((career, unlocked)) => {
                self.career = career;
                self.career_file = CareerFile::Read;
                if !unlocked.is_empty() {
                    if self.notify_unlocks { self.toasts.push(&unlocked, &unlocked); }
                    // (The record shown is read again, with them.)
                    self.stale_details();
                }
            }
            Err(error) => {
                log::warn!("the career of profile {id} cannot be read: {error}");
                self.career_file = CareerFile::Damaged(error);
            }
        }
    }

    /// The career as the Profile page's record read it (with its history), or why it could not.
    pub(super) fn career_from_record(&mut self, read: Result<&Career, &str>) {
        self.career_stale = false;
        match read {
            Ok(career) => {
                self.career = career.clone();
                self.career_file = CareerFile::Read;
            }
            Err(error) => {
                log::warn!("the career cannot be read: {error}");
                self.career_file = CareerFile::Damaged(error.to_string());
            }
        }
    }

    /// The career known, for a battle about to start (it must be recorded): the read under way
    /// waited for, or read here when nothing is known of it, or it could not be read (it may
    /// have been put right since). A career read already is not read again.
    pub(super) fn settle_career(&mut self) {
        let mut taken = false;
        if let Some((id, receiver)) = self.career_pending.take()
            && let Ok(read) = receiver.recv()
        {
            self.take_career(&id, read);
            taken = true;
        }
        if !taken && (self.unlock_due || self.career_file != CareerFile::Read)
            && let (Some(store), Some(id)) = (self.store.clone(), self.active.as_ref().map(|p| p.id.clone()))
        {
            let unlock = std::mem::take(&mut self.unlock_due);
            self.career_stale = false;
            self.take_career(&id, read_career(&store, &id, unlock));
        }
    }

    /// Whether the profile control has the career it shows, and the Profile page, when shown
    /// (`on_page`), what it shows.
    pub(super) fn capture_ready(&self, on_page: bool) -> bool {
        self.active.is_none() || (self.career_file != CareerFile::Unknown && self.career_pending.is_none()
            && (!on_page || self.record_read() || self.details_error.is_some() || matches!(self.career_file, CareerFile::Damaged(_))))
    }

    /// Whether the record on show is the newest there is, the campaigns with it.
    pub(super) fn record_read(&self) -> bool {
        self.details.is_some() && !self.details_stale && self.details_pending.is_none()
    }

    /// The Profile page's record to be read again when it is next shown, the one there is shown
    /// until then (a read under way goes on, and is followed by another).
    pub(super) fn stale_details(&mut self) {
        self.details_stale = true;
        self.details_error = None;
    }

    /// A commander's career as far as it is known before their record has come: the active one's own,
    /// once it is read, else as the last record had it.
    pub(super) fn known_career(&self, id: &str) -> Option<&Career> {
        let own = self.career_file == CareerFile::Read && self.active.as_ref().is_some_and(|p| p.id == id);
        if own { Some(&self.career) } else { self.known.0.get(id) }
    }

    /// Where a commander's picture is, if they have one: known since the commanders were listed (asked
    /// of the store it would be a file read for each, every frame).
    pub(super) fn picture(&self, profile: &Profile) -> Option<&Path> {
        self.pictures.get(&profile.id).filter(|_| profile.has_avatar).map(PathBuf::as_path)
    }

    /// The Profile page's record let go of: another commander's, or a career begun afresh.
    fn forget_details(&mut self) {
        self.details = None;
        self.details_stale = false;
        self.details_pending = None;
        self.details_error = None;
    }

    /// What the reader of the record has sent so far, taken in ([`DetailsRead`]).
    pub(super) fn poll_details(&mut self) {
        while let Some(receiver) = &self.details_pending {
            match receiver.try_recv() {
                Ok(DetailsRead::Record(details)) => {
                    self.career_from_record(Ok(&details.record.career));
                    let before = self.details.replace(*details);
                    // (The campaigns as last read, until they come too.)
                    if let (Some(details), Some(campaigns)) = (&mut self.details, before.and_then(|before| before.campaigns)) {
                        details.take_campaigns(campaigns);
                    }
                }
                Ok(DetailsRead::Campaigns(campaigns)) => {
                    if let Some(details) = &mut self.details { details.take_campaigns(campaigns); }
                    self.details_pending = None;
                }
                // (What was on show is no longer what the files say.)
                Ok(DetailsRead::Failed(failed)) => {
                    if failed.career { self.career_from_record(Err(&failed.error)); }
                    self.forget_details();
                    self.details_error = Some(failed.error);
                }
                Err(TryRecvError::Disconnected) => {
                    self.forget_details();
                    self.details_error = Some(t("Could not load profile.").to_string());
                }
                Err(TryRecvError::Empty) => return,
            }
        }
    }

    /// The rank's line as the profile control shows it: the rank, or that the career is being
    /// read, or that it cannot be; in its colour.
    pub(super) fn rank_line(&self) -> (String, egui::Color32) {
        match &self.career_file {
            CareerFile::Read => (ta_ui::profiles::rank_text(&self.career), AMBER),
            CareerFile::Unknown => (t("Loading service record…").to_string(), STEEL),
            CareerFile::Damaged(_) => (t("Service record unreadable").to_string(), RED),
        }
    }

    /// [`Profiles::rank_line`] where it is cut: the level before the title.
    fn rank_line_cut(&self) -> String {
        match &self.career_file {
            CareerFile::Read => ta_ui::profiles::rank_line_level_first(&self.career.rank()),
            _ => self.rank_line().0,
        }
    }

    /// Asks for the Profile page, at `tab` (the launcher shows it on its next frame).
    pub(super) fn show_page(&mut self, tab: ProfileTab) {
        self.open_page = Some(tab);
        self.view = CareerView::default();
        self.view.tab = match tab {
            ProfileTab::Achievements => ta_ui::profiles::CareerTab::Achievements,
            ProfileTab::Campaign => ta_ui::profiles::CareerTab::Campaign,
            ProfileTab::History => ta_ui::profiles::CareerTab::History,
            _ => ta_ui::profiles::CareerTab::Overview,
        };
    }
    pub(super) fn show_career(&mut self) { self.show_page(ProfileTab::Overview); }

    /// The active commander has not finished a battle yet, or there is none yet (the Play page leads
    /// them to the tutorial and a first battle): known once their career is read.
    pub(crate) fn newcomer(&self) -> bool {
        match &self.active {
            Some(_) => self.career_file == CareerFile::Read && self.career.matches_finished == 0,
            None => self.error.is_none(),
        }
    }

    /// Whether it is known if they are a newcomer.
    pub(crate) fn newcomer_known(&self) -> bool {
        self.active.is_none() || self.career_file != CareerFile::Unknown
    }
    pub(super) fn show_achievements(&mut self) { self.show_page(ProfileTab::Achievements); }
    pub(super) fn show_achievement(&mut self, id: &str) {
        self.show_achievements();
        if let Some(a) = ta_config::achievements::find(id) { self.view.achievement(a.id); }
    }
    pub(super) fn show_campaign(&mut self) { self.show_page(ProfileTab::Campaign); }
    pub(super) fn show_history(&mut self) { self.show_page(ProfileTab::History); }
    pub(super) fn show_menu(&mut self) { self.open_menu = true; }

    pub(super) fn edit(&mut self, existing: bool) {
        self.editing = existing;
        let mut editor = ProfileEditor::new(if existing { self.active.as_ref() } else { None });
        // (The other commanders' names, said to be taken before saving.)
        let own = self.active.as_ref().filter(|_| existing).map(|p| p.id.clone());
        editor.taken = self.list.iter().filter(|p| Some(&p.id) != own.as_ref()).map(|p| p.name.clone()).collect();
        self.editor = Some(editor);
        self.confirm_leave = false;
    }
    pub fn data_dir(&self, fallback: PathBuf) -> PathBuf {
        self.store.as_ref().zip(self.active.as_ref()).and_then(|(store, p)| store.data_dir(&p.id).ok()).unwrap_or(fallback)
    }
    pub fn refresh(&mut self) {
        // (What the Profile page shows is read again when it is next shown, and the career with
        // it or on its own: off the interface's thread, never here.)
        self.stale_details();
        let Some(store) = &self.store else { return };
        let result = (|| -> std::io::Result<()> {
            match &mut self.active {
                Some(active) => *active = store.get(&active.id)?,
                // (None: the profile list read again, its error kept while it does not read.)
                None => { store.active()?; }
            }
            Ok(())
        })();
        self.error = result.err().map(|e| e.to_string());
        self.career_stale = self.active.is_some();
        self.refresh_list();
    }

    /// The career to be read again at once (TRY AGAIN, after a fresh one began): nothing known of
    /// it until it is.
    pub(super) fn reread_career(&mut self) {
        self.career_file = CareerFile::Unknown;
        self.career_pending = None;
        self.career_stale = self.active.is_some();
        self.forget_details();
    }

    fn refresh_list(&mut self) {
        let Some(store) = &self.store else { return };
        match store.list_available() {
            Ok((list, unreadable)) => {
                self.list = list;
                for profile in &unreadable { log::warn!("profile {} cannot be read: {}", profile.folder.display(), profile.error); }
                self.unreadable = unreadable;
                self.list_error = None;
            }
            Err(error) => {
                // A directory-listing problem must not discard an already validated
                // active identity. The chooser still offers it and reports the issue.
                self.list = self.active.iter().cloned().collect();
                self.unreadable.clear();
                self.list_error = Some(error.to_string());
            }
        }
        self.pictures = self.list.iter().filter_map(|p| Some((p.id.clone(), store.avatar_path(&p.id).ok()?))).collect();
    }
}

/// A commander's career read (on a thread of its own), with what its play has met unlocked first
/// when `unlock` ([`ProfileStore::career_refreshed`]).
fn read_career(store: &ProfileStore, id: &str, unlock: bool) -> CareerRead {
    let read = if unlock { store.career_refreshed(id) } else { store.career(id).map(|career| (career, Vec::new())) };
    read.map_err(|error| error.to_string())
}

/// A profile store's error, for the editor or a notice: what was refused, in the player's
/// language; else what could not be done (`doing`, a translated sentence with `{error}`) and the
/// file's or the system's own words.
pub(super) fn store_error(error: &std::io::Error, doing: &str) -> String {
    match Problem::of(error) {
        Some(problem) => ta_ui::profiles::problem_text(problem).to_string(),
        None => tf(doing, &[("error", &ta_ui::profiles::first_line(&error.to_string()))]),
    }
}

impl LauncherApp {
    pub(super) fn refresh_profile(&mut self) {
        self.rescan();
        self.discover_mods();
        self.profiles.refresh();
    }

    pub(super) fn sync_profile_name(&mut self) {
        if !matches!(self.store.status, crate::persist::SaveStatus::Saved(_)) { return; }
        let Some(profile) = &self.profiles.active else { return };
        if profile.name == self.config.gameplay.player_name { return; }
        let Some(store) = &self.profiles.store else { return };
        // (The allegiance as the profile has it now: an edit just saved may have changed it
        // along with the name, after `active` was read.)
        let allegiance = store.get(&profile.id).map_or(profile.allegiance, |current| current.allegiance);
        match store.update(&profile.id, &self.config.gameplay.player_name, allegiance) {
            Ok(profile) => {
                // The store trims names. Adopt that canonical value immediately so the
                // next frame cannot keep writing the same rename transaction forever.
                self.config.gameplay.player_name = profile.name.clone();
                self.profiles.active = Some(profile);
                self.profiles.refresh();
            }
            Err(error) => {
                self.config.gameplay.player_name = profile.name.clone();
                self.notify(tf("Could not update profile: {error}", &[("error", &ta_ui::profiles::error_text(&error))]), RED);
            }
        }
        // A normalized or rejected name must also reach disk before an immediate Play,
        // profile switch or Close; do not leave it waiting on the next frame's debounce.
        let _ = self.store.flush(&mut self.config);
    }

    /// How wide the profile control is to show the commander's name and rank line whole: their
    /// picture, the words, and the rank's insignia with the menu's arrow. The header gives it
    /// this, in the room it has.
    pub(super) fn profile_widget_width(&self, ui: &Ui) -> f32 {
        let name = self.profiles.active.as_ref().map_or_else(|| t("CHOOSE PROFILE").to_string(), |p| p.name.clone());
        let mut words = ta_ui::widgets::galley(ui, RichText::new(name).font(strong(13.5))).size().x;
        // (Not the moment's "Loading service record…": the control would shrink as it is read.)
        if self.profiles.active.is_some() && self.profiles.career_file != CareerFile::Unknown {
            words = words.max(ta_ui::widgets::galley(ui, RichText::new(self.profiles.rank_line().0).font(body(10.5))).size().x);
        }
        let ranked = self.profiles.active.is_some() && self.profiles.career_file == CareerFile::Read;
        (56.0 + words + if ranked { 24.0 + 34.0 + 6.0 } else { 24.0 } + 4.0).ceil()
    }

    /// A single compact identity control in the launcher's top-right corner. The
    /// full career and profile management live in its menu rather than another toolbar.
    pub(super) fn profile_widget(&mut self, ui: &mut Ui) {
        // (The career comes in off the interface's thread; the Profile page reads it with its record.)
        let page_reads = self.page == super::Page::Profile && self.profiles.active.is_some();
        self.profiles.poll_career(ui.ctx(), page_reads);
        let mut choose = None;
        let blocked = self.profile_blocked();
        let running = blocked.is_some();
        let profile = self.profiles.active.clone();
        let name = profile.as_ref().map_or_else(|| t("CHOOSE PROFILE").to_string(), |p| p.name.clone());
        let (rank, rank_color) = self.profiles.rank_line();
        let read = self.profiles.career_file == CareerFile::Read;
        let damaged = matches!(self.profiles.career_file, CareerFile::Damaged(_));
        let response = ui.scope(|ui| {
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), egui::Sense::click());
            let fill = if response.hovered() || response.has_focus() { PANEL_HI } else { BG_DEEP };
            ui.painter().rect_filled(rect, 5.0, fill);
            ui.painter().rect_stroke(rect, 5.0, egui::Stroke::new(1.0, if response.hovered() || response.has_focus() { AMBER_DIM } else { LINE }), egui::StrokeKind::Inside);
            ta_ui::widgets::reveal_focus(ui, &response);
            let avatar = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(40.0, 40.0));
            let mut picture = ui.new_child(UiBuilder::new().max_rect(avatar).layout(Layout::top_down(Align::Min)));
            let texture = profile.as_ref().and_then(|profile| {
                let current = ta_ui::profiles::current(ui.ctx()).filter(|p| p.id == profile.id);
                self.profiles.picture(current.as_ref().unwrap_or(profile)).and_then(|path| ta_ui::portrait::texture_at(ui.ctx(), path))
            });
            ta_ui::profiles::avatar_picture(&mut picture, texture.as_ref(), profile.as_ref().map(|p| p.allegiance), 40.0);
            // (The rank's insignia, before the menu's arrow: once the career is read.)
            let has_rank = profile.is_some() && read;
            let insignia_size = 34.0;
            let right = if has_rank { 24.0 + insignia_size + 6.0 } else { 24.0 };
            if has_rank {
                let at = Rect::from_center_size(pos2(rect.max.x - 24.0 - insignia_size / 2.0, rect.center().y), vec2(insignia_size, insignia_size));
                ta_ui::badges::paint_insignia(ui.ctx(), ui.painter(), at, self.profiles.career.rank().grade);
            }
            // (A name over a rank; no profile's call to choose one alone, in the middle.)
            let text_rect = if profile.is_some() {
                Rect::from_min_max(rect.min + vec2(56.0, 5.0), rect.max - vec2(right, 5.0))
            } else {
                Rect::from_min_max(pos2(rect.min.x + 56.0, rect.center().y - 9.0), pos2(rect.max.x - right, rect.center().y + 10.0))
            };
            let mut text = ui.new_child(UiBuilder::new().max_rect(text_rect).layout(Layout::top_down(Align::Min)));
            text.set_clip_rect(text.clip_rect().intersect(text_rect));
            text.spacing_mut().item_spacing.y = 1.0;
            text.add(egui::Label::new(RichText::new(&name).font(strong(13.5)).color(TEXT_BRIGHT)).truncate());
            if profile.is_some() {
                // (Too long for the control, the level goes before the title: what is cut is the
                // title's end, never the level.)
                let fits = ta_ui::widgets::galley(&text, RichText::new(&rank).font(body(10.5))).size().x <= text_rect.width();
                let shown = if fits { rank.clone() } else { self.profiles.rank_line_cut() };
                text.add(egui::Label::new(RichText::new(shown).font(body(10.5)).color(rank_color)).truncate());
                if read {
                    let bar = Rect::from_min_size(pos2(text_rect.min.x, rect.max.y - 10.0), vec2(text_rect.width(), 5.0));
                    ta_ui::profiles::paint_xp_track(&text, bar, self.profiles.career.rank().progress);
                }
            }
            let c = pos2(rect.max.x - 12.0, rect.center().y);
            ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-3.5, -2.0), c + vec2(3.5, -2.0), c + vec2(0.0, 2.0)], STEEL, egui::Stroke::NONE));
            ta_ui::widgets::focus_ring(ui, &response, rect);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), format!("{}: {name}, {rank}", t("PLAYER PROFILE"))));
            response
        }).inner;
        let response = response.hover_tip_ui(|ui| {
                ui.label(RichText::new(t("PLAYER PROFILE")).font(strong(12.0)).color(STEEL));
                ui.label(RichText::new(&name).color(TEXT_BRIGHT));
                if profile.is_some() {
                    ui.label(RichText::new(&rank).color(rank_color));
                    if read {
                        let rank = self.profiles.career.rank();
                        ui.label(ta_ui::profiles::progress_text(&rank));
                    }
                }
            });
        if self.profiles.open_menu {
            egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&response));
            self.profiles.open_menu = false;
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        egui::Popup::menu(&response).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).align(egui::emath::RectAlign::BOTTOM_END)
            .width(320.0_f32.min(ui.ctx().content_rect().width() - 24.0))
            .show(|ui| {
                // Popup areas start with egui's 400-point default height. Allow the
                // menu to use the available screen before its contents need to scroll.
                let height = (ui.ctx().content_rect().height() - 110.0).max(120.0);
                ui.set_max_height(height);
                // (A short window: the dossier at its most compact, the commanders' list the room;
                // NEW PROFILE and EDIT PROFILE side by side where their words fit.)
                let short = ui.ctx().content_rect().height() < 720.0;
                let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).floor();
                let fits = |label: &str| ta_ui::widgets::galley(ui, RichText::new(t(label)).font(strong(13.5)).extra_letter_spacing(ta_ui::i18n::tracking(0.8))).size().x + 24.0 <= half;
                let paired = short && profile.is_some() && fits("NEW PROFILE") && fits("EDIT PROFILE");
                // The profiles' actions stay in sight under the dossier and the list (which scroll
                // where they do not fit): their rows of buttons, 30 points and a gap each, and a rule.
                let rows = 1 + usize::from(profile.is_some() && !paired) + usize::from(profile.is_some() || !self.profiles.unreadable.is_empty())
                    + usize::from(self.profiles.error.is_some());
                let actions = rows as f32 * 38.0 + 10.0;
                ta_ui::scroll::show(ui, egui::ScrollArea::vertical().id_salt("profile_menu_body").max_height((height - actions).max(80.0)), ta_ui::scroll::Behind::Fill(PANEL), |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    // Menu rows fill the width, but wrapped names and diagnostics
                    // must not inherit justified glyph spacing from that layout.
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        if profile.is_some() {
                            ui.label(ta_ui::widgets::caption("COMMANDER DOSSIER"));
                            if read {
                                ui.horizontal_top(|ui| {
                                    ta_ui::profiles::rank_insignia(ui, &self.profiles.career, 48.0);
                                    ui.vertical(|ui| {
                                        ui.add(egui::Label::new(RichText::new(&name).font(strong(19.0)).color(TEXT_BRIGHT)).wrap());
                                        ui.add(egui::Label::new(RichText::new(&rank).color(AMBER)).wrap());
                                        ui.add(egui::Label::new(RichText::new(ta_ui::profiles::next_rank_text(&self.profiles.career.rank())).small().color(STEEL)).wrap());
                                    });
                                });
                                // (In a short window the control above shows the bar to the next rank.)
                                if !short {
                                    ta_ui::profiles::xp_progress(ui, &self.profiles.career);
                                }
                                ui.label(RichText::new(tf("{xp} XP · {wins} wins · {matches} matches", &[("xp", &grouped(self.profiles.career.total_xp())), ("wins", &grouped(self.profiles.career.wins)), ("matches", &grouped(self.profiles.career.matches_finished))])).small().color(STEEL));
                            } else {
                                // (Not a Recruit's empty record: the career is being read, or cannot be.)
                                ui.add(egui::Label::new(RichText::new(&name).font(strong(19.0)).color(TEXT_BRIGHT)).wrap());
                                let line = if damaged { t("Your service record could not be read: no battle starts until it is put right.") } else { rank.as_str() };
                                ui.add(egui::Label::new(RichText::new(line).color(rank_color)).wrap());
                            }
                            if damaged {
                                if ui.add(ta_ui::widgets::ActionButton::primary("PUT IT RIGHT").size(ui.available_width(), 34.0))
                                    .hover_tip(t("The Profile page: start a fresh career, the damaged record kept, or try reading it again")).clicked() {
                                    self.profiles.show_career(); ui.close();
                                }
                            } else {
                                // (Side by side in a short window, the commanders' room.)
                                let (view, achievements) = if short {
                                    let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).floor();
                                    ui.horizontal(|ui| (ui.add(ta_ui::widgets::ActionButton::primary("VIEW PROFILE").size(half, 30.0)).clicked(),
                                        ui.add(ta_ui::widgets::ActionButton::secondary("ACHIEVEMENTS").size(half, 30.0)).clicked())).inner
                                } else {
                                    (ui.add(ta_ui::widgets::ActionButton::primary("VIEW PROFILE").size(ui.available_width(), 34.0)).clicked(),
                                        ui.add(ta_ui::widgets::ActionButton::secondary("ACHIEVEMENTS").size(ui.available_width(), 30.0)).clicked())
                                };
                                if view {
                                    self.profiles.show_career(); ui.close();
                                }
                                if achievements {
                                    self.profiles.show_achievements(); ui.close();
                                }
                            }
                            ui.separator();
                        }
                        ui.label(ta_ui::widgets::caption("PLAYING ON THIS DEVICE"));
                        if let Some(error) = &self.profiles.list_error {
                            ui.add(egui::Label::new(RichText::new(tf("The profiles' folder could not be read: {error}", &[("error", &ta_ui::profiles::first_line(error))])).color(AMBER).size(12.0)).wrap());
                        }
                        // (Profiles that cannot be read: where they are shown, with what to do.)
                        let unreadable = match self.profiles.unreadable.len() {
                            0 => None,
                            1 => Some(t("A profile on this device cannot be read: MANAGE PROFILES shows it, with what to do.").to_string()),
                            count => Some(tf("{count} profiles on this device cannot be read: MANAGE PROFILES shows them, with what to do.", &[("count", &count)])),
                        };
                        if let Some(text) = unreadable {
                            ui.add(egui::Label::new(RichText::new(text).color(AMBER).size(12.0)).wrap());
                        }
                        if let Some(reason) = &blocked { ui.add(egui::Label::new(RichText::new(*reason).color(STEEL).size(12.0)).wrap()); }
                        for entry in &self.profiles.list {
                            let selected = profile.as_ref().is_some_and(|p| p.id == entry.id);
                            let texture = self.profiles.picture(entry).and_then(|path| ta_ui::portrait::texture_at(ui.ctx(), path));
                            if ui.add_enabled_ui(!running, |ui| ta_ui::profiles::profile_choice(ui, entry, texture.as_ref(), selected)).inner.clicked() {
                                if !selected { choose = Some(entry.id.clone()); }
                                ui.close();
                            }
                        }
                    });
                });
                ui.separator();
                ui.spacing_mut().item_spacing.y = 8.0;
                let blocked = blocked.unwrap_or_default();
                let (new, edit) = if paired {
                    ui.horizontal(|ui| (ui.add_enabled(!running, ta_ui::widgets::ActionButton::secondary("NEW PROFILE").size(half, 30.0)).disabled_tip(blocked).clicked(),
                        ui.add_enabled(!running, ta_ui::widgets::ActionButton::secondary("EDIT PROFILE").size(half, 30.0)).disabled_tip(blocked).clicked())).inner
                } else {
                    (ui.add_enabled(!running, ta_ui::widgets::ActionButton::secondary("NEW PROFILE").size(ui.available_width(), 30.0)).disabled_tip(blocked).clicked(),
                        profile.is_some() && ui.add_enabled(!running, ta_ui::widgets::ActionButton::secondary("EDIT PROFILE").size(ui.available_width(), 30.0)).disabled_tip(blocked).clicked())
                };
                if new {
                    self.profiles.edit(false); ui.close();
                }
                if edit {
                    self.profiles.edit(true); ui.close();
                }
                if (profile.is_some() || !self.profiles.unreadable.is_empty()) && ui.add(ta_ui::widgets::ActionButton::secondary("MANAGE PROFILES").size(ui.available_width(), 30.0))
                    .hover_tip(t("Every commander on this device: switch, edit or delete them")).clicked() {
                    self.profiles.show_page(ProfileTab::Commanders); ui.close();
                }
                if self.profiles.error.is_some() && ui.add(ta_ui::widgets::ActionButton::secondary("PROFILE ERROR").size(ui.available_width(), 30.0)).clicked() {
                    self.profiles.edit(profile.is_some()); ui.close();
                }
            });
        if let Some(id) = choose { self.switch_profile(&id); }
    }

    pub(super) fn profile_dialog(&mut self, ctx: &egui::Context) {
        if self.profiles.confirm_delete.is_some() { self.delete_profile_dialog(ctx); return; }
        if self.profiles.confirm_fresh { self.fresh_career_dialog(ctx); return; }
        let game_running = self.game_running();
        let required = self.profile_editor_required();
        let Some(editor) = &mut self.profiles.editor else { return };
        let width = (ctx.content_rect().width() - 76.0).clamp(180.0, 460.0);
        let panel = Panel::new(if self.profiles.editing { "EDIT PROFILE" } else { "CREATE PROFILE" }).width(width).max_height((ctx.content_rect().height() - 24.0).max(120.0))
            .exit(if required { Exit::None } else { Exit::Close });
        let response = ta_ui::panel::modal(ctx, "commander_setup", panel, !required, |ui| {
            if let Some(error) = &self.profiles.error {
                ui.add(egui::Label::new(RichText::new(tf("Could not load profile: {error}", &[("error", &ta_ui::profiles::first_line(error))])).color(RED)).wrap());
            }
            ui.add_enabled_ui(!game_running && !self.installer.busy() && !self.skins.busy() && !self.maps.importing(), |ui| editor.show(ui)).inner
        });
        let changed = editor.changed();
        if let Some(draft) = response.inner { self.save_profile(draft); }
        else if response.exit && !required {
            // (Changes are not dropped by the way out: the X and Escape ask first, as leaving the skin
            // editor does; a click beside the dialog leaves it open.)
            if !changed { self.profiles.editor = None; } else if !response.beside { self.profiles.confirm_leave = true; }
        }
        if self.profiles.confirm_leave && self.profiles.editor.is_some() { self.leave_editor_dialog(ctx); }
    }

    /// The question before the profile editor's changes are dropped, over it.
    fn leave_editor_dialog(&mut self, ctx: &egui::Context) {
        let width = (ctx.content_rect().width() - 76.0).clamp(180.0, 400.0);
        let panel = Panel::new("UNSAVED CHANGES").width(width).max_height((ctx.content_rect().height() - 24.0).max(120.0)).exit(Exit::Close).accent(AMBER);
        let (mut discard, mut keep) = (false, false);
        let response = ta_ui::panel::modal(ctx, "commander_leave", panel, true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(egui::Label::new(RichText::new(t("The profile you are editing has changes that are not saved.")).color(TEXT)).wrap());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                // (What cannot be undone first, the way out last, as in every question.)
                discard = ui.add(ta_ui::widgets::ActionButton::danger("DISCARD CHANGES")).clicked();
                keep = ui.add(ta_ui::widgets::ActionButton::secondary("KEEP EDITING")).clicked();
            });
        });
        if discard { self.profiles.editor = None; }
        if discard || keep || response.exit { self.profiles.confirm_leave = false; }
    }

    /// A commander made before anything else, where one is needed and there is none: once there is a game
    /// to play as one.
    pub(super) fn first_commander(&mut self) {
        if self.profile_editor_required() && self.profiles.editor.is_none() {
            self.profiles.edit(false);
        }
    }

    /// Whether the profile editor must be filled in before anything else, with no way to close it:
    /// a commander is needed and none is chosen. Not before there is a game to play as one (opened from the
    /// menu then, it closes as it does any other time), nor while the profile list cannot be read (a
    /// damaged one, a newer TA Reborn's), where no commander can be made, nor once a save failed.
    pub(super) fn profile_editor_required(&self) -> bool {
        self.profiles.active.is_none() && self.profiles.required && self.profiles.error.is_none() && !self.profiles.save_failed && self.detection.install().is_some()
    }

    pub(super) fn save_profile(&mut self, draft: ProfileDraft) {
        if let Some(why) = self.profile_blocked() { self.notify(why.to_string(), AMBER); return; }
        // (What the store refuses is said in the player's language; a file out of reach in its own words.)
        let failed = |error: std::io::Error| store_error(&error, n("Could not save the profile: {error}"));
        let result = (|| -> Result<String, String> {
            self.store.flush(&mut self.config)?;
            self.sync_profile_name();
            self.store.flush(&mut self.config)?;
            let store = self.profiles.store.as_ref().ok_or_else(|| self.profiles.error.clone().unwrap_or_default())?;
            if self.profiles.editing {
                let id = self.profiles.active.as_ref().ok_or_else(|| t("Choose a profile first.").to_string())?.id.clone();
                store.update(&id, &draft.name, draft.allegiance).map_err(failed)?;
                store.set_motto(&id, &draft.motto).map_err(failed)?;
                if let Some(bytes) = &draft.avatar_png { store.set_avatar(&id, bytes).map_err(failed)?; }
                else if draft.clear_avatar { store.remove_avatar(&id).map_err(failed)?; }
                Ok(id)
            } else {
                let profile = store.create(&draft.name, draft.allegiance, draft.avatar_png.as_deref(), &self.config).map_err(failed)?;
                if !draft.motto.is_empty() { store.set_motto(&profile.id, &draft.motto).map_err(failed)?; }
                if draft.clear_avatar { store.remove_avatar(&profile.id).map_err(failed)?; }
                Ok(profile.id)
            }
        })();
        match result {
            Ok(id) => {
                if self.switch_profile(&id) { self.profiles.editor = None; } else { self.profiles.save_failed = true; }
            }
            Err(error) => {
                self.profiles.save_failed = true;
                if let Some(editor) = &mut self.profiles.editor { editor.error = Some(error); }
            }
        }
    }

    pub(crate) fn switch_profile(&mut self, id: &str) -> bool {
        if let Some(why) = self.profile_blocked() { self.notify(why.to_string(), AMBER); return false; }
        let relieved = self.profiles.active.as_ref().map(|p| (self.profiles.known_career(&p.id).map(|career| career.rank().grade), p.name.clone()));
        let result = (|| -> Result<(), String> {
            self.store.flush(&mut self.config)?;
            self.sync_profile_name();
            self.store.flush(&mut self.config)?;
            let profiles = self.profiles.store.as_ref().ok_or_else(|| t("Choose a profile first.").to_string())?;
            let path = profiles.config_path(id).map_err(|e| ta_ui::profiles::error_text(&e))?;
            // Prepare the exact values to adopt before changing either identity.
            // Do not reopen after selection: an intervening read failure would
            // silently replace this commander's settings with recovered defaults.
            let (store, config) = ConfigStore::try_open_in(path, self.store.dir()).map_err(|e| ta_ui::profiles::first_line(&e.to_string()))?;
            // (The career is the new commander's own state, read off the interface's thread once
            // they are chosen: one that cannot be read is told of, with how to put it right, and
            // keeps them from no setting, only from battles.)
            let profile = if cfg!(test) { profiles.select(id) } else { profiles.select_and_pin(id) }.map_err(|e| ta_ui::profiles::error_text(&e))?;
            self.profiles.toasts = Default::default();
            self.store = store;
            self.config = config;
            // (Their mods are as they left them: nothing turned on or off, but the mods that come
            // with TA Reborn these settings have not had yet, on once for them too.)
            self.followed_mods = crate::supcom::Followed::of(&self.config);
            if self.config.mods.adopt(&self.mods.bundled_ids()) {
                log::info!("the mods that come with TA Reborn turned on for this profile");
            }
            self.profiles.active = Some(profile);
            // A record is a snapshot of one pinned identity, never shared on handover. (What it had of
            // every commander's career is their own: shown until the new one's record has come.)
            if let Some(details) = self.profiles.details.take() { self.profiles.known = (details.careers, details.unreadable); }
            self.profiles.forget_details();
            self.profiles.view = CareerView::default();
            self.profiles.begin_career(!cfg!(test));
            self.profiles.error = None;
            Ok(())
        })();
        if let Err(error) = result {
            // Validation or selection failed before the in-memory handover.
            // Poisoning the active profile's error state here would disable Play
            // even though its settings and identity have never been replaced.
            if let Some(editor) = &mut self.profiles.editor { editor.error = Some(error.clone()); }
            self.notify(tf("Could not load profile: {error}", &[("error", &error)]), RED);
            return false;
        }
        // (Seen where it happens: on the plate at the head of the page.)
        if self.page == super::Page::Profile && matches!(self.profiles.tab, ProfileTab::Overview | ProfileTab::Commanders) {
            let (insignia, name) = relieved.unwrap_or_default();
            self.plate.hand_over(insignia, name);
        }
        self.profiles.refresh();
        self.battles = crate::battles::Battles::scan(&self.profiles.data_dir(self.store.dir()), ta_config::pictures_dir());
        self.debriefs.forget();
        self.forget_mod_changes();
        self.settings_view = ta_ui::settings::SettingsView::default();
        self.confirm_reset = false;
        self.rescan();
        self.refresh_mods();
        self.skins.shutdown();
        self.skins = crate::skins::Library::new(self.store.dir().join("skins"), [self.config.graphics.unit_skin.clone(), self.config.graphics.enemy_skin().to_string()]);
        let language = std::env::var("TA_LANG").unwrap_or_else(|_| self.config.gameplay.language.clone());
        if let Err(error) = ta_ui::i18n::set_language(&language, &self.language_dirs) { log::warn!("{error}"); }
        true
    }

    /// The battles in the commander's service record, asked for once for each commander (`since`: for the
    /// run of the game begun then, too), for the Play page to tell of.
    pub(crate) fn look_at_battles(&mut self, since: Option<std::time::SystemTime>) {
        if since.is_none() && self.debriefs.asked() {
            return;
        }
        if let (Some(store), Some(profile)) = (&self.profiles.store, &self.profiles.active) {
            self.debriefs.look(store.clone(), profile.id.clone(), since);
        }
    }

    /// The Profile page at the battles in the commander's service record.
    pub(crate) fn show_battles_fought(&mut self) {
        self.page = super::Page::Profile;
        self.profiles.show_history();
    }

    /// The names the active commander's cannot be: the device's other commanders'.
    pub(crate) fn profile_names_taken(&self) -> Vec<String> {
        let active = self.profiles.active.as_ref().map(|p| p.id.as_str());
        self.profiles.list.iter().filter(|p| Some(p.id.as_str()) != active).map(|p| p.name.clone()).collect()
    }

    /// The id of the commander whose settings these are.
    pub(crate) fn commander(&self) -> Option<String> {
        self.profiles.active.as_ref().map(|profile| profile.id.clone())
    }

    /// The other commanders of this computer.
    pub(crate) fn other_commanders(&self) -> impl Iterator<Item = &Profile> {
        let active = self.profiles.active.as_ref().map(|profile| profile.id.as_str());
        self.profiles.list.iter().filter(move |profile| Some(profile.id.as_str()) != active)
    }

    /// Where the active commander's settings, saved games and pictures are kept.
    pub(crate) fn commander_dir(&self) -> PathBuf {
        self.profiles.data_dir(self.store.dir())
    }

    /// The active commander's service record cannot be read: no battle starts until it is put
    /// right (the Play page's banner says so; the Profile page offers a fresh career).
    pub(crate) fn career_unreadable(&self) -> bool {
        matches!(self.profiles.career_file, CareerFile::Damaged(_))
    }

    /// The Profile page, where the career is put right.
    pub(crate) fn show_career_problem(&mut self) {
        self.profiles.show_career();
    }

    /// Asks before a damaged career is set aside for a fresh one: it is the player's history.
    fn fresh_career_dialog(&mut self, ctx: &egui::Context) {
        let width = (ctx.content_rect().width() - 80.0).clamp(1.0, 520.0);
        let max_height = (ctx.content_rect().height() - 24.0).max(1.0);
        let folder = self.profiles.store.as_ref().zip(self.profiles.active.as_ref()).and_then(|(s, p)| s.data_dir(&p.id).ok());
        let blocked = self.profile_blocked();
        let mut start = false;
        let response = ta_ui::panel::modal(ctx, "launcher_fresh_career", Panel::new("START A FRESH CAREER?").exit(Exit::Close).width(width).max_height(max_height).accent(RED), true, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(egui::Label::new(RichText::new(t("Your service record cannot be read. It is set aside in your profile folder (renamed career.damaged-…, with the pictures of your achievements): nothing is deleted, and it can be put back if it is ever repaired."))
                .color(TEXT)).wrap());
            ui.add(egui::Label::new(RichText::new(t("Your career then starts again from Recruit: rank, XP, achievements and match history begin anew. Your settings, saved games, replays and campaign progress stay as they are."))
                .color(TEXT)).wrap());
            if let Some(folder) = &folder { ui.add(egui::Label::new(RichText::new(folder.display().to_string()).font(mono(12.0)).color(STEEL)).wrap()); }
            if let Some(why) = blocked { ui.add(egui::Label::new(RichText::new(why).color(AMBER).size(12.0)).wrap()); }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                start = ui.add_enabled(blocked.is_none(), ta_ui::widgets::ActionButton::danger("START A FRESH CAREER")).clicked();
                if ui.add(ta_ui::widgets::ActionButton::secondary("CANCEL")).clicked() { self.profiles.confirm_fresh = false; }
            });
        });
        if start {
            self.profiles.confirm_fresh = false;
            self.start_fresh_career();
        } else if response.exit {
            self.profiles.confirm_fresh = false;
        }
    }

    /// The damaged career set aside (kept in the profile's folder) and a fresh one begun.
    pub(super) fn start_fresh_career(&mut self) {
        if let Some(why) = self.profile_blocked() { self.notify(why.to_string(), AMBER); return; }
        let (Some(store), Some(id)) = (self.profiles.store.clone(), self.profiles.active.as_ref().map(|p| p.id.clone())) else { return };
        match store.set_aside_career(&id) {
            Ok(Some(file)) => self.notify(tf("Your damaged service record is kept in your profile folder as {file}: a fresh career begins.", &[("file", &file)]), AMBER),
            Ok(None) => self.notify(t("Your service record can be read again: it is left as it is."), GREEN),
            Err(error) => {
                log::warn!("could not set the career of profile {id} aside: {error}");
                self.notify(tf("Could not set your service record aside: {error}", &[("error", &ta_ui::profiles::error_text(&error))]), RED);
                return;
            }
        }
        self.profiles.reread_career();
    }
}

#[cfg(test)]
mod tests {
    use super::super::driven::Driven;
    use super::*;
    use clap::Parser;
    use egui::Key;
    use ta_config::{Config, profiles::Allegiance};

    fn launcher(name: &str) -> (PathBuf, LauncherApp, ProfileStore, Profile, Profile) {
        let root = std::env::temp_dir().join(format!("ta_launcher_profiles_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let profiles = ProfileStore::open(&root).unwrap();
        let first = profiles.create("First", Allegiance::Arm, None, &Config::default()).unwrap();
        let second = profiles.create("Second", Allegiance::Core, None, &Config::default()).unwrap();
        profiles.select(&first.id).unwrap();
        let path = root.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--config", path.to_str().unwrap()]);
        let ctx = egui::Context::default();
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(ctx), args);
        app.skins.shutdown();
        (root, app, profiles, first, second)
    }

    /// Once the game has ended the Play page tells what the battle fought in it came to, whether the launcher
    /// started it or only followed it; not one fought before, nor one left in the middle, and nothing from
    /// the next start on.
    #[test]
    fn a_battle_is_told_of_once_its_game_has_ended() {
        use crate::launch::GameState;
        use ta_config::profiles::{MatchContext, MatchCounters, MatchMode};
        let (root, mut app, store, first, _) = launcher("told");
        let ctx = egui::Context::default();
        let fight = |id: u8, finished: bool, won: bool| {
            let counters = MatchCounters { played_seconds: 900, kills: 30, finished, won, ..Default::default() };
            store.award_match(&first.id, &format!("{id:032x}"), &counters, &MatchContext { mode: MatchMode::Skirmish, map: "Coast To Coast".into(), ..Default::default() }).unwrap();
        };
        let ended = |started| GameState::Exited { code: Some(0), success: true, ran_for: std::time::Duration::from_secs(900), started, log: None, crash: None, error: None, api: None };
        let told = |app: &mut LauncherApp| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while app.debriefs.reading() {
                assert!(std::time::Instant::now() < until, "the record is read");
                app.debriefs.poll(&ctx);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            app.debriefs.shown().map(|debrief| (debrief.battle.context.map.clone(), debrief.battle.counters.won))
        };
        // (The record keeps whole seconds: a run begun well before the battle, or well after it.)
        let (now, hour) = (std::time::SystemTime::now(), std::time::Duration::from_secs(3600));
        fight(1, false, false);
        app.game = ended(now - hour);
        app.game_ended(&ctx);
        assert_eq!(told(&mut app), None, "left in the middle it came to nothing yet");
        fight(2, true, true);
        app.game = ended(now + hour);
        app.game_ended(&ctx);
        assert_eq!(told(&mut app), None, "fought before that game began: another run's");
        app.game = ended(now - hour);
        app.game_ended(&ctx);
        assert_eq!(told(&mut app), Some(("Coast To Coast".into(), true)));
        // (Begun by itself, and followed by its lock.)
        app.game = GameState::Idle;
        app.followed_since = Some(now - hour);
        app.game_ended(&ctx);
        assert_eq!(told(&mut app), Some(("Coast To Coast".into(), true)));
        app.debriefs.dismiss();
        assert_eq!(told(&mut app), None);
        // (A later one followed by its lock, in which nothing was fought: what the launcher's own run before it
        // came to has been told.)
        app.game = ended(now - hour);
        app.followed_since = Some(now + hour);
        app.game_ended(&ctx);
        assert_eq!(told(&mut app), None);
        assert!(app.followed_since.is_none());
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A profile list that cannot be read (here a newer TA Reborn's) makes no commander: PLAY says
    /// so rather than opening the editor, and the editor, opened all the same, can be closed; as it
    /// can once a save failed, where it is otherwise required.
    #[test]
    fn an_unreadable_profile_list_never_traps_the_player_in_the_editor() {
        let root = std::env::temp_dir().join(format!("ta_launcher_profiles_unreadable_list_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("profiles.toml"), "version = 999\n").unwrap();
        let path = root.join("config.toml");
        let args = crate::Args::parse_from(["ta-launcher", "--offline", "--pretend-missing", "--config", path.to_str().unwrap()]);
        let mut app = LauncherApp::new(&eframe::CreationContext::_new_kittest(egui::Context::default()), args);
        app.skins.shutdown();
        let game = root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES { std::fs::write(game.join(file), b"").unwrap(); }
        app.config.game_dir = Some(game.clone());
        app.detection = crate::detect::detect(Some(&game), true);
        app.profiles.required = true;
        assert!(app.profiles.active.is_none() && app.profiles.error.is_some(), "{:?}", app.profiles.error);
        app.play(&[]);
        assert!(app.profiles.editor.is_none(), "PLAY says what is wrong instead of opening the editor");
        assert!(matches!(&app.game, crate::launch::GameState::Failed(words) if words.starts_with("Your profile could not be read")), "{:?}", app.game);
        assert!(app.profiles.error.is_some(), "the list read again keeps its error while it does not read");
        app.profiles.edit(false);
        assert!(!app.profile_editor_required(), "the editor can be closed");
        // (Were the error not known, the editor is required until a save fails.)
        app.profiles.error = None;
        assert!(app.profile_editor_required());
        app.save_profile(ProfileDraft { name: "New".into(), motto: String::new(), allegiance: Allegiance::Arm, avatar_png: None, clear_avatar: false });
        assert!(app.profiles.editor.as_ref().is_some_and(|editor| editor.error.is_some()), "the save fails, and says so");
        assert!(!app.profile_editor_required(), "the editor can be closed once a save failed");
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The first commander is made once there is a game to play as one: until then the page with no game found
    /// is all there is to see to. The moment that shows it found waits for them, however long they take, and
    /// welcomes them by name.
    #[test]
    fn the_first_commander_is_made_once_the_game_is_found() {
        let root = std::env::temp_dir().join(format!("ta_launcher_profiles_first_commander_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut launcher = Driven::on(root, vec2(1120.0, 720.0));
        launcher.app.profiles.required = true;
        launcher.app.config.gameplay.reduced_motion = false;
        launcher.settle();
        assert!(launcher.app.profiles.editor.is_none() && launcher.named("CHOOSE FOLDER…").is_some());
        // (Made before that all the same, from the menu: it closes as it opened.)
        launcher.app.profiles.edit(false);
        launcher.wait(0.0);
        launcher.wait(1.0);
        assert!(launcher.app.profiles.editor.is_some());
        launcher.tap(Key::Escape);
        launcher.wait(1.0);
        assert!(launcher.app.profiles.editor.is_none(), "no game to play as one yet: it is no gate");
        launcher.install_a_game();
        launcher.app.rescan();
        for _ in 0..8 { launcher.wait(1.0); }
        assert!(launcher.app.profiles.editor.is_some() && launcher.app.start.tells());
        launcher.app.save_profile(ProfileDraft { name: "Aria".into(), motto: String::new(), allegiance: Allegiance::Arm, avatar_png: None, clear_avatar: false });
        launcher.settle();
        launcher.wait(1.0);
        assert!(launcher.app.profiles.editor.is_none() && launcher.app.start.tells() && launcher.says("WELCOME, ARIA"), "{:?}", launcher.app.profiles.error);
        for _ in 0..5 { launcher.wait(1.0); }
        assert!(!launcher.app.start.tells() && launcher.play().is_some());
        launcher.done();
    }

    #[test]
    fn launcher_qa_unsaved_profile_edits_are_kept_when_closing() {
        let (root, mut app, profiles, first, _) = launcher("qa_close_profile");
        app.profiles.edit(true);
        assert!(app.work_at_risk().is_empty(), "opening an unchanged editor creates no unsaved work");
        app.profiles.editor.as_mut().unwrap().motto = "Unsaved motto".into();
        assert!(!app.work_at_risk().is_empty(), "closing must protect a profile draft just like a skin draft");
        assert!(profiles.get(&first.id).unwrap().motto.is_empty(), "the draft has not been written yet");
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn profile_names_are_normalized_and_rejected_edits_repaired_before_launch() {
        let (root, mut app, profiles, first, _) = launcher("canonical_name");
        app.config.gameplay.player_name = "  New Commander  ".into();
        app.store.flush(&mut app.config).unwrap();
        app.sync_profile_name();
        assert_eq!(app.config.gameplay.player_name, "New Commander");
        assert_eq!(profiles.get(&first.id).unwrap().name, "New Commander");
        let path = profiles.config_path(&first.id).unwrap();
        assert_eq!(Config::try_load_from(&path).unwrap().gameplay.player_name, "New Commander");
        app.config.gameplay.player_name = "Second".into();
        app.store.flush(&mut app.config).unwrap();
        app.sync_profile_name();
        assert_eq!(app.config.gameplay.player_name, "New Commander", "duplicate identity rejected");
        assert_eq!(app.last_notice().map(|notice| notice.text.clone()).as_deref(), Some("Could not update profile: Another commander on this device already has this name."),
            "said in the player's words, not the store's");
        assert_eq!(Config::try_load_from(&path).unwrap().gameplay.player_name, "New Commander", "rejection persists before another frame");
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// EDIT PROFILE with a new name and a new allegiance: both are kept (the rename taken into
    /// the settings must not write the allegiance back as it was).
    #[test]
    fn editing_the_name_and_allegiance_together_keeps_both() {
        let (root, mut app, profiles, first, _) = launcher("rename_and_allegiance");
        assert_eq!(first.allegiance, Allegiance::Arm);
        app.profiles.edit(true);
        app.save_profile(ProfileDraft { name: "Renamed".into(), motto: "New motto".into(), allegiance: Allegiance::Core, avatar_png: None, clear_avatar: false });
        assert!(app.profiles.editor.is_none(), "the edit is saved: {:?}", app.profiles.editor.as_ref().and_then(|e| e.error.clone()));
        let saved = profiles.get(&first.id).unwrap();
        assert_eq!((saved.name.as_str(), saved.allegiance, saved.motto.as_str()), ("Renamed", Allegiance::Core, "New motto"));
        let active = app.profiles.active.as_ref().unwrap();
        assert_eq!((active.name.as_str(), active.allegiance), ("Renamed", Allegiance::Core));
        assert_eq!(app.config.gameplay.player_name, "Renamed");
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn switching_profiles_flushes_the_previous_commanders_pending_rename() {
        let (root, mut app, profiles, first, second) = launcher("switch_rename");
        app.config.gameplay.player_name = " Renamed ".into();
        assert!(app.switch_profile(&second.id));
        assert_eq!(profiles.get(&first.id).unwrap().name, "Renamed");
        assert_eq!(Config::try_load_from(&profiles.config_path(&first.id).unwrap()).unwrap().gameplay.player_name, "Renamed");
        assert_eq!(app.config.gameplay.player_name, "Second");
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A commander whose career cannot be read is switched to whole (identity, settings), and told
    /// of it: no battle starts (the benchmark, which records none, does), nothing is written to
    /// the file, and a fresh career begins only when asked for, the damaged file kept.
    #[test]
    fn an_unreadable_career_is_told_and_put_right_without_splitting_identities() {
        let (root, mut app, profiles, first, second) = launcher("career_handover");
        let career = profiles.data_dir(&second.id).unwrap().join("career.toml");
        std::fs::write(&career, "version = [broken career").unwrap();
        app.config.audio.music = 0.25;
        let first_settings = app.store.path.clone();
        assert!(app.switch_profile(&second.id), "the career is the commander's own state: it splits no identity");
        assert_eq!(profiles.active().unwrap().unwrap().id, second.id);
        assert_eq!(app.store.path, profiles.config_path(&second.id).unwrap(), "the settings are the new commander's");
        assert_eq!(Config::try_load_from(&first_settings).unwrap().audio.music, 0.25, "the last commander's edits were saved");
        app.profiles.settle_career();
        assert!(app.career_unreadable() && app.profiles.error.is_none());
        assert!(!app.profiles.newcomer(), "not a newcomer's empty record");
        assert_eq!(app.profiles.rank_line().0, "Service record unreadable");
        app.play(&[]);
        assert!(matches!(&app.game, crate::launch::GameState::Failed(m) if m.contains("service record")), "{:?}", app.game);
        app.game = crate::launch::GameState::Idle;
        app.play(&["--benchmark".into(), root.join("report.json").into_os_string()]);
        assert!(!matches!(&app.game, crate::launch::GameState::Failed(m) if m.contains("service record")), "the benchmark records no battle");
        assert_eq!(std::fs::read_to_string(&career).unwrap(), "version = [broken career", "nothing is written to it");
        // (Put right: a fresh career, the damaged file kept beside it; once the new commander's
        // skins are read, as anything done to profiles waits for.)
        app.skins.shutdown();
        app.start_fresh_career();
        app.profiles.settle_career();
        assert!(!app.career_unreadable(), "{:?}", app.last_notice().map(|n| n.text.clone()));
        assert_eq!(app.profiles.career, Career::default());
        let kept: Vec<_> = std::fs::read_dir(career.parent().unwrap()).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("career.damaged-")).collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read_to_string(kept[0].path()).unwrap(), "version = [broken career");
        assert!(app.switch_profile(&first.id));
        app.skins.shutdown();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn profile_handover_cannot_discard_an_unsaved_skin_editor() {
        let (root, mut app, profiles, first, second) = launcher("dirty_skin_handover");
        let mut editor = crate::skin_editor::Editor::open(ta_skins::load("builtin:navy", &root.join("skins")).unwrap(), None);
        editor.manifest.name = "Unsaved paint".into();
        assert!(editor.changed());
        app.skins.editor = Some(editor);
        assert!(!app.switch_profile(&second.id));
        assert_eq!(profiles.active().unwrap().unwrap().id, first.id);
        app.profiles.edit(false);
        app.save_profile(ProfileDraft { name: "Third".into(), motto: String::new(), allegiance: Allegiance::Arm, avatar_png: None, clear_avatar: false });
        assert_eq!(profiles.list().unwrap().len(), 2, "saving a new profile must respect the same editor guard");
        assert_eq!(app.skins.editor.as_ref().unwrap().manifest.name, "Unsaved paint");
        app.skins.editor = None;
        assert!(app.switch_profile(&second.id));
        app.skins.shutdown();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_destination_keeps_the_current_profile_usable_and_can_be_retried() {
        let (root, mut app, profiles, first, second) = launcher("invalid_destination");
        let second_path = profiles.config_path(&second.id).unwrap();
        let original = std::fs::read(&second_path).unwrap();
        let current_path = app.store.path.clone();
        app.config.audio.music = 0.25;
        for broken in [Some("graphics = [[[ invalid profile"), None] {
            if let Some(text) = broken { std::fs::write(&second_path, text).unwrap(); }
            else { std::fs::remove_file(&second_path).unwrap(); }
            assert!(!app.switch_profile(&second.id));
            assert_eq!(app.profiles.active.as_ref().unwrap().id, first.id);
            assert_eq!(profiles.active().unwrap().unwrap().id, first.id);
            assert_eq!(app.store.path, current_path);
            assert_eq!(app.config.audio.music, 0.25);
            assert!(app.profiles.error.is_none(), "an invalid destination must not disable the valid active profile");
            assert!(app.last_notice().is_some_and(|notice| notice.text.contains("Could not load profile")));
        }
        assert_eq!(Config::try_load_from(&current_path).unwrap().audio.music, 0.25, "pending edits to the old profile remain saved");
        std::fs::write(&second_path, original).unwrap();
        assert!(app.switch_profile(&second.id), "repairing the destination allows an ordinary retry");
        app.skins.shutdown();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn damaged_sibling_metadata_does_not_block_healthy_profiles_or_their_careers() {
        let (root, mut app, profiles, first, second) = launcher("damaged_sibling");
        let third = profiles.create("Third", Allegiance::Arm, None, &Config::default()).unwrap();
        profiles.select(&first.id).unwrap();
        let award = profiles.award(&first.id, "healthy-match", &ta_config::profiles::MatchCounters { kills: 3, ..Default::default() }).unwrap();
        assert!(award.xp > 0);
        let path = profiles.data_dir(&second.id).unwrap().join("profile.toml");
        let original = std::fs::read(&path).unwrap();
        std::fs::write(&path, "name = [broken metadata").unwrap();

        app.profiles.refresh();
        app.profiles.settle_career();
        let mut reopened = Profiles::open(root.clone(), true);
        reopened.settle_career();
        for state in [&app.profiles, &reopened] {
            assert!(state.error.is_none(), "unrelated metadata must not disable Play for a healthy commander");
            assert_eq!(state.active.as_ref().unwrap().id, first.id);
            assert_eq!(state.career.xp, award.xp, "career still loads after startup and refresh");
            assert_eq!(state.unreadable.iter().map(|u| u.id.as_str()).collect::<Vec<_>>(), [second.id.as_str()]);
            assert!(state.list_error.is_none());
            assert_eq!(state.list.len(), 2);
            assert!(!state.list.iter().any(|profile| profile.id == second.id));
        }
        assert!(app.switch_profile(&third.id), "other healthy commanders remain selectable");
        app.profiles.settle_career();
        assert_eq!(app.profiles.career.xp, 0);
        assert!(app.profiles.error.is_none());
        std::fs::write(&path, original).unwrap();
        app.profiles.refresh();
        assert!(app.profiles.unreadable.is_empty());
        assert_eq!(app.profiles.list.len(), 3);
        app.skins.shutdown();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Another commander's damaged profile.toml blocks no edit (motto, allegiance, a rename), no
    /// new commander, and it can be removed; what the store refuses is said in the player's
    /// words, not its own.
    #[test]
    fn a_damaged_profile_blocks_no_edit_and_is_removed_when_asked() {
        let draft = |name: &str, motto: &str, allegiance| ProfileDraft { name: name.into(), motto: motto.into(), allegiance, avatar_png: None, clear_avatar: false };
        let (root, mut app, profiles, first, second) = launcher("damaged_edit");
        let path = profiles.data_dir(&second.id).unwrap().join("profile.toml");
        std::fs::write(&path, "name = [broken metadata").unwrap();
        app.profiles.refresh();
        assert_eq!(app.profiles.unreadable.iter().map(|u| u.folder.clone()).collect::<Vec<_>>(), [path.parent().unwrap().to_path_buf()]);
        app.profiles.edit(true);
        app.save_profile(draft("First", "Still here", Allegiance::Core));
        assert!(app.profiles.editor.is_none(), "{:?}", app.profiles.editor.as_ref().and_then(|e| e.error.clone()));
        assert_eq!((profiles.get(&first.id).unwrap().motto.as_str(), profiles.get(&first.id).unwrap().allegiance), ("Still here", Allegiance::Core));
        app.skins.shutdown();
        app.profiles.edit(true);
        app.save_profile(draft("Renamed", "Still here", Allegiance::Core));
        assert_eq!(profiles.get(&first.id).unwrap().name, "Renamed");
        app.skins.shutdown();
        app.profiles.edit(false);
        app.save_profile(draft("Third", "", Allegiance::Arm));
        assert!(app.profiles.editor.is_none(), "a new commander: {:?}", app.profiles.editor.as_ref().and_then(|e| e.error.clone()));
        app.skins.shutdown();
        app.profiles.edit(true);
        assert_eq!(app.profiles.editor.as_ref().unwrap().taken, ["Renamed"], "the other commanders' names, said before saving");
        app.save_profile(draft("renamed", "", Allegiance::Arm));
        assert_eq!(app.profiles.editor.as_ref().unwrap().error.as_deref(), Some("Another commander on this device already has this name."));
        app.profiles.editor = None;
        assert_eq!(app.profile_names_taken(), ["Renamed"], "the settings' name says so too");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "name = [broken metadata", "left as it is");
        app.delete_profile(&second.id, "The unreadable profile");
        assert!(!path.exists(), "removed when asked (to the Recycle Bin, outside tests)");
        assert!(app.profiles.unreadable.is_empty());
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The career is read off the interface's thread: refreshing the profile (a visit to its page,
    /// F5, a game ended) reads none of it there, and the read comes in with the frames after.
    #[test]
    fn the_career_is_never_read_on_the_interfaces_thread() {
        let (root, mut app, profiles, first, _) = launcher("career_thread");
        app.profiles.settle_career();
        assert_eq!(app.profiles.career.kills, 0);
        profiles.award(&first.id, "later", &ta_config::profiles::MatchCounters { kills: 7, ..Default::default() }).unwrap();
        app.profiles.refresh();
        assert_eq!((app.profiles.career.kills, &app.profiles.career_file), (0, &CareerFile::Read), "the career last read stands until the new read comes");
        let ctx = egui::Context::default();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while app.profiles.career.kills != 7 && std::time::Instant::now() < until {
            app.profiles.poll_career(&ctx, false);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.profiles.career.kills, 7, "read off the interface's thread");
        // (On the Profile page the record's read brings it: no second read is begun.)
        app.profiles.refresh();
        app.profiles.poll_career(&ctx, true);
        assert!(app.profiles.career_pending.is_none());
        // (A commander switched to: nothing known of their career until it is read.)
        let third = profiles.create("Third", Allegiance::Arm, None, &Config::default()).unwrap();
        profiles.select(&first.id).unwrap();
        app.profiles.refresh();
        assert!(app.switch_profile(&third.id));
        assert_eq!(app.profiles.career_file, CareerFile::Unknown);
        assert!(!app.profiles.newcomer(), "not taken for a newcomer before the career is read");
        app.profiles.settle_career();
        assert!(app.profiles.newcomer());
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A career that cannot be read is said where the commander looks: the profile control, the
    /// Play page's banner (its button no longer said ready), the Profile page with the ways out.
    #[test]
    fn an_unreadable_career_is_said_on_the_banner_the_control_and_the_profile_page() {
        use eframe::App as _;
        fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
            fn collect(shape: &egui::Shape, out: &mut Vec<String>) {
                match shape {
                    egui::Shape::Text(text) => out.push(text.galley.text().to_string()),
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                    _ => {}
                }
            }
            let mut out = Vec::new();
            for clipped in shapes { collect(&clipped.shape, &mut out); }
            out
        }
        let (root, mut app, profiles, first, _) = launcher("career_said");
        let game = root.join("game");
        std::fs::create_dir_all(&game).unwrap();
        for file in ta_vfs::install::REQUIRED_FILES { std::fs::write(game.join(file), b"").unwrap(); }
        app.detection = crate::detect::detect(Some(&game), true);
        app.config.gameplay.reduced_motion = true;
        std::fs::write(profiles.data_dir(&first.id).unwrap().join("career.toml"), "version = 5\n").unwrap();
        app.profiles.reread_career();
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        let mut frame = eframe::Frame::_new_kittest();
        let mut run = |app: &mut LauncherApp| {
            let mut seen = Vec::new();
            for _ in 0..4 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1120.0, 720.0))), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
                output.textures_delta.clear();
                seen = texts(&output.shapes);
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            seen
        };
        app.page = super::super::Page::Play;
        let start = std::time::Instant::now();
        let mut seen = run(&mut app);
        while !app.career_unreadable() && start.elapsed().as_secs() < 20 { seen = run(&mut app); }
        for wanted in ["Service record unreadable", "SERVICE RECORD UNREADABLE", "CAREER NEEDS ATTENTION", "PUT IT RIGHT"] {
            assert!(seen.iter().any(|t| t == wanted), "{wanted:?} not in {seen:?}");
        }
        assert!(!seen.iter().any(|t| t == "READY FOR DEPLOYMENT" || t == "ALL SYSTEMS GO" || t == "Recruit · Level 1"));
        app.profiles.show_career();
        let seen = run(&mut app);
        for wanted in ["YOUR SERVICE RECORD COULD NOT BE READ", "START A FRESH CAREER…", "TRY AGAIN"] {
            assert!(seen.iter().any(|t| t == wanted), "{wanted:?} not in {seen:?}");
        }
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The Profile page's tabs stay in sight as its lists scroll under them; in a very short window, or at a
    /// large interface scale, it scrolls whole, its lists running on in it rather than in short scrolls of
    /// their own. In either the medals are come to down to the last kind of them.
    #[test]
    fn a_short_profile_page_scrolls_whole_with_its_lists_at_their_own_height() {
        use eframe::App as _;
        fn shown(shape: &egui::Shape, clip: Rect, wanted: &str) -> bool {
            match shape {
                egui::Shape::Text(text) => text.galley.text() == wanted && clip.contains_rect(shape.visual_bounding_rect()),
                egui::Shape::Vec(shapes) => shapes.iter().any(|s| shown(s, clip, wanted)),
                _ => false,
            }
        }
        let (root, mut app, profiles, first, _) = launcher("short_profile_page");
        profiles.set_motto(&first.id, "Hold the line").unwrap();
        app.profiles.refresh();
        app.config.gameplay.reduced_motion = true;
        let last = ta_ui::badges::category_label(ta_config::achievements::ALL.last().unwrap().category);
        // (The smallest window, a short one, the launcher's own size; a large interface.)
        for (points, scale, natural, motto) in [(vec2(940.0, 600.0), 1.0, false, true), (vec2(1120.0, 700.0), 1.0, false, true),
            (vec2(1120.0, 720.0), 1.0, false, true), (vec2(1120.0, 700.0) / 1.75, 1.75, true, false)] {
            app.config.gameplay.ui_scale = scale;
            let ctx = egui::Context::default();
            ta_ui::theme::install(&ctx);
            ctx.set_zoom_factor(scale);
            let mut frame = eframe::Frame::_new_kittest();
            app.profiles.show_page(ProfileTab::Overview);
            app.capture_scroll = None;
            let mut run = |app: &mut LauncherApp, wanted: &str| {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), points)), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
                output.textures_delta.clear();
                output.shapes.iter().any(|s| shown(&s.shape, s.clip_rect, wanted))
            };
            // (egui lays out the frame a zoom changes in at the old size: a few frames first.)
            let start = std::time::Instant::now();
            for n in 0.. {
                run(&mut app, "");
                if (n >= 3 && app.profiles.details.is_some()) || start.elapsed().as_secs() > 60 { break; }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(app.profiles.details.is_some());
            assert_eq!(app.profiles.natural, natural, "{points:?} at {scale}: whether the page scrolls whole");
            assert_eq!(run(&mut app, "\u{201c}Hold the line\u{201d}"), motto, "{points:?} at {scale}: whether the plate has the room for the motto");
            app.profiles.show_page(ProfileTab::Achievements);
            assert!((0..3).fold(false, |_, _| run(&mut app, "MATCH HISTORY")), "{points:?} at {scale}: the tabs");
            assert!(!run(&mut app, last), "{points:?} at {scale}: more of them than fit");
            // (A screen at a time: the last kind may have more of them than a short window shows under its name.)
            let come_to = |app: &mut LauncherApp, run: &mut dyn FnMut(&mut LauncherApp, &str) -> bool| (1..60).any(|step| {
                app.capture_scroll = Some(step as f32 * 100.0);
                (0..2).fold(false, |_, _| run(app, last))
            });
            assert!(come_to(&mut app, &mut run), "{points:?} at {scale}: the last of them");
            assert_eq!(run(&mut app, "MATCH HISTORY"), !natural, "{points:?} at {scale}: the tabs above them");
        }
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What was changed about one commander's mods has no UNDO left once another's settings are in use: it
    /// would have made the one's load order the other's.
    #[test]
    fn a_change_to_the_mods_is_not_undone_for_another_commander() {
        use crate::app::Action;
        let (root, mut app, _, _, second) = launcher("mods_handover");
        app.notify_with("Off", AMBER, "UNDO", Action::UseModOrder(vec!["theirs".into()]));
        app.notify_with("Saved over", AMBER, "UNDO", Action::PutBackModSet(ta_config::ModSet { name: "Theirs".into(), mods: Vec::new() }));
        app.notify_with("Look here", AMBER, "SHOW", Action::ShowModsWithErrors);
        app.mod_library.order.undo.push(vec!["theirs".into()]);
        app.mod_library.order.seen = (10, Vec::new());
        assert!(app.switch_profile(&second.id));
        assert_eq!(app.last_notice_words(), Some(("Look here".into(), Some("SHOW"))), "what has nothing to undo stays");
        assert!(app.notices.is_empty(), "{:?}", app.notices.iter().map(|notice| &notice.text).collect::<Vec<_>>());
        assert_eq!(app.mod_library.order.seen.0, 0, "the order's own changes are begun anew");
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn switching_profiles_discards_open_dossier_and_pending_previous_player_data() {
        let (root, mut app, _, _, second) = launcher("dossier_handover");
        app.profiles.show_career();
        app.profiles.details = Some(Details::new(CareerData { career: Career { xp: 10000, ..Default::default() }, ..Default::default() }, Default::default(), Default::default()));
        let (send, receive) = std::sync::mpsc::channel();
        app.profiles.details_pending = Some(receive);
        assert!(app.switch_profile(&second.id));
        assert!(app.profiles.details.is_none() && app.profiles.details_pending.is_none());
        assert!(send.send(DetailsRead::Record(Default::default())).is_err(), "old reader cannot deliver into the new profile");
        app.profiles.show_career();
        app.profiles.settle_career();
        assert_eq!(app.profiles.career.xp, 0);
        assert!(app.profiles.details.is_none());
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Coming back to the Profile page, the record stays on show while it is read again: no
    /// loading line in its place. The record comes as soon as it is read, the campaigns after it
    /// (those there were shown meanwhile); one read at a time, however often the page is opened;
    /// a record that cannot be read any more goes.
    #[test]
    fn the_record_stays_on_show_while_it_is_read_again() {
        let (root, mut app, _, _, _) = launcher("record_again");
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        let words = |app: &mut LauncherApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1120.0, 900.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| app.profile_page(ui));
            output.textures_delta.clear();
            seen(&output).into_iter().map(|(text, ..)| text).collect::<Vec<_>>()
        };
        let record = |kills: u64| DetailsRead::Record(Box::new(Details::new(CareerData { career: Career { kills, ..Default::default() }, ..Default::default() }, Default::default(), Default::default())));
        let campaign = |title: &str| CampaignSummary { id: title.to_lowercase(), title: title.into(), missions: vec!["First".into()], ..Default::default() };
        let kills = |app: &LauncherApp| app.profiles.details.as_ref().map(|d| d.record.career.kills);
        const LOADING: &str = "Loading service record…";
        app.profiles.tab = ProfileTab::Campaign;
        // The first read: the record at once, the campaigns to come (their tab says so).
        let (send, receive) = std::sync::mpsc::channel();
        app.profiles.details_pending = Some(receive);
        assert!(words(&mut app).iter().any(|w| w == LOADING));
        send.send(record(1)).unwrap();
        words(&mut app);
        assert_eq!(kills(&app), Some(1), "on show before the campaigns are read");
        assert!(words(&mut app).iter().any(|w| w == LOADING), "the CAMPAIGN tab waits for them");
        assert!(!app.profiles.record_read(), "(a picture taken waits too)");
        send.send(DetailsRead::Campaigns(Ok(vec![campaign("Arm Campaign")]))).unwrap();
        let shown = words(&mut app);
        assert!(shown.iter().any(|w| w == "Arm Campaign") && !shown.iter().any(|w| w == LOADING), "{shown:?}");
        assert!(app.profiles.record_read());
        // Opened again, twice while it is read: the record stays, and the read goes on.
        let (send, receive) = std::sync::mpsc::channel();
        app.profiles.details_pending = Some(receive);
        app.profiles.refresh();
        app.profiles.refresh();
        let shown = words(&mut app);
        assert!(shown.iter().any(|w| w == "Arm Campaign") && !shown.iter().any(|w| w == LOADING), "{shown:?}");
        send.send(record(2)).expect("the read under way goes on");
        let shown = words(&mut app);
        assert_eq!(kills(&app), Some(2));
        assert!(shown.iter().any(|w| w == "Arm Campaign"), "the campaigns there were, until the new ones come: {shown:?}");
        send.send(DetailsRead::Campaigns(Ok(vec![campaign("Core Campaign")]))).unwrap();
        app.profiles.poll_details();
        assert!(app.profiles.details.as_ref().is_some_and(|d| d.record.campaigns[0].title == "Core Campaign"));
        assert!(!app.profiles.record_read(), "opened since the read began: read once more");
        let start = std::time::Instant::now();
        while !app.profiles.record_read() && app.profiles.details_error.is_none() && start.elapsed().as_secs() < 60 {
            assert!(!words(&mut app).iter().any(|w| w == LOADING));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(kills(&app), Some(0), "the commander's own, from their files");
        // It cannot be read now: said, not the old one shown on.
        let (send, receive) = std::sync::mpsc::channel();
        app.profiles.details_pending = Some(receive);
        send.send(DetailsRead::Failed(DetailsFailed { career: false, error: "in use".into() })).unwrap();
        assert!(words(&mut app).iter().any(|w| w == "Could not load profile: in use"));
        assert!(app.profiles.details.is_none());
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn deleting_the_active_commander_hands_over_and_the_last_one_stays() {
        let (root, mut app, profiles, first, second) = launcher("delete_active");
        let first_dir = profiles.data_dir(&first.id).unwrap();
        app.delete_profile(&first.id, &first.name);
        assert!(!first_dir.exists(), "the profile's folder is gone");
        assert_eq!(app.profiles.active.as_ref().unwrap().id, second.id, "the next commander takes over");
        assert_eq!(profiles.active().unwrap().unwrap().id, second.id);
        assert_eq!(app.profiles.list.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), [second.id.as_str()]);
        assert!(app.store.path.starts_with(profiles.data_dir(&second.id).unwrap()), "the settings are the new commander's");
        // (The last commander stays: the launcher's settings are theirs.)
        app.delete_profile(&second.id, &second.name);
        assert!(profiles.data_dir(&second.id).unwrap().exists());
        assert_eq!(app.profiles.active.as_ref().unwrap().id, second.id);
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The active commander deleted hands over to the first of the others that can take over: one
    /// whose settings cannot be read is passed over.
    #[test]
    fn deleting_the_active_commander_passes_over_one_who_cannot_take_over() {
        let (root, mut app, profiles, first, _) = launcher("delete_active_unreadable");
        profiles.create("Third", Allegiance::Arm, None, &Config::default()).unwrap();
        app.profiles.refresh();
        let others: Vec<Profile> = app.profiles.list.iter().filter(|p| p.id != first.id).cloned().collect();
        assert_eq!(others.len(), 2);
        let broken = profiles.config_path(&others[0].id).unwrap();
        std::fs::create_dir_all(broken.parent().unwrap()).unwrap();
        std::fs::write(&broken, "graphics = [[[ broken").unwrap();
        let first_dir = profiles.data_dir(&first.id).unwrap();
        app.delete_profile(&first.id, &first.name);
        assert!(!first_dir.exists(), "the profile's folder is gone");
        assert_eq!(app.profiles.active.as_ref().unwrap().id, others[1].id, "the next who can takes over");
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_profile_page_shows_every_tab_once_its_record_is_read() {
        use eframe::App as _;
        let (root, mut app, profiles, first, _) = launcher("profile_page");
        profiles.set_motto(&first.id, "Hold the line").unwrap();
        profiles.award(&first.id, "page-match", &ta_config::profiles::MatchCounters { kills: 12, finished: true, won: true, ..Default::default() }).unwrap();
        app.profiles.refresh();
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        let mut frame = eframe::Frame::_new_kittest();
        for tab in [ProfileTab::Overview, ProfileTab::Achievements, ProfileTab::Campaign, ProfileTab::History, ProfileTab::Commanders] {
            app.profiles.show_page(tab);
            let start = std::time::Instant::now();
            for _ in 0..3 {
                loop {
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1120.0, 720.0))), ..Default::default() };
                    ctx.run_ui(input, |ui| app.ui(ui, &mut frame)).drop_without_applying_deltas();
                    if app.profiles.details.is_some() || app.profiles.details_error.is_some() || start.elapsed().as_secs() > 60 { break; }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
            assert!(app.profiles.details_error.is_none(), "{:?}", app.profiles.details_error);
            assert_eq!(app.profiles.details.as_ref().unwrap().record.career.kills, 12);
            assert_eq!(app.profiles.details.as_ref().unwrap().careers.len(), 2, "every commander's rank");
            assert_eq!((app.page, app.profiles.tab), (super::super::Page::Profile, tab));
        }
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn profile_menu_shows_both_commanders_and_management_controls_without_needless_scroll() {
        fn visible_text(shape: &egui::Shape, clip: Rect, expected: &str) -> bool {
            match shape {
                egui::Shape::Text(text) => text.galley.text() == expected && clip.contains_rect(shape.visual_bounding_rect()),
                egui::Shape::Vec(shapes) => shapes.iter().any(|shape| visible_text(shape, clip, expected)),
                _ => false,
            }
        }
        let (root, mut app, _, _, _) = launcher("menu_height");
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        app.profiles.show_menu();
        for frame in 0..4 {
            let mut output = ctx.run_ui(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1120.0, 800.0))),
                time: Some(frame as f64 / 60.0), ..Default::default()
            }, |ui| { app.profile_widget(ui); });
            output.textures_delta.clear();
            if frame == 3 {
                for label in ["First", "Second", "NEW PROFILE", "EDIT PROFILE"] {
                    assert!(output.shapes.iter().any(|clipped| visible_text(&clipped.shape, clipped.clip_rect, label)),
                        "profile menu needlessly hides {label}");
                }
            }
        }
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Every text a frame painted where it can be seen, with where it is and whether it was cut.
    fn seen(output: &egui::FullOutput) -> Vec<(String, Rect, bool)> {
        fn collect(shape: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect, bool)>) {
            match shape {
                egui::Shape::Text(text) => {
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    if clip.contains_rect(rect.shrink(0.5)) { out.push((text.galley.text().to_string(), rect, text.galley.elided)); }
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        output.shapes.iter().for_each(|clipped| collect(&clipped.shape, clipped.clip_rect, &mut texts));
        texts
    }

    /// A long career's: a battle won with many kills, recorded in its match history.
    fn long_career(profiles: &ProfileStore, id: &str, match_id: &str) {
        use ta_config::profiles::{MatchContext, MatchCounters, MatchMode};
        profiles.award_match(id, match_id, &MatchCounters { kills: 20_000, played_seconds: 1800, finished: true, won: true, ..Default::default() },
            &MatchContext { mode: MatchMode::Skirmish, map: "Coast To Coast".into(), ..Default::default() }).unwrap();
    }

    /// Left alone, a service record draws nothing more, whichever of its tabs is open.
    #[test]
    fn a_record_left_alone_comes_to_rest() {
        let (mut launcher, profiles, made) = Driven::new("rest_record", &["First", "Second"], vec2(1120.0, 720.0));
        long_career(&profiles, &made[0].id, &ta_config::profiles::new_id());
        launcher.app.config.gameplay.reduced_motion = false;
        launcher.app.profiles.refresh();
        launcher.app.open_page(super::super::Page::Profile);
        for tab in [ProfileTab::Overview, ProfileTab::Achievements, ProfileTab::Campaign, ProfileTab::History, ProfileTab::Commanders] {
            launcher.app.profiles.show_page(tab);
            // (What it shows is asked for as it is drawn: the medals struck, the record read.)
            launcher.settle();
            launcher.until(|launcher| launcher.app.profiles.details.is_some() && launcher.app.foundry.idle());
            assert_eq!(launcher.rests(), Ok(()), "{tab:?}");
        }
        launcher.done();
    }

    /// In the smallest window the profile menu keeps NEW PROFILE, EDIT PROFILE and MANAGE PROFILES
    /// in sight under a long career's dossier and three commanders, which scroll above them.
    #[test]
    fn the_profile_menus_actions_stay_in_sight_in_the_smallest_window() {
        let (root, mut app, profiles, first, _) = launcher("menu_small_window");
        profiles.create("Commander Ostrava-Halvek", Allegiance::Core, None, &Config::default()).unwrap();
        profiles.select(&first.id).unwrap();
        long_career(&profiles, &first.id, &ta_config::profiles::new_id());
        app.profiles.refresh();
        app.profiles.reread_career();
        app.profiles.settle_career();
        assert!(app.profiles.career.xp > 0);
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        app.profiles.show_menu();
        let mut texts = Vec::new();
        for frame in 0..4 {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(940.0, 600.0))), time: Some(frame as f64 / 60.0), ..Default::default() },
                |ui| app.profile_widget(ui));
            output.textures_delta.clear();
            texts = seen(&output);
        }
        assert!(texts.iter().any(|(text, ..)| text == "COMMANDER DOSSIER"), "the dossier: {texts:?}");
        for label in ["NEW PROFILE", "EDIT PROFILE", "MANAGE PROFILES"] {
            assert!(texts.iter().any(|(text, rect, _)| text == label && rect.max.y <= 600.0), "{label} in sight: {texts:?}");
        }
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The header's profile control is as wide as the commander's name and rank want: a long name
    /// and its rank whole in the compact header (940×600) and the full one (1280×800). Where even
    /// the room there is is too narrow (the interface at twice its size in a window narrower than
    /// the launcher's least), the rank's line is cut after the level, never before it.
    #[test]
    fn the_profile_control_shows_a_long_name_and_its_rank_whole() {
        use eframe::App as _;
        let (root, mut app, profiles, _, _) = launcher("control_width");
        let long = profiles.create("Commander Ostrava-Halvek", Allegiance::Core, None, &Config::default()).unwrap();
        long_career(&profiles, &long.id, &ta_config::profiles::new_id());
        assert!(app.switch_profile(&long.id));
        app.profiles.settle_career();
        let rank = ta_ui::profiles::rank_text(&app.profiles.career);
        let level_first = ta_ui::profiles::rank_line_level_first(&app.profiles.career.rank());
        for (size, scale) in [(vec2(940.0, 600.0), 1.0), (vec2(1280.0, 800.0), 1.0), (vec2(700.0, 600.0), 2.0)] {
            app.config.gameplay.ui_scale = scale;
            let ctx = egui::Context::default();
            ta_ui::theme::install(&ctx);
            let mut frame = eframe::Frame::_new_kittest();
            let mut texts = Vec::new();
            for _ in 0..4 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size / scale)), ..Default::default() };
                let mut output = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
                output.textures_delta.clear();
                texts = seen(&output);
            }
            let header: Vec<_> = texts.iter().filter(|(_, rect, _)| rect.max.y < 84.0).collect();
            if scale == 1.0 {
                assert!(header.iter().any(|(text, _, cut)| text == "Commander Ostrava-Halvek" && !cut), "{size:?}: the name whole: {header:?}");
                assert!(header.iter().any(|(text, _, cut)| *text == rank && !cut), "{size:?}: the rank whole, {rank}: {header:?}");
            } else {
                assert!(header.iter().any(|(text, _, _)| *text == level_first), "{size:?} at {scale}: the level before the title, {level_first}: {header:?}");
            }
        }
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The launcher on the Profile page's COMMANDERS, with these commanders: their careers read.
    fn commanders(name: &str, names: &[&str]) -> (Driven, ProfileStore, Vec<Profile>) {
        let (mut launcher, store, made) = Driven::new(name, names, vec2(1120.0, 720.0));
        launcher.app.profiles.show_page(ProfileTab::Commanders);
        launcher.until(|launcher| launcher.app.profiles.details.is_some());
        launcher.settle();
        (launcher, store, made)
    }

    /// With the keys every commander of the device is come to, in sight or not, each button once and
    /// brought into view: SWITCH TO (the active one's EDIT), then DELETE; Down goes from one to the next.
    /// (Those out of sight had no buttons: of ten the fourth was the last the keys came to, and Enter then
    /// asked to delete the fifth, which was not on the screen.) No two buttons are called the same.
    #[test]
    fn the_keys_come_to_every_commander() {
        let names = ["Alder", "Bracken", "Cinder", "Dunmore", "Ember", "Foxglove", "Garnet", "Hollis", "Ironwood", "Juniper"];
        let (mut launcher, _, _) = commanders("keys_commanders", &names);
        let active = launcher.app.commander().unwrap();
        let stops: Vec<String> = launcher.app.profiles.list.iter()
            .flat_map(|entry| [if entry.id == active { "EDIT" } else { "SWITCH TO" }, "DELETE"].map(|label| format!("{label}, {}", entry.name))).collect();
        assert_eq!(stops.len(), 20);
        let called: Vec<&str> = launcher.spoken.iter().filter(|c| c.role == egui::accesskit::Role::Button).map(|c| &*c.name).collect();
        assert_eq!(called.iter().collect::<BTreeSet<_>>().len(), called.len(), "{called:?}");
        // (All of its row: the list shows none that its edge cuts.)
        let in_sight = |launcher: &Driven, name: &str| {
            let at = launcher.named(name).unwrap().rect;
            let row = launcher.spoken.iter().find(|c| c.role == egui::accesskit::Role::Label && (c.rect.height() - 68.0).abs() < 0.5 && c.rect.contains_rect(at)).expect("its row").rect;
            launcher.words.iter().any(|word| at.contains_rect(word.rect) && word.view.contains_rect(row.shrink(0.5)))
        };
        assert!(!in_sight(&launcher, &stops[19]), "more of them than the page shows at once");
        launcher.focus_on(&stops[0]);
        for stop in &stops[1..] {
            launcher.press(Key::Tab);
            assert_eq!(launcher.focused().as_ref(), Some(stop));
            assert!(in_sight(&launcher, stop), "{stop}: brought into view");
        }
        launcher.focus_on(&stops[0]);
        let ways = stops.iter().step_by(2).skip(1).map(|stop| (Key::ArrowDown, stop)).chain(stops.iter().step_by(2).rev().skip(1).map(|stop| (Key::ArrowUp, stop)));
        for (way, stop) in ways {
            launcher.press(way);
            assert_eq!(launcher.focused().as_ref(), Some(stop), "{way:?}");
            assert!(in_sight(&launcher, stop), "{way:?} to {stop}: brought into view");
        }
        launcher.done();
    }

    /// From a switch until the new commander's record has come, nothing moves under the pointer: SWITCH TO
    /// double clicked chooses that commander, and no other. (The head shrank to "Loading service record…",
    /// every row jumped by one and a bit, and the second click chose the commander after.) Nor does it press
    /// the EDIT that comes in its place.
    #[test]
    fn a_double_click_on_switch_to_chooses_one_commander() {
        let names = ["Alder", "Bracken", "Cinder", "Dunmore", "Ember"];
        let (mut launcher, _, _) = commanders("double_switch", &names);
        let places = |launcher: &Driven| names.map(|name| launcher.named(&format!("DELETE, {name}")).unwrap().rect.min.y);
        let before = places(&launcher);
        let at = launcher.named("SWITCH TO, Bracken").unwrap().rect.center();
        launcher.click_at(at);
        assert_eq!(places(&launcher), before);
        // (However long the look through the skins takes that a switch begins.)
        let _look = launcher.app.skins.pretend_scanning();
        launcher.wait(0.1);
        assert_eq!(places(&launcher), before, "as the skins are looked through");
        launcher.click_at(at);
        assert_eq!(launcher.app.profiles.active.as_ref().unwrap().name, "Bracken");
        assert!(launcher.app.profiles.editor.is_none());
        launcher.until(|launcher| {
            assert_eq!(places(launcher), before, "as the record is read");
            launcher.app.profiles.details.is_some()
        });
        launcher.settle();
        assert_eq!(places(&launcher), before, "and once it has come");
        // (Half a second after it came up, EDIT is a button like any other.)
        launcher.wait(0.6);
        launcher.click_at(at);
        assert!(launcher.app.profiles.editor.is_some());
        launcher.done();
    }

    /// NEW PROFILE double clicked opens its dialog: the second click, beside it by then, closed it again. A
    /// click beside it later does.
    #[test]
    fn a_double_click_that_opens_a_dialog_leaves_it_open() {
        let (mut launcher, _, _) = commanders("double_dialog", &["First", "Second"]);
        let at = launcher.named("NEW PROFILE").unwrap().rect.center();
        launcher.click_at(at);
        launcher.wait(0.1);
        launcher.click_at(at);
        assert!(launcher.app.profiles.editor.is_some());
        launcher.wait(0.6);
        launcher.click_at(at);
        assert!(launcher.app.profiles.editor.is_none(), "a click beside it");
        launcher.done();
    }

    /// Changes in the profile editor are not dropped by the way out of it: a click beside it leaves it open,
    /// the X and Escape ask first, over it. With none made it closes, as it did.
    #[test]
    fn the_profile_editor_asks_before_its_changes_are_dropped() {
        let (mut launcher, store, made) = commanders("leave_editor", &["First", "Second"]);
        let beside = pos2(900.0, 640.0);
        let open = |launcher: &mut Driven, name: &str| {
            launcher.app.profiles.edit(true);
            launcher.wait(0.0);
            launcher.wait(0.6);
            launcher.app.profiles.editor.as_mut().unwrap().name = name.into();
            launcher.settle();
        };
        let named = |launcher: &Driven| launcher.app.profiles.editor.as_ref().map(|editor| editor.name.clone());
        let asked = |launcher: &Driven| launcher.named("KEEP EDITING").is_some();
        open(&mut launcher, "First");
        launcher.click_at(beside);
        assert_eq!(named(&launcher), None, "nothing changed: it closes");
        open(&mut launcher, "Another");
        launcher.click_at(beside);
        assert_eq!((named(&launcher).as_deref(), asked(&launcher)), (Some("Another"), false), "a click beside it does nothing");
        launcher.tap(Key::Escape);
        assert_eq!((named(&launcher).as_deref(), asked(&launcher)), (Some("Another"), true), "Escape asks");
        launcher.tap(Key::Escape);
        assert_eq!((named(&launcher).as_deref(), asked(&launcher)), (Some("Another"), false), "and is no yes");
        launcher.tap(Key::Escape);
        launcher.wait(0.6);
        launcher.click("KEEP EDITING");
        assert_eq!((named(&launcher).as_deref(), asked(&launcher)), (Some("Another"), false));
        // Held down it asks once, and answers nothing.
        for _ in 0..90 {
            launcher.frame(vec![egui::Event::Key { key: Key::Escape, physical_key: Some(Key::Escape), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
        }
        assert_eq!((named(&launcher).as_deref(), asked(&launcher)), (Some("Another"), true));
        launcher.click("DISCARD CHANGES");
        assert_eq!((named(&launcher), asked(&launcher)), (None, false));
        assert_eq!(store.get(&made[0].id).unwrap().name, "First");
        launcher.done();
    }

    /// A commander's picture is where it was when the commanders were listed: no frame reads a profile's file
    /// for it (each read one a picture, the header's on every page: a slow drive held the interface up).
    #[test]
    fn a_picture_is_drawn_without_reading_the_profile_again() {
        let picture = {
            let mut png = std::io::Cursor::new(Vec::new());
            image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 120, 20, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
            png.into_inner()
        };
        let (root, app, store, _, _) = launcher("picture_paths");
        drop(app);
        let pictured = store.create("Pictured", Allegiance::Arm, Some(&picture), &Config::default()).unwrap();
        store.select(&pictured.id).unwrap();
        let mut launcher = Driven::on(root, vec2(1120.0, 720.0));
        launcher.app.profiles.show_page(ProfileTab::Commanders);
        launcher.until(|launcher| launcher.app.profiles.details.is_some());
        let path = launcher.app.profiles.picture(&pictured).expect("their picture").to_owned();
        let drawn = |launcher: &mut Driven| {
            let texture = ta_ui::portrait::texture_at(&launcher.ctx, &path).expect("the picture").id();
            launcher.frame(Vec::new()).shapes.iter().filter(|clipped| clipped.shape.texture_id() == texture).count()
        };
        launcher.settle();
        let before = drawn(&mut launcher);
        assert!(before >= 3, "in the header, the page's head and the commander's row: {before}");
        let profile = path.with_file_name("profile.toml");
        assert!(profile.is_file());
        std::fs::rename(&profile, profile.with_extension("away")).unwrap();
        launcher.wait(2.0);
        assert_eq!(drawn(&mut launcher), before);
        launcher.done();
    }

    /// Commanders are switched, edited and deleted while the launcher only looks through the maps; not while
    /// it imports some.
    #[test]
    fn a_look_through_the_maps_keeps_no_commander_waiting() {
        let (root, mut app, _, _, second) = launcher("maps_read");
        app.maps.scan(crate::maps::Request { game_dir: None, builtin: None, mods: Vec::new(), enabled: Vec::new(), user_mods: None });
        assert!(app.maps.busy());
        assert_eq!(app.profile_blocked(), None);
        assert!(app.switch_profile(&second.id));
        let _import = app.maps.pretend_importing("moon");
        assert_eq!(app.profile_blocked(), Some("Wait for the maps being imported"));
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Nor while it only looks through the skins, as it does from every switch on (the page said to wait for
    /// that, every button of it grey); while other work on them is under way they wait, and where a share
    /// file dropped on the window is imported next.
    #[test]
    fn a_look_through_the_skins_keeps_no_commander_waiting() {
        let (root, mut app, _, _, second) = launcher("skins_read");
        let wait = Some("Wait for the current skin operation to finish, then try again.");
        let _work = app.skins.pretend_busy();
        assert_eq!(app.profile_blocked(), wait);
        let _look = app.skins.pretend_scanning();
        assert_eq!(app.profile_blocked(), None);
        assert!(app.switch_profile(&second.id));
        let _look = app.skins.pretend_scanning();
        app.skins.import(root.join("skins"), root.join("dropped.taskin"));
        assert_eq!(app.profile_blocked(), wait);
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The replay of the commander `id`'s match `match_id`, as the game writes one: the record, the mods it was
    /// made with, its metadata, and the match it recorded.
    fn replay_of(profiles: &ProfileStore, id: &str, match_id: &str) -> PathBuf {
        let replays = profiles.data_dir(id).unwrap().join("replays");
        std::fs::create_dir_all(&replays).unwrap();
        let replay = replays.join(format!("1795988993-{match_id}.tarep"));
        let title = "Coast To Coast — 2 players";
        let mut bytes = ta_config::RECORD_VERSION.to_le_bytes().to_vec();
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&[2; 200]);
        bytes.extend_from_slice(&(30u64 * 600).to_le_bytes());
        bytes.extend_from_slice(&1_761_000_000u64.to_le_bytes());
        bytes.extend_from_slice(&(title.len() as u64).to_le_bytes());
        bytes.extend_from_slice(title.as_bytes());
        ta_config::records::append_mods(&mut bytes, &[]).unwrap();
        ta_config::records::append_metadata(&mut bytes, &ta_config::records::RecordMetadata {
            simulation_version: ta_config::SIMULATION_VERSION, match_data_hash: 1, engine_build: "fixture".into(), full_commands: true,
        }).unwrap();
        ta_config::profiles::append_record_metadata(&mut bytes, match_id, false).unwrap();
        std::fs::write(&replay, bytes).unwrap();
        assert!(crate::battles::read_record(&replay).is_some(), "a replay the launcher reads");
        replay
    }

    /// SHOW ALL on the overview lies where the battles come up: the second click of a double click on it is not for
    /// the one that is under the pointer then. A moment later a click there watches it.
    #[test]
    fn the_double_click_that_led_to_the_battles_watches_none() {
        let (mut launcher, store, made) = Driven::new("history_double", &["First"], vec2(1120.0, 720.0));
        for _ in 0..12 {
            let fought = ta_config::profiles::new_id();
            long_career(&store, &made[0].id, &fought);
            replay_of(&store, &made[0].id, &fought);
        }
        launcher.app.profiles.refresh();
        launcher.app.profiles.show_page(ProfileTab::Overview);
        launcher.until(|launcher| launcher.app.profiles.details.is_some());
        launcher.settle();
        let all = launcher.spoken.iter().find(|control| control.name.ends_with("SHOW ALL 12")).expect("the way to all of them").name.clone();
        launcher.bring(&all);
        let way = launcher.named(&all).unwrap().rect.center();
        launcher.click_at(way);
        assert_eq!(launcher.app.profiles.tab, ProfileTab::History);
        launcher.frame(Vec::new());
        assert!(launcher.spoken.iter().any(|control| control.name.starts_with("WATCH · ") && control.rect.contains(way)), "a battle lies there now");
        launcher.click_at(way);
        // (No game is found here: what is watched is told as not started.)
        assert_eq!(launcher.app.last_notice_words(), None, "{:?}", launcher.app.game);
        launcher.wait(1.0);
        launcher.click_at(way);
        launcher.settle();
        assert!(launcher.app.last_notice_words().is_some_and(|(text, _)| text.starts_with("Total Annihilation was not found")), "{:?}", launcher.app.last_notice_words());
        launcher.done();
    }

    /// The keys come to every battle of a long career, each in sight as they do, though only those about what is
    /// in sight are laid out; and the one they are on keeps them while the wheel goes elsewhere.
    #[test]
    fn the_keys_come_to_every_battle_of_a_long_career() {
        use ta_config::profiles::{MatchContext, MatchCounters, MatchMode};
        // (More than are laid out about those in sight, on both sides.)
        const FOUGHT: usize = 110;
        let (mut launcher, store, made) = Driven::new("history_keys", &["First"], vec2(1120.0, 720.0));
        for k in 0..FOUGHT {
            store.award_match(&made[0].id, &ta_config::profiles::new_id(), &MatchCounters { kills: 20, played_seconds: 900, finished: true, won: true, ..Default::default() },
                &MatchContext { mode: MatchMode::Skirmish, map: format!("Battlefield {k}."), ..Default::default() }).unwrap();
        }
        launcher.app.profiles.refresh();
        launcher.app.profiles.show_page(ProfileTab::History);
        launcher.until(|launcher| launcher.app.profiles.details.is_some());
        launcher.settle();
        let strips = |launcher: &Driven| {
            let mut strips: Vec<(String, Rect, bool)> = launcher.spoken.iter().filter(|control| control.name.starts_with("Battlefield ")).map(|control| (control.name.clone(), control.rect, control.focused)).collect();
            strips.sort_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y));
            strips
        };
        let first = strips(&launcher)[0].clone();
        let id = launcher.spoken.iter().find(|control| control.name == first.0).unwrap().id;
        let focus = egui::accesskit::ActionRequest { action: egui::accesskit::Action::Focus, target_tree: egui::accesskit::TreeId::ROOT, target_node: id, data: None };
        launcher.frame(vec![egui::Event::AccessKitActionRequest(focus)]);
        launcher.settle();
        let view = launcher.words.iter().find(|word| first.0.starts_with(&word.text) && !word.text.is_empty()).expect("its name").view;
        let mut been = std::collections::BTreeSet::new();
        for k in 0..FOUGHT {
            let shown = strips(&launcher);
            assert!(shown.len() < FOUGHT, "{} are laid out", shown.len());
            let on = shown.iter().find(|(_, _, focused)| *focused).unwrap_or_else(|| panic!("the keys are on one after {k}"));
            assert!(view.expand(1.0).contains_rect(on.1), "{} is in sight: {:?} in {view:?}", on.0, on.1);
            assert!(been.insert(on.0.clone()), "{} again", on.0);
            if k + 1 < FOUGHT { launcher.tap(Key::Tab); }
        }
        assert_eq!(been.len(), FOUGHT);
        // The wheel goes back to the first: the last keeps the keys, and they go on from it.
        let last = launcher.focused().unwrap();
        launcher.frame(vec![egui::Event::PointerMoved(view.center())]);
        for _ in 0..FOUGHT {
            launcher.frame(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 600.0), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE }]);
        }
        launcher.settle();
        assert!(view.expand(1.0).contains_rect(strips(&launcher)[0].1), "the first is in sight");
        assert_eq!(launcher.focused().as_ref(), Some(&last), "and the last has the keys");
        launcher.done();
    }

    /// A match in the history whose replay is still in the profile's folder is watched with a press on its
    /// strip, which starts the game on that replay (as the Play page's WATCH does); one without is only read.
    #[test]
    fn a_match_in_the_history_with_its_replay_can_be_watched() {
        let (root, mut app, profiles, first, _) = launcher("history_watch");
        let (watched, other) = (ta_config::profiles::new_id(), ta_config::profiles::new_id());
        long_career(&profiles, &first.id, &watched);
        long_career(&profiles, &first.id, &other);
        let replay = replay_of(&profiles, &first.id, &watched);
        app.profiles.refresh();
        app.profiles.show_page(ProfileTab::History);
        app.profiles.tab = ProfileTab::History;
        app.page = super::super::Page::Profile;
        let ctx = egui::Context::default();
        ta_ui::theme::install(&ctx);
        ctx.enable_accesskit();
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1600.0));
        // (What the page says to a screen reader: each control's role, its name and its middle.)
        let run = |app: &mut LauncherApp, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| app.profile_page(ui));
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.take().unwrap();
            tree.nodes.iter().filter_map(|(_, node)| {
                let (at, name) = (node.bounds()?, node.label().or(node.value())?);
                Some((node.role(), name.to_owned(), pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0)))
            }).collect::<Vec<_>>()
        };
        let start = std::time::Instant::now();
        while app.profiles.details.is_none() && app.profiles.details_error.is_none() && start.elapsed().as_secs() < 60 {
            run(&mut app, Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(app.profiles.details.as_ref().map(|d| d.record.replays.len()), Some(1), "{:?}", app.profiles.details_error);
        let said = run(&mut app, Vec::new());
        let of = |role: egui::accesskit::Role| said.iter().filter(|(r, name, _)| *r == role && name.contains("Coast To Coast")).collect::<Vec<_>>();
        let (watch, read) = (of(egui::accesskit::Role::Button), of(egui::accesskit::Role::Label));
        assert_eq!((watch.len(), read.len()), (1, 1), "the match with its replay is there to press, the other to read: {said:?}");
        assert!(watch[0].1.starts_with("WATCH"), "{watch:?}");
        let watch = [watch[0].2];
        // (What has only just come up takes no click.)
        for _ in 0..36 { run(&mut app, Vec::new()); }
        app.actions.clear();
        run(&mut app, vec![egui::Event::PointerMoved(watch[0])]);
        for pressed in [true, false] {
            run(&mut app, vec![egui::Event::PointerButton { pos: watch[0], button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }]);
        }
        assert!(app.actions.iter().any(|action| matches!(action, super::super::Action::PlayWith(args) if args.len() == 2 && args[0] == "--replay" && args[1] == replay.as_os_str())),
            "the game started on the replay: {:?}", app.actions);
        app.skins.shutdown();
        drop(app);
        let _ = std::fs::remove_dir_all(root);
    }
}
