use poset_game::{
    game::{
        Game, GameError, GameResult,
        rules::{Player, PlayerId, PlayerRole},
    },
    pattern::{
        explicit_sets::{ExplicitSets, WinningSet},
        fixed_connection::{FixedConnection, FixedConnectionConfig},
    },
};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Receiver;
use std::{collections::HashMap, sync::mpsc};

use crate::{
    board_renderer::{
        BoardRenderer, EvaluatorOverlay, ExplicitSetsHighlight, NodePainter, PosetInteraction,
        poset_layout::{BoardPosition, Poset, PosetLayout, WithLayout},
    },
    editor_screen::EditorState,
    game_selector_screen::BoardGenerator,
    players::{
        AgentType, ControllerKind, ControllerSelectionState, HeuristicConfig, MinimaxConfig,
        PlayerController, PlayerControllerConfig,
    },
};

pub struct GameScreenState {
    pub active_game: ActiveGame,
    pub controller_selection: ControllerSelectionState,
    pub controllers: HashMap<PlayerId, PlayerController>,
    pub editing_player: Option<PlayerId>,
    pub ai_state: Option<AiState>,
    pub poset_layout: PosetLayout,
    pub renderer: BoardRenderer,
    pub renderer_fit: bool,
    pub last_error: Option<String>,
}

impl GameScreenState {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if !self.renderer_fit {
            let available_size = ui.available_size();
            self.renderer
                .fit_to_viewport(&self.poset_layout, available_size);
            self.renderer_fit = true;
        }

        if !self.are_controllers_set() || self.editing_player.is_some() {
            self.show_controller_selection(ui);
        }

        let interaction = self.show_board(ui);

        if let Err(e) = self.process_move(ui, &interaction) {
            self.last_error = Some(e.to_string());
        }
    }

    fn show_controller_selection(&mut self, ui: &mut egui::Ui) {
        egui::Modal::new("controller".into()).show(ui.ctx(), |ui| {
            let [first_player, second_player] = self.active_game.player_ids();
            ui.columns(2, |cols| {
                cols[0].label("First Player:");
                self.show_player_config_ui(&mut cols[0], first_player);
                cols[1].label("Second Player:");
                self.show_player_config_ui(&mut cols[1], second_player);
            });
            if ui
                .add_enabled(
                    self.controller_selection.are_both_selected(),
                    egui::Button::new("Start Game"),
                )
                .clicked()
            {
                self.editing_player = None;
                self.apply_controller_configs();
                if self
                    .controllers
                    .values()
                    .any(|pc| matches!(pc, PlayerController::Agent(_)))
                {
                    self.ai_state = Some(AiState::Idle);
                }
            }
        });
    }

    fn show_player_config_ui(&mut self, ui: &mut egui::Ui, player_id: PlayerId) {
        let player_controller_config = self
            .controller_selection
            .player_controller_config_mut(player_id);
        let evaluator_kind = self.active_game.evaluator_kind();
        ui.horizontal(|ui| {
            if ui
                .selectable_value(
                    player_controller_config,
                    Some(PlayerControllerConfig::Human),
                    "Human",
                )
                .clicked()
            {
                self.editing_player = None;
            }
            if ui
                .selectable_value(
                    player_controller_config,
                    Some(PlayerControllerConfig::Random),
                    "Random",
                )
                .clicked()
            {
                self.editing_player = None;
            };
            if ui
                .add_enabled(matches!(evaluator_kind, EvaluatorKind::ExplicitSets), {
                    egui::Button::selectable(
                        matches!(
                            player_controller_config,
                            Some(PlayerControllerConfig::Minimax(_))
                        ),
                        "Minimax",
                    )
                })
                .clicked()
            {
                if !matches!(
                    player_controller_config,
                    Some(PlayerControllerConfig::Minimax(_))
                ) {
                    *player_controller_config =
                        Some(PlayerControllerConfig::Minimax(MinimaxConfig::default()));
                }
                self.editing_player = Some(player_id);
            }
        });
        if matches!(
            player_controller_config,
            Some(PlayerControllerConfig::Minimax(_))
        ) && self.editing_player == Some(player_id)
        {
            self.show_minimax_config_ui(ui, player_id, evaluator_kind);
        }
    }
    fn show_minimax_config_ui(
        &mut self,
        ui: &mut egui::Ui,
        player_id: PlayerId,
        evaluator_kind: EvaluatorKind,
    ) {
        let player_controller_config = self
            .controller_selection
            .player_controller_config_mut(player_id);
        let Some(PlayerControllerConfig::Minimax(minimax_config)) = player_controller_config else {
            return;
        };
        egui::ComboBox::from_label("Search Algorithm")
            .selected_text(format!("{:?}", minimax_config.search_algorithm))
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut minimax_config.search_algorithm,
                    poset_game::agents::minimax::SearchAlgorithm::AlphaBeta,
                    "AlphaBeta",
                );
                ui.selectable_value(
                    &mut minimax_config.search_algorithm,
                    poset_game::agents::minimax::SearchAlgorithm::Pvs,
                    "PVS",
                );
                ui.selectable_value(
                    &mut minimax_config.search_algorithm,
                    poset_game::agents::minimax::SearchAlgorithm::Mtdf,
                    "MTD(f)",
                );
            });
        ui.checkbox(&mut minimax_config.eval_cache, "Evaluation Cache");
        ui.checkbox(&mut minimax_config.iter_deep, "Iterative Deepening");
        match evaluator_kind {
            EvaluatorKind::ExplicitSets => {
                ui.group(|ui| {
                    ui.label("Minimax Configuration");
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Search Depth:");
                            ui.add(egui::DragValue::new(&mut minimax_config.depth).range(1..=10));
                        });
                        let label_id = egui::Id::new((player_id, "heuristic style"));
                        let current_text = match minimax_config.heuristic {
                            HeuristicConfig::Attacker => "Attacker",
                            HeuristicConfig::Defender => "Defender",
                            HeuristicConfig::Balanced => "Balanced",
                            HeuristicConfig::Custom { .. } => "Custom",
                        };
                        egui::ComboBox::new(label_id, "Choose heuristic style")
                            .selected_text(current_text)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut minimax_config.heuristic,
                                    HeuristicConfig::Attacker,
                                    "Attacker",
                                );
                                ui.selectable_value(
                                    &mut minimax_config.heuristic,
                                    HeuristicConfig::Defender,
                                    "Defender",
                                );
                                ui.selectable_value(
                                    &mut minimax_config.heuristic,
                                    HeuristicConfig::Balanced,
                                    "Balanced",
                                );
                                ui.selectable_value(
                                    &mut minimax_config.heuristic,
                                    HeuristicConfig::Custom {
                                        closeness_to_sets_weight: 0,
                                        opp_closeness_to_sets_weight: 0,
                                        owned_intersections_weight: 0,
                                        opp_owned_intersections_weight: 0,
                                        empty_intersections_weight: 0,
                                        opp_empty_intersections_weight: 0,
                                        discarded_sets_weight: 0,
                                    },
                                    "Custom",
                                );
                            });
                        match &mut minimax_config.heuristic {
                            HeuristicConfig::Custom {
                                closeness_to_sets_weight,
                                opp_closeness_to_sets_weight,
                                owned_intersections_weight,
                                opp_owned_intersections_weight,
                                empty_intersections_weight,
                                opp_empty_intersections_weight,
                                discarded_sets_weight,
                            } => {
                                ui.label("Closeness to sets weight");
                                ui.add(
                                    egui::DragValue::new(closeness_to_sets_weight).range(0..=100),
                                );
                                ui.label("Opp. closeness to sets");
                                ui.add(
                                    egui::DragValue::new(opp_closeness_to_sets_weight)
                                        .range(0..=100),
                                );
                                ui.label("Owned intersections");
                                ui.add(
                                    egui::DragValue::new(owned_intersections_weight).range(0..=100),
                                );
                                ui.label("Opp. owned intersections");
                                ui.add(
                                    egui::DragValue::new(opp_owned_intersections_weight)
                                        .range(0..=100),
                                );
                                ui.label("Empty intersections");
                                ui.add(
                                    egui::DragValue::new(empty_intersections_weight).range(0..=100),
                                );
                                ui.label("Opp empty intersections");
                                ui.add(
                                    egui::DragValue::new(opp_empty_intersections_weight)
                                        .range(0..=100),
                                );
                                ui.label("Discarded sets");
                                ui.add(egui::DragValue::new(discarded_sets_weight).range(0..=100));
                            }
                            _ => {}
                        };
                    });
                    if ui.button("Done").clicked() {
                        self.editing_player = None;
                    }
                });
            }
            EvaluatorKind::FixedConnection => {}
        }
    }

    fn show_board(&mut self, ui: &mut egui::Ui) -> PosetInteraction {
        let active_game = &self.active_game;
        let evaluator_overlay = match active_game {
            ActiveGame::ExplicitSets(game) => EvaluatorOverlay::ExplicitSets {
                winning_sets: &game.evaluator().as_vec(),
                highlight_mode: crate::board_renderer::ExplicitSetsHighlight::HoveredNode,
            },
            ActiveGame::FixedConnection(game) => EvaluatorOverlay::FixedConnection {
                terminal_nodes: game.evaluator().terminal_nodes(),
                neighbor_edges: &game.evaluator().neighbor_edges(),
                show_neighbor_edges: false,
            },
        };

        let node_painter = active_game.new_node_painter(self.renderer.hovered_node);
        self.renderer.show(
            ui,
            &self.active_game.poset(),
            &self.poset_layout,
            Some(&evaluator_overlay),
            &node_painter,
        )
    }

    fn process_move(
        &mut self,
        ui: &mut egui::Ui,
        interaction: &PosetInteraction,
    ) -> anyhow::Result<()> {
        let Some(current_player) = self.active_game.current_player() else {
            return Ok(());
        };

        let controller_kind = match self.controllers.get(&current_player.id()) {
            Some(PlayerController::Human) => ControllerKind::Human,
            Some(PlayerController::Agent(_)) => ControllerKind::Agent,
            None => ControllerKind::Missing,
        };

        match controller_kind {
            ControllerKind::Human => {
                if let Some(node_clicked) = interaction.clicked_node {
                    let result = self.active_game.apply_move(current_player, node_clicked)?;
                    if result.is_some() {
                        self.ai_state = Some(AiState::Paused);
                    }
                }
                Ok(())
            }
            ControllerKind::Agent => self.tick_ai(ui, current_player),
            ControllerKind::Missing => {
                anyhow::bail!("current player's controller is not set up")
            }
        }
    }

    fn tick_ai(&mut self, ui: &mut egui::Ui, player: Player) -> anyhow::Result<()> {
        let controller = self.controllers.get_mut(&player.id());
        match &self.ai_state {
            Some(state) => match state {
                AiState::Idle => {
                    let Some(PlayerController::Agent(agent_opt)) = controller else {
                        anyhow::bail!("can't tick AI for non-AI controller")
                    };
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
                        Ok(())
                    } else {
                        anyhow::bail!("AI controller in idle state should contain an agent")
                    }
                }
                AiState::Thinking(rx) => match rx.try_recv() {
                    Ok((chosen_pos, returned_agent)) => {
                        let result = self.active_game.apply_move(player, chosen_pos)?;
                        if result.is_some() {
                            self.ai_state = Some(AiState::Paused);
                        } else {
                            self.ai_state = Some(AiState::Idle);
                        }

                        if let Some(PlayerController::Agent(slot)) = controller
                            && slot.is_none()
                        {
                            *slot = Some(returned_agent);
                        }

                        ui.request_repaint();
                        Ok(())
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        egui::Window::new("AI Status").show(ui.ctx(), |ui| {
                            ui.spinner();
                            ui.label("AI is thinking...");
                        });
                        ui.request_repaint();
                        Ok(())
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.ai_state = Some(AiState::Idle);
                        Ok(())
                    }
                },
                _ => Ok(()),
            },
            None => {
                anyhow::bail!(
                    "AI state should be initialized if current player's controller is an agent"
                )
            }
        }
    }

    fn apply_controller_configs(&mut self) {
        let [first_player, second_player] = self.active_game.player_ids();
        if let Some(config) = &self.controller_selection.first_player_config {
            self.apply_single_config(first_player, config.clone());
        }
        if let Some(config) = &self.controller_selection.second_player_config {
            self.apply_single_config(second_player, config.clone());
        }
    }
    fn apply_single_config(&mut self, player_id: PlayerId, config: PlayerControllerConfig) {
        let controller = match config {
            PlayerControllerConfig::Human => PlayerController::Human,
            PlayerControllerConfig::Random => {
                let agent = AgentType::new_random(&self.active_game);
                PlayerController::Agent(Some(agent))
            }
            PlayerControllerConfig::Minimax(minimax_config) => {
                match minimax_config.create_minimax_agent(
                    &self.active_game,
                    minimax_config.search_algorithm,
                    minimax_config.eval_cache,
                    minimax_config.iter_deep,
                ) {
                    Ok(agent) => PlayerController::Agent(Some(agent)),
                    Err(e) => {
                        self.last_error = Some(e.to_string());
                        return;
                    }
                }
            }
        };
        self.controllers.insert(player_id, controller);
    }

    fn are_controllers_set(&self) -> bool {
        self.active_game
            .player_ids()
            .iter()
            .all(|id| self.controllers.contains_key(id))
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

impl Default for GameScreenState {
    fn default() -> Self {
        let board = BoardGenerator::default_connect_four().generate();
        let rules = WithLayout::<RulesConfig> {
            data: RulesConfig {
                board: board.data,
                first_player_role: PlayerRole::default(),
                second_player_role: PlayerRole::default(),
            },
            poset_layout: board.poset_layout,
        };
        let active_game: ActiveGame = rules.data.try_into().unwrap();

        Self {
            active_game,
            controllers: HashMap::new(),
            controller_selection: ControllerSelectionState::default(),
            editing_player: None,
            ai_state: None,
            poset_layout: rules.poset_layout,
            renderer: BoardRenderer::default(),
            renderer_fit: false,
            last_error: None,
        }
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

    pub fn evaluator_kind(&self) -> EvaluatorKind {
        match self {
            ActiveGame::ExplicitSets(_) => EvaluatorKind::ExplicitSets,
            ActiveGame::FixedConnection(_) => EvaluatorKind::FixedConnection,
        }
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

    pub fn player_ids(&self) -> [PlayerId; 2] {
        match self {
            ActiveGame::ExplicitSets(game) => game.player_ids(),
            ActiveGame::FixedConnection(game) => game.player_ids(),
        }
    }

    pub fn current_player(&self) -> Option<Player> {
        match self {
            ActiveGame::ExplicitSets(game) => game.current_player(),
            ActiveGame::FixedConnection(game) => game.current_player(),
        }
    }

    pub fn current_player_id(&self) -> Option<PlayerId> {
        match self {
            ActiveGame::ExplicitSets(game) => game.current_player_id(),
            ActiveGame::FixedConnection(game) => game.current_player_id(),
        }
    }

    pub fn current_player_role(&self) -> Option<PlayerRole> {
        match self {
            ActiveGame::ExplicitSets(game) => game.current_player_role(),
            ActiveGame::FixedConnection(game) => game.current_player_role(),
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

    fn new_node_painter(&self, hovered_node: Option<BoardPosition>) -> NodePainter<'_> {
        let selected = None;
        let claimed = Some(self.claimed_positions());
        let source_node = None;
        let winning_set = None;

        NodePainter::new(hovered_node, selected, claimed, source_node, winning_set)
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
                highlight_mode: ExplicitSetsHighlight::default(),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvaluatorKind {
    ExplicitSets,
    FixedConnection,
}

#[derive(Debug, Default)]
pub enum AiState {
    #[default]
    Paused,
    Idle,
    Thinking(Receiver<(BoardPosition, AgentType)>),
}
