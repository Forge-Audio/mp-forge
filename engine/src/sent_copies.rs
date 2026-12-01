//! What a plugin's files were in a packed file, so that when a copy comes back MP Forge can say who changed
//! what: the other person, the musician, or both. It is remembered for a file the plugin was packed into for
//! somebody, and for the file a plugin was taken in from, since either is where two copies started alike.
//!
//! Each file is remembered by a fingerprint, never by its contents. The plugin's name is left out of what is
//! fingerprinted, so a plugin renamed since, here or there, does not read as changed. The manifest is
//! remembered as the two things it says that somebody may change: its name card, and how many channels of sound
//! go in and out.
//!
//! The record is kept in the hidden folder MP Forge keeps its own things in and is never carried in a file.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ring::digest::{SHA256, digest};
use serde_json::{Value, json};

use crate::online;
use crate::origin::ORIGIN_FILE;
use crate::plugin_name;
use crate::project_file::{self, CODE_FOLDER, LICENSE_FILES, MANIFEST};
use crate::sample_app;

/// What the manifest says of the plugin for people to read. Each is free words the musician may change.
pub const SAID_ON_THE_NAME_CARD: [&str; 6] = ["version", "category", "description", "author", "url", "license"];
/// What the manifest says that goes with the code.
pub const SAID_OF_THE_SOUND: [&str; 2] = ["numInputs", "numOutputs"];
/// The names the two halves of a manifest are remembered by, beside the files.
pub const NAME_CARD: &str = "plugin.json: name card";
pub const CHANNELS: &str = "plugin.json: channels";

const SENT_FOLDER: [&str; 2] = [".workbench", "sent"];
const MOST_FILES_REMEMBERED: usize = 12;
/// Stands where the plugin's name stands in its code while the code is fingerprinted.
const ANY_NAME: &str = "any name";

/// Every thing of a project that is compared, with the fingerprint of what it holds.
pub type Fingerprints = BTreeMap<String, String>;

/// The fingerprints of the project in this folder as it stands.
pub fn fingerprints_of(project: &Path) -> Fingerprints {
    let manifest = manifest_of(project);
    let name = manifest["name"].as_str().unwrap_or_default().to_string();
    let of_files = compared_files_in(project).into_iter().filter_map(|file| Some((project_file::written_with_slashes(&file), fingerprint_of_file(project, &file, &name)?)));
    let of_the_manifest = [(NAME_CARD, &SAID_ON_THE_NAME_CARD[..]), (CHANNELS, &SAID_OF_THE_SOUND[..])].map(|(part, fields)| (part.to_string(), fingerprint(said_in(&manifest, fields).to_string().as_bytes())));
    of_files.chain(of_the_manifest).collect()
}

/// The files of a project that somebody may have changed. Its licence and the note of where it came from stay
/// as they are whoever sends what, and the code MP Forge writes itself before every build is nobody's change.
pub fn compared_files_in(project: &Path) -> Vec<PathBuf> {
    let stays_as_it_is = |file: &PathBuf| file == Path::new(MANIFEST) || file == Path::new(ORIGIN_FILE) || LICENSE_FILES.iter().any(|license| file == Path::new(license));
    project_file::carried_files_in(project).into_iter().filter(|file| !stays_as_it_is(file) && !is_written_by_mp_forge(file)).collect()
}

/// The manifest of the project, holding only what a manifest may say. Empty for a project whose manifest
/// cannot be read.
pub fn manifest_of(project: &Path) -> Value {
    let written = fs::read_to_string(project.join(MANIFEST)).ok().and_then(|written| serde_json::from_str::<Value>(&written).ok());
    written.and_then(|written| project_file::manifest_afresh(&written).ok()).unwrap_or_default()
}

/// The few `fields` of a manifest, in the order given.
pub fn said_in(manifest: &Value, fields: &[&str]) -> Value {
    fields.iter().map(|field| json!([field, manifest[*field]])).collect()
}

/// Remembers the plugin's files as they are now, which is as the packed file known as `file` holds them: it was
/// just packed from them, or they were just taken in from it. Only the newest few files are remembered.
pub fn remember_as_packed_in(plugin_dir: &Path, file: &str) -> io::Result<()> {
    let folder = sent_folder_of(plugin_dir);
    fs::create_dir_all(&folder)?;
    fs::write(record_of(plugin_dir, file), json!({ "files": fingerprints_of(plugin_dir) }).to_string())?;
    forget_all_but_the_newest(&folder)
}

/// The plugin's files as the packed file known as `file` held them. None when that is not remembered.
pub fn as_packed_in(plugin_dir: &Path, file: &str) -> Option<Fingerprints> {
    let record: Value = serde_json::from_str(&fs::read_to_string(record_of(plugin_dir, file)).ok()?).ok()?;
    let files = record["files"].as_object()?;
    Some(files.iter().filter_map(|(file, fingerprint)| Some((file.clone(), fingerprint.as_str()?.to_string()))).collect())
}

fn is_written_by_mp_forge(file: &Path) -> bool {
    file.strip_prefix(CODE_FOLDER).is_ok_and(|within_the_code| sample_app::is_named_as_the_kit(within_the_code) || online::is_kept_for_the_helper(within_the_code))
}

fn fingerprint_of_file(project: &Path, file: &Path, plugin_name: &str) -> Option<String> {
    let held = fs::read(project.join(file)).ok()?;
    if !file.starts_with(CODE_FOLDER) {
        return Some(fingerprint(&held));
    }
    Some(fingerprint(plugin_name::code_renamed(&String::from_utf8_lossy(&held), plugin_name, ANY_NAME).as_bytes()))
}

fn fingerprint(held: &[u8]) -> String {
    digest(&SHA256, held).as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

fn sent_folder_of(plugin_dir: &Path) -> PathBuf {
    SENT_FOLDER.iter().fold(plugin_dir.to_path_buf(), |folder, part| folder.join(part))
}

fn record_of(plugin_dir: &Path, file: &str) -> PathBuf {
    sent_folder_of(plugin_dir).join(format!("{file}.json"))
}

fn forget_all_but_the_newest(folder: &Path) -> io::Result<()> {
    let written_at = |record: &PathBuf| fs::metadata(record).and_then(|details| details.modified()).ok();
    let mut records: Vec<PathBuf> = fs::read_dir(folder)?.flatten().map(|entry| entry.path()).collect();
    records.sort_by_key(written_at);
    let too_old = records.len().saturating_sub(MOST_FILES_REMEMBERED);
    records.iter().take(too_old).try_for_each(fs::remove_file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::test_support::TemporaryFolder;

    fn write(folder: &Path, inside: &str, contents: impl AsRef<[u8]>) {
        let file = folder.join(inside);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
    }

    fn manifest_of_a_plugin_called(name: &str) -> String {
        json!({ "name": name, "manufacturer": "Forge Tests", "version": "1.0.0", "kind": "effect", "uid": "WFmo", "description": "A worn tape echo." }).to_string()
    }

    fn plugin_called(name: &str, label: &str) -> TemporaryFolder {
        let plugin = TemporaryFolder::create(label);
        write(&plugin.0, MANIFEST, manifest_of_a_plugin_called(name));
        write(&plugin.0, "src/Echo.cpp", format!("info.name = \"{name}\";\nfloat wet = 0.5f;\n"));
        write(&plugin.0, "ui.json", r#"{ "pages": [] }"#);
        write(&plugin.0, "Content/Samples/thump.wav", "RIFF");
        plugin
    }

    #[test]
    fn a_plugin_under_another_name_has_the_same_fingerprints() {
        let (mine, theirs) = (plugin_called("Dusty Tape", "sent-mine"), plugin_called("Worn Tape", "sent-theirs"));

        assert_eq!(fingerprints_of(&mine.0), fingerprints_of(&theirs.0));
    }

    #[test]
    fn each_changed_thing_has_another_fingerprint_and_nothing_else_does() {
        let plugin = plugin_called("Dusty Tape", "sent-changed");
        let before = fingerprints_of(&plugin.0);

        write(&plugin.0, "src/Echo.cpp", "info.name = \"Dusty Tape\";\nfloat wet = 0.9f;\n");
        write(&plugin.0, MANIFEST, manifest_of_a_plugin_called("Dusty Tape").replace("A worn tape echo.", "Warmer."));
        let after = fingerprints_of(&plugin.0);

        let changed: Vec<&String> = before.keys().filter(|thing| before[*thing] != after[*thing]).collect();
        assert_eq!(changed, [NAME_CARD, "src/Echo.cpp"]);
        assert_eq!(before.keys().collect::<Vec<_>>(), ["Content/Samples/thump.wav", CHANNELS, NAME_CARD, "src/Echo.cpp", "ui.json"]);
    }

    #[test]
    fn what_stays_with_a_plugin_whoever_sends_it_and_what_mp_forge_writes_is_not_compared() {
        let plugin = plugin_called("Dusty Tape", "sent-not-compared");
        for (file, held) in [("LICENSE", "MIT"), ("origin.json", "{}"), ("src/mpc_sample_app.h", "// the kit"), ("src/mp_forge_stream.cpp", "// the helper"), ("build/out.so", "built")] {
            write(&plugin.0, file, held);
        }

        let compared = compared_files_in(&plugin.0);

        assert_eq!(compared, [PathBuf::from("Content/Samples/thump.wav"), PathBuf::from("src/Echo.cpp"), PathBuf::from("ui.json")]);
    }

    #[test]
    fn what_was_sent_is_remembered_by_the_file_it_went_in_and_never_among_what_is_carried() {
        let plugin = plugin_called("Dusty Tape", "sent-remembered");
        let as_sent = fingerprints_of(&plugin.0);

        remember_as_packed_in(&plugin.0, "aa11").unwrap();
        write(&plugin.0, "ui.json", r#"{ "pages": [1] }"#);

        assert_eq!(as_packed_in(&plugin.0, "aa11"), Some(as_sent));
        assert_eq!(as_packed_in(&plugin.0, "bb22"), None);
        assert!(project_file::carried_files_in(&plugin.0).iter().all(|file| !file.starts_with(".workbench")));
    }

    #[test]
    fn only_the_newest_files_sent_are_remembered() {
        let plugin = plugin_called("Dusty Tape", "sent-newest");

        for sent in 0..MOST_FILES_REMEMBERED + 3 {
            remember_as_packed_in(&plugin.0, &format!("{sent:04x}")).unwrap();
            fs::OpenOptions::new().write(true).open(record_of(&plugin.0, &format!("{sent:04x}"))).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + sent as u64)).unwrap();
        }
        remember_as_packed_in(&plugin.0, "ffff").unwrap();

        assert_eq!(fs::read_dir(sent_folder_of(&plugin.0)).unwrap().count(), MOST_FILES_REMEMBERED);
        assert!(as_packed_in(&plugin.0, "0000").is_none() && as_packed_in(&plugin.0, "ffff").is_some());
    }
}
