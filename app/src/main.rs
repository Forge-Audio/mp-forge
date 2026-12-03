//! The desktop app: one window showing the workbench screen, driving the engine.
//!
//! The same program doubles as the tool server that Claude Code starts, so there is only one thing
//! to install. Started with `serve-tools`, it never opens a window. Started with `play`, it is the live
//! player for one built plugin, and with `read-clock` it watches one for the safety check, so a plugin's
//! code never runs inside the window's own process.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accounts;
mod chatgpt;
mod claude_code_setup;
mod commands;
mod key_store;
mod one_at_a_time;
mod own_sign_ins;
mod payloads;
mod picked_card;
mod player;
mod sample_player;
mod updates;
mod upload;
mod workbench;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tauri::Manager;
use tauri::path::PathResolver;
use workbench_engine::carried_sdk::CarriedSdk;
use workbench_engine::live_player::{self, PLAY_COMMAND};
use workbench_engine::sample_player::{self as sample_app_player, PLAY_SAMPLE_APP_COMMAND};
use workbench_engine::sample_smith::{self, KEEPS_STILL, SHOW_SMITH_COMMAND};
use workbench_engine::maker::{ONLINE_PLUGINS_FLAG, SERVE_TOOLS_COMMAND};
use workbench_engine::picture_clock::{self, READ_CLOCK_COMMAND};
use workbench_engine::sample_trial::{self, TRY_SAMPLE_APP_COMMAND};
use workbench_engine::plugin_tools;
use workbench_engine::sdk::Sdk;

use player::LivePlayer;
use sample_player::SamplePlayer;
use updates::Offer;
use workbench::Workbench;

const PLUGINS_FOLDER_OF_AN_INSTALLED_COPY: &str = "MP Forge";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.as_slice() {
        [command, plugin_dir, _sdk_flag, sdk_dir] if command == SERVE_TOOLS_COMMAND => serve_tools(plugin_dir, sdk_dir, false),
        [command, plugin_dir, _sdk_flag, sdk_dir, online] if command == SERVE_TOOLS_COMMAND && online == ONLINE_PLUGINS_FLAG => serve_tools(plugin_dir, sdk_dir, true),
        [command, plugin_library] if command == PLAY_COMMAND => play(plugin_library),
        [command, app_dir] if command == PLAY_SAMPLE_APP_COMMAND => play_sample_app(app_dir),
        [command] if command == SHOW_SMITH_COMMAND => show_smith_on_sample(false),
        [command, still] if command == SHOW_SMITH_COMMAND && still == KEEPS_STILL => show_smith_on_sample(true),
        [command, plugin_library, control] if command == READ_CLOCK_COMMAND => read_clock(plugin_library, control),
        [command, app_dir, touches_file, picture_file] if command == TRY_SAMPLE_APP_COMMAND => try_sample_app(app_dir, touches_file, picture_file),
        _ => open_window(),
    }
}

/// The blacksmith shown on the MPC Sample is the one the window shows over a plugin's view.
fn show_smith_on_sample(keeps_still: bool) -> ExitCode {
    match sample_smith::show_on_standard_io(include_bytes!("../ui/blacksmith.png"), keeps_still) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// Standard output carries only the player's answers here, so nothing else may print to it.
fn play(plugin_library: &str) -> ExitCode {
    match live_player::play_on_standard_io(Path::new(plugin_library)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// Standard output carries only what the Sample app shows here, so why it could not be played goes to the other.
fn play_sample_app(app_dir: &str) -> ExitCode {
    match sample_app_player::play_on_standard_io(Path::new(app_dir)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

/// Plays a built Sample app with nobody at it and prints how it stood up to that, for the safety check.
fn try_sample_app(app_dir: &str, touches_file: &str, picture_file: &str) -> ExitCode {
    match sample_trial::hold_and_print(Path::new(app_dir), Path::new(touches_file), Path::new(picture_file)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(explanation) => {
            eprintln!("{explanation}");
            ExitCode::FAILURE
        }
    }
}

/// Runs a built plugin in silence and prints how one of its controls turned by itself, for the safety check.
fn read_clock(plugin_library: &str, control: &str) -> ExitCode {
    match picture_clock::print_watched(Path::new(plugin_library), control) {
        Ok(()) => ExitCode::SUCCESS,
        Err(explanation) => {
            eprintln!("{explanation}");
            ExitCode::FAILURE
        }
    }
}

/// Standard output carries only protocol messages here, so nothing else may print to it.
fn serve_tools(plugin_dir: &str, sdk_dir: &str, online_plugins: bool) -> ExitCode {
    let served = Sdk::at(sdk_dir).map_err(|not_found| not_found.to_string()).and_then(|sdk| {
        plugin_tools::serve_on_standard_io(&sdk, Path::new(plugin_dir), online_plugins).map_err(|error| error.to_string())
    });
    match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(explanation) => {
            eprintln!("{explanation}");
            ExitCode::FAILURE
        }
    }
}

/// The workbench of this copy of MP Forge. An installed copy carries Akai's SDK with it. A copy run from its
/// source folder uses the SDK fetched there.
fn workbench_of<R: tauri::Runtime>(paths: &PathResolver<R>) -> tauri::Result<Workbench> {
    let carried = paths.resource_dir().ok().and_then(|installed_files| CarriedSdk::among(&installed_files));
    let workbench = match carried {
        Some(sdk) => Workbench::installed(sdk.unpacked_in(&paths.app_local_data_dir()?), plugins_folder_of_an_installed_copy(paths)?),
        None => Workbench::at_home(),
    };
    Ok(workbench.remembering_places_in(&paths.app_config_dir()?))
}

/// Among the musician's music, where they would look for it. A computer with no such folder keeps the plugins
/// with MP Forge's own things.
fn plugins_folder_of_an_installed_copy<R: tauri::Runtime>(paths: &PathResolver<R>) -> tauri::Result<PathBuf> {
    let music = paths.audio_dir().or_else(|_no_music_folder| paths.app_local_data_dir())?;
    Ok(music.join(PLUGINS_FOLDER_OF_AN_INSTALLED_COPY))
}

/// A folder that cannot be made, such as one on a drive that is not plugged in, is shown as missing in Settings.
fn make_sure_the_plugins_have_a_folder(workbench: &Workbench) {
    let _ = fs::create_dir_all(workbench.plugins_dir());
}

fn open_window() -> ExitCode {
    let started = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let workbench = workbench_of(app.path())?;
            make_sure_the_plugins_have_a_folder(&workbench);
            app.manage(workbench);
            Ok(())
        })
        .manage(LivePlayer::default())
        .manage(SamplePlayer::default())
        .manage(picked_card::PickedCard::default())
        .manage(Offer::default())
        .manage(claude_code_setup::Installing::default())
        .manage(own_sign_ins::SigningIn::default())
        .invoke_handler(tauri::generate_handler![
            commands::library,
            commands::open_plugin,
            commands::add_sample,
            commands::remove_sample,
            commands::start_plugin,
            commands::change_plugin,
            commands::architect_questions,
            commands::roll_the_dice,
            commands::lucky_find,
            commands::open_mpc_catalog,
            commands::remix_readme,
            commands::remix_screenshot,
            commands::check_plugin,
            commands::preview_plugin,
            commands::picture_image,
            commands::skin_image,
            commands::add_attachment,
            commands::stop_work,
            commands::conversation,
            commands::keep_conversation,
            commands::versions,
            commands::go_to_version,
            commands::forget_version,
            commands::fold_old_versions,
            commands::send_to_mpc,
            commands::clipboard_words,
            commands::this_copy,
            updates::newest_version,
            updates::install_update,
            updates::open_download_page,
            accounts::ai_accounts,
            accounts::claude_code_standing,
            claude_code_setup::install_claude_code,
            claude_code_setup::stop_installing_claude_code,
            own_sign_ins::sign_in_to_claude_code,
            own_sign_ins::sign_in_to_codex,
            own_sign_ins::stop_own_sign_in,
            accounts::keep_key,
            accounts::forget_key,
            accounts::mpc_password_is_kept,
            accounts::web_search_account,
            accounts::models_offered,
            accounts::sign_in_with_browser,
            accounts::stop_signing_in,
            accounts::open_chatgpt_usage,
            commands::rename_plugin,
            commands::plugins_folder,
            commands::show_plugins_folder,
            commands::choose_plugins_folder,
            commands::choose_test_sound,
            commands::keep_plugins_in,
            commands::delete_plugin,
            commands::export_plugin,
            commands::open_mpc_listing_state,
            commands::list_on_open_mpc,
            commands::allow_online_plugins,
            commands::guide_state,
            commands::make_guide,
            commands::choose_plugin_to_import,
            commands::import_plugin,
            commands::import_from_open_mpc,
            commands::open_mpc_source_holds_a_project,
            commands::sample_app_start,
            commands::sample_app_pick_sound,
            commands::sample_app_tell,
            commands::sample_app_shown,
            commands::sample_app_stop,
            commands::sample_smith_start,
            commands::make_link_for_mpc_sample,
            commands::choose_card_for_sample_app,
            commands::put_sample_app_on_card,
            commands::six_knobs,
            commands::choose_six_knobs,
            commands::put_effect_on_card,
            commands::plugins_a_file_is_a_copy_of,
            commands::changes_brought_back,
            commands::changed_lines,
            commands::take_changes,
            commands::put_sounds_back,
            commands::add_comment,
            commands::mark_comment,
            commands::delete_comment,
            commands::send_sample_app_by_link,
            commands::begin_editing,
            commands::keep_look,
            commands::add_artwork,
            commands::art_size,
            commands::layer_image,
            commands::page_art_image,
            commands::font_names,
            commands::attachment_image,
            commands::player_start,
            commands::player_tell,
            commands::what_is_needed,
            commands::fetch_what_is_missing,
            commands::player_stop,
        ])
        .run(tauri::generate_context!());
    match started {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("The app could not start: {error}");
            ExitCode::FAILURE
        }
    }
}
