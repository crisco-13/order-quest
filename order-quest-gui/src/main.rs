mod app;
mod board_renderer;
mod editor_screen;
mod game_screen;
mod game_selector_screen;
mod players;
mod storage;

use anyhow::anyhow;
use app::GameApp;

use crate::storage::{get_project_dirs, persistence::AppState};

fn main() -> anyhow::Result<()> {
    let dirs = directories::ProjectDirs::from("", "", "Order Quest")
        .ok_or(anyhow!("Could not determine project directories"))?;

    storage::set_project_dirs(dirs);

    let data_dir = get_project_dirs().data_dir();
    if !data_dir.exists() {
        std::fs::create_dir_all(data_dir)?;
    }

    let config_dir = get_project_dirs().config_dir();
    if !config_dir.exists() {
        std::fs::create_dir_all(config_dir)?;
    }

    let options = eframe::NativeOptions::default();

    let rules_files_dir = data_dir.join("rules");
    if !rules_files_dir.exists() {
        std::fs::create_dir_all(rules_files_dir)?;
    }

    let posets_files_dir = data_dir.join("posets");
    if !posets_files_dir.exists() {
        std::fs::create_dir_all(posets_files_dir)?;
    }

    let boards_files_dir = data_dir.join("boards");
    if !boards_files_dir.exists() {
        std::fs::create_dir_all(boards_files_dir)?;
    }

    let app_state = AppState::init();

    let app = GameApp::new_with_state(app_state);

    eframe::run_native("Order Quest", options, Box::new(|_cc| Ok(Box::new(app))))?;
    Ok(())
}
