//! Where programs are looked for by name.
//!
//! An app opened from the desktop, and not from a terminal, is only told of the system's own folders, so a
//! program the musician installed themselves, such as `claude`, would not be found. Two more kinds of folder
//! are looked in after those. On macOS and Linux, the folders the musician's own shell looks in. On every
//! system, the folders installers put programs in without telling the system of it: Claude Code's own
//! installer is one of those, and says so: https://code.claude.com/docs/en/troubleshoot-install
//!
//! A folder is only a place to look. Whether a program is in it is asked each time, so one installed while
//! MP Forge is open is found without opening MP Forge again.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

use crate::process::run_with_time_limit;

/// Has the musician's own shell say which folders it looks for programs in, between marks nothing else prints.
const SHELL_SAYS_ITS_FOLDERS: [&str; 2] = ["-ilc", "printf '<<folders:%s>>' \"$PATH\""];
const FOLDERS_ARE_SAID_BETWEEN: (&str, &str) = ("<<folders:", ">>");
const LONGEST_WAIT_FOR_THE_SHELL: Duration = Duration::from_secs(5);

/// A folder an installer puts programs in: the variable that names where it starts, and the way down from there.
struct InstallersFolder {
    system: &'static str,
    starts_at: &'static str,
    then: &'static [&'static str],
}

/// Claude Code's own installer, npm, WinGet and Codex's own installer each have a folder of their own on
/// Windows. The last is where Windows keeps PowerShell, which Claude Code asks for when the computer has no Git
/// for Windows.
const INSTALLERS_FOLDERS: [InstallersFolder; 7] = [
    InstallersFolder { system: "windows", starts_at: "USERPROFILE", then: &[".local", "bin"] },
    InstallersFolder { system: "windows", starts_at: "APPDATA", then: &["npm"] },
    InstallersFolder { system: "windows", starts_at: "LOCALAPPDATA", then: &["Microsoft", "WinGet", "Links"] },
    InstallersFolder { system: "windows", starts_at: "LOCALAPPDATA", then: &["Programs", "OpenAI", "Codex", "bin"] },
    InstallersFolder { system: "windows", starts_at: "SystemRoot", then: &["System32", "WindowsPowerShell", "v1.0"] },
    InstallersFolder { system: "macos", starts_at: "HOME", then: &[".local", "bin"] },
    InstallersFolder { system: "linux", starts_at: "HOME", then: &[".local", "bin"] },
];

impl InstallersFolder {
    fn under(&self, starts_at: OsString) -> PathBuf {
        self.then.iter().fold(PathBuf::from(starts_at), |folder, next| folder.join(next))
    }
}

/// Every folder programs are looked for in, written the way the system writes its own list of them. Which
/// folders these are is worked out once: asking the shell takes a moment.
pub(crate) fn searched() -> &'static OsString {
    static SEARCHED: OnceLock<OsString> = OnceLock::new();
    SEARCHED.get_or_init(|| {
        let told_of = env::var_os("PATH").unwrap_or_default();
        let of_the_shell = if cfg!(unix) { folders_the_shell_looks_in() } else { None }.unwrap_or_default();
        let of_installers = folders_installers_use(env::consts::OS, &|variable| env::var_os(variable));
        let every_folder = env::split_paths(&told_of).chain(env::split_paths(&of_the_shell)).chain(of_installers);
        as_one_list(every_folder).unwrap_or(told_of)
    })
}

/// None when a folder's name cannot be written in such a list.
fn as_one_list(folders: impl Iterator<Item = PathBuf>) -> Option<OsString> {
    env::join_paths(folders).ok()
}

/// The folders installers use on this kind of system. One whose start the computer does not name is left out.
fn folders_installers_use(system: &str, named: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let on_this_system = INSTALLERS_FOLDERS.iter().filter(|folder| folder.system == system);
    on_this_system.filter_map(|folder| named(folder.starts_at).map(|starts_at| folder.under(starts_at))).collect()
}

fn folders_the_shell_looks_in() -> Option<OsString> {
    let mut shell = Command::new(env::var_os("SHELL")?);
    shell.args(SHELL_SAYS_ITS_FOLDERS);
    let said = run_with_time_limit(&mut shell, LONGEST_WAIT_FOR_THE_SHELL).ok()?.output;
    folders_said_in(&said).map(OsString::from)
}

/// A shell prints greetings and warnings of its own as it starts, so only what stands between the marks is taken.
fn folders_said_in(said: &str) -> Option<&str> {
    let (opening, closing) = FOLDERS_ARE_SAID_BETWEEN;
    let (_, after_the_opening) = said.split_once(opening)?;
    let (folders, _) = after_the_opening.split_once(closing)?;
    Some(folders).filter(|folders| !folders.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named_on_a_windows_computer(variable: &str) -> Option<OsString> {
        let folder = match variable {
            "USERPROFILE" => "home",
            "APPDATA" => "roaming",
            "LOCALAPPDATA" => "local",
            "SystemRoot" => "windows",
            _ => return None,
        };
        Some(OsString::from(folder))
    }

    fn down_from(start: &str, then: &[&str]) -> PathBuf {
        then.iter().fold(PathBuf::from(start), |folder, next| folder.join(next))
    }

    #[test]
    fn on_windows_the_folders_of_claude_codes_installer_of_npm_of_winget_of_codexs_installer_and_of_powershell_are_looked_in() {
        let folders = folders_installers_use("windows", &named_on_a_windows_computer);

        assert_eq!(folders, [
            down_from("home", &[".local", "bin"]),
            down_from("roaming", &["npm"]),
            down_from("local", &["Microsoft", "WinGet", "Links"]),
            down_from("local", &["Programs", "OpenAI", "Codex", "bin"]),
            down_from("windows", &["System32", "WindowsPowerShell", "v1.0"]),
        ]);
    }

    #[test]
    fn on_macos_and_linux_the_folder_of_claude_codes_installer_is_looked_in() {
        let named = |variable: &str| (variable == "HOME").then(|| OsString::from("home"));

        assert_eq!(folders_installers_use("macos", &named), [down_from("home", &[".local", "bin"])]);
        assert_eq!(folders_installers_use("linux", &named), [down_from("home", &[".local", "bin"])]);
    }

    #[test]
    fn a_folder_whose_start_the_computer_does_not_name_is_left_out_and_so_is_a_system_nobody_knows() {
        let names_only_the_home = |variable: &str| (variable == "USERPROFILE").then(|| OsString::from("home"));

        assert_eq!(folders_installers_use("windows", &names_only_the_home), [down_from("home", &[".local", "bin"])]);
        assert!(folders_installers_use("some other system", &named_on_a_windows_computer).is_empty());
    }

    #[test]
    fn folders_are_looked_in_in_the_order_they_are_given() {
        let folders = ["told-of", "of-the-shell", "of-an-installer"].map(PathBuf::from);

        let listed = as_one_list(folders.iter().cloned()).unwrap();

        assert_eq!(env::split_paths(&listed).collect::<Vec<_>>(), folders);
    }

    #[test]
    fn the_folders_installers_use_on_this_computer_are_among_those_looked_in() {
        let of_installers = folders_installers_use(env::consts::OS, &|variable| env::var_os(variable));

        assert!(of_installers.iter().all(|of_an_installer| env::split_paths(searched()).any(|folder| &folder == of_an_installer)));
    }

    #[test]
    fn the_shells_folders_are_read_from_between_the_marks_whatever_else_it_prints() {
        assert_eq!(folders_said_in("Welcome back!\n<<folders:/usr/bin:/opt/homebrew/bin>>\nbye"), Some("/usr/bin:/opt/homebrew/bin"));
        assert_eq!(folders_said_in("no marks here"), None);
        assert_eq!(folders_said_in("<<folders:>>"), None);
    }

    /// Not every computer that runs these tests has a shell of the musician's: one that builds them unattended
    /// may have none. Where there is one, what it says is among the folders looked in.
    #[cfg(unix)]
    #[test]
    fn where_this_computer_has_a_shell_its_folders_are_looked_in() {
        let Some(of_the_shell) = folders_the_shell_looks_in() else { return };

        assert!(env::split_paths(&of_the_shell).all(|of_the_shell| env::split_paths(searched()).any(|folder| folder == of_the_shell)));
    }
}
