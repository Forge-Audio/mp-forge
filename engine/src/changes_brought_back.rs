//! What somebody changed in a copy of a plugin, told part by part, and the parts the musician wants taken into
//! their own plugin.
//!
//! The copy is unpacked to be looked at and never lands among the plugins. It is set beside the plugin it is
//! a copy of and compared thing by thing. The things are told in the few parts that can honestly be taken one
//! without the other: how it works, the look the musician arranged, its sound files, its words and its name
//! card. Where MP Forge remembers the packed file both copies started from, each part also says who changed
//! it since.
//!
//! Taking a part keeps a version first, so GO BACK undoes it. How it works and the look are tried against each
//! other before anything is written, and a mix that does not fit the screen is refused in words. A sound file
//! is never taken away, and the ones replaced are set aside so they can be put back.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::arranged_screen::{arranged, problems_with};
use crate::comments::{self, Comment};
use crate::handover::Handover;
use crate::history;
use crate::kept_look::{self, NotKept};
use crate::line_diff::{self, Line};
use crate::look::{self, LOOK_FILE, Look};
use crate::online::{self, ONLINE_FILE};
use crate::ordered_json::Json;
use crate::page_controls;
use crate::pictures::pictures_of;
use crate::plugin_name;
use crate::project_file::{LookedAt, MANIFEST};
use crate::sample_app;
use crate::samples::{SampleError, SampleShelf};
use crate::screen_layout::{SCREEN_LAYOUT, ScreenLayout};
use crate::sent_copies::{self, CHANNELS, Fingerprints, NAME_CARD, SAID_OF_THE_SOUND, SAID_ON_THE_NAME_CARD};

const SOUNDS_FOLDER: &str = "Content/Samples/";
const ARTWORK_FOLDER: &str = "artwork/";
const WORDS_FILES: [&str; 2] = ["README.md", "guide.json"];
/// Pictures and sound cannot be read as lines.
const ENDINGS_NOT_READ_AS_LINES: [&str; 2] = [".png", ".wav"];
/// What two manifests have to say alike for one project to be a copy of the other, beside what tells a
/// plugin from its maker's others: its four letters, or its name for an app for the MPC Sample, which has none.
const SAID_ALIKE_BY_COPIES: [&str; 2] = ["manufacturer", "kind"];
/// Where the sound files a taking replaced are set aside, with a note of the ones it added.
const SOUNDS_SET_ASIDE: [&str; 2] = [".workbench", "sounds-before-taking"];
const NOTE_OF_SOUNDS_ADDED: &str = "added.json";

/// A part of a plugin that can be taken from a copy by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    HowItWorks,
    Look,
    Sounds,
    Words,
    NameCard,
    /// The comments left on the copy that the musician does not have yet.
    Comments,
}

impl Part {
    pub const ALL: [Part; 6] = [Part::HowItWorks, Part::Look, Part::Sounds, Part::Words, Part::NameCard, Part::Comments];

    /// The word the part goes by between MP Forge's window and here.
    pub fn word(&self) -> &'static str {
        match self {
            Part::HowItWorks => "how-it-works",
            Part::Look => "look",
            Part::Sounds => "sounds",
            Part::Words => "words",
            Part::NameCard => "name-card",
            Part::Comments => "comments",
        }
    }

    pub fn called(word: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|part| part.word() == word)
    }

    /// The part a compared thing belongs to. An app for the MPC Sample has no look of its own and no name
    /// card to speak of: whatever it has of a look goes with how it works.
    fn of(thing: &str, is_a_sample_app: bool) -> Option<Part> {
        let of_a_plugin = match thing {
            NAME_CARD => Part::NameCard,
            LOOK_FILE => Part::Look,
            _ if thing.starts_with(ARTWORK_FOLDER) => Part::Look,
            _ if thing.starts_with(SOUNDS_FOLDER) => Part::Sounds,
            _ if WORDS_FILES.contains(&thing) => Part::Words,
            _ => Part::HowItWorks,
        };
        match (is_a_sample_app, of_a_plugin) {
            (true, Part::NameCard) => None,
            (true, Part::Look) => Some(Part::HowItWorks),
            _ => Some(of_a_plugin),
        }
    }

    /// Whether taking the part removes what the copy no longer has. Sound files and words are only ever
    /// added or replaced: nothing brings one back once it is gone.
    fn takes_away(&self) -> bool {
        matches!(self, Part::HowItWorks | Part::Look)
    }
}

/// How one thing differs in the copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    New,
    Gone,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThingChanged {
    /// A file by its place in the project, or one of the two halves of the manifest.
    pub thing: String,
    pub how: How,
    /// How many lines the copy adds and how many of the musician's it leaves out, for a thing read as lines.
    pub lines_added_and_gone: Option<(usize, usize)>,
}

/// Who changed a part since the two copies were alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangedBy {
    Them,
    You,
    Both,
    /// The file both started from is not remembered here.
    NotKnown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartChanged {
    pub part: Part,
    pub changed_by: ChangedBy,
    pub things: Vec<ThingChanged>,
    /// Where the copy brings sound in from, when what it says of that differs.
    pub goes_online_at: Vec<String>,
}

/// Everything that differs in a copy that came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    pub is_a_sample_app: bool,
    /// What the copy calls itself.
    pub their_name: String,
    pub parts: Vec<PartChanged>,
    pub warnings: Vec<String>,
}

/// What is already settled when the files of a part are taken.
struct Settled<'layout> {
    /// The screen's layout as it will stand, when how it works is taken.
    layout: Option<&'layout str>,
    /// Whether their look has been fitted to the musician's own controls, which wrote it.
    look_is_written: bool,
}

/// What a taking left behind for undoing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// The version that holds the plugin as it was.
    pub version_kept: usize,
    pub sounds_were_set_aside: bool,
}

#[derive(Debug)]
pub enum NotTaken {
    /// Why the parts chosen do not go together on the plugin's screen, in words.
    DoesNotFit(Vec<String>),
    Sound(SampleError),
    Io(io::Error),
}

impl fmt::Display for NotTaken {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotTaken::DoesNotFit(problems) => write!(formatter, "Nothing was taken, because these parts do not fit together on the screen: {} Take how it works and the look together, or leave one of them.", problems.join(" ")),
            NotTaken::Sound(problem) => write!(formatter, "One of their sound files could not be taken: {problem}"),
            NotTaken::Io(cause) => write!(formatter, "The changes could not be written: {cause}"),
        }
    }
}

impl From<io::Error> for NotTaken {
    fn from(cause: io::Error) -> Self {
        NotTaken::Io(cause)
    }
}

impl From<SampleError> for NotTaken {
    fn from(problem: SampleError) -> Self {
        NotTaken::Sound(problem)
    }
}

/// Whether the project that was looked at can be reviewed against the plugin in this folder: it is the
/// same plugin, or it started from a file of this plugin.
pub fn is_a_copy_of(plugin_dir: &Path, looked_at: &LookedAt) -> bool {
    is_the_same_plugin(plugin_dir, looked_at) || started_from_a_file_of(plugin_dir, looked_at)
}

/// Whether the project is the plugin in this folder under whatever name. Two projects that both carry a
/// note of the plugin they belong to go by that note. Without it, as with a file from before there were
/// notes, they go by what their manifests say of who made them and what they are.
pub fn is_the_same_plugin(plugin_dir: &Path, looked_at: &LookedAt) -> bool {
    let (mine, theirs) = (sent_copies::manifest_of(plugin_dir), sent_copies::manifest_of(looked_at.folder()));
    match (Handover::of_plugin(plugin_dir), &looked_at.handover) {
        (Some(my_note), Some(their_note)) => my_note.plugin == their_note.plugin,
        _ => say_alike(&mine, &theirs, SAID_ALIKE_BY_COPIES) && say_alike(&mine, &theirs, [what_tells_it_apart(&mine)]),
    }
}

/// Whether the project was packed from this plugin, or started from a file this plugin was packed into or
/// taken in from. A copy the musician brought in beside its original, as a plugin of its own, is still told
/// from the original this way, as long as it is the same kind of thing by the same maker.
pub fn started_from_a_file_of(plugin_dir: &Path, looked_at: &LookedAt) -> bool {
    let files_it_names = looked_at.handover.iter().flat_map(|note| [note.sent.clone(), note.came_from.clone()]).flatten();
    let is_remembered_here = files_it_names.into_iter().any(|file| sent_copies::as_packed_in(plugin_dir, &file).is_some());
    is_remembered_here && say_alike(&sent_copies::manifest_of(plugin_dir), &sent_copies::manifest_of(looked_at.folder()), SAID_ALIKE_BY_COPIES)
}

fn say_alike<const COUNT: usize>(mine: &Value, theirs: &Value, fields: [&str; COUNT]) -> bool {
    fields.into_iter().all(|field| mine[field] == theirs[field] && !mine[field].is_null())
}

fn what_tells_it_apart(manifest: &Value) -> &'static str {
    if manifest["kind"] == sample_app::KIND { "name" } else { "uid" }
}

/// A copy that came back, set beside the plugin it is a copy of.
pub struct BroughtBack {
    mine: PathBuf,
    theirs: LookedAt,
    is_a_sample_app: bool,
    my_things: Fingerprints,
    their_things: Fingerprints,
    /// Both copies as the packed file they started from held them, when that is remembered.
    as_they_started: Option<Fingerprints>,
}

impl BroughtBack {
    /// Sets the copy beside the plugin. Wherever the copy states its own name it is given the plugin's, so a
    /// copy under another name differs only where somebody changed something.
    pub fn beside(plugin_dir: &Path, theirs: LookedAt) -> io::Result<BroughtBack> {
        let my_manifest = sent_copies::manifest_of(plugin_dir);
        let my_name = my_manifest["name"].as_str().unwrap_or_default();
        plugin_name::rename_where_it_is_written(theirs.folder(), &theirs.name, my_name)?;
        Ok(BroughtBack {
            mine: plugin_dir.to_path_buf(),
            is_a_sample_app: my_manifest["kind"] == sample_app::KIND,
            my_things: sent_copies::fingerprints_of(plugin_dir),
            their_things: sent_copies::fingerprints_of(theirs.folder()),
            as_they_started: where_both_started(plugin_dir, &theirs),
            theirs,
        })
    }

    pub fn review(&self) -> Review {
        let parts = Part::ALL.into_iter().filter_map(|part| self.changed_in(part)).collect();
        Review { is_a_sample_app: self.is_a_sample_app, their_name: self.theirs.name.clone(), parts, warnings: self.warnings() }
    }

    /// One file of the two copies line by line, the musician's as before and the copy's as after. None for
    /// a thing that is no file of theirs, or that is not read as lines.
    pub fn lines_of(&self, thing: &str) -> Option<Vec<Line>> {
        let is_compared = self.every_thing().contains(thing) && is_read_as_lines(thing);
        is_compared.then(|| line_diff::lines_compared(&text_at(&self.mine, thing), &text_at(self.theirs.folder(), thing)))
    }

    /// Takes these parts of the copy into the plugin. `from` says where the copy came from, worded to follow
    /// "taking changes from". Nothing is written unless everything chosen goes together.
    pub fn take(&self, parts: &[Part], from: &str) -> Result<Taken, NotTaken> {
        let wanted: Vec<Part> = Part::ALL.into_iter().filter(|part| parts.contains(part)).collect();
        let layout_once_taken = self.layout_once_taken(&wanted)?;
        let version_kept = history::keep_version(&self.mine, &format!("taking changes from {from}"))?;
        let look_is_written = wanted.contains(&Part::Look) && !wanted.contains(&Part::HowItWorks);
        if look_is_written {
            self.fit_their_look_to_my_controls()?;
        }
        let sounds_were_set_aside = wanted.contains(&Part::Sounds) && self.set_aside_the_sounds_about_to_change()?;
        let settled = Settled { layout: layout_once_taken.as_deref(), look_is_written };
        for part in wanted {
            self.take_part(part, &settled)?;
        }
        Ok(Taken { version_kept, sounds_were_set_aside })
    }

    fn every_thing(&self) -> BTreeSet<&str> {
        self.my_things.keys().chain(self.their_things.keys()).map(String::as_str).collect()
    }

    fn things_of(&self, part: Part) -> Vec<&str> {
        self.every_thing().into_iter().filter(|thing| Part::of(thing, self.is_a_sample_app) == Some(part)).collect()
    }

    fn differs(&self, thing: &str) -> bool {
        self.my_things.get(thing) != self.their_things.get(thing)
    }

    fn changed_in(&self, part: Part) -> Option<PartChanged> {
        if part == Part::Comments {
            return self.comments_they_added();
        }
        let things: Vec<ThingChanged> = self.things_of(part).into_iter().filter(|thing| self.differs(thing)).filter_map(|thing| self.as_changed(thing, part)).collect();
        let goes_online_at = if things.iter().any(|changed| changed.thing == ONLINE_FILE) { self.where_their_copy_goes_online() } else { Vec::new() };
        (!things.is_empty()).then(|| PartChanged { part, changed_by: self.who_changed(part), things, goes_online_at })
    }

    /// Each comment of theirs the musician does not have yet, told by who wrote it and what it says.
    fn comments_they_added(&self) -> Option<PartChanged> {
        let as_told = |comment: Comment| if comment.by.is_empty() { comment.text } else { format!("{}: {}", comment.by, comment.text) };
        let added = comments::new_among(&self.theirs.comments, &comments::comments_of(&self.mine));
        let things: Vec<ThingChanged> = added.into_iter().map(|comment| ThingChanged { thing: as_told(comment), how: How::New, lines_added_and_gone: None }).collect();
        (!things.is_empty()).then(|| PartChanged { part: Part::Comments, changed_by: ChangedBy::Them, things, goes_online_at: Vec::new() })
    }

    fn as_changed(&self, thing: &str, part: Part) -> Option<ThingChanged> {
        let how = match (self.my_things.contains_key(thing), self.their_things.contains_key(thing)) {
            (false, _) => How::New,
            (true, false) => How::Gone,
            (true, true) => How::Changed,
        };
        let is_told = how != How::Gone || part.takes_away();
        let lines_added_and_gone = is_read_as_lines(thing).then(|| line_diff::lines_added_and_gone(&text_at(&self.mine, thing), &text_at(self.theirs.folder(), thing)));
        is_told.then(|| ThingChanged { thing: thing.to_string(), how, lines_added_and_gone })
    }

    fn who_changed(&self, part: Part) -> ChangedBy {
        let Some(started) = &self.as_they_started else { return ChangedBy::NotKnown };
        let changed_since = |now: &Fingerprints| self.things_of(part).into_iter().any(|thing| now.get(thing) != started.get(thing));
        match (changed_since(&self.their_things), changed_since(&self.my_things)) {
            (true, true) => ChangedBy::Both,
            (true, false) => ChangedBy::Them,
            (false, true) => ChangedBy::You,
            (false, false) => ChangedBy::NotKnown,
        }
    }

    fn where_their_copy_goes_online(&self) -> Vec<String> {
        let streams = online::streams_written_in(&text_at(self.theirs.folder(), ONLINE_FILE)).unwrap_or_default();
        streams.iter().map(online::Stream::address).collect()
    }

    /// A copy under another name is renamed only where a plugin states its name. Anything else in its code
    /// that says the other name is the musician's to look at.
    fn warnings(&self) -> Vec<String> {
        let their_name_in_quotes = format!("\"{}\"", self.theirs.name);
        let my_name = self.mine.file_name().unwrap_or_default().to_string_lossy();
        let still_says_it = |thing: &&str| thing.starts_with("src/") && text_at(self.theirs.folder(), thing).contains(&their_name_in_quotes);
        let goes_by_another_name = self.theirs.name != my_name;
        let says_it_still: Vec<&str> = self.things_of(Part::HowItWorks).into_iter().filter(|thing| goes_by_another_name && still_says_it(thing)).collect();
        if says_it_still.is_empty() {
            return Vec::new();
        }
        vec![format!("Their copy is called `{}`. Its code still says that name in {}, where MP Forge does not change it.", self.theirs.name, says_it_still.join(", "))]
    }

    /// The screen's layout as it will stand once how it works is taken, tried against the look it will be
    /// shown with. None when how it works is not taken, or there is no screen to lay out.
    fn layout_once_taken(&self, wanted: &[Part]) -> Result<Option<String>, NotTaken> {
        let their_layout = text_at(self.theirs.folder(), SCREEN_LAYOUT);
        if !wanted.contains(&Part::HowItWorks) || self.is_a_sample_app || their_layout.is_empty() {
            return Ok(None);
        }
        let does_not_fit = |problem: String| NotTaken::DoesNotFit(vec![problem]);
        let their_look = look::look_of(self.theirs.folder()).map_err(does_not_fit)?;
        let (layout, shown_with) = if wanted.contains(&Part::Look) { (their_layout, their_look) } else { self.their_layout_under_my_look(&their_layout, &their_look)? };
        let problems = problems_with(&arranged(&ScreenLayout::written_in(&layout), &pictures_of(self.theirs.folder()).unwrap_or_default(), &shown_with));
        if problems.is_empty() { Ok(Some(layout)) } else { Err(NotTaken::DoesNotFit(problems)) }
    }

    /// Their layout holds the controls their look put on a page or took off one. Those are undone and the
    /// ones the musician's own look asks for are made in their place.
    fn their_layout_under_my_look(&self, their_layout: &str, their_look: &Look) -> Result<(String, Look), NotTaken> {
        let does_not_fit = |problem: String| NotTaken::DoesNotFit(vec![problem]);
        let my_look = look::look_of(&self.mine).map_err(does_not_fit)?;
        let layout = page_controls::with_changes_between(their_layout, their_look, &my_look).map_err(does_not_fit)?;
        Ok((layout, my_look))
    }

    /// Their look goes onto the musician's own controls the way a look edited by hand does, which refuses
    /// one that does not fit and then writes nothing.
    fn fit_their_look_to_my_controls(&self) -> Result<(), NotTaken> {
        let their_look = look::look_of(self.theirs.folder()).map_err(|problem| NotTaken::DoesNotFit(vec![problem]))?;
        match kept_look::keep_if_it_fits(&self.mine, &their_look) {
            Ok(_) => Ok(()),
            Err(NotKept::DoesNotFit(problems)) => Err(NotTaken::DoesNotFit(problems)),
            Err(NotKept::CouldNotBeWritten(cause)) => Err(NotTaken::Io(cause)),
        }
    }

    fn take_part(&self, part: Part, settled: &Settled) -> Result<(), NotTaken> {
        match part {
            Part::Sounds => self.take_their_sounds(),
            Part::NameCard => Ok(self.take_from_their_manifest(&SAID_ON_THE_NAME_CARD)?),
            Part::Comments => Ok(comments::take_new_from(&self.mine, &self.theirs.comments)?),
            _ => Ok(self.take_their_files_of(part, settled)?),
        }
    }

    fn take_their_files_of(&self, part: Part, settled: &Settled) -> io::Result<()> {
        for thing in self.things_of(part) {
            match (thing, settled.layout) {
                (CHANNELS, _) => self.take_from_their_manifest(&SAID_OF_THE_SOUND)?,
                (SCREEN_LAYOUT, Some(layout)) => fs::write(self.mine.join(SCREEN_LAYOUT), layout)?,
                (LOOK_FILE, _) if settled.look_is_written => {}
                _ => self.make_mine_as_theirs(thing, part.takes_away())?,
            }
        }
        Ok(())
    }

    fn make_mine_as_theirs(&self, thing: &str, takes_away: bool) -> io::Result<()> {
        let (mine, theirs) = (self.mine.join(thing), self.theirs.folder().join(thing));
        if theirs.is_file() {
            fs::create_dir_all(mine.parent().unwrap_or(&self.mine))?;
            fs::copy(theirs, mine).map(|_| ())
        } else if takes_away && mine.is_file() {
            fs::remove_file(mine)
        } else {
            Ok(())
        }
    }

    fn take_from_their_manifest(&self, fields: &[&str]) -> io::Result<()> {
        let manifest_file = self.mine.join(MANIFEST);
        let theirs = sent_copies::manifest_of(self.theirs.folder());
        let Ok(mut mine) = Json::parse(&fs::read_to_string(&manifest_file)?) else { return Ok(()) };
        for field in fields.iter().filter(|field| !theirs[**field].is_null()) {
            mine.set(field, Json::parse(&theirs[*field].to_string()).expect("a manifest's value is plain JSON"));
        }
        fs::write(manifest_file, mine.written())
    }

    fn their_sounds_that_differ(&self) -> Vec<&str> {
        self.things_of(Part::Sounds).into_iter().filter(|thing| self.differs(thing) && self.their_things.contains_key(*thing)).collect()
    }

    fn take_their_sounds(&self) -> Result<(), NotTaken> {
        let shelf = SampleShelf::of_plugin(&self.mine);
        for thing in self.their_sounds_that_differ() {
            shelf.add(file_name_of(thing), &fs::read(self.theirs.folder().join(thing))?)?;
        }
        Ok(())
    }

    /// Copies aside every sound file about to be replaced, and notes the ones about to be added. Whatever
    /// was set aside by an earlier taking is cleared away. Says whether there was anything to set aside.
    fn set_aside_the_sounds_about_to_change(&self) -> io::Result<bool> {
        let about_to_change = self.their_sounds_that_differ();
        let aside = sounds_set_aside_of(&self.mine);
        remove_if_there(&aside)?;
        if about_to_change.is_empty() {
            return Ok(false);
        }
        fs::create_dir_all(&aside)?;
        let (replaced, added): (Vec<&str>, Vec<&str>) = about_to_change.into_iter().partition(|thing| self.my_things.contains_key(*thing));
        for thing in replaced {
            fs::copy(self.mine.join(thing), aside.join(file_name_of(thing)))?;
        }
        let added: Vec<&str> = added.into_iter().map(file_name_of).collect();
        fs::write(aside.join(NOTE_OF_SOUNDS_ADDED), json!(added).to_string())?;
        Ok(true)
    }
}

/// Puts the plugin's sound files back as they were before the last taking: the ones it replaced are put
/// back and the ones it added are taken off again. Says whether there was anything set aside.
pub fn put_sounds_back(plugin_dir: &Path) -> io::Result<bool> {
    let aside = sounds_set_aside_of(plugin_dir);
    let Ok(note) = fs::read_to_string(aside.join(NOTE_OF_SOUNDS_ADDED)) else { return Ok(false) };
    let shelf = plugin_dir.join(SOUNDS_FOLDER);
    for added in serde_json::from_str::<Vec<String>>(&note).unwrap_or_default().iter().filter(|name| is_a_bare_file_name(name)) {
        remove_file_if_there(&shelf.join(added))?;
    }
    for set_aside in fs::read_dir(&aside)?.flatten().map(|entry| entry.path()).filter(|file| !file.ends_with(NOTE_OF_SOUNDS_ADDED)) {
        fs::copy(&set_aside, shelf.join(set_aside.file_name().unwrap_or_default()))?;
    }
    remove_if_there(&aside)?;
    Ok(true)
}

/// Whether sound files are set aside for the plugin, to be put back.
pub fn has_sounds_set_aside(plugin_dir: &Path) -> bool {
    sounds_set_aside_of(plugin_dir).join(NOTE_OF_SOUNDS_ADDED).is_file()
}

/// The packed file the two copies were last alike in: the file of the musician's the other person took in,
/// the file that came back when it is one the musician packed or took in before, or else the file of theirs
/// the musician's own plugin was taken in from.
fn where_both_started(plugin_dir: &Path, theirs: &LookedAt) -> Option<Fingerprints> {
    let they_came_from = theirs.handover.as_ref().and_then(|note| note.came_from.clone());
    let the_file_itself = theirs.handover.as_ref().and_then(|note| note.sent.clone());
    let mine_came_from = Handover::of_plugin(plugin_dir).and_then(|note| note.came_from);
    [they_came_from, the_file_itself, mine_came_from].into_iter().flatten().find_map(|file| sent_copies::as_packed_in(plugin_dir, &file))
}

fn is_read_as_lines(thing: &str) -> bool {
    thing != NAME_CARD && thing != CHANNELS && !ENDINGS_NOT_READ_AS_LINES.iter().any(|ending| thing.ends_with(ending))
}

/// Empty for a file that is not there.
fn text_at(project: &Path, thing: &str) -> String {
    fs::read(project.join(thing)).map(|held| String::from_utf8_lossy(&held).into_owned()).unwrap_or_default()
}

fn file_name_of(thing: &str) -> &str {
    thing.rsplit('/').next().unwrap_or(thing)
}

fn is_a_bare_file_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\']) && name != ".." && name != "."
}

fn sounds_set_aside_of(plugin_dir: &Path) -> PathBuf {
    SOUNDS_SET_ASIDE.iter().fold(plugin_dir.to_path_buf(), |folder, part| folder.join(part))
}

fn remove_if_there(folder: &Path) -> io::Result<()> {
    if folder.exists() { fs::remove_dir_all(folder) } else { Ok(()) }
}

fn remove_file_if_there(file: &Path) -> io::Result<()> {
    if file.is_file() { fs::remove_file(file) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handover::{hand_over, make_a_plugin_of_its_own, take_in_handed_over};
    use crate::project_file::{pack, unpack_to_look_at};
    use crate::samples::test_support::wav_of;
    use crate::workspace::test_support::TemporaryFolder;

    const MY_NAME: &str = "Dusty Tape";
    const THEIR_NAME: &str = "Worn Tape";
    const CODE: &str = "info.name = \"Dusty Tape\";\nfloat wet = 0.5f;\nfloat dry = 1.0f;\n";

    fn write(folder: &Path, inside: &str, contents: impl AsRef<[u8]>) {
        let file = folder.join(inside);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
    }

    fn read(folder: &Path, inside: &str) -> String {
        fs::read_to_string(folder.join(inside)).unwrap()
    }

    fn manifest(kind: &str) -> String {
        json!({ "name": MY_NAME, "manufacturer": "Forge Tests", "version": "1.0.0", "format": "vst2", "kind": kind, "uid": "WFmo", "numInputs": 2, "numOutputs": 2,
                "category": "Delay", "description": "A worn tape echo.", "author": "Forge Tests", "url": "", "license": "MIT" }).to_string()
    }

    /// The musician's computer and somebody else's, each with its own plugins.
    struct TwoComputers {
        mine: TemporaryFolder,
        theirs: TemporaryFolder,
        on_the_way: TemporaryFolder,
    }

    impl TwoComputers {
        /// The musician has Dusty Tape, with a thing of every part.
        fn with_dusty_tape(label: &str) -> TwoComputers {
            let computers = TwoComputers { mine: TemporaryFolder::create(&format!("{label}-mine")), theirs: TemporaryFolder::create(&format!("{label}-theirs")), on_the_way: TemporaryFolder::create(&format!("{label}-sent")) };
            let plugin = computers.my_plugin();
            write(&plugin, MANIFEST, manifest("effect"));
            write(&plugin, "src/DustyTape.cpp", CODE);
            write(&plugin, SCREEN_LAYOUT, r#"{ "pages": [] }"#);
            write(&plugin, LOOK_FILE, r#"{ "pages": [] }"#);
            write(&plugin, "artwork/art-1.png", b"\x89PNG mine");
            write(&plugin, "Content/Samples/thump.wav", wav_of(1, 44_100, 16, 10));
            write(&plugin, "Content/Samples/hiss.wav", wav_of(1, 44_100, 16, 20));
            write(&plugin, "README.md", "# Dusty Tape\nAn echo.\n");
            computers
        }

        fn my_plugin(&self) -> PathBuf {
            self.mine.0.join(MY_NAME)
        }

        fn their_plugin(&self) -> PathBuf {
            self.theirs.0.join(THEIR_NAME)
        }

        /// The musician packs Dusty Tape for somebody, who takes it in as Worn Tape.
        fn i_send_it(&self) {
            let file = self.on_the_way.0.join("to-them.mpforge");
            hand_over(&self.my_plugin(), &file).unwrap();
            take_in_handed_over(&file, &self.theirs.0, Some(THEIR_NAME)).unwrap();
        }

        /// They pack their copy as it stands, and the musician sets it beside Dusty Tape.
        fn it_comes_back(&self) -> BroughtBack {
            let file = self.on_the_way.0.join("back-to-me.mpforge");
            hand_over(&self.their_plugin(), &file).unwrap();
            BroughtBack::beside(&self.my_plugin(), unpack_to_look_at(&file).unwrap()).unwrap()
        }

        fn sent_and_back_after(&self, they_change: impl Fn(&Path)) -> BroughtBack {
            self.i_send_it();
            they_change(&self.their_plugin());
            self.it_comes_back()
        }
    }

    fn things_by_part(review: &Review) -> Vec<(Part, Vec<(&str, How)>)> {
        review.parts.iter().map(|changed| (changed.part, changed.things.iter().map(|thing| (thing.thing.as_str(), thing.how)).collect())).collect()
    }

    fn who_changed_how_it_works(review: &Review) -> Option<ChangedBy> {
        review.parts.iter().find(|changed| changed.part == Part::HowItWorks).map(|changed| changed.changed_by)
    }

    fn their_code_is_wetter(their_plugin: &Path) {
        write(their_plugin, "src/DustyTape.cpp", read(their_plugin, "src/DustyTape.cpp").replace("0.5f", "0.9f"));
    }

    #[test]
    fn a_copy_that_went_out_and_came_back_under_another_name_has_no_change() {
        let computers = TwoComputers::with_dusty_tape("back-unchanged");

        let back = computers.sent_and_back_after(|_| {});

        assert_eq!(back.review(), Review { is_a_sample_app: false, their_name: THEIR_NAME.to_string(), parts: Vec::new(), warnings: Vec::new() });
        assert!(read(&computers.their_plugin(), "src/DustyTape.cpp").contains("info.name = \"Worn Tape\""), "their copy did go by another name");
    }

    #[test]
    fn a_file_is_known_as_a_copy_by_the_note_it_carries_and_a_strangers_is_not() {
        let computers = TwoComputers::with_dusty_tape("back-whose");
        computers.i_send_it();
        let (their_file, of_its_own) = (computers.on_the_way.0.join("theirs.mpforge"), computers.on_the_way.0.join("own.mpforge"));
        hand_over(&computers.their_plugin(), &their_file).unwrap();
        make_a_plugin_of_its_own(&computers.their_plugin()).unwrap();
        hand_over(&computers.their_plugin(), &of_its_own).unwrap();

        assert!(is_the_same_plugin(&computers.my_plugin(), &unpack_to_look_at(&their_file).unwrap()));
        assert!(!is_the_same_plugin(&computers.my_plugin(), &unpack_to_look_at(&of_its_own).unwrap()), "the same four letters, but a plugin of its own");
    }

    #[test]
    fn a_copy_brought_in_beside_its_original_and_sent_back_is_still_reviewed_against_the_original() {
        let computers = TwoComputers::with_dusty_tape("back-beside");
        let (out, back) = (computers.on_the_way.0.join("out.mpforge"), computers.on_the_way.0.join("back.mpforge"));
        hand_over(&computers.my_plugin(), &out).unwrap();
        let beside = computers.mine.0.join(take_in_handed_over(&out, &computers.mine.0, Some("Dusty Tape 2")).unwrap());
        make_a_plugin_of_its_own(&beside).unwrap();
        their_code_is_wetter(&beside);
        hand_over(&beside, &back).unwrap();

        let looked_at = unpack_to_look_at(&back).unwrap();
        let (is_the_original, started_from_it) = (is_the_same_plugin(&computers.my_plugin(), &looked_at), started_from_a_file_of(&computers.my_plugin(), &looked_at));
        let review = BroughtBack::beside(&computers.my_plugin(), looked_at).unwrap().review();

        assert!(!is_the_original && started_from_it && is_the_same_plugin(&beside, &unpack_to_look_at(&back).unwrap()));
        assert_eq!(who_changed_how_it_works(&review), Some(ChangedBy::Them));
    }

    #[test]
    fn a_file_the_musician_packed_themselves_shows_what_they_changed_since() {
        let computers = TwoComputers::with_dusty_tape("back-own-file");
        let kept = computers.on_the_way.0.join("kept.mpforge");
        hand_over(&computers.my_plugin(), &kept).unwrap();
        write(&computers.my_plugin(), "src/DustyTape.cpp", CODE.replace("1.0f", "0.8f"));

        let review = BroughtBack::beside(&computers.my_plugin(), unpack_to_look_at(&kept).unwrap()).unwrap().review();

        assert_eq!(who_changed_how_it_works(&review), Some(ChangedBy::You));
    }

    #[test]
    fn a_strangers_plugin_that_names_a_file_nobody_here_remembers_is_no_copy() {
        let computers = TwoComputers::with_dusty_tape("back-stranger");
        let strangers = computers.theirs.0.join("Other Echo");
        write(&strangers, MANIFEST, manifest("effect").replace("WFmo", "Othr"));
        write(&strangers, "src/Other.cpp", CODE);
        let file = computers.on_the_way.0.join("stranger.mpforge");
        hand_over(&strangers, &file).unwrap();

        assert!(!is_a_copy_of(&computers.my_plugin(), &unpack_to_look_at(&file).unwrap()));
    }

    #[test]
    fn a_file_from_before_there_were_notes_is_a_copy_when_its_maker_kind_and_letters_are_the_same() {
        let computers = TwoComputers::with_dusty_tape("back-old-file");
        let (old_file, others_file) = (computers.on_the_way.0.join("old.mpforge"), computers.on_the_way.0.join("other.mpforge"));
        pack(&computers.my_plugin(), &old_file).unwrap();
        let somebody_elses = computers.theirs.0.join("Other Echo");
        write(&somebody_elses, MANIFEST, manifest("effect").replace("WFmo", "Othr"));
        write(&somebody_elses, "src/Other.cpp", CODE);
        pack(&somebody_elses, &others_file).unwrap();

        assert!(is_a_copy_of(&computers.my_plugin(), &unpack_to_look_at(&old_file).unwrap()));
        assert!(!is_a_copy_of(&computers.my_plugin(), &unpack_to_look_at(&others_file).unwrap()));
    }

    #[test]
    fn each_change_is_told_in_the_part_it_belongs_to() {
        let computers = TwoComputers::with_dusty_tape("back-parts");

        let back = computers.sent_and_back_after(|theirs| {
            their_code_is_wetter(theirs);
            write(theirs, "src/Grain.h", "float grain();\n");
            write(theirs, LOOK_FILE, r#"{ "pages": [ ] }"#);
            fs::remove_file(theirs.join("artwork/art-1.png")).unwrap();
            write(theirs, "Content/Samples/thump.wav", wav_of(1, 44_100, 16, 30));
            write(theirs, "Content/Samples/crackle.wav", wav_of(1, 44_100, 16, 5));
            write(theirs, "README.md", "# Worn Tape\nAn echo, wetter.\n");
            write(theirs, MANIFEST, read(theirs, MANIFEST).replace("A worn tape echo.", "Wetter."));
        });

        assert_eq!(things_by_part(&back.review()), [
            (Part::HowItWorks, vec![("src/DustyTape.cpp", How::Changed), ("src/Grain.h", How::New)]),
            (Part::Look, vec![("artwork/art-1.png", How::Gone), ("look.json", How::Changed)]),
            (Part::Sounds, vec![("Content/Samples/crackle.wav", How::New), ("Content/Samples/thump.wav", How::Changed)]),
            (Part::Words, vec![("README.md", How::Changed)]),
            (Part::NameCard, vec![(NAME_CARD, How::Changed)]),
        ]);
        let code = &back.review().parts[0].things[0];
        assert_eq!(code.lines_added_and_gone, Some((1, 1)));
    }

    #[test]
    fn a_sound_file_or_words_they_no_longer_have_are_not_told_as_gone_and_are_never_taken_away() {
        let computers = TwoComputers::with_dusty_tape("back-never-gone");

        let back = computers.sent_and_back_after(|theirs| {
            fs::remove_file(theirs.join("Content/Samples/hiss.wav")).unwrap();
            fs::remove_file(theirs.join("README.md")).unwrap();
        });
        let review = back.review();
        back.take(&[Part::Sounds, Part::Words], "a test").unwrap();

        assert!(review.parts.is_empty(), "{review:?}");
        assert!(computers.my_plugin().join("Content/Samples/hiss.wav").is_file() && computers.my_plugin().join("README.md").is_file());
    }

    #[test]
    fn each_part_says_whether_they_changed_it_the_musician_did_or_both() {
        let only_them = TwoComputers::with_dusty_tape("back-who-them");
        let only_me = TwoComputers::with_dusty_tape("back-who-me");
        let both = TwoComputers::with_dusty_tape("back-who-both");
        only_me.i_send_it();
        both.i_send_it();
        write(&only_me.my_plugin(), "src/DustyTape.cpp", CODE.replace("1.0f", "0.8f"));
        write(&both.my_plugin(), "src/DustyTape.cpp", CODE.replace("1.0f", "0.8f"));
        their_code_is_wetter(&both.their_plugin());

        assert_eq!(who_changed_how_it_works(&only_them.sent_and_back_after(their_code_is_wetter).review()), Some(ChangedBy::Them));
        assert_eq!(who_changed_how_it_works(&only_me.it_comes_back().review()), Some(ChangedBy::You));
        assert_eq!(who_changed_how_it_works(&both.it_comes_back().review()), Some(ChangedBy::Both));
    }

    #[test]
    fn who_changed_a_part_is_not_known_for_a_file_from_before_there_were_notes() {
        let computers = TwoComputers::with_dusty_tape("back-who-unknown");
        let old_file = computers.on_the_way.0.join("old.mpforge");
        pack(&computers.my_plugin(), &old_file).unwrap();
        write(&computers.my_plugin(), "src/DustyTape.cpp", CODE.replace("1.0f", "0.8f"));

        let back = BroughtBack::beside(&computers.my_plugin(), unpack_to_look_at(&old_file).unwrap()).unwrap();

        assert_eq!(who_changed_how_it_works(&back.review()), Some(ChangedBy::NotKnown));
    }

    #[test]
    fn the_musician_who_was_sent_a_plugin_is_told_who_changed_what_when_its_maker_sends_it_again() {
        let computers = TwoComputers::with_dusty_tape("back-from-its-maker");
        computers.i_send_it();
        their_code_is_wetter(&computers.their_plugin());
        let again = computers.on_the_way.0.join("again.mpforge");
        write(&computers.my_plugin(), "README.md", "# Dusty Tape\nNow with grain.\n");
        hand_over(&computers.my_plugin(), &again).unwrap();

        let at_theirs = BroughtBack::beside(&computers.their_plugin(), unpack_to_look_at(&again).unwrap()).unwrap().review();

        let who: Vec<(Part, ChangedBy)> = at_theirs.parts.iter().map(|changed| (changed.part, changed.changed_by)).collect();
        assert_eq!(who, [(Part::HowItWorks, ChangedBy::You), (Part::Words, ChangedBy::Them)]);
    }

    #[test]
    fn code_can_be_read_line_by_line_and_nothing_else_of_a_computer_can() {
        let computers = TwoComputers::with_dusty_tape("back-lines");
        let back = computers.sent_and_back_after(their_code_is_wetter);

        let lines: Vec<(line_diff::Fared, String)> = back.lines_of("src/DustyTape.cpp").unwrap().into_iter().map(|line| (line.fared, line.text)).collect();

        assert_eq!(lines[1..3], [(line_diff::Fared::Gone, "float wet = 0.5f;".to_string()), (line_diff::Fared::Added, "float wet = 0.9f;".to_string())]);
        for not_read in ["Content/Samples/thump.wav", NAME_CARD, "../../somewhere/else.txt", ".workbench/handover.json", "build/out.so"] {
            assert!(back.lines_of(not_read).is_none(), "{not_read}");
        }
    }

    #[test]
    fn how_it_works_is_taken_by_itself_and_going_back_undoes_it() {
        let computers = TwoComputers::with_dusty_tape("back-take-workings");
        computers.i_send_it();
        their_code_is_wetter(&computers.their_plugin());
        write(&computers.their_plugin(), "src/Grain.h", "float grain();\n");
        write(&computers.their_plugin(), "README.md", "# Worn Tape\n");
        write(&computers.my_plugin(), "src/Old.h", "// only mine");

        let taken = computers.it_comes_back().take(&[Part::HowItWorks], "back-to-me.mpforge").unwrap();

        let mine = computers.my_plugin();
        assert!(read(&mine, "src/DustyTape.cpp").contains("0.9f") && read(&mine, "src/DustyTape.cpp").contains("info.name = \"Dusty Tape\""), "their code, under my name");
        assert!(mine.join("src/Grain.h").is_file() && !mine.join("src/Old.h").exists(), "what they added is here and what they no longer have is gone");
        assert_eq!(read(&mine, "README.md"), "# Dusty Tape\nAn echo.\n", "a part that was not taken is as it was");
        assert!(history::versions(&mine).iter().any(|version| version.number == taken.version_kept && version.kept_before == "taking changes from back-to-me.mpforge"));
        history::go_to(&mine, taken.version_kept).unwrap();
        assert!(read(&mine, "src/DustyTape.cpp").contains("0.5f") && mine.join("src/Old.h").is_file() && !mine.join("src/Grain.h").exists());
    }

    #[test]
    fn their_look_is_taken_with_its_artwork() {
        let computers = TwoComputers::with_dusty_tape("back-take-look");
        let back = computers.sent_and_back_after(|theirs| {
            write(theirs, LOOK_FILE, r#"{ "pages": [ ] }"#);
            fs::remove_file(theirs.join("artwork/art-1.png")).unwrap();
            write(theirs, "artwork/art-2.png", b"\x89PNG theirs");
        });

        back.take(&[Part::Look], "a test").unwrap();

        let mine = computers.my_plugin();
        assert!(mine.join("artwork/art-2.png").is_file() && !mine.join("artwork/art-1.png").exists());
    }

    #[test]
    fn sound_files_taken_can_be_put_back_as_they_were() {
        let computers = TwoComputers::with_dusty_tape("back-take-sounds");
        let back = computers.sent_and_back_after(|theirs| {
            write(theirs, "Content/Samples/thump.wav", wav_of(1, 44_100, 16, 30));
            write(theirs, "Content/Samples/crackle.wav", wav_of(1, 44_100, 16, 5));
        });
        let mine = computers.my_plugin();
        let thump_before = fs::read(mine.join("Content/Samples/thump.wav")).unwrap();

        let taken = back.take(&[Part::Sounds], "a test").unwrap();
        let thump_taken = fs::read(mine.join("Content/Samples/thump.wav")).unwrap();
        let was_set_aside = has_sounds_set_aside(&mine);
        let put_back = put_sounds_back(&mine).unwrap();

        assert!(taken.sounds_were_set_aside && was_set_aside && put_back);
        assert_eq!(thump_taken, wav_of(1, 44_100, 16, 30));
        assert_eq!(fs::read(mine.join("Content/Samples/thump.wav")).unwrap(), thump_before);
        assert!(!mine.join("Content/Samples/crackle.wav").exists() && mine.join("Content/Samples/hiss.wav").is_file());
        assert!(!has_sounds_set_aside(&mine) && !put_sounds_back(&mine).unwrap(), "there is nothing to put back twice");
    }

    #[test]
    fn the_name_card_is_taken_into_the_manifest_which_keeps_its_name_and_its_order() {
        let computers = TwoComputers::with_dusty_tape("back-take-name-card");
        let in_the_order_written = |manifest: &str| {
            let mut said = ["\"name\"", "\"uid\"", "\"version\"", "\"description\"", "\"license\""];
            said.sort_by_key(|field| manifest.find(field));
            said
        };
        let order_before = in_the_order_written(&read(&computers.my_plugin(), MANIFEST));
        let back = computers.sent_and_back_after(|theirs| write(theirs, MANIFEST, read(theirs, MANIFEST).replace("A worn tape echo.", "Wetter.").replace("1.0.0", "1.1.0")));

        back.take(&[Part::NameCard], "a test").unwrap();

        let written = read(&computers.my_plugin(), MANIFEST);
        let said: Value = serde_json::from_str(&written).unwrap();
        assert_eq!((said["name"].as_str(), said["description"].as_str(), said["version"].as_str(), said["uid"].as_str()), (Some(MY_NAME), Some("Wetter."), Some("1.1.0"), Some("WFmo")));
        assert_eq!(in_the_order_written(&written), order_before);
    }

    #[test]
    fn code_that_still_says_their_name_where_mp_forge_does_not_change_it_is_pointed_out() {
        let computers = TwoComputers::with_dusty_tape("back-warns");

        let back = computers.sent_and_back_after(|theirs| write(theirs, "src/DustyTape.cpp", read(theirs, "src/DustyTape.cpp") + "const char* shown = \"Worn Tape\";\n"));

        let warnings = back.review().warnings;
        assert_eq!(warnings, ["Their copy is called `Worn Tape`. Its code still says that name in src/DustyTape.cpp, where MP Forge does not change it."]);
    }

    #[test]
    fn an_app_for_the_mpc_sample_has_no_look_or_name_card_and_its_kit_is_nobodys_change() {
        let computers = TwoComputers::with_dusty_tape("back-sample-app");
        write(&computers.my_plugin(), MANIFEST, json!({ "name": MY_NAME, "manufacturer": "Forge Tests", "version": "1.0.0", "kind": sample_app::KIND }).to_string());
        write(&computers.my_plugin(), "src/mpc_sample_app.h", "// the kit, number 8");

        let back = computers.sent_and_back_after(|theirs| {
            write(theirs, "src/mpc_sample_app.h", "// the kit, number 9");
            write(theirs, LOOK_FILE, r#"{ "pages": [ ] }"#);
            write(theirs, MANIFEST, read(theirs, MANIFEST).replace("1.0.0", "2.0.0"));
        });

        let review = back.review();
        assert!(review.is_a_sample_app);
        assert_eq!(things_by_part(&review), [(Part::HowItWorks, vec![("look.json", How::Changed)])]);
    }

    #[test]
    fn comments_they_left_travel_in_the_file_and_are_added_to_the_musicians_own() {
        let computers = TwoComputers::with_dusty_tape("back-comments");
        let on_the_page = |text: &str, by: &str| comments::Written { by: by.into(), text: text.into(), on: comments::Spot::on_a_page("MAIN", 100, 50), about: String::new() };
        comments::add(&computers.my_plugin(), on_the_page("Mine, from before", "Me")).unwrap();

        let back = computers.sent_and_back_after(|theirs| {
            comments::add(theirs, on_the_page("Make the echo longer", "A Friend")).unwrap();
        });
        let review = back.review();
        back.take(&[Part::Comments], "a test").unwrap();

        assert_eq!(comments::comments_of(&computers.their_plugin()).len(), 2, "mine went out with the plugin");
        assert_eq!(things_by_part(&review), [(Part::Comments, vec![("A Friend: Make the echo longer", How::New)])]);
        let texts: Vec<String> = comments::comments_of(&computers.my_plugin()).into_iter().map(|comment| comment.text).collect();
        assert_eq!(texts, ["Mine, from before", "Make the echo longer"]);
        assert!(!computers.my_plugin().join("comments.json").exists() && !computers.their_plugin().join("comments.json").exists());
    }

    #[test]
    fn looking_at_a_copy_leaves_nothing_behind_on_the_computer() {
        let computers = TwoComputers::with_dusty_tape("back-nothing-left");
        let back = computers.sent_and_back_after(their_code_is_wetter);
        let unpacked_at = back.theirs.folder().to_path_buf();

        back.review();
        drop(back);

        assert!(!unpacked_at.exists());
        assert_eq!(fs::read_dir(&computers.mine.0).unwrap().count(), 1, "only the musician's own plugin is among their plugins");
    }
}
