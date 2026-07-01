use std::{path::Path, sync::OnceLock};

use serde::{Serialize, de::DeserializeOwned};

static PROJECT_DIRS: OnceLock<directories::ProjectDirs> = OnceLock::new();

pub fn get_project_dirs() -> &'static directories::ProjectDirs {
    PROJECT_DIRS
        .get()
        .expect("project directories should be already be initialized")
}

pub fn set_project_dirs(dirs: directories::ProjectDirs) {
    PROJECT_DIRS
        .set(dirs)
        .expect("project directories should be initialized only once");
}

pub fn save<T, P>(value: &T, path: P) -> anyhow::Result<()>
where
    T: Serialize,
    P: AsRef<Path>,
{
    let pretty = ron::ser::PrettyConfig::default();
    let contents = ron::ser::to_string_pretty(value, pretty)?;
    std::fs::write(path, contents)?;
    Ok(())
}

pub fn load<T, P>(path: P) -> anyhow::Result<T>
where
    T: DeserializeOwned,
    P: AsRef<Path>,
{
    let contents = std::fs::read_to_string(path)?;
    Ok(ron::from_str(&contents)?)
}

pub mod contents;

pub mod persistence {
    use std::path::PathBuf;

    use poset_game::game::rules::PlayerRole;
    use serde::Deserialize;

    use crate::{
        board_renderer::poset_layout::WithLayout, game_screen::RulesConfig,
        game_selector_screen::BoardGenerator, storage::contents::FileName,
    };

    use super::*;

    #[derive(Default, Clone, Serialize, Deserialize)]
    pub struct AppState {
        pub last_rules_name: Option<FileName>,
        pub last_board_generator: BoardGenerator,
        pub last_player_roles: [PlayerRole; 2],
        pub recent_files: Vec<PathBuf>,
        pub favorite_boards: Vec<PathBuf>,
    }

    impl AppState {
        pub fn init() -> Self {
            match load(Self::get_file_path()) {
                Ok(state) => state,
                Err(e) => {
                    if let Some(io_err) = e.downcast_ref::<std::io::Error>() {
                        if io_err.kind() != std::io::ErrorKind::NotFound {
                            eprintln!("Failed to load app state: {e}");
                        }
                    } else {
                        eprintln!("Failed to load app state: {e}");
                    }
                    Self::default()
                }
            }
        }
        fn get_file_path() -> PathBuf {
            get_project_dirs().config_dir().join("app_state.ron")
        }

        pub fn save(&self) -> anyhow::Result<()> {
            let path = Self::get_file_path();
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            save(self, path)
        }

        pub fn rules_from_generator(&self) -> WithLayout<RulesConfig> {
            let board = self.last_board_generator.generate();
            WithLayout {
                data: RulesConfig {
                    board: board.data,
                    first_player_role: self.last_player_roles[0],
                    second_player_role: self.last_player_roles[1],
                },
                poset_layout: board.poset_layout,
            }
        }
    }

    impl From<AppState> for WithLayout<RulesConfig> {
        fn from(app: AppState) -> Self {
            let rules: WithLayout<RulesConfig> = if let Some(filename) = &app.last_rules_name {
                WithLayout::<RulesConfig>::load_from_filename(filename)
                    .unwrap_or(app.rules_from_generator())
            } else {
                app.rules_from_generator()
            };

            rules
        }
    }
}
