use poset_game::{examples::mnk, game::rules::PlayerRole};

use crate::{
    board_renderer::{Poset, PosetLayout, WithLayout},
    game_screen::{BoardConfig, EvaluatorConfig},
};

#[derive(Default, Clone)]
pub struct GameSelectorState {
    pub board: Option<WithLayout<BoardConfig>>,
    pub poset: Option<WithLayout<Poset>>,
    pub evaluator: Option<EvaluatorConfig>,
    pub board_generator: Option<BoardGenerator>,
    pub first_player_role: PlayerRole,
    pub second_player_role: PlayerRole,
    pub modal_open: bool,
    pub last_error: Option<String>,
}

impl GameSelectorState {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Choose generator", |ui| {
            if ui.button("(m,n,k)-board").clicked() {
                self.board_generator
                    .get_or_insert(BoardGenerator::MnkStrong {
                        m: 7,
                        n: 6,
                        k: 4,
                        gravity: true,
                    });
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

            Some(BoardGenerator::Hex { size }) => todo!(),
            None => {}
        }

        egui::ComboBox::from_label("First Player")
            .selected_text(format! {"{:?}", self.first_player_role})
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.first_player_role, PlayerRole::Maker, "Maker");
                ui.selectable_value(&mut self.first_player_role, PlayerRole::Breaker, "Breaker");
                ui.selectable_value(&mut self.first_player_role, PlayerRole::Avoider, "Avoider");
                ui.selectable_value(
                    &mut self.first_player_role,
                    PlayerRole::Enforcer,
                    "Enforcer",
                );
            });

        egui::ComboBox::from_label("Second Player")
            .selected_text(format! {"{:?}", self.second_player_role})
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.second_player_role, PlayerRole::Maker, "Maker");
                ui.selectable_value(&mut self.second_player_role, PlayerRole::Breaker, "Breaker");
                ui.selectable_value(&mut self.second_player_role, PlayerRole::Avoider, "Avoider");
                ui.selectable_value(
                    &mut self.second_player_role,
                    PlayerRole::Enforcer,
                    "Enforcer",
                );
            });
    }
}

#[derive(Clone)]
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
                todo!()
            }
            BoardGenerator::MnkStrong { m, n, k, gravity } => {
                let (poset, winning_sets) = mnk::m_n_k_board_config(*m, *n, *k, *gravity);
                WithLayout {
                    data: BoardConfig {
                        poset,
                        evaluator_config: EvaluatorConfig::ExplicitSets(winning_sets),
                    },
                    poset_layout: PosetLayout::grid(*m, *n),
                }
            }
        }
    }
}
