use poset_game::{examples::mnk, game::rules::PlayerRole};

use crate::{
    board_renderer::{Layout, Poset, PosetRenderer, WithLayout},
    editor_screen::EvaluatorConfig,
};

#[derive(Default, Clone)]
pub struct GameSelectorState {
    pub poset_with_layout: WithLayout<Poset>,
    pub evaluator_config: Option<EvaluatorConfig>,
    pub first_player_role: Option<PlayerRole>,
    pub board_generator: Option<BoardGenerator>,
    pub second_player_role: Option<PlayerRole>,
    pub renderer: PosetRenderer,
    pub modal_open: bool,
    pub last_error: Option<String>,
}

impl GameSelectorState {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Generate", |ui| {
            if ui.button("(m,n,k)-game").clicked() {
                self.board_generator = Some(BoardGenerator::MnkStrong {
                    m: 7,
                    n: 6,
                    k: 4,
                    gravity: true,
                });
                self.modal_open = true;
            };
        });

        if let Some(generator) = &mut self.board_generator {
            if self.modal_open {
                let id = egui::Id::new("generate");
                let modal = egui::Modal::new(id).show(ui.ctx(), |ui| {
                    ui.heading(format!("Generate (m,n,k)-game"));
                    if let BoardGenerator::MnkStrong { m, n, k, gravity } = generator {
                        ui.add(egui::DragValue::new(m).range(2..=25));
                        ui.add(egui::DragValue::new(n).range(2..=25));
                        let max_k = *m.min(n);
                        ui.add(egui::DragValue::new(k).range(2..=max_k));
                        ui.checkbox(gravity, "gravity");
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Generate").clicked() {
                            let (poset, evaluator, layout) = generator.generate();
                            self.poset_with_layout = WithLayout {
                                data: poset,
                                layout,
                            };
                            self.evaluator_config = Some(evaluator);
                            self.modal_open = false;
                        };
                        if ui.button("Cancel").clicked() {
                            self.modal_open = false;
                        }
                    })
                });
                if modal.should_close() {
                    self.modal_open = false;
                }
            }
        }
        egui::ComboBox::from_label("First Player")
            .selected_text(format! {"{:?}", self.first_player_role})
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
            .selected_text(format! {"{:?}", self.second_player_role})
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
    pub fn generate(&self) -> (Poset, EvaluatorConfig, Layout) {
        match self {
            BoardGenerator::Hex { size } => {
                todo!()
            }
            BoardGenerator::MnkStrong { m, n, k, gravity } => {
                let (poset, config) = mnk::m_n_k_board_config(*m, *n, *k, *gravity);
                (
                    poset,
                    EvaluatorConfig::ExplicitSets(config),
                    Layout::grid(*m, *n, 120.0, egui::Pos2::from((960.0, 540.0))),
                )
            }
        }
    }
}
