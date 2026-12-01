//! Comments left on a spot of a plugin's screen, or on the drawing of the MPC Sample for an app.
//!
//! A comment says who wrote it, when, and where it points: a place on a page of the screen in the MPC's own
//! pixels, or a place on the drawing of the device in thousandths of its width and height. It may reach
//! right and down from there, over the area it is about. It may also say what was under it when it was
//! written, such as a control's name.
//!
//! Comments are kept in the hidden folder MP Forge keeps its own things in, so the AI and a listing never
//! see them, and they are no part of a version. They travel at the top of a packed file. What arrives in a
//! file is somebody else's writing: it is read as plain words, cut to length, and anything that is not a
//! comment is left out.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::handover::fresh_id;

/// The comments' name at the top of a packed file.
pub const COMMENTS_FILE: &str = "comments.json";

const MP_FORGES_OWN_FOLDER: &str = ".workbench";
pub const MOST_COMMENTS: usize = 200;
pub const LONGEST_COMMENT: usize = 600;
const LONGEST_NAME: usize = 60;
/// An area may hold several controls, and what a comment is about names them.
const LONGEST_ABOUT: usize = 120;
const LONGEST_ID: usize = 64;
const SIZE_OF_A_PAGE: Reach = Reach { width: 1280, height: 628 };
const SIZE_OF_THE_DRAWING: Reach = Reach { width: 1000, height: 1000 };

/// What a comment is left on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Surface {
    /// A page of the plugin's screen, by its name, measured in the MPC's own pixels.
    Page(String),
    /// The drawing of the MPC Sample, measured in thousandths whatever size it is shown at.
    TheDrawing,
}

impl Surface {
    fn size(&self) -> Reach {
        match self {
            Surface::Page(_) => SIZE_OF_A_PAGE,
            Surface::TheDrawing => SIZE_OF_THE_DRAWING,
        }
    }
}

/// How far something reaches right and down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reach {
    pub width: u32,
    pub height: u32,
}

/// Where a comment points: a place, and how far the area it is about reaches from there. A comment on a
/// single spot reaches nowhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub on: Surface,
    pub x: u32,
    pub y: u32,
    pub reach: Reach,
}

impl Spot {
    pub fn on_a_page(page: &str, x: u32, y: u32) -> Spot {
        Spot { on: Surface::Page(page.to_string()), x, y, reach: Reach::default() }
    }

    pub fn on_the_drawing(x: u32, y: u32) -> Spot {
        Spot { on: Surface::TheDrawing, x, y, reach: Reach::default() }
    }

    /// The same place, as the corner of an area this wide and this high.
    pub fn reaching(self, width: u32, height: u32) -> Spot {
        Spot { reach: Reach { width, height }, ..self }
    }

    pub fn is_an_area(&self) -> bool {
        self.reach != Reach::default()
    }

    /// The same spot, with nothing of it outside what it is on.
    fn within_bounds(self) -> Spot {
        let size = self.on.size();
        let (x, y) = (self.x.min(size.width), self.y.min(size.height));
        let reach = Reach { width: self.reach.width.min(size.width - x), height: self.reach.height.min(size.height - y) };
        Spot { x, y, reach, ..self }
    }

    fn as_json(&self) -> Value {
        let mut said = match &self.on {
            Surface::Page(page) => json!({ "page": page }),
            Surface::TheDrawing => json!({ "drawing": true }),
        };
        said["x"] = json!(self.x);
        said["y"] = json!(self.y);
        if self.is_an_area() {
            said["width"] = json!(self.reach.width);
            said["height"] = json!(self.reach.height);
        }
        said
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    /// Who wrote it, as they call themselves.
    pub by: String,
    /// Seconds since 1970.
    pub at: u64,
    pub text: String,
    pub on: Spot,
    /// What was under the spot, or in the area, when it was written. Empty when nothing was.
    pub about: String,
    pub is_done: bool,
}

/// A comment as the musician has just written it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub by: String,
    pub text: String,
    pub on: Spot,
    pub about: String,
}

#[derive(Debug)]
pub enum NotKept {
    Empty,
    TooMany,
    Io(io::Error),
}

impl fmt::Display for NotKept {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotKept::Empty => write!(formatter, "A comment needs some words."),
            NotKept::TooMany => write!(formatter, "This plugin already has {MOST_COMMENTS} comments, which is as many as it can keep. Delete some that are done."),
            NotKept::Io(cause) => write!(formatter, "The comment could not be kept: {cause}"),
        }
    }
}

impl From<io::Error> for NotKept {
    fn from(cause: io::Error) -> Self {
        NotKept::Io(cause)
    }
}

/// The comments kept with the plugin in this folder, oldest first.
pub fn comments_of(plugin_dir: &Path) -> Vec<Comment> {
    fs::read_to_string(kept_at(plugin_dir)).map(|written| written_in(&written)).unwrap_or_default()
}

/// Keeps a new comment with the plugin and hands it back as it was kept.
pub fn add(plugin_dir: &Path, written: Written) -> Result<Comment, NotKept> {
    let mut kept = comments_of(plugin_dir);
    if kept.len() >= MOST_COMMENTS {
        return Err(NotKept::TooMany);
    }
    let text = plain(&written.text, LONGEST_COMMENT);
    if text.is_empty() {
        return Err(NotKept::Empty);
    }
    let comment = Comment { id: fresh_id()?, by: plain(&written.by, LONGEST_NAME), at: seconds_since_1970(), text, on: written.on.within_bounds(), about: plain(&written.about, LONGEST_ABOUT), is_done: false };
    kept.push(comment.clone());
    keep(plugin_dir, &kept)?;
    Ok(comment)
}

/// Marks a comment as done, or as not done after all. Says whether there was a comment of that id.
pub fn mark(plugin_dir: &Path, id: &str, is_done: bool) -> io::Result<bool> {
    let mut kept = comments_of(plugin_dir);
    let Some(comment) = kept.iter_mut().find(|comment| comment.id == id) else { return Ok(false) };
    comment.is_done = is_done;
    keep(plugin_dir, &kept).map(|()| true)
}

/// Throws a comment away. Says whether there was a comment of that id.
pub fn delete(plugin_dir: &Path, id: &str) -> io::Result<bool> {
    let kept = comments_of(plugin_dir);
    let left: Vec<Comment> = kept.iter().filter(|comment| comment.id != id).cloned().collect();
    if left.len() == kept.len() {
        return Ok(false);
    }
    keep(plugin_dir, &left).map(|()| true)
}

/// The comments of `theirs` the plugin does not have yet, by their ids.
pub fn new_among(theirs: &[Comment], mine: &[Comment]) -> Vec<Comment> {
    theirs.iter().filter(|comment| mine.iter().all(|kept| kept.id != comment.id)).cloned().collect()
}

/// Adds the comments of `theirs` the plugin does not have yet to its own, as many as it has room for.
pub fn take_new_from(plugin_dir: &Path, theirs: &[Comment]) -> io::Result<()> {
    let mut kept = comments_of(plugin_dir);
    let room = MOST_COMMENTS.saturating_sub(kept.len());
    kept.extend(new_among(theirs, &kept).into_iter().take(room));
    keep(plugin_dir, &kept)
}

/// Keeps these as the plugin's comments, in place of the ones it had.
pub fn keep(plugin_dir: &Path, comments: &[Comment]) -> io::Result<()> {
    fs::create_dir_all(plugin_dir.join(MP_FORGES_OWN_FOLDER))?;
    fs::write(kept_at(plugin_dir), as_written(comments))
}

/// The comments a file holds. Whatever in it is not a comment is left out, and no more are read than a
/// plugin may keep.
pub fn written_in(file: &str) -> Vec<Comment> {
    let said: Value = serde_json::from_str(file).unwrap_or_default();
    let listed = said["comments"].as_array().map(Vec::as_slice).unwrap_or_default();
    listed.iter().filter_map(comment_said_in).take(MOST_COMMENTS).collect()
}

pub fn as_written(comments: &[Comment]) -> String {
    json!({ "comments": comments.iter().map(as_json).collect::<Vec<Value>>() }).to_string()
}

pub fn as_json(comment: &Comment) -> Value {
    json!({ "id": comment.id, "by": comment.by, "at": comment.at, "text": comment.text, "on": comment.on.as_json(), "about": comment.about, "done": comment.is_done })
}

/// Where a comment points, as the window or a file says it. None for anything that is not a spot.
pub fn spot_said_in(on: &Value) -> Option<Spot> {
    let number_at = |side: &str| on[side].as_u64().and_then(|number| u32::try_from(number).ok());
    let surface = match on["page"].as_str() {
        Some(page) => Surface::Page(plain(page, LONGEST_NAME)),
        None if on["drawing"] == true => Surface::TheDrawing,
        None => return None,
    };
    let reach = Reach { width: number_at("width").unwrap_or(0), height: number_at("height").unwrap_or(0) };
    Some(Spot { on: surface, x: number_at("x")?, y: number_at("y")?, reach }.within_bounds())
}

fn comment_said_in(said: &Value) -> Option<Comment> {
    let id = said["id"].as_str().filter(|id| is_a_plain_id(id))?;
    let text = plain(said["text"].as_str()?, LONGEST_COMMENT);
    let words_at = |field: &str, longest: usize| plain(said[field].as_str().unwrap_or_default(), longest);
    let comment = Comment { id: id.to_string(), by: words_at("by", LONGEST_NAME), at: said["at"].as_u64().unwrap_or(0), text, on: spot_said_in(&said["on"])?, about: words_at("about", LONGEST_ABOUT), is_done: said["done"] == true };
    (!comment.text.is_empty()).then_some(comment)
}

/// Words on one line with nothing in them but what can be read, and no longer than `longest` letters.
fn plain(words: &str, longest: usize) -> String {
    let on_one_line: String = words.chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
    on_one_line.trim().chars().take(longest).collect::<String>().trim_end().to_string()
}

fn is_a_plain_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= LONGEST_ID && id.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
}

fn seconds_since_1970() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0)
}

fn kept_at(plugin_dir: &Path) -> PathBuf {
    plugin_dir.join(MP_FORGES_OWN_FOLDER).join(COMMENTS_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::test_support::TemporaryFolder;

    fn on_the_main_page(text: &str) -> Written {
        Written { by: "Forge Tests".into(), text: text.into(), on: Spot::on_a_page("MAIN", 640, 300), about: "Mix".into() }
    }

    #[test]
    fn a_comment_is_kept_with_who_wrote_it_and_where_it_points_out_of_the_ais_sight() {
        let plugin = TemporaryFolder::create("comments-kept");

        let kept = add(&plugin.0, on_the_main_page("Make this knob bigger")).unwrap();

        assert_eq!(comments_of(&plugin.0), [kept.clone()]);
        assert_eq!((kept.by.as_str(), kept.text.as_str(), kept.about.as_str(), kept.is_done), ("Forge Tests", "Make this knob bigger", "Mix", false));
        assert_eq!(kept.on, Spot::on_a_page("MAIN", 640, 300));
        assert!(kept.at > 0 && !plugin.0.join(COMMENTS_FILE).exists(), "it is kept in the hidden folder, not at the plugin's top");
    }

    #[test]
    fn a_comment_can_be_marked_done_and_thrown_away() {
        let plugin = TemporaryFolder::create("comments-done");
        let (first, second) = (add(&plugin.0, on_the_main_page("One")).unwrap(), add(&plugin.0, on_the_main_page("Two")).unwrap());

        let marked = mark(&plugin.0, &first.id, true).unwrap();
        let deleted = delete(&plugin.0, &second.id).unwrap();

        let left = comments_of(&plugin.0);
        assert!(marked && deleted && left.len() == 1 && left[0].is_done && left[0].id == first.id);
        assert!(!mark(&plugin.0, "nobody", true).unwrap() && !delete(&plugin.0, "nobody").unwrap());
    }

    #[test]
    fn a_comment_with_no_words_is_not_kept_and_a_plugin_keeps_only_so_many() {
        let plugin = TemporaryFolder::create("comments-limits");
        let full: Vec<Comment> = (0..MOST_COMMENTS).map(|number| Comment { id: format!("c{number}"), by: String::new(), at: 0, text: "x".into(), on: Spot::on_the_drawing(1, 1), about: String::new(), is_done: false }).collect();

        let empty = add(&plugin.0, on_the_main_page("  \n ")).unwrap_err();
        keep(&plugin.0, &full).unwrap();
        let one_too_many = add(&plugin.0, on_the_main_page("One more")).unwrap_err();

        assert!(matches!(empty, NotKept::Empty) && matches!(one_too_many, NotKept::TooMany));
    }

    #[test]
    fn what_somebody_elses_file_says_is_read_as_plain_words_within_bounds_and_the_rest_is_left_out() {
        let long = "x".repeat(LONGEST_COMMENT + 50);
        let file = json!({ "comments": [
            { "id": "aa11", "by": "A\nFriend", "at": 5, "text": format!("  {long}  "), "on": { "page": "MAIN", "x": 99999, "y": 10 }, "about": "Mix", "done": true },
            { "id": "bb22", "text": "On the drawing", "on": { "drawing": true, "x": 500, "y": 5000 } },
            { "id": "../etc", "text": "An id that could name a file", "on": { "page": "MAIN", "x": 1, "y": 1 } },
            { "id": "cc33", "text": "No spot" },
            { "id": "dd44", "text": "   ", "on": { "page": "MAIN", "x": 1, "y": 1 } },
            "not a comment",
        ] }).to_string();

        let read = written_in(&file);

        assert_eq!(read.len(), 2);
        assert_eq!((read[0].by.as_str(), read[0].text.len(), read[0].is_done, &read[0].on), ("A Friend", LONGEST_COMMENT, true, &Spot::on_a_page("MAIN", 1280, 10)));
        assert_eq!((read[1].by.as_str(), &read[1].on, read[1].at), ("", &Spot::on_the_drawing(500, 1000), 0));
        assert!(written_in("not a file of comments").is_empty() && written_in("{}").is_empty());
    }

    #[test]
    fn a_file_holding_more_comments_than_a_plugin_keeps_is_read_no_further() {
        let many: Vec<Value> = (0..MOST_COMMENTS + 40).map(|number| json!({ "id": format!("c{number}"), "text": "x", "on": { "drawing": true, "x": 1, "y": 1 } })).collect();

        assert_eq!(written_in(&json!({ "comments": many }).to_string()).len(), MOST_COMMENTS);
    }

    #[test]
    fn their_new_comments_are_added_to_the_musicians_own_and_none_comes_twice() {
        let plugin = TemporaryFolder::create("comments-merged");
        let mine = add(&plugin.0, on_the_main_page("Mine")).unwrap();
        let theirs = vec![mine.clone(), Comment { id: "ee55".into(), text: "Theirs".into(), ..mine.clone() }];

        take_new_from(&plugin.0, &theirs).unwrap();
        take_new_from(&plugin.0, &theirs).unwrap();

        let texts: Vec<String> = comments_of(&plugin.0).into_iter().map(|comment| comment.text).collect();
        assert_eq!(texts, ["Mine", "Theirs"]);
        assert_eq!(new_among(&theirs, &[mine]).len(), 1);
    }

    #[test]
    fn comments_read_back_as_they_were_written() {
        let plugin = TemporaryFolder::create("comments-round-trip");
        let on_a_page = add(&plugin.0, on_the_main_page("On a page")).unwrap();
        let on_the_drawing = add(&plugin.0, Written { on: Spot::on_the_drawing(250, 700), ..on_the_main_page("On the drawing") }).unwrap();
        let on_an_area = add(&plugin.0, Written { on: Spot::on_a_page("MAIN", 100, 50).reaching(300, 200), ..on_the_main_page("On an area") }).unwrap();

        assert_eq!(written_in(&as_written(&[on_a_page.clone(), on_the_drawing.clone(), on_an_area.clone()])), [on_a_page, on_the_drawing, on_an_area]);
    }

    #[test]
    fn a_comment_can_be_about_an_area_and_one_on_a_single_spot_says_nothing_of_a_size() {
        let plugin = TemporaryFolder::create("comments-area");

        let on_an_area = add(&plugin.0, Written { on: Spot::on_a_page("MAIN", 100, 50).reaching(300, 200), about: "Time, Mix and Output".into(), ..on_the_main_page("Move these closer") }).unwrap();
        let on_a_spot = add(&plugin.0, on_the_main_page("Just here")).unwrap();

        assert!(on_an_area.on.is_an_area() && !on_a_spot.on.is_an_area());
        assert_eq!(as_json(&on_an_area)["on"], json!({ "page": "MAIN", "x": 100, "y": 50, "width": 300, "height": 200 }));
        assert_eq!(as_json(&on_a_spot)["on"], json!({ "page": "MAIN", "x": 640, "y": 300 }));
        assert_eq!(comments_of(&plugin.0)[0].about, "Time, Mix and Output");
    }

    #[test]
    fn an_area_is_kept_inside_what_it_is_on() {
        let over_the_edge = json!({ "page": "MAIN", "x": 1200, "y": 600, "width": 5000, "height": 5000 });
        let on_the_drawing = json!({ "drawing": true, "x": 900, "y": 2000, "width": 400, "height": 10 });
        let with_an_odd_size = json!({ "page": "MAIN", "x": 10, "y": 10, "width": "wide", "height": -4 });

        assert_eq!(spot_said_in(&over_the_edge), Some(Spot::on_a_page("MAIN", 1200, 600).reaching(80, 28)));
        assert_eq!(spot_said_in(&on_the_drawing), Some(Spot::on_the_drawing(900, 1000).reaching(100, 0)));
        assert_eq!(spot_said_in(&with_an_odd_size), Some(Spot::on_a_page("MAIN", 10, 10)));
    }
}
