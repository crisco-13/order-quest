use poset_game::{
    examples::{hex, mnk},
    game::rules::{PlayerId, PlayerRole},
};
use serde::{Deserialize, Serialize};

use crate::{
    board_renderer::poset_layout::{PosetLayout, WithLayout},
    game_screen::{BoardConfig, EvaluatorConfig, RulesConfig},
    players::show_player_role_combobox,
    storage::contents::{
        self, ContentLevel, ContentName, Description, LoadedContent, SaveLoadMenu, Tag,
    },
    theme,
};

#[derive(Clone)]
pub enum BoardSource {
    Generated(BoardGenerator),
    Loaded {
        board: WithLayout<BoardConfig>,
        board_name: ContentName,
        description: Option<Description>,
        tags: Vec<Tag>,
    },
}

#[derive(Clone)]
pub enum RulesSource {
    Loaded {
        rules: WithLayout<RulesConfig>,
        ruleset_name: ContentName,
        description: Option<Description>,
        tags: Vec<Tag>,
    },
    Composed {
        board: BoardSource,
        first_player_role: PlayerRole,
        second_player_role: PlayerRole,
    },
}

impl RulesSource {
    pub fn construct_ruleset_metadata(&self) -> contents::Metadata {
        match self {
            RulesSource::Loaded {
                ruleset_name,
                description,
                tags,
                ..
            } => contents::Metadata {
                name: ruleset_name.to_owned(),
                description: description.to_owned(),
                tags: tags.to_owned(),
            },
            RulesSource::Composed { board, .. } => match board {
                BoardSource::Generated(board_generator) => contents::Metadata {
                    name: board_generator.content_name(),
                    description: Some(board_generator.description()),
                    tags: board_generator.tags(),
                },
                BoardSource::Loaded {
                    board_name,
                    description,
                    tags,
                    ..
                } => contents::Metadata {
                    name: board_name.to_owned(),
                    description: description.to_owned(),
                    tags: tags.to_owned(),
                },
            },
        }
    }

    fn new_from_board_source(board: BoardSource) -> Self {
        Self::Composed {
            board,
            first_player_role: PlayerRole::default(),
            second_player_role: PlayerRole::default(),
        }
    }

    fn set_board_source(&mut self, board_source: BoardSource) {
        match self {
            RulesSource::Loaded { .. } => {
                *self = Self::new_from_board_source(board_source);
            }
            RulesSource::Composed { board, .. } => {
                *board = board_source;
            }
        }
    }
}

impl Default for RulesSource {
    fn default() -> Self {
        Self::Composed {
            board: BoardSource::Generated(BoardGenerator::default()),
            first_player_role: PlayerRole::default(),
            second_player_role: PlayerRole::default(),
        }
    }
}

impl From<RulesSource> for WithLayout<RulesConfig> {
    fn from(source: RulesSource) -> Self {
        match source {
            RulesSource::Loaded { rules, .. } => rules,
            RulesSource::Composed {
                board,
                first_player_role,
                second_player_role,
            } => {
                let board = match board {
                    BoardSource::Generated(board_generator) => board_generator.generate(),
                    BoardSource::Loaded { board, .. } => board,
                };
                WithLayout {
                    data: RulesConfig {
                        board: board.data,
                        first_player_role,
                        second_player_role,
                    },
                    poset_layout: board.poset_layout,
                }
            }
        }
    }
}

#[derive(Default, Clone)]
pub struct GameSelectorState {
    pub rules_source: RulesSource,
    pub save_load_menu: SaveLoadMenu,
    pub last_error: Option<String>,
}

impl GameSelectorState {
    pub fn new() -> Self {
        Self {
            save_load_menu: SaveLoadMenu::new("selector"),
            ..Default::default()
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.set_max_width(420.0);

        self.show_board_generator_selection(ui);
        self.show_load_menu(ui);
        ui.add_space(theme::spacing::SPACING_MD);
        self.show_source_info(ui);
        ui.add_space(theme::spacing::SPACING_MD);

        egui::Frame::group(ui.style()).show(ui, |ui| match &mut self.rules_source {
            RulesSource::Loaded { .. } => {}
            RulesSource::Composed {
                board,
                first_player_role,
                second_player_role,
            } => {
                match board {
                    BoardSource::Generated(board_generator) => match board_generator {
                        BoardGenerator::MnkStrong { m, n, k, gravity } => {
                            egui::Grid::new("mnk_params").num_columns(2).show(ui, |ui| {
                                ui.label("Width (m):");
                                ui.add(egui::DragValue::new(m).range(2..=25));
                                ui.end_row();

                                ui.label("Height (n):");
                                ui.add(egui::DragValue::new(n).range(2..=25));
                                ui.end_row();

                                let max_k = *m.min(n);
                                ui.label("Line length (k):");
                                ui.add(egui::DragValue::new(k).range(2..=max_k));
                                ui.end_row();

                                ui.label("Gravity:");
                                ui.checkbox(gravity, "");
                                ui.end_row();
                            });
                        }
                        BoardGenerator::Hex { size } => {
                            ui.horizontal(|ui| {
                                ui.label("Board size:");
                                ui.add(egui::DragValue::new(size).range(3..=25));
                            });
                        }
                    },
                    BoardSource::Loaded { .. } => {}
                }

                ui.add_space(theme::spacing::SPACING_SM);
                ui.columns(2, |cols| {
                    show_player_role_combobox(
                        &mut cols[0],
                        PlayerId::first_id(),
                        first_player_role,
                    );
                    show_player_role_combobox(
                        &mut cols[1],
                        PlayerId::second_id(),
                        second_player_role,
                    );
                });
            }
        });
    }

    fn show_board_generator_selection(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Choose generator", |ui| {
            if ui.button("(m,n,k)-board").clicked()
                && !matches!(
                    self.rules_source,
                    RulesSource::Composed {
                        board: BoardSource::Generated(BoardGenerator::MnkStrong { .. }),
                        ..
                    }
                )
            {
                let board = BoardSource::Generated(BoardGenerator::default_connect_four());
                self.rules_source.set_board_source(board);
            };
            if ui.button("Hex board").clicked()
                && !matches!(
                    self.rules_source,
                    RulesSource::Composed {
                        board: BoardSource::Generated(BoardGenerator::Hex { .. }),
                        ..
                    }
                )
            {
                let board = BoardSource::Generated(BoardGenerator::default_hex());
                self.rules_source.set_board_source(board);
            };
        });
    }

    fn show_load_menu(&mut self, ui: &mut egui::Ui) {
        let content_levels = [ContentLevel::Board, ContentLevel::Rules];
        if let Some(request) = self.save_load_menu.show(ui, &content_levels, false, true) {
            match request {
                crate::storage::contents::DialogRequest::Save { .. } => {
                    unreachable!()
                }
                crate::storage::contents::DialogRequest::Load {
                    file_type,
                    filename,
                } => match file_type.load_content(&filename) {
                    Ok(content) => {
                        if let Err(e) = self.apply_load(content) {
                            self.last_error = Some(e.to_string());
                        }
                    }
                    Err(e) => {
                        self.last_error = Some(e.to_string());
                    }
                },
            }
        }
    }

    fn show_source_info(&mut self, ui: &mut egui::Ui) {
        let metadata = self.rules_source.construct_ruleset_metadata();

        let source_label = match &self.rules_source {
            RulesSource::Loaded { .. } => "Rules loaded",
            RulesSource::Composed { board, .. } => match board {
                BoardSource::Generated(_) => "Generating board",
                BoardSource::Loaded { .. } => "Board loaded",
            },
        };

        ui.heading(format!("{}: {}", source_label, metadata.name));

        if let Some(description) = metadata.description {
            let job = egui::text::LayoutJob::single_section(
                description.to_string(),
                egui::TextFormat::default(),
            );
            ui.label(job);
        }

        let tags = metadata.tags;
        if !tags.is_empty() {
            let mut tags_text = String::from("tags: ");
            for tag in &tags[..tags.len() - 1] {
                tags_text.push_str(&format!("{tag}, "));
            }
            tags_text.push_str(&format!("{}", tags.last().unwrap()));

            let job = egui::text::LayoutJob::simple_singleline(
                tags_text,
                egui::FontId::default(),
                egui::Color32::WHITE,
            );
            ui.label(job);
        }
    }

    fn apply_load(&mut self, loaded_content: LoadedContent) -> anyhow::Result<()> {
        match loaded_content {
            LoadedContent::Poset(_) => {
                anyhow::bail!("selector doesn't support loading posets yet")
            }
            LoadedContent::PositionedPoset(_) => {
                anyhow::bail!("selector doesn't support loading posets yet")
            }
            LoadedContent::Board(saved_file) => {
                let poset_layout = PosetLayout::default_from_poset(&saved_file.data.poset);
                let board = WithLayout::<BoardConfig> {
                    data: saved_file.data,
                    poset_layout,
                };
                let board_source = BoardSource::Loaded {
                    board: board,
                    board_name: saved_file.metadata.name,
                    description: saved_file.metadata.description,
                    tags: saved_file.metadata.tags,
                };
                self.rules_source.set_board_source(board_source);
            }
            LoadedContent::PositionedBoard(saved_file) => {
                let board_source = BoardSource::Loaded {
                    board: saved_file.data,
                    board_name: saved_file.metadata.name,
                    description: saved_file.metadata.description,
                    tags: saved_file.metadata.tags,
                };
                self.rules_source.set_board_source(board_source)
            }
            LoadedContent::Rules(saved_file) => {
                let poset_layout = PosetLayout::default_from_poset(&saved_file.data.board.poset);
                let rules = WithLayout::<RulesConfig> {
                    data: saved_file.data,
                    poset_layout,
                };
                self.rules_source = RulesSource::Loaded {
                    rules: rules,
                    ruleset_name: saved_file.metadata.name,
                    description: saved_file.metadata.description,
                    tags: saved_file.metadata.tags,
                }
            }
            LoadedContent::PositionedRules(saved_file) => {
                self.rules_source = RulesSource::Loaded {
                    rules: saved_file.data,
                    ruleset_name: saved_file.metadata.name,
                    description: saved_file.metadata.description,
                    tags: saved_file.metadata.tags,
                }
            }
        }

        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub enum BoardGenerator {
    Hex {
        size: usize,
    },
    MnkStrong {
        m: usize,
        n: usize,
        k: usize,
        gravity: bool,
    },
}

impl BoardGenerator {
    pub fn default_hex() -> Self {
        Self::Hex { size: 11 }
    }

    pub fn default_connect_four() -> Self {
        Self::MnkStrong {
            m: 7,
            n: 6,
            k: 4,
            gravity: true,
        }
    }

    pub fn generate(&self) -> WithLayout<BoardConfig> {
        match self {
            BoardGenerator::Hex { size } => {
                let (poset, fixed_conn_config) = hex::hex_board_config(*size);
                WithLayout {
                    data: BoardConfig {
                        poset,
                        evaluator_config: EvaluatorConfig::FixedConnection(fixed_conn_config),
                    },
                    poset_layout: PosetLayout::hex_game_grid(*size),
                }
            }
            BoardGenerator::MnkStrong { m, n, k, gravity } => {
                let (poset, winning_sets) = mnk::m_n_k_board_config(*m, *n, *k, *gravity);
                WithLayout {
                    data: BoardConfig {
                        poset,
                        evaluator_config: EvaluatorConfig::ExplicitSets(winning_sets),
                    },
                    poset_layout: PosetLayout::mnk_grid(*m, *n),
                }
            }
        }
    }

    pub fn content_name(&self) -> ContentName {
        match self {
            BoardGenerator::Hex { .. } => "Hex".try_into().unwrap(),
            BoardGenerator::MnkStrong { .. } => "m-n-k".try_into().unwrap(),
        }
    }

    pub fn description(&self) -> Description {
        match self {
            BoardGenerator::Hex { ..} => {
                "The board of the classic Hex game. Connecting any position from the top row to any position of the bottom row forms a winning set for the first player; analogously, connecting any position from left and right forms a winning set for the second player.".try_into().unwrap()
            }
            BoardGenerator::MnkStrong {..} => "An m by n grid where the winning sets are contiguous positions forming horizontal, vertical, or diagonal segments of length k. Home of classics such as tic-tac-toe or connect four. Can be set to have 'gravity' like connect four or not like tic-tac-toe.".try_into().unwrap(),
        }
    }

    pub fn tags(&self) -> Vec<Tag> {
        match self {
            BoardGenerator::Hex { .. } => {
                vec![
                    "connection".try_into().unwrap(),
                    "hexagonal-grid".try_into().unwrap(),
                ]
            }
            BoardGenerator::MnkStrong { .. } => {
                vec![
                    "rectangular-grid".try_into().unwrap(),
                    "chains".try_into().unwrap(),
                ]
            }
        }
    }
}

impl Default for BoardGenerator {
    fn default() -> Self {
        Self::default_connect_four()
    }
}
