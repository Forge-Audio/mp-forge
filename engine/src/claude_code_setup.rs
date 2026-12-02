//! Puts Claude Code on this computer for the musician, the way Anthropic's own installer does.
//!
//! Anthropic publishes Claude Code as one program for each kind of computer, beside the number of the newest
//! version and a list of every build with its fingerprint and size: https://code.claude.com/docs/en/setup
//! Its own installer fetches the build, checks the fingerprint and has the program install itself. MP Forge does
//! the same, and on macOS and Windows also asks the system whether Anthropic signed what arrived.
//!
//! Claude Code is only ever fetched from Anthropic, on the musician's say-so. It is never carried inside MP Forge
//! and never changed, and what arrives is run only to install itself. Signing in is no part of this: that is
//! between the musician and Claude Code.

use std::env;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::archive::fingerprint_of;
use crate::claude_code::last_words_of;
use crate::model_http::{self, HTTP_OK};
use crate::process::{Finished, command_for, run_with_time_limit};
use crate::stop_signal::StopSignal;

const PUBLISHED_AT: &str = "https://downloads.claude.ai/claude-code-releases";
const NEWEST_VERSION_IS_SAID_AT: &str = "latest";
const BUILDS_ARE_LISTED_IN: &str = "manifest.json";
/// What Anthropic calls its build for each kind of computer MP Forge runs on.
const BUILDS: [(&str, &str, &str); 6] = [
    ("windows", "x86_64", "win32-x64"),
    ("windows", "aarch64", "win32-arm64"),
    ("macos", "aarch64", "darwin-arm64"),
    ("macos", "x86_64", "darwin-x64"),
    ("linux", "x86_64", "linux-x64"),
    ("linux", "aarch64", "linux-arm64"),
];
const KEPT_WHILE_ARRIVING_IN: &str = "claude-code-arriving";
/// Several times the size of a build today. A list that names a larger one is not believed.
const LARGEST_BUILD: u64 = 2 * 1024 * 1024 * 1024;
const LENGTH_OF_A_FINGERPRINT: usize = 64;
const PIECE_READ_AT_A_TIME: usize = 64 * 1024;
const TIME_TO_DOWNLOAD: Duration = Duration::from_secs(60 * 60);
const TIME_TO_CHECK_A_SIGNATURE: Duration = Duration::from_secs(2 * 60);
const TIME_TO_INSTALL_ITSELF: Duration = Duration::from_secs(20 * 60);
/// What the fetched program is told, as Anthropic's installer tells it.
const INSTALLS_ITSELF: [&str; 1] = ["install"];
/// Where Claude Code installs itself: a folder under the musician's own, the same on every system.
const HOME_IS_NAMED_BY: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
const INSTALLS_ITSELF_IN: [&str; 2] = [".local", "bin"];
const INSTALLED_AS: &str = if cfg!(windows) { "claude.exe" } else { "claude" };
/// What macOS is asked of the program: that Apple vouches for its signature, and that the signature is the one
/// of Anthropic's developer account.
const SIGNED_BY_ANTHROPIC_ON_MACOS: &str = "-R=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"Q6L2SF6YDW\"";
const MACOS_CHECKS_SIGNATURES_WITH: (&str, [&str; 2]) = ("codesign", ["--verify", "--strict"]);
/// Has Windows say whether the program's signature holds and whose it is, between marks nothing else prints.
const WINDOWS_SAYS_WHO_SIGNED: [&str; 4] = ["-NoProfile", "-NonInteractive", "-Command", "$signature = Get-AuthenticodeSignature -LiteralPath $env:MP_FORGE_FILE_ASKED_ABOUT; '<<signature:{0}|{1}>>' -f $signature.Status, $signature.SignerCertificate.Subject"];
const WINDOWS_CHECKS_SIGNATURES_WITH: &str = "powershell";
const FILE_WINDOWS_IS_ASKED_ABOUT: &str = "MP_FORGE_FILE_ASKED_ABOUT";
const SIGNATURE_IS_SAID_BETWEEN: (&str, &str) = ("<<signature:", ">>");
const A_SIGNATURE_THAT_HOLDS: &str = "Valid";
const ANTHROPIC_AS_WINDOWS_NAMES_IT: &str = "Anthropic, PBC";
/// What Windows answers when another program, most often antivirus software, has the file open.
const HELD_BY_ANOTHER_PROGRAM_ON_WINDOWS: i32 = 32;

/// How far the setting up has come, for the musician to see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Arriving { hundredths: u64, of_bytes: u64 },
    Checking,
    PuttingInPlace,
}

/// Why Claude Code was not put on this computer, in words for the musician.
#[derive(Debug, PartialEq, Eq)]
pub enum NotSetUp {
    NoBuildForThisComputer,
    NotOffered,
    Stopped,
    Unreachable(String),
    NotWhatWasPublished,
    NotSignedByAnthropic,
    CouldNotKeep(String),
    WouldNotInstall(String),
}

impl fmt::Display for NotSetUp {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotSetUp::NoBuildForThisComputer => write!(formatter, "Anthropic publishes no Claude Code for this kind of computer."),
            NotSetUp::NotOffered => write!(formatter, "Anthropic's download page did not answer with a version. Claude Code may not be offered where you are, or something on your network is in the way."),
            NotSetUp::Stopped => write!(formatter, "Stopped. Nothing was installed."),
            NotSetUp::Unreachable(cause) => write!(formatter, "Claude Code could not be downloaded ({cause}). Check the network and try again."),
            NotSetUp::NotWhatWasPublished => write!(formatter, "What arrived is not the Claude Code that Anthropic published, so it was thrown away. Try again."),
            NotSetUp::NotSignedByAnthropic => write!(formatter, "What arrived is not signed by Anthropic, so it was thrown away and never run."),
            NotSetUp::CouldNotKeep(cause) => write!(formatter, "Claude Code could not be put on this computer: {cause}"),
            NotSetUp::WouldNotInstall(said) => write!(formatter, "Claude Code's own installer did not finish. {said}"),
        }
    }
}

/// Claude Code where its own installer puts it, when it is there. It is looked for here before anywhere else,
/// so the one MP Forge set up is the one MP Forge uses.
pub fn installed_program() -> Option<PathBuf> {
    let home = PathBuf::from(env::var_os(HOME_IS_NAMED_BY)?);
    Some(as_installed_under(&home)).filter(|program| program.is_file())
}

fn as_installed_under(home: &Path) -> PathBuf {
    INSTALLS_ITSELF_IN.iter().fold(home.to_path_buf(), |folder, next| folder.join(next)).join(INSTALLED_AS)
}

/// The setting up of Claude Code: where what arrives is kept meanwhile, who may stop it and who is told how far
/// it has come.
pub struct Setup<'a> {
    kept_in: PathBuf,
    stop: StopSignal,
    tell: Box<dyn FnMut(Step) + 'a>,
}

impl<'a> Setup<'a> {
    pub fn keeping_what_arrives_in(folder: &Path) -> Self {
        Self { kept_in: folder.join(KEPT_WHILE_ARRIVING_IN), stop: StopSignal::default(), tell: Box::new(|_| {}) }
    }

    pub fn stopped_by(mut self, stop: StopSignal) -> Self {
        self.stop = stop;
        self
    }

    pub fn telling(mut self, tell: impl FnMut(Step) + 'a) -> Self {
        self.tell = Box::new(tell);
        self
    }

    /// Fetches the newest Claude Code for this computer from Anthropic, checks it and has it install itself.
    /// One that is already here is brought up to that version. What was fetched is thrown away afterwards,
    /// whether it was installed or not.
    pub fn install(mut self) -> Result<(), NotSetUp> {
        let build = build_for(env::consts::OS, env::consts::ARCH).ok_or(NotSetUp::NoBuildForThisComputer)?;
        let published = published_for(build)?;
        let installed = self.install_what_is(&published);
        let _ = fs::remove_dir_all(&self.kept_in);
        installed
    }

    fn install_what_is(&mut self, published: &Published) -> Result<(), NotSetUp> {
        fs::create_dir_all(&self.kept_in).map_err(|problem| could_not_keep(&problem))?;
        let program = self.kept_in.join(&published.file_name);
        self.fetch(published, &program)?;
        (self.tell)(Step::Checking);
        refuse_unless_genuine(&program, published)?;
        (self.tell)(Step::PuttingInPlace);
        have_it_install_itself(&program)
    }

    fn fetch(&mut self, published: &Published, into: &Path) -> Result<(), NotSetUp> {
        let arriving = arriving_from(published)?;
        let kept = File::create(into).map_err(|problem| could_not_keep(&problem))?;
        let mut how_far = HowFar::of(published.size);
        keep_as_it_arrives(arriving, kept, &mut |arrived| {
            how_far.after(arrived).into_iter().for_each(|step| (self.tell)(step));
            !self.stop.is_asked()
        })
    }
}

/// One build of Claude Code as Anthropic's list names it.
#[derive(Debug, PartialEq, Eq)]
struct Published {
    address: String,
    file_name: String,
    fingerprint: String,
    size: u64,
}

fn build_for(system: &str, chip: &str) -> Option<&'static str> {
    BUILDS.iter().find(|(of_system, of_chip, _)| (*of_system, *of_chip) == (system, chip)).map(|(_, _, build)| *build)
}

fn published_for(build: &str) -> Result<Published, NotSetUp> {
    let version = version_said_in(&said_at(&format!("{PUBLISHED_AT}/{NEWEST_VERSION_IS_SAID_AT}"))?).ok_or(NotSetUp::NotOffered)?;
    let list = said_at(&format!("{PUBLISHED_AT}/{version}/{BUILDS_ARE_LISTED_IN}"))?;
    let listed = listed_in(&list, build).ok_or_else(|| NotSetUp::Unreachable("Anthropic's list of builds could not be read".to_string()))?;
    Ok(Published { address: format!("{PUBLISHED_AT}/{version}/{build}/{}", listed.file_name), ..listed })
}

/// What a page of Anthropic's says. A page that is refused says nothing, which is told apart from one that
/// could not be reached at all: a refusal is how a country Claude Code is not offered in is answered.
fn said_at(address: &str) -> Result<String, NotSetUp> {
    let answer = model_http::quick_client().get(address).call().map_err(|problem| NotSetUp::Unreachable(problem.to_string()))?;
    if answer.status().as_u16() != HTTP_OK {
        return Ok(String::new());
    }
    answer.into_body().read_to_string().map_err(|problem| NotSetUp::Unreachable(problem.to_string()))
}

/// The version a page names, such as `2.1.333`. It becomes part of a web address, so anything but numbers
/// with points between them is not taken for one.
fn version_said_in(said: &str) -> Option<String> {
    let version = said.trim();
    let numbers: Vec<&str> = version.split('.').collect();
    let is_a_version = numbers.len() >= 3 && numbers.iter().all(|number| !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit()));
    is_a_version.then(|| version.to_string())
}

/// A build as the list names it, with its address still to be filled in. One named in a way that could not be
/// a file's name, a fingerprint or a believable size is not taken.
fn listed_in(list: &str, build: &str) -> Option<Published> {
    let listed = &serde_json::from_str::<Value>(list).ok()?["platforms"][build];
    let file_name = listed["binary"].as_str().filter(|name| is_a_plain_file_name(name))?.to_string();
    let fingerprint = listed["checksum"].as_str().filter(|fingerprint| is_a_fingerprint(fingerprint))?.to_ascii_lowercase();
    let size = listed["size"].as_u64().filter(|size| (1..=LARGEST_BUILD).contains(size))?;
    Some(Published { address: String::new(), file_name, fingerprint, size })
}

fn is_a_plain_file_name(name: &str) -> bool {
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '.' || letter == '-' || letter == '_';
    !name.is_empty() && !name.starts_with('.') && name.chars().all(is_plain)
}

fn is_a_fingerprint(fingerprint: &str) -> bool {
    fingerprint.len() == LENGTH_OF_A_FINGERPRINT && fingerprint.bytes().all(|digit| digit.is_ascii_hexdigit())
}

fn arriving_from(published: &Published) -> Result<impl Read + use<>, NotSetUp> {
    let client: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).timeout_global(Some(TIME_TO_DOWNLOAD)).build().into();
    let answer = client.get(&published.address).call().map_err(|problem| NotSetUp::Unreachable(problem.to_string()))?;
    if answer.status().as_u16() != HTTP_OK {
        return Err(NotSetUp::Unreachable(format!("the download page answered {}", answer.status().as_u16())));
    }
    Ok(answer.into_body().into_with_config().limit(published.size).reader())
}

/// Keeps what arrives, a piece at a time. After each piece it says how much has arrived so far and is told
/// whether to go on.
fn keep_as_it_arrives(mut arriving: impl Read, mut kept: impl Write, goes_on_after: &mut dyn FnMut(u64) -> bool) -> Result<(), NotSetUp> {
    let mut piece = vec![0u8; PIECE_READ_AT_A_TIME];
    let mut arrived = 0u64;
    loop {
        let read = arriving.read(&mut piece).map_err(|problem| NotSetUp::Unreachable(problem.to_string()))?;
        if read == 0 {
            return kept.flush().map_err(|problem| could_not_keep(&problem));
        }
        kept.write_all(&piece[..read]).map_err(|problem| could_not_keep(&problem))?;
        arrived += read as u64;
        if !goes_on_after(arrived) {
            return Err(NotSetUp::Stopped);
        }
    }
}

/// How much of a download has arrived, told once for each hundredth and not for each piece.
struct HowFar {
    of_bytes: u64,
    last_told: Option<u64>,
}

impl HowFar {
    fn of(of_bytes: u64) -> Self {
        Self { of_bytes, last_told: None }
    }

    fn after(&mut self, arrived: u64) -> Option<Step> {
        let hundredths = (arrived.saturating_mul(100) / self.of_bytes.max(1)).min(100);
        if self.last_told == Some(hundredths) {
            return None;
        }
        self.last_told = Some(hundredths);
        Some(Step::Arriving { hundredths, of_bytes: self.of_bytes })
    }
}

fn refuse_unless_genuine(program: &Path, published: &Published) -> Result<(), NotSetUp> {
    let fingerprint = fingerprint_of(program).map_err(|problem| could_not_keep(&problem))?;
    if fingerprint != published.fingerprint {
        return Err(NotSetUp::NotWhatWasPublished);
    }
    if signature_on(program) == Signature::OfSomebodyElse { Err(NotSetUp::NotSignedByAnthropic) } else { Ok(()) }
}

/// Whose signature a program carries, as the system itself says. Not asked where the system has no way of
/// saying, as on Linux, or where its way could not be used: then the fingerprint alone vouches for the program,
/// as it does for Anthropic's own installer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signature {
    OfAnthropic,
    OfSomebodyElse,
    NotAsked,
}

fn signature_on(program: &Path) -> Signature {
    match env::consts::OS {
        "macos" => signature_macos_finds_on(program),
        "windows" => signature_windows_finds_on(program),
        _ => Signature::NotAsked,
    }
}

fn signature_macos_finds_on(program: &Path) -> Signature {
    let (checker, asked_to_verify) = MACOS_CHECKS_SIGNATURES_WITH;
    let mut asked = command_for(checker);
    asked.args(asked_to_verify).arg(SIGNED_BY_ANTHROPIC_ON_MACOS).arg(program);
    match run_with_time_limit(&mut asked, TIME_TO_CHECK_A_SIGNATURE) {
        Ok(answered) if answered.succeeded() => Signature::OfAnthropic,
        Ok(_) => Signature::OfSomebodyElse,
        Err(_) => Signature::NotAsked,
    }
}

fn signature_windows_finds_on(program: &Path) -> Signature {
    let mut asked = command_for(WINDOWS_CHECKS_SIGNATURES_WITH);
    asked.args(WINDOWS_SAYS_WHO_SIGNED).env(FILE_WINDOWS_IS_ASKED_ABOUT, program);
    run_with_time_limit(&mut asked, TIME_TO_CHECK_A_SIGNATURE).map_or(Signature::NotAsked, |answered| signature_windows_reports(&answered.output))
}

/// What Windows said between the marks: whether the signature holds, then whose it is. Without the marks
/// Windows did not answer the question, so nothing is concluded from it.
fn signature_windows_reports(said: &str) -> Signature {
    let (opening, closing) = SIGNATURE_IS_SAID_BETWEEN;
    let between_the_marks = said.split_once(opening).and_then(|(_, after)| after.split_once(closing)).map(|(reported, _)| reported);
    let Some((standing, signer)) = between_the_marks.and_then(|reported| reported.split_once('|')) else { return Signature::NotAsked };
    if standing == A_SIGNATURE_THAT_HOLDS && signer.contains(ANTHROPIC_AS_WINDOWS_NAMES_IT) { Signature::OfAnthropic } else { Signature::OfSomebodyElse }
}

fn have_it_install_itself(program: &Path) -> Result<(), NotSetUp> {
    make_runnable(program).map_err(|problem| could_not_keep(&problem))?;
    let mut installer = command_for(program);
    installer.args(INSTALLS_ITSELF);
    let finished = run_with_time_limit(&mut installer, TIME_TO_INSTALL_ITSELF).map_err(|_| NotSetUp::WouldNotInstall(String::new()))?;
    if installed_itself(&finished) { Ok(()) } else { Err(NotSetUp::WouldNotInstall(last_words_of(&finished.output))) }
}

fn installed_itself(finished: &Finished) -> bool {
    finished.succeeded() && installed_program().is_some()
}

#[cfg(unix)]
fn make_runnable(program: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    const RUN_BY_ITS_OWNER: u32 = 0o700;
    fs::set_permissions(program, fs::Permissions::from_mode(RUN_BY_ITS_OWNER))
}

#[cfg(not(unix))]
fn make_runnable(_program: &Path) -> io::Result<()> {
    Ok(())
}

fn could_not_keep(problem: &io::Error) -> NotSetUp {
    let held = cfg!(windows) && problem.raw_os_error() == Some(HELD_BY_ANOTHER_PROGRAM_ON_WINDOWS);
    let what_to_do = if held { " Antivirus software may be looking at the file. Try again in a minute." } else { "" };
    NotSetUp::CouldNotKeep(format!("{problem}.{what_to_do}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::test_support::TemporaryFolder;

    const A_FINGERPRINT: &str = "6d4de3f08b06ffd0170c6d4de3f08b06ffd0170c6d4de3f08b06ffd0170c6d4d";

    fn a_list_naming(build: &str, listed: Value) -> String {
        serde_json::json!({ "version": "2.1.333", "platforms": { build: listed } }).to_string()
    }

    #[test]
    fn each_kind_of_computer_mp_forge_runs_on_has_a_build_and_no_other_has() {
        assert_eq!(build_for("windows", "x86_64"), Some("win32-x64"));
        assert_eq!(build_for("windows", "aarch64"), Some("win32-arm64"));
        assert_eq!(build_for("macos", "aarch64"), Some("darwin-arm64"));
        assert_eq!(build_for("macos", "x86_64"), Some("darwin-x64"));
        assert_eq!(build_for("linux", "x86_64"), Some("linux-x64"));
        assert_eq!(build_for("linux", "aarch64"), Some("linux-arm64"));
        assert_eq!(build_for("windows", "x86"), None);
        assert!(build_for(env::consts::OS, env::consts::ARCH).is_some());
    }

    #[test]
    fn a_version_is_numbers_with_points_between_them_and_nothing_else_is() {
        assert_eq!(version_said_in("2.1.333\n"), Some("2.1.333".to_string()));
        assert_eq!(version_said_in("<html>Not available in your region</html>"), None);
        assert_eq!(version_said_in("2.1"), None);
        assert_eq!(version_said_in("2.1.333/../../elsewhere"), None);
        assert_eq!(version_said_in(""), None);
    }

    #[test]
    fn a_build_is_read_from_the_list_with_its_file_fingerprint_and_size() {
        let list = a_list_naming("win32-x64", serde_json::json!({ "binary": "claude.exe", "checksum": A_FINGERPRINT.to_uppercase(), "size": 416_165_024_u64 }));

        let listed = listed_in(&list, "win32-x64").unwrap();

        assert_eq!(listed, Published { address: String::new(), file_name: "claude.exe".into(), fingerprint: A_FINGERPRINT.into(), size: 416_165_024 });
        assert_eq!(listed_in(&list, "linux-x64"), None);
        assert_eq!(listed_in("<html>busy</html>", "win32-x64"), None);
    }

    #[test]
    fn a_build_named_as_no_file_fingerprint_or_size_could_be_is_not_taken() {
        let named = |binary: &str, checksum: &str, size: u64| listed_in(&a_list_naming("linux-x64", serde_json::json!({ "binary": binary, "checksum": checksum, "size": size })), "linux-x64");

        assert!(named("claude", A_FINGERPRINT, 400).is_some());
        assert_eq!(named("../claude", A_FINGERPRINT, 400), None);
        assert_eq!(named("folder/claude", A_FINGERPRINT, 400), None);
        assert_eq!(named(".hidden", A_FINGERPRINT, 400), None);
        assert_eq!(named("claude", "not a fingerprint", 400), None);
        assert_eq!(named("claude", A_FINGERPRINT, 0), None);
        assert_eq!(named("claude", A_FINGERPRINT, LARGEST_BUILD + 1), None);
    }

    #[test]
    fn what_arrives_is_kept_whole_and_how_far_it_has_come_is_told_once_for_each_hundredth() {
        let arriving = vec![7u8; PIECE_READ_AT_A_TIME * 3];
        let mut kept = Vec::new();
        let mut how_far = HowFar::of(arriving.len() as u64);
        let mut told = Vec::new();

        let fetched = keep_as_it_arrives(arriving.as_slice(), &mut kept, &mut |arrived| {
            told.extend(how_far.after(arrived));
            true
        });

        assert_eq!(fetched, Ok(()));
        assert_eq!(kept, arriving);
        assert_eq!(told.first(), Some(&Step::Arriving { hundredths: 33, of_bytes: arriving.len() as u64 }));
        assert_eq!(told.last(), Some(&Step::Arriving { hundredths: 100, of_bytes: arriving.len() as u64 }));
        assert_eq!(HowFar { of_bytes: 100, last_told: Some(50) }.after(50), None);
    }

    #[test]
    fn a_download_the_musician_stops_goes_no_further() {
        let arriving = vec![7u8; PIECE_READ_AT_A_TIME * 3];
        let mut kept = Vec::new();

        let fetched = keep_as_it_arrives(arriving.as_slice(), &mut kept, &mut |_arrived| false);

        assert_eq!(fetched, Err(NotSetUp::Stopped));
        assert_eq!(kept.len(), PIECE_READ_AT_A_TIME);
    }

    #[test]
    fn a_file_with_another_fingerprint_than_the_one_published_is_refused() {
        let folder = TemporaryFolder::create("claude-code-setup");
        let program = folder.0.join("claude");
        fs::write(&program, "not what was published").unwrap();
        let published = Published { address: String::new(), file_name: "claude".into(), fingerprint: A_FINGERPRINT.into(), size: 22 };

        assert_eq!(refuse_unless_genuine(&program, &published), Err(NotSetUp::NotWhatWasPublished));
    }

    #[test]
    fn windows_is_believed_only_when_the_signature_holds_and_is_anthropics() {
        let reports = |standing: &str, signer: &str| signature_windows_reports(&format!("a warning of its own\r\n<<signature:{standing}|{signer}>>\r\n"));

        assert_eq!(reports("Valid", "CN=\"Anthropic, PBC\", O=\"Anthropic, PBC\", L=San Francisco, S=California, C=US"), Signature::OfAnthropic);
        assert_eq!(reports("Valid", "CN=Somebody Else, O=Somebody Else"), Signature::OfSomebodyElse);
        assert_eq!(reports("HashMismatch", "CN=\"Anthropic, PBC\""), Signature::OfSomebodyElse);
        assert_eq!(reports("NotSigned", ""), Signature::OfSomebodyElse);
        assert_eq!(signature_windows_reports("powershell could not be run that way"), Signature::NotAsked);
        assert_eq!(signature_windows_reports(""), Signature::NotAsked);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_does_not_take_a_program_of_apples_or_one_nobody_signed_for_anthropics() {
        let folder = TemporaryFolder::create("claude-code-setup");
        let signed_by_nobody = folder.0.join("claude");
        fs::write(&signed_by_nobody, "signed by nobody").unwrap();

        assert_eq!(signature_on(Path::new("/bin/ls")), Signature::OfSomebodyElse);
        assert_eq!(signature_on(&signed_by_nobody), Signature::OfSomebodyElse);
    }

    /// Needs a Claude Code installed by Anthropic's own installer, so it is run by hand.
    #[cfg(any(target_os = "macos", windows))]
    #[test]
    #[ignore]
    fn the_system_finds_anthropics_signature_on_the_claude_code_this_computer_has() {
        assert_eq!(signature_on(&installed_program().unwrap()), Signature::OfAnthropic);
    }

    #[test]
    fn claude_code_installs_itself_in_the_same_folder_of_the_musicians_on_every_system() {
        let installed = as_installed_under(Path::new("home"));

        assert_eq!(installed, Path::new("home").join(".local").join("bin").join(INSTALLED_AS));
    }

    #[test]
    fn a_file_another_program_holds_on_windows_is_told_with_what_to_do() {
        let held = could_not_keep(&io::Error::from_raw_os_error(HELD_BY_ANOTHER_PROGRAM_ON_WINDOWS)).to_string();
        let full = could_not_keep(&io::Error::other("no space left")).to_string();

        assert_eq!(held.contains("Antivirus"), cfg!(windows));
        assert!(full.contains("no space left") && !full.contains("Antivirus"));
    }

    /// Goes out to Anthropic, so it is run by hand. It only reads the list: nothing is downloaded.
    #[test]
    #[ignore]
    fn anthropic_publishes_a_build_for_this_computer() {
        let published = published_for(build_for(env::consts::OS, env::consts::ARCH).unwrap()).unwrap();

        assert!(published.address.starts_with(PUBLISHED_AT) && published.address.ends_with(INSTALLED_AS), "{published:?}");
    }

    /// Downloads Claude Code and installs it for whoever runs the test, so it is only ever run on a computer
    /// set up for the purpose and never on a musician's or a developer's own.
    #[test]
    #[ignore]
    fn the_real_claude_code_is_installed_and_then_found_without_being_told_where() {
        let folder = TemporaryFolder::create("claude-code-setup");
        let mut steps = Vec::new();

        let installed = Setup::keeping_what_arrives_in(&folder.0).telling(|step| steps.push(step)).install();

        assert_eq!(installed, Ok(()));
        assert!(steps.ends_with(&[Step::Checking, Step::PuttingInPlace]), "{steps:?}");
        assert!(installed_program().is_some());
        assert_ne!(crate::claude_code::standing(), crate::claude_code::Standing::NotInstalled);
        assert!(!folder.0.join(KEPT_WHILE_ARRIVING_IN).exists());
    }
}
