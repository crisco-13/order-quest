use poset_game::{
    examples::{hex, mnk},
    game::rules::{PlayerId, PlayerRole},
};
use serde::{Deserialize, Serialize};

use crate::{
    board_renderer::poset_layout::{Poset, PosetLayout, WithLayout},
    game_screen::{BoardConfig, EvaluatorConfig, RulesConfig},
    players::show_player_role_combobox,
};

#[derive(Clone)]
pub enum BoardSource {
    Generated(BoardGenerator),
    Loaded(WithLayout<BoardConfig>),
}

#[derive(Clone)]
pub enum RulesSource {
    Loaded(WithLayout<RulesConfig>),
    Composed {
        board: BoardSource,
        first_player_role: PlayerRole,
        second_player_role: PlayerRole,
    },
}

impl RulesSource {
    fn new_from_board_source(board: BoardSource) -> Self {
        Self::Composed {
            board,
            first_player_role: PlayerRole::default(),
            second_player_role: PlayerRole::default(),
        }
    }

    fn set_board_source(&mut self, board_source: BoardSource) {
        match self {
            RulesSource::Loaded(_) => {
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
            RulesSource::Loaded(rules) => rules,
            RulesSource::Composed {
                board,
                first_player_role,
                second_player_role,
            } => {
                let board = match board {
                    BoardSource::Generated(board_generator) => board_generator.generate(),
                    BoardSource::Loaded(board) => board,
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
        self.show_board_generator_selection(ui);

        match &mut self.rules_source {
            RulesSource::Loaded(_) => todo!(),
            RulesSource::Composed {
                board,
                first_player_role,
                second_player_role,
            } => {
                match board {
                    BoardSource::Generated(board_generator) => match board_generator {
                        BoardGenerator::MnkStrong { m, n, k, gravity } => {
                            ui.heading(format!("Generate (m,n,k)-game"));
                            ui.add(egui::DragValue::new(m).range(2..=25));
                            ui.add(egui::DragValue::new(n).range(2..=25));
                            let max_k = *m.min(n);
                            ui.add(egui::DragValue::new(k).range(2..=max_k));
                            ui.checkbox(gravity, "gravity");
                        }

                        BoardGenerator::Hex { size } => {
                            ui.heading("Generate hex game");
                            ui.add(egui::DragValue::new(size).range(3..=25));
                        }
                    },
                    BoardSource::Loaded(_) => todo!(),
                }

                show_player_role_combobox(ui, PlayerId::first_id(), first_player_role);
                show_player_role_combobox(ui, PlayerId::second_id(), second_player_role);
            }
        }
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
}

impl Default for BoardGenerator {
    fn default() -> Self {
        Self::default_connect_four()
    }
}
