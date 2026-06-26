use std::path::PathBuf;

use poset_game::{
    examples::{hex, mnk},
    game::rules::PlayerRole,
};
use serde::{Deserialize, Serialize};

use crate::{
    board_renderer::{Poset, PosetLayout, WithLayout},
    game_screen::{BoardConfig, EvaluatorConfig, RulesConfig},
};

#[derive(Default, Clone)]
pub struct GameSelectorState {
    pub rules: Option<WithLayout<RulesConfig>>,
    pub board: Option<WithLayout<BoardConfig>>,
    pub poset: Option<WithLayout<Poset>>,
    pub evaluator: Option<EvaluatorConfig>,
    pub board_generator: Option<BoardGenerator>,
    pub first_player_role: Option<PlayerRole>,
    pub second_player_role: Option<PlayerRole>,
    pub modal_open: bool,
    pub last_error: Option<String>,
}

impl GameSelectorState {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Choose generator", |ui| {
            if ui.button("(m,n,k)-board").clicked() {
                if !matches!(self.board_generator, Some(BoardGenerator::MnkStrong { .. }),) {
                    let _ = self.board_generator.insert(BoardGenerator::MnkStrong {
                        m: 7,
                        n: 6,
                        k: 4,
                        gravity: true,
                    });
                }
            };
            if ui.button("Hex board").clicked() {
                if !matches!(self.board_generator, Some(BoardGenerator::Hex { .. })) {
                    let _ = self
                        .board_generator
                        .insert(BoardGenerator::Hex { size: 11 });
                }
            };
        });

        match &mut self.board_generator {
            Some(BoardGenerator::MnkStrong { m, n, k, gravity }) => {
                ui.heading(format!("Generate (m,n,k)-game"));
                ui.add(egui::DragValue::new(m).range(2..=25));
                ui.add(egui::DragValue::new(n).range(2..=25));
                let max_k = *m.min(n);
                ui.add(egui::DragValue::new(k).range(2..=max_k));
                ui.checkbox(gravity, "gravity");

                ui.horizontal(|ui| {
                    if ui.button("Set").clicked() {
                        self.modal_open = false;
                    };
                    if ui.button("Cancel").clicked() {
                        self.modal_open = false;
                    };
                });
            }

            Some(BoardGenerator::Hex { size }) => {
                ui.heading("Generate hex game");
                ui.add(egui::DragValue::new(size).range(3..=25));
                ui.horizontal(|ui| {
                    if ui.button("Set").clicked() {
                        self.modal_open = false;
                    };
                    if ui.button("Cancel").clicked() {
                        self.modal_open = false;
                    };
                });
            }
            None => {}
        }

        egui::ComboBox::from_label("First Player")
            .selected_text(
                format! {"{}", self.first_player_role.map_or("".to_string(), |p| p.to_string())},
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.first_player_role,
                    Some(PlayerRole::Maker),
                    "Maker",
                );
                ui.selectable_value(
                    &mut self.first_player_role,
                    Some(PlayerRole::Breaker),
                    "Breaker",
                );
                ui.selectable_value(
                    &mut self.first_player_role,
                    Some(PlayerRole::Avoider),
                    "Avoider",
                );
                ui.selectable_value(
                    &mut self.first_player_role,
                    Some(PlayerRole::Enforcer),
                    "Enforcer",
                );
            });

        egui::ComboBox::from_label("Second Player")
            .selected_text(
                format! {"{}", self.second_player_role.map_or("".to_string(), |p| p.to_string())},
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.second_player_role,
                    Some(PlayerRole::Maker),
                    "Maker",
                );
                ui.selectable_value(
                    &mut self.second_player_role,
                    Some(PlayerRole::Breaker),
                    "Breaker",
                );
                ui.selectable_value(
                    &mut self.second_player_role,
                    Some(PlayerRole::Avoider),
                    "Avoider",
                );
                ui.selectable_value(
                    &mut self.second_player_role,
                    Some(PlayerRole::Enforcer),
                    "Enforcer",
                );
            });
    }
}

impl TryFrom<GameSelectorState> for WithLayout<RulesConfig> {
    type Error = anyhow::Error;

    fn try_from(selector: GameSelectorState) -> Result<Self, Self::Error> {
        let (rules_config, poset_layout) = if let Some(rules) = selector.rules {
            (rules.data, rules.poset_layout)
        } else {
            let layout_board = if let Some(board) = selector.board {
                board
            } else if let Some(board_gen) = selector.board_generator {
                board_gen.generate()
            } else if let Some(poset) = selector.poset
                && let Some(evaluator_config) = selector.evaluator
            {
                WithLayout::<BoardConfig> {
                    data: BoardConfig {
                        poset: poset.data,
                        evaluator_config,
                    },
                    poset_layout: poset.poset_layout,
                }
            } else {
                anyhow::bail!("failed to start a game because there is no way to create a board")
            };

            let (Some(first_player_role), Some(second_player_role)) =
                (selector.first_player_role, selector.second_player_role)
            else {
                anyhow::bail!("failed to start a game because the player roles are not set")
            };

            (
                RulesConfig {
                    board: layout_board.data,
                    first_player_role,
                    second_player_role,
                },
                layout_board.poset_layout,
            )
        };
        Ok(WithLayout {
            data: rules_config,
            poset_layout,
        })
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
        Self::MnkStrong {
            m: 7,
            n: 6,
            k: 4,
            gravity: true,
        }
    }
}
