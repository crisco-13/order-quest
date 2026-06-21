use poset_game::{
    game::{
        Game, GameError, GameResult,
        rules::{Player, PlayerRole},
    },
    pattern::{
        explicit_sets::{ExplicitSets, WinningSet},
        fixed_connection::{FixedConnection, FixedConnectionConfig},
    },
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::mpsc};

use crate::{
    board_renderer::{
        BoardPosition, EvaluatorOverlay, ExplicitSetsHighlight, NodeColorMode, Poset, PosetLayout,
        PosetRenderer, WithLayout,
    },
    editor_screen::EditorState,
    game_selector_screen::GameSelectorState,
    players::{AgentType, AiState, PlayerController},
    storage::{self, contents::FileType, persistence::AppState},
};

#[derive(Default)]
pub struct ControllerSelection {
    pub first_controller_label: String,
    pub second_controller_label: String,
    pub controllers_set: bool,
}

#[derive(Default)]
pub struct GameScreenState {
    pub active_game: ActiveGame,
    pub controller_selection: ControllerSelection,
    pub controllers: HashMap<Player, PlayerController>,
    pub ai_state: Option<AiState>,
    pub poset_layout: PosetLayout,
    pub renderer: PosetRenderer,
    pub last_error: Option<String>,
}

impl GameScreenState {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if !self.controller_selection.controllers_set {
            egui::Modal::new("controller".into()).show(ui.ctx(), |ui| {
                let [first_player, second_player] = *self.active_game.players();

                egui::ComboBox::from_label("First Player")
                    .selected_text(self.controller_selection.first_controller_label.as_str())
                    .show_ui(ui, |ui| {
                        if ui.button("Human").clicked() {
                            self.controllers
                                .insert(first_player, PlayerController::Human);
                            self.controller_selection.first_controller_label = "Human".to_string();
                        };
                        ui.menu_button("AiAgent", |ui| {
                            if ui.button("Random").clicked() {
                                let agent = AgentType::new_random(&self.active_game);
                                self.controllers
                                    .insert(first_player, PlayerController::Agent(Some(agent)));
                                self.controller_selection.first_controller_label =
                                    "RandomAgent".to_string();
                            }
                        })
                    });

                egui::ComboBox::from_label("Second Player")
                    .selected_text(self.controller_selection.second_controller_label.as_str())
                    .show_ui(ui, |ui| {
                        if ui.button("Human").clicked() {
                            self.controllers
                                .insert(second_player, PlayerController::Human);
                            self.controller_selection.second_controller_label = "Human".to_string();
                        };
                        ui.menu_button("AiAgent", |ui| {
                            if ui.button("Random").clicked() {
                                let agent = AgentType::new_random(&self.active_game);
                                self.controllers
                                    .insert(second_player, PlayerController::Agent(Some(agent)));
                                self.controller_selection.second_controller_label =
                                    "RandomAgent".to_string();
                            }
                        })
                    });

                if ui.button("Set controllers").clicked()
                    && self.controllers.contains_key(&first_player)
                    && self.controllers.contains_key(&second_player)
                {
                    self.ai_state = Some(AiState::Idle);
                    self.controller_selection.controllers_set = true;
                }
            });
        }

        match self.active_game.current_player() {
            Some(player) => {
                if let Some(PlayerController::Agent(agent_opt)) = self.controllers.get_mut(&player)
                    && matches!(self.ai_state, Some(AiState::Idle))
                {
                    if let Some(mut agent) = agent_opt.take() {
                        let (tx, rx) = mpsc::channel();

                        let game = self.active_game.snapshot();
                        std::thread::spawn(move || {
                            let pos = agent
                                .select_move(&game)
                                .expect("agent type and game evaluator should match");
                            let _ = tx.send((pos, agent));
                        });

                        self.ai_state = Some(AiState::Thinking(rx));
                    }
                }
            }

            None => self.ai_state = None,
        }

        let active_game = &self.active_game;
        let evaluator_overlay = match active_game {
            ActiveGame::ExplicitSets(game) => EvaluatorOverlay::ExplicitSets {
                winning_sets: &game.evaluator().as_vec(),
                highlight_mode: crate::board_renderer::ExplicitSetsHighlight::HoveredNode,
            },
            ActiveGame::FixedConnection(game) => EvaluatorOverlay::FixedConnection {
                terminal_nodes: game.evaluator().terminal_nodes(),
                neighbor_edges: &game.evaluator().neighbor_edges(),
                show_neighbor_edges: true,
            },
        };

        let node_color_mode = active_game.new_node_color_mode(self.renderer.hovered_node);

        let interaction = self.renderer.show(
            ui,
            &self.active_game.poset(),
            &self.poset_layout,
            Some(evaluator_overlay),
            &node_color_mode,
        );

        match &self.ai_state {
            Some(AiState::Thinking(rx)) => match rx.try_recv() {
                Ok((chosen_pos, returned_agent)) => {
                    let _ = self
                        .active_game
                        .apply_move(self.active_game.current_player().unwrap(), chosen_pos);

                    for player in self.active_game.players() {
                        if let Some(PlayerController::Agent(slot)) =
                            self.controllers.get_mut(player)
                        {
                            if slot.is_none() {
                                *slot = Some(returned_agent);
                                break;
                            }
                        }
                    }

                    self.ai_state = Some(AiState::Idle);
                    ui.request_repaint();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    egui::CentralPanel::default().show_inside(ui, |ui| {
                        ui.spinner();
                        ui.label("AI is thinking...");
                    });

                    egui::Window::new("AI Status").show(ui.ctx(), |ui| {
                        ui.spinner();
                        ui.label("AI is thinking...");
                    });
                    ui.request_repaint();
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.ai_state = Some(AiState::Idle);
                }
            },
            _ => {
                if let Some(node_clicked) = interaction.clicked_node {
                    if let Some(current_player) = active_game.current_player() {
                        if let Err(e) = self.active_game.apply_move(current_player, node_clicked) {
                            self.last_error = Some(e.to_string());
                        }
                    }
                }
            }
        }
    }
}

impl TryFrom<WithLayout<RulesConfig>> for GameScreenState {
    type Error = GameError;

    fn try_from(rules: WithLayout<RulesConfig>) -> Result<Self, Self::Error> {
        let active_game = ActiveGame::try_from(rules.data)?;

        Ok(Self {
            active_game,
            poset_layout: rules.poset_layout,
            ..Default::default()
        })
    }
}

impl TryFrom<AppState> for GameScreenState {
    type Error = anyhow::Error;

    fn try_from(app: AppState) -> Result<Self, Self::Error> {
        let rules: WithLayout<RulesConfig> = if let Some(filename) = app.last_rules_name {
            WithLayout::<RulesConfig>::load_from_filename(&filename)?
        } else {
            let board = app.last_board_generator.generate();
            WithLayout {
                data: RulesConfig {
                    board: board.data,
                    first_player_role: app.last_player_roles[0],
                    second_player_role: app.last_player_roles[1],
                },
                poset_layout: board.poset_layout,
            }
        };

        let active_game = rules.data.try_into()?;

        Ok(GameScreenState {
            active_game,
            poset_layout: rules.poset_layout,
            ..Default::default()
        })
    }
}

impl TryFrom<EditorState> for GameScreenState {
    type Error = GameError;

    fn try_from(editor: EditorState) -> Result<Self, Self::Error> {
        let active_game = editor.rules.data.try_into()?;

        Ok(GameScreenState {
            active_game,
            poset_layout: editor.rules.poset_layout,
            renderer: editor.renderer,
            ..Default::default()
        })
    }
}

#[derive(Debug, Clone)]
pub enum ActiveGame {
    ExplicitSets(Game<ExplicitSets>),
    FixedConnection(Game<FixedConnection>),
}

impl ActiveGame {
    pub fn new_with_explicit_sets(
        winning_sets: Vec<WinningSet>,
        poset: Poset,
        first_player_role: PlayerRole,
        second_player_role: PlayerRole,
    ) -> Result<Self, GameError> {
        Ok(ActiveGame::ExplicitSets(Game::<ExplicitSets>::new(
            winning_sets,
            poset,
            first_player_role,
            second_player_role,
        )?))
    }

    pub fn new_with_fixed_connection(
        fixed_connection_config: FixedConnectionConfig,
        poset: Poset,
        first_player_role: PlayerRole,
        second_player_role: PlayerRole,
    ) -> Result<Self, GameError> {
        Ok(ActiveGame::FixedConnection(Game::<FixedConnection>::new(
            fixed_connection_config,
            poset,
            first_player_role,
            second_player_role,
        )?))
    }

    pub fn snapshot(&self) -> Self {
        self.clone()
    }

    pub fn poset(&self) -> &Poset {
        match self {
            ActiveGame::ExplicitSets(game) => game.board().poset(),
            ActiveGame::FixedConnection(game) => game.board().poset(),
        }
    }

    pub fn players(&self) -> &[Player; 2] {
        match self {
            ActiveGame::ExplicitSets(game) => game.players(),
            ActiveGame::FixedConnection(game) => game.players(),
        }
    }

    pub fn current_player(&self) -> Option<Player> {
        match self {
            ActiveGame::ExplicitSets(game) => game.current_player(),
            ActiveGame::FixedConnection(game) => game.current_player(),
        }
    }

    pub fn result(&self) -> Option<GameResult> {
        match self {
            ActiveGame::ExplicitSets(game) => game.result(),
            ActiveGame::FixedConnection(game) => game.result(),
        }
    }

    pub fn apply_move(
        &mut self,
        player: Player,
        board_pos: BoardPosition,
    ) -> anyhow::Result<Option<GameResult>> {
        match self {
            ActiveGame::ExplicitSets(game) => Ok(game.apply_move((player, board_pos).into())?),
            ActiveGame::FixedConnection(game) => Ok(game.apply_move((player, board_pos).into())?),
        }
    }

    pub fn claimed_positions(&self) -> &HashMap<BoardPosition, Player> {
        match self {
            ActiveGame::ExplicitSets(game) => game.claimed_positions(),
            ActiveGame::FixedConnection(game) => game.claimed_positions(),
        }
    }

    pub fn reset(&mut self) {
        match self {
            ActiveGame::ExplicitSets(game) => game.reset(),
            ActiveGame::FixedConnection(game) => game.reset(),
        }
    }

    fn new_node_color_mode(&self, hovered_node: Option<BoardPosition>) -> NodeColorMode<'_> {
        let selected = None;
        let claimed = Some(self.claimed_positions());
        let source_node = None;
        let winning_set = None;

        NodeColorMode::new(hovered_node, selected, claimed, source_node, winning_set)
    }
}

// impl<P: PatternEvaluator> for ActiveGame {
//     pub fn inner_game(&self) -> &Game<P> {
//         match self {
//             ActiveGame::ExplicitSets(game) => todo!(),
//             ActiveGame::FixedConnection(game) => todo!(),
//         }
//     }
// }

impl Default for ActiveGame {
    fn default() -> Self {
        Self::ExplicitSets(poset_game::examples::mnk::m_n_k_strong(7, 6, 4, true))
    }
}

impl TryFrom<RulesConfig> for ActiveGame {
    type Error = GameError;

    fn try_from(rules: RulesConfig) -> Result<Self, Self::Error> {
        match rules.board.evaluator_config {
            EvaluatorConfig::ExplicitSets(winning_sets) => ActiveGame::new_with_explicit_sets(
                winning_sets,
                rules.board.poset,
                rules.first_player_role,
                rules.second_player_role,
            ),
            EvaluatorConfig::FixedConnection(fixed_connection_config) => {
                ActiveGame::new_with_fixed_connection(
                    fixed_connection_config,
                    rules.board.poset,
                    rules.first_player_role,
                    rules.second_player_role,
                )
            }
        }
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct RulesConfig {
    pub board: BoardConfig,
    pub first_player_role: PlayerRole,
    pub second_player_role: PlayerRole,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct BoardConfig {
    pub poset: Poset,
    pub evaluator_config: EvaluatorConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EvaluatorConfig {
    ExplicitSets(Vec<WinningSet>),
    FixedConnection(FixedConnectionConfig),
}

impl EvaluatorConfig {
    pub fn new_evaluator_overlay(&self) -> Option<EvaluatorOverlay<'_>> {
        match &self {
            EvaluatorConfig::ExplicitSets(sets) => Some(EvaluatorOverlay::ExplicitSets {
                winning_sets: sets,
                highlight_mode: ExplicitSetsHighlight::AllSets,
            }),
            EvaluatorConfig::FixedConnection(config) => Some(EvaluatorOverlay::FixedConnection {
                terminal_nodes: config.terminal_nodes(),
                neighbor_edges: config.edges(),
                show_neighbor_edges: true,
            }),
        }
    }
}

impl Default for EvaluatorConfig {
    fn default() -> Self {
        Self::ExplicitSets(vec![])
    }
}
