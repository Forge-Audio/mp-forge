//! Which plugin a project is a copy of, so a file that comes back can be told from a stranger's.
//!
//! A plugin is given an id once, the first time it is packed for somebody. Every copy carries that id, whatever
//! name the copy goes by. Each packed file gets an id of its own as well, and a copy taken in from a file
//! remembers which file that was. So when a copy comes back, MP Forge knows which of the files it once sent
//! the other person started from.
//!
//! The note travels at the top of a packed file. With a plugin it is kept in the hidden folder MP Forge keeps
//! its own things in, where neither the AI nor a listing sees it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Value, json};

use crate::project_file::{self, NotTakenIn};
use crate::sent_copies;

/// The note's name at the top of a packed file.
pub const HANDOVER_FILE: &str = "handover.json";

const MP_FORGES_OWN_FOLDER: &str = ".workbench";
const BYTES_IN_AN_ID: usize = 12;
const LONGEST_ID: usize = 64;
const LETTERS_OF_AN_ID: &str = "0123456789abcdef";

/// What a plugin, or a packed file of it, says of where it belongs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handover {
    /// The plugin every copy of it is a copy of.
    pub plugin: String,
    /// The packed file this is, when it is one.
    pub sent: Option<String>,
    /// The packed file this copy was taken in from, when it was.
    pub came_from: Option<String>,
}

impl Handover {
    /// The note kept with the plugin in this folder. None for a plugin that was never packed or taken in.
    pub fn of_plugin(plugin_dir: &Path) -> Option<Handover> {
        Handover::written_in(&fs::read_to_string(kept_at(plugin_dir)).ok()?)
    }

    /// The note kept with the plugin, made now for a plugin that has none.
    pub fn of_plugin_or_new(plugin_dir: &Path) -> io::Result<Handover> {
        match Handover::of_plugin(plugin_dir) {
            Some(kept) => Ok(kept),
            None => Handover::new_plugin()?.kept_with(plugin_dir),
        }
    }

    /// A note for a plugin that is nobody's copy.
    pub fn new_plugin() -> io::Result<Handover> {
        Ok(Handover { plugin: fresh_id()?, sent: None, came_from: None })
    }

    /// None for a note that cannot be read or whose ids are not plain ones.
    pub fn written_in(note: &str) -> Option<Handover> {
        let said: Value = serde_json::from_str(note).ok()?;
        let id_at = |field: &str| said[field].as_str().filter(|id| is_a_plain_id(id)).map(str::to_string);
        Some(Handover { plugin: id_at("plugin")?, sent: id_at("sent"), came_from: id_at("cameFrom") })
    }

    pub fn as_written(&self) -> String {
        let mut said = json!({ "plugin": self.plugin });
        for (field, id) in [("sent", &self.sent), ("cameFrom", &self.came_from)] {
            if let Some(id) = id {
                said[field] = json!(id);
            }
        }
        said.to_string()
    }

    /// The note a file packed from this plugin carries, with the id that file is known by.
    pub fn of_a_file_sent_as(&self, sent: &str) -> Handover {
        Handover { sent: Some(sent.to_string()), ..self.clone() }
    }

    /// The note a copy taken in from a packed file keeps: the same plugin, come from that file.
    pub fn of_a_copy_taken_in(&self) -> Handover {
        Handover { plugin: self.plugin.clone(), sent: None, came_from: self.sent.clone() }
    }

    /// The same copy as a plugin of its own, so two plugins on one computer are never taken for each other.
    pub fn as_a_plugin_of_its_own(&self) -> io::Result<Handover> {
        Ok(Handover { plugin: fresh_id()?, ..self.clone() })
    }

    /// Keeps the note with the plugin and hands it back.
    pub fn kept_with(self, plugin_dir: &Path) -> io::Result<Handover> {
        fs::create_dir_all(plugin_dir.join(MP_FORGES_OWN_FOLDER))?;
        fs::write(kept_at(plugin_dir), self.as_written())?;
        Ok(self)
    }
}

/// Packs the plugin's project into one file for somebody. The file carries the note of which plugin it is a
/// copy of, and what went into it is remembered, so a copy that comes back can be told from this one part by
/// part. A file already there is replaced.
pub fn hand_over(plugin_dir: &Path, into: &Path) -> io::Result<()> {
    let sent = fresh_id()?;
    project_file::pack_with_note(plugin_dir, into, &Handover::of_plugin_or_new(plugin_dir)?.of_a_file_sent_as(&sent))?;
    sent_copies::remember_as_packed_in(plugin_dir, &sent)
}

/// Takes a project in as a new plugin, as `project_file::take_in` does, and returns its name. A copy that
/// came in a packed file with a note is remembered as that file held it.
pub fn take_in_handed_over(from: &Path, plugins_dir: &Path, named: Option<&str>) -> Result<String, NotTakenIn> {
    let name = project_file::take_in(from, plugins_dir, named)?;
    let plugin_dir = plugins_dir.join(&name);
    if let Some(came_from) = Handover::of_plugin(&plugin_dir).and_then(|note| note.came_from) {
        sent_copies::remember_as_packed_in(&plugin_dir, &came_from)?;
    }
    Ok(name)
}

/// Makes the plugin in this folder nobody's copy but its own, as when the musician brings a copy in beside
/// the plugin it is a copy of.
pub fn make_a_plugin_of_its_own(plugin_dir: &Path) -> io::Result<()> {
    let note = match Handover::of_plugin(plugin_dir) {
        Some(carried) => carried.as_a_plugin_of_its_own()?,
        None => Handover::new_plugin()?,
    };
    note.kept_with(plugin_dir).map(|_| ())
}

/// An id nobody else has, for a plugin or for a packed file.
pub fn fresh_id() -> io::Result<String> {
    let mut bytes = [0u8; BYTES_IN_AN_ID];
    SystemRandom::new().fill(&mut bytes).map_err(|_| io::Error::other("This computer could not make an id for the plugin."))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// An id is used as a file's name, so only one made of plain letters is taken from a note somebody wrote.
fn is_a_plain_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= LONGEST_ID && id.chars().all(|letter| LETTERS_OF_AN_ID.contains(letter))
}

fn kept_at(plugin_dir: &Path) -> PathBuf {
    plugin_dir.join(MP_FORGES_OWN_FOLDER).join(HANDOVER_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::test_support::TemporaryFolder;

    #[test]
    fn a_plugin_is_given_its_id_once_and_keeps_it() {
        let plugin = TemporaryFolder::create("handover-once");

        let first = Handover::of_plugin_or_new(&plugin.0).unwrap();
        let again = Handover::of_plugin_or_new(&plugin.0).unwrap();

        assert_eq!(first, again);
        assert_eq!(Handover::of_plugin(&plugin.0), Some(first));
        assert!(!plugin.0.join(HANDOVER_FILE).exists(), "the note is kept out of sight of the AI and of a listing");
    }

    #[test]
    fn two_plugins_never_share_an_id() {
        assert_ne!(Handover::new_plugin().unwrap().plugin, Handover::new_plugin().unwrap().plugin);
    }

    #[test]
    fn a_copy_taken_in_is_the_same_plugin_and_remembers_the_file_it_came_from() {
        let mine = Handover { plugin: "aa11".into(), sent: None, came_from: None };

        let in_the_file = mine.of_a_file_sent_as("bb22");
        let their_copy = Handover::written_in(&in_the_file.as_written()).unwrap().of_a_copy_taken_in();
        let sent_back = their_copy.of_a_file_sent_as("cc33");

        assert_eq!(their_copy, Handover { plugin: "aa11".into(), sent: None, came_from: Some("bb22".into()) });
        assert_eq!(sent_back, Handover { plugin: "aa11".into(), sent: Some("cc33".into()), came_from: Some("bb22".into()) });
    }

    #[test]
    fn a_copy_brought_in_as_a_plugin_of_its_own_gets_another_id() {
        let copy = Handover { plugin: "aa11".into(), sent: None, came_from: Some("bb22".into()) };

        let of_its_own = copy.as_a_plugin_of_its_own().unwrap();

        assert_ne!(of_its_own.plugin, "aa11");
        assert_eq!(of_its_own.came_from, Some("bb22".to_string()));
    }

    #[test]
    fn a_note_whose_id_could_name_another_file_is_not_read() {
        for note in [r#"{ "plugin": "../../etc" }"#, r#"{ "plugin": "" }"#, r#"{ "plugin": 7 }"#, "not a note", r#"{ "sent": "aa11" }"#] {
            assert_eq!(Handover::written_in(note), None, "{note}");
        }
        let with_an_odd_file_id = Handover::written_in(r#"{ "plugin": "aa11", "sent": "a/b", "cameFrom": "cc33" }"#).unwrap();
        assert_eq!(with_an_odd_file_id, Handover { plugin: "aa11".into(), sent: None, came_from: Some("cc33".into()) });
    }
}
