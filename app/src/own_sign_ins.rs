//! Signing in to Claude Code and to Codex, each through its own sign-in.
//!
//! The program's sign-in opens in a window of its own, where the musician signs in themselves. MP Forge is only
//! told how it ended. One such window is open at a time, and the wait for it can be stopped.

use tauri::State;
use workbench_engine::claude_code_sign_in::{self, Account};
use workbench_engine::codex;
use workbench_engine::sign_in_window::{Outcome, SignIn};

use crate::one_at_a_time::{self, Turn, UnderWay};

/// The word the screen asks for an Anthropic Console account by. Anything else is a Claude plan.
const CONSOLE_ACCOUNT: &str = "console";
const ALREADY_SIGNING_IN: &str = "A sign-in window is already open.";

/// The sign-in the musician is in the middle of, if any, with the signal that stops the wait for it.
#[derive(Default)]
pub struct SigningIn(UnderWay);

/// Opens Claude Code's own sign-in and waits for the musician to finish it there. Says how it ended.
#[tauri::command(async)]
pub fn sign_in_to_claude_code(account: String, signing_in: State<SigningIn>) -> Result<&'static str, String> {
    how_it_ended(&signing_in, || claude_code_sign_in::open(account_called(&account)))
}

/// Opens Codex's own sign-in and waits for the musician to finish it there. Says how it ended.
#[tauri::command(async)]
pub fn sign_in_to_codex(signing_in: State<SigningIn>) -> Result<&'static str, String> {
    how_it_ended(&signing_in, codex::open_sign_in)
}

#[tauri::command]
pub fn stop_own_sign_in(signing_in: State<SigningIn>) {
    one_at_a_time::stop(&signing_in.0);
}

fn how_it_ended(signing_in: &SigningIn, open: impl FnOnce() -> Result<SignIn, String>) -> Result<&'static str, String> {
    let turn = Turn::claim(&signing_in.0, ALREADY_SIGNING_IN)?;
    Ok(word_for(open()?.outcome_unless_stopped_by(&turn.stop)))
}

fn account_called(word: &str) -> Account {
    if word == CONSOLE_ACCOUNT { Account::Console } else { Account::ClaudePlan }
}

fn word_for(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::SignedIn => "signed-in",
        Outcome::Stopped => "stopped",
        Outcome::WindowClosed => "window-closed",
        Outcome::TookTooLong => "took-too-long",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claude_plan_is_signed_in_to_unless_the_screen_asks_for_a_console_account() {
        assert_eq!(account_called("console"), Account::Console);
        assert_eq!(account_called("claude"), Account::ClaudePlan);
        assert_eq!(account_called(""), Account::ClaudePlan);
    }

    #[test]
    fn a_second_sign_in_is_refused_while_one_is_open_and_no_window_is_opened_for_it() {
        let signing_in = SigningIn::default();
        let _open_already = Turn::claim(&signing_in.0, ALREADY_SIGNING_IN).unwrap();

        let second = how_it_ended(&signing_in, || unreachable!("no window is opened for a sign-in that is refused"));

        assert_eq!(second, Err(ALREADY_SIGNING_IN.to_string()));
    }

    #[test]
    fn a_window_that_could_not_be_opened_is_said_and_the_next_sign_in_may_start() {
        let signing_in = SigningIn::default();

        let first = how_it_ended(&signing_in, || Err("no terminal was found".to_string()));

        assert_eq!(first, Err("no terminal was found".to_string()));
        assert!(Turn::claim(&signing_in.0, ALREADY_SIGNING_IN).is_ok());
    }

    #[test]
    fn the_screen_is_told_each_way_a_sign_in_ends_by_a_word_of_its_own() {
        let words = [Outcome::SignedIn, Outcome::Stopped, Outcome::WindowClosed, Outcome::TookTooLong].map(word_for);

        assert_eq!(words, ["signed-in", "stopped", "window-closed", "took-too-long"]);
    }
}
