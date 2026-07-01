mod app;
mod board_renderer;
mod editor_screen;
mod game_screen;
mod game_selector_screen;
mod players;
mod storage;

use anyhow::anyhow;
use app::GameApp;

use crate::storage::persistence::AppState;

fn main() -> anyhow::Result<()> {
    let dirs = directories::ProjectDirs::from("", "", "Order Quest")
        .ok_or(anyhow!("Could not determine project directories"))?;

    storage::set_project_dirs(dirs);

    let options = eframe::NativeOptions::default();

    let app_state = AppState::init();

    let app = GameApp::new_with_state(app_state);

    eframe::run_native("Order Quest", options, Box::new(|_cc| Ok(Box::new(app))))?;
    Ok(())
}
