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
use std::collections::HashMap;

use crate::{
    board_renderer::{
        BoardConfig, BoardPosition, EvaluatorOverlay, NodeColorMode, Poset, PosetRenderer,
        WithLayout,
    },
    editor_screen::EditorState,
    game_selector_screen::GameSelectorState,
};

#[derive(Debug, Default, Clone)]
pub struct GameScreenState {
    pub active_game: ActiveGame,
    pub positioned_poset: WithLayout<Poset>,
    pub renderer: PosetRenderer,
    pub last_error: Option<String>,
}

impl GameScreenState {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let active_game = &self.active_game;
        let evaluator_overlay = match active_game {
            ActiveGame::ExplicitSets(game) => EvaluatorOverlay::ExplicitSets {
                winning_sets: &game.evaluator().as_vec(),
                highlight_mode: crate::board_renderer::ExplicitSetsHighlight::HoveredNode,
            },
            ActiveGame::FixedConnection(game) => todo!(),
        };

        let node_color_mode = active_game.new_node_color_mode(self.renderer.hovered_node);

        let interaction = self.renderer.show(
            ui,
            &self.positioned_poset,
            Some(evaluator_overlay),
            &node_color_mode,
            None,
        );

        let active_game = &mut self.active_game;

        if let Some(node_clicked) = interaction.clicked_node {
            if let Some(current_player) = active_game.current_player() {
                if let Err(e) = active_game.apply_move(current_player, node_clicked) {
                    self.last_error = Some(e.to_string());
                }
            }
        }
    }
}
impl TryFrom<EditorState> for GameScreenState {
    type Error = GameError;

    fn try_from(value: EditorState) -> Result<Self, Self::Error> {
        let evaluator_config = value.evaluator_config.ok_or(GameError::InvalidRules(
            "Couldn't find a pattern evaluator".to_string(),
        ))?;
        let first_player_role = value.first_player_role.ok_or(GameError::InvalidRules(
            "Couldn't find the first player".to_string(),
        ))?;
        let second_player_role = value.second_player_role.ok_or(GameError::InvalidRules(
            "Couldn't find the second player".to_string(),
        ))?;
        let poset = value.poset_with_layout.data.clone();

        let active_game = match evaluator_config {
            crate::editor_screen::EvaluatorConfig::ExplicitSets(winning_sets) => {
                ActiveGame::new_with_explicit_sets(
                    winning_sets,
                    poset,
                    first_player_role,
                    second_player_role,
                )?
            }
            crate::editor_screen::EvaluatorConfig::FixedConnection(fixed_connection_config) => {
                ActiveGame::new_with_fixed_connection(
                    fixed_connection_config,
                    poset,
                    first_player_role,
                    second_player_role,
                )?
            }
        };

        Ok(GameScreenState {
            active_game: active_game,
            positioned_poset: value.poset_with_layout,
            renderer: value.renderer,
            last_error: None,
        })
    }
}

impl TryFrom<GameSelectorState> for GameScreenState {
    type Error = GameError;

    fn try_from(value: GameSelectorState) -> Result<Self, Self::Error> {
        let evaluator_config = value.evaluator_config.ok_or(GameError::InvalidRules(
            "Couldn't find a pattern evaluator".to_string(),
        ))?;
        let first_player_role = value.first_player_role.ok_or(GameError::InvalidRules(
            "Couldn't find the first player".to_string(),
        ))?;
        let second_player_role = value.second_player_role.ok_or(GameError::InvalidRules(
            "Couldn't find the second player".to_string(),
        ))?;
        let poset = value.poset_with_layout.data.clone();

        let active_game = match evaluator_config {
            crate::editor_screen::EvaluatorConfig::ExplicitSets(winning_sets) => {
                ActiveGame::new_with_explicit_sets(
                    winning_sets,
                    poset,
                    first_player_role,
                    second_player_role,
                )?
            }
            crate::editor_screen::EvaluatorConfig::FixedConnection(fixed_connection_config) => {
                ActiveGame::new_with_fixed_connection(
                    fixed_connection_config,
                    poset,
                    first_player_role,
                    second_player_role,
                )?
            }
        };

        Ok(GameScreenState {
            active_game: active_game,
            positioned_poset: value.poset_with_layout,
            renderer: value.renderer,
            last_error: None,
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

impl Default for ActiveGame {
    fn default() -> Self {
        Self::ExplicitSets(poset_game::examples::mnk::m_n_k_strong(7, 6, 4, true))
    }
}

#[derive(Serialize, Deserialize)]
pub struct RulesConfig {
    pub board: BoardConfig,
    pub first_player_role: PlayerRole,
    pub second_player_role: PlayerRole,
}
