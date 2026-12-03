//! Putting Claude Code on this computer from inside MP Forge.
//!
//! It happens only when the musician asks for it, one install at a time, and it can be stopped. Claude Code is
//! fetched from Anthropic and installs itself.

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};
use workbench_engine::claude_code_setup::{Setup, Step};

use crate::one_at_a_time::{self, Turn, UnderWay};

const PROGRESS: &str = "claude-code-progress";
const BYTES_IN_A_MEGABYTE: u64 = 1_000_000;
const ALREADY_INSTALLING: &str = "Claude Code is already being installed.";

/// The install that is under way, if any, with the signal that stops it.
#[derive(Default)]
pub struct Installing(UnderWay);

/// Fetches Claude Code from Anthropic and has it install itself, telling the screen how far it has come. It
/// takes minutes, so it runs off the main thread.
#[tauri::command(async)]
pub fn install_claude_code(app: AppHandle, installing: State<Installing>) -> Result<(), String> {
    let turn = Turn::claim(&installing.0, ALREADY_INSTALLING)?;
    let kept_in = app.path().app_local_data_dir().map_err(|problem| problem.to_string())?;
    let tell_the_screen = |step| {
        let _ = app.emit(PROGRESS, said_of(step));
    };
    Setup::keeping_what_arrives_in(&kept_in).stopped_by(turn.stop.clone()).telling(tell_the_screen).install().map_err(|problem| problem.to_string())
}

#[tauri::command]
pub fn stop_installing_claude_code(installing: State<Installing>) {
    one_at_a_time::stop(&installing.0);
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
    fn the_screen_is_told_how_much_has_arrived_and_of_how_many_megabytes() {
        assert_eq!(said_of(Step::Arriving { hundredths: 42, of_bytes: 416_165_024 }), json!({ "arrived": 42, "megabytes": 416 }));
        assert_eq!(said_of(Step::Checking), json!({ "checking": true }));
        assert_eq!(said_of(Step::PuttingInPlace), json!({ "puttingInPlace": true }));
    }
}
