//! Setting up Claude Code from inside MP Forge: putting it on this computer, and opening its own sign-in.
//!
//! Either happens only when the musician asks for it, one at a time, and either can be stopped. Claude Code is
//! fetched from Anthropic and installs itself. Signing in is done in Claude Code's own window: MP Forge is only
//! told how it ended.

use std::sync::Mutex;

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};
use workbench_engine::claude_code_setup::{Setup, Step};
use workbench_engine::claude_code_sign_in::{Account, Outcome, SignIn};
use workbench_engine::stop_signal::StopSignal;

const PROGRESS: &str = "claude-code-progress";
const BYTES_IN_A_MEGABYTE: u64 = 1_000_000;
/// The word the screen asks for an Anthropic Console account by. Anything else is a Claude plan.
const CONSOLE_ACCOUNT: &str = "console";
const ALREADY_INSTALLING: &str = "Claude Code is already being installed.";
const ALREADY_SIGNING_IN: &str = "Claude Code's sign-in is already open.";

/// What is under way of setting Claude Code up, each with the signal that stops it.
#[derive(Default)]
pub struct SettingUp {
    installing: UnderWay,
    signing_in: UnderWay,
}

type UnderWay = Mutex<Option<StopSignal>>;

/// One piece of setting up, for as long as this is held. Nothing else of its kind starts meanwhile.
struct Turn<'a> {
    of: &'a UnderWay,
    stop: StopSignal,
}

impl<'a> Turn<'a> {
    fn claim(of: &'a UnderWay, why_not: &str) -> Result<Self, String> {
        let mut under_way = held(of);
        if under_way.is_some() {
            return Err(why_not.to_string());
        }
        let stop = StopSignal::default();
        *under_way = Some(stop.clone());
        Ok(Self { of, stop })
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        *held(self.of) = None;
    }
}

fn held(under_way: &UnderWay) -> std::sync::MutexGuard<'_, Option<StopSignal>> {
    under_way.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn stop(under_way: &UnderWay) {
    held(under_way).iter().for_each(StopSignal::ask_to_stop);
}

/// Fetches Claude Code from Anthropic and has it install itself, telling the screen how far it has come. It
/// takes minutes, so it runs off the main thread.
#[tauri::command(async)]
pub fn install_claude_code(app: AppHandle, setting_up: State<SettingUp>) -> Result<(), String> {
    let turn = Turn::claim(&setting_up.installing, ALREADY_INSTALLING)?;
    let kept_in = app.path().app_local_data_dir().map_err(|problem| problem.to_string())?;
    let tell_the_screen = |step| {
        let _ = app.emit(PROGRESS, said_of(step));
    };
    Setup::keeping_what_arrives_in(&kept_in).stopped_by(turn.stop.clone()).telling(tell_the_screen).install().map_err(|problem| problem.to_string())
}

/// Opens Claude Code's own sign-in and waits for the musician to finish it there. Says how it ended.
#[tauri::command(async)]
pub fn sign_in_to_claude_code(account: String, setting_up: State<SettingUp>) -> Result<&'static str, String> {
    let turn = Turn::claim(&setting_up.signing_in, ALREADY_SIGNING_IN)?;
    let sign_in = SignIn::open(account_called(&account))?;
    Ok(word_for(sign_in.outcome_unless_stopped_by(&turn.stop)))
}

#[tauri::command]
pub fn stop_setting_up_claude_code(setting_up: State<SettingUp>) {
    stop(&setting_up.installing);
    stop(&setting_up.signing_in);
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

fn said_of(step: Step) -> Value {
    match step {
        Step::Arriving { hundredths, of_bytes } => json!({ "arrived": hundredths, "megabytes": of_bytes / BYTES_IN_A_MEGABYTE }),
        Step::Checking => json!({ "checking": true }),
        Step::PuttingInPlace => json!({ "puttingInPlace": true }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_of_a_kind_is_under_way_at_a_time_and_the_next_may_start_once_it_ends() {
        let installing = UnderWay::default();
        let first = Turn::claim(&installing, ALREADY_INSTALLING).unwrap();

        assert!(Turn::claim(&installing, ALREADY_INSTALLING).is_err_and(|why| why == ALREADY_INSTALLING));
        drop(first);

        assert!(Turn::claim(&installing, ALREADY_INSTALLING).is_ok());
    }

    #[test]
    fn what_is_under_way_hears_that_it_is_to_stop_and_stopping_nothing_does_nothing() {
        let signing_in = UnderWay::default();
        stop(&signing_in);
        let turn = Turn::claim(&signing_in, ALREADY_SIGNING_IN).unwrap();

        assert!(!turn.stop.is_asked());
        stop(&signing_in);

        assert!(turn.stop.is_asked());
    }

    #[test]
    fn the_screen_is_told_how_much_has_arrived_and_of_how_many_megabytes() {
        assert_eq!(said_of(Step::Arriving { hundredths: 42, of_bytes: 416_165_024 }), json!({ "arrived": 42, "megabytes": 416 }));
        assert_eq!(said_of(Step::Checking), json!({ "checking": true }));
        assert_eq!(said_of(Step::PuttingInPlace), json!({ "puttingInPlace": true }));
    }

    #[test]
    fn a_claude_plan_is_signed_in_to_unless_the_screen_asks_for_a_console_account() {
        assert_eq!(account_called("console"), Account::Console);
        assert_eq!(account_called("claude"), Account::ClaudePlan);
        assert_eq!(account_called(""), Account::ClaudePlan);
    }
}
