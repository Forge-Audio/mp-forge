//! Opens a program's own sign-in for the musician, and waits until the program says it is signed in.
//!
//! Claude Code and Codex each sign the musician in themselves. The sign-in runs in a window of its own, where
//! the musician sees what the program says and answers it themselves. MP Forge neither hears nor says anything
//! there, and never holds what the musician signs in with. All it does is ask the program, every few seconds,
//! whether it is signed in yet.

use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

use crate::stop_signal::StopSignal;

const BETWEEN_QUESTIONS: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(10 * 60);

/// A program's own sign-in: the program, what it is asked to start it, and how it is asked whether it is done.
pub(crate) struct ItsOwnSignIn<'a> {
    pub program: &'a Path,
    pub started_with: &'a [&'a str],
    pub is_done: fn() -> bool,
}

impl ItsOwnSignIn<'_> {
    /// Says why not when no window could be opened on this computer.
    pub(crate) fn open(&self) -> Result<SignIn, String> {
        show(self.program, self.started_with).map(|window| SignIn { window, is_done: self.is_done })
    }
}

/// How a wait for a sign-in ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    SignedIn,
    Stopped,
    WindowClosed,
    TookTooLong,
}

/// A sign-in the musician is in the middle of, in the program's own window.
pub struct SignIn {
    window: Window,
    is_done: fn() -> bool,
}

impl SignIn {
    /// Waits until the program says it is signed in, for as long as a sign-in can take.
    pub fn outcome_unless_stopped_by(mut self, stop: &StopSignal) -> Outcome {
        let waiting = Waiting { is_signed_in: &self.is_done, window_has_closed: &mut || self.window.has_closed(), between_questions: BETWEEN_QUESTIONS, limit: LONGEST_WAIT };
        waiting.outcome_unless_stopped_by(stop)
    }
}

/// A wait for a sign-in: how it is known to be done, how the window is known to be gone, and for how long.
struct Waiting<'a> {
    is_signed_in: &'a dyn Fn() -> bool,
    window_has_closed: &'a mut dyn FnMut() -> bool,
    between_questions: Duration,
    limit: Duration,
}

impl Waiting<'_> {
    /// A program writes down that it is signed in just before its window closes, so a window found closed is
    /// asked about once more before the sign-in is given up as not done.
    fn outcome_unless_stopped_by(self, stop: &StopSignal) -> Outcome {
        let started = Instant::now();
        loop {
            if (self.is_signed_in)() {
                return Outcome::SignedIn;
            }
            if (self.window_has_closed)() {
                return if (self.is_signed_in)() { Outcome::SignedIn } else { Outcome::WindowClosed };
            }
            if started.elapsed() > self.limit {
                return Outcome::TookTooLong;
            }
            if !stop.lets_pass(self.between_questions) {
                return Outcome::Stopped;
            }
        }
    }
}

/// The window a sign-in runs in. Only Windows lets MP Forge see when it has closed. On macOS the small script
/// the Terminal runs is kept for as long as the window may need it.
struct Window {
    shown_by: Option<Child>,
    script: Option<PathBuf>,
}

impl Window {
    fn has_closed(&mut self) -> bool {
        self.shown_by.as_mut().is_some_and(|shown_by| matches!(shown_by.try_wait(), Ok(Some(_))))
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.script.iter().for_each(|script| drop(std::fs::remove_file(script)));
    }
}

/// On Windows, the program is started in a console window of its own, which closes when the sign-in ends.
#[cfg(windows)]
fn show(program: &Path, asked: &[&str]) -> Result<Window, String> {
    let shown_by = crate::process::command_shown_for(program).args(asked).spawn().map_err(|problem| problem.to_string())?;
    Ok(Window { shown_by: Some(shown_by), script: None })
}

/// On macOS the Terminal opens a window for a script it is handed, so the program is started by a script of
/// one line.
#[cfg(target_os = "macos")]
fn show(program: &Path, asked: &[&str]) -> Result<Window, String> {
    use std::os::unix::fs::PermissionsExt;
    const TERMINAL_RUNS_FILES_ENDING: &str = "command";
    const OPENS_WITH_THE_TERMINAL: &str = "open";
    const RUN_BY_ITS_OWNER: u32 = 0o700;

    let window = Window { shown_by: None, script: Some(crate::process::temporary_file_of_its_own(TERMINAL_RUNS_FILES_ENDING)) };
    let script = window.script.as_deref().unwrap_or(program);
    let written = std::fs::write(script, script_running(program, asked)).and_then(|()| std::fs::set_permissions(script, std::fs::Permissions::from_mode(RUN_BY_ITS_OWNER)));
    written.map_err(|problem| problem.to_string())?;
    let opened = crate::process::command_for(OPENS_WITH_THE_TERMINAL).arg(script).status().map_err(|problem| problem.to_string())?;
    if opened.success() { Ok(window) } else { Err("the Terminal would not open".to_string()) }
}

/// On Linux each desktop has a terminal of its own, so the first one this computer has is used.
#[cfg(all(unix, not(target_os = "macos")))]
fn show(program: &Path, asked: &[&str]) -> Result<Window, String> {
    /// Each terminal with what it is told before the program it is to run.
    const TERMINALS: [(&str, &str); 5] = [("x-terminal-emulator", "-e"), ("gnome-terminal", "--"), ("konsole", "-e"), ("xfce4-terminal", "-x"), ("xterm", "-e")];

    let (terminal, runs_what_follows) = TERMINALS.iter().find(|(terminal, _)| crate::process::is_installed(terminal)).ok_or("no terminal was found on this computer")?;
    let opened = crate::process::command_for(terminal).arg(runs_what_follows).arg(program).args(asked).spawn();
    opened.map(|_terminal| Window { shown_by: None, script: None }).map_err(|problem| problem.to_string())
}

/// A script that becomes the program, asked what it is asked here. Every word is quoted, so a folder with a
/// space or a quote in its name is still one word to the shell.
#[cfg(target_os = "macos")]
fn script_running(program: &Path, asked: &[&str]) -> String {
    let quoted = |word: &str| format!("'{}'", word.replace('\'', "'\\''"));
    let words: Vec<String> = std::iter::once(program.to_string_lossy().as_ref()).chain(asked.iter().copied()).map(quoted).collect();
    format!("#!/bin/sh\nexec {}\n", words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const NO_TIME: Duration = Duration::from_millis(1);
    const A_LONG_TIME: Duration = Duration::from_secs(60);

    fn a_window_that_stays_open() -> bool {
        false
    }

    #[test]
    fn the_wait_ends_as_soon_as_the_program_says_it_is_signed_in() {
        let times_asked = Cell::new(0);
        let signed_in_the_third_time = || {
            times_asked.set(times_asked.get() + 1);
            times_asked.get() >= 3
        };
        let waiting = Waiting { is_signed_in: &signed_in_the_third_time, window_has_closed: &mut a_window_that_stays_open, between_questions: NO_TIME, limit: A_LONG_TIME };

        assert_eq!(waiting.outcome_unless_stopped_by(&StopSignal::default()), Outcome::SignedIn);
        assert_eq!(times_asked.get(), 3);
    }

    #[test]
    fn the_wait_ends_when_the_musician_stops_it() {
        let stop = StopSignal::default();
        stop.ask_to_stop();
        let waiting = Waiting { is_signed_in: &|| false, window_has_closed: &mut a_window_that_stays_open, between_questions: A_LONG_TIME, limit: A_LONG_TIME };

        assert_eq!(waiting.outcome_unless_stopped_by(&stop), Outcome::Stopped);
    }

    #[test]
    fn a_window_closed_before_signing_in_ends_the_wait_and_says_so() {
        let waiting = Waiting { is_signed_in: &|| false, window_has_closed: &mut || true, between_questions: A_LONG_TIME, limit: A_LONG_TIME };

        assert_eq!(waiting.outcome_unless_stopped_by(&StopSignal::default()), Outcome::WindowClosed);
    }

    #[test]
    fn a_window_that_closed_just_as_the_sign_in_was_written_down_counts_as_signed_in() {
        let times_asked = Cell::new(0);
        let written_down_by_the_second_question = || {
            times_asked.set(times_asked.get() + 1);
            times_asked.get() >= 2
        };
        let waiting = Waiting { is_signed_in: &written_down_by_the_second_question, window_has_closed: &mut || true, between_questions: A_LONG_TIME, limit: A_LONG_TIME };

        assert_eq!(waiting.outcome_unless_stopped_by(&StopSignal::default()), Outcome::SignedIn);
    }

    #[test]
    fn a_sign_in_nobody_finishes_is_given_up_after_a_while() {
        let waiting = Waiting { is_signed_in: &|| false, window_has_closed: &mut a_window_that_stays_open, between_questions: NO_TIME, limit: Duration::ZERO };

        assert_eq!(waiting.outcome_unless_stopped_by(&StopSignal::default()), Outcome::TookTooLong);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_script_the_terminal_runs_becomes_the_program_however_its_folder_is_named() {
        let script = script_running(Path::new("/Users/a musician's/.local/bin/claude"), &["auth", "login"]);

        assert_eq!(script, "#!/bin/sh\nexec '/Users/a musician'\\''s/.local/bin/claude' 'auth' 'login'\n");
    }
}
