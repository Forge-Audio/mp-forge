//! Opens Claude Code's own sign-in for the musician.
//!
//! The sign-in is Claude Code's from start to finish, as Anthropic asks of whatever runs Claude Code:
//! https://code.claude.com/docs/en/legal-and-compliance
//! It runs in a window of its own, and MP Forge only asks Claude Code whether it is signed in yet.

use crate::claude_code;
use crate::process::file_of;
use crate::sign_in_window::{ItsOwnSignIn, SignIn};

const SIGNS_IN: [&str; 2] = ["auth", "login"];
/// Has Claude Code sign in to an Anthropic Console account, which pays for what it uses, and not to a Claude plan.
const TO_A_CONSOLE_ACCOUNT: &str = "--console";
const HOW_TO_SIGN_IN_BY_HAND: &str = "You can sign in yourself: open a terminal, type  claude auth login  and press CHECK AGAIN when it is done.";

/// Which of Claude Code's own ways of signing in the musician asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Account {
    ClaudePlan,
    Console,
}

impl Account {
    fn is_asked_for_with(self) -> Vec<&'static str> {
        let which_account = match self {
            Account::ClaudePlan => None,
            Account::Console => Some(TO_A_CONSOLE_ACCOUNT),
        };
        SIGNS_IN.into_iter().chain(which_account).collect()
    }
}

/// Opens the window the musician signs in to Claude Code in.
pub fn open(account: Account) -> Result<SignIn, String> {
    let claude_code = file_of(&claude_code::program());
    let its_own = ItsOwnSignIn { program: &claude_code, started_with: &account.is_asked_for_with(), is_done: claude_code::says_it_is_signed_in };
    its_own.open().map_err(|problem| format!("Claude Code's sign-in could not be opened: {problem}. {HOW_TO_SIGN_IN_BY_HAND}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claude_plan_is_signed_in_to_unless_a_console_account_is_asked_for() {
        assert_eq!(Account::ClaudePlan.is_asked_for_with(), ["auth", "login"]);
        assert_eq!(Account::Console.is_asked_for_with(), ["auth", "login", "--console"]);
    }
}
