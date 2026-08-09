use poset_game::{
    agents::{
        Agent,
        heuristics::explicit_sets::ExplicitSetsWeightedFeatures,
        minimax::{MinimaxAgent, SearchAlgorithm},
        random::RandomAgent,
    },
    game::rules::{PlayerId, PlayerRole},
    pattern::{explicit_sets::ExplicitSets, fixed_connection::FixedConnection},
};

use crate::{board_renderer::poset_layout::BoardPosition, game_screen::ActiveGame};

#[derive(Default, Debug)]
pub enum PlayerController {
    #[default]
    Human,
    Agent(Option<AgentType>),
}

#[derive(Default, Debug)]
pub enum ControllerKind {
    #[default]
    Human,
    Agent,
    Missing,
}

pub enum AgentType {
    ExplicitSets(Box<dyn Agent<ExplicitSets> + Send>),
    FixedConnection(Box<dyn Agent<FixedConnection> + Send>),
}

impl std::fmt::Debug for AgentType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ExplicitSets(_) => f.debug_tuple("ExplicitSets Agent").finish(),
            Self::FixedConnection(_) => f.debug_tuple("FixedConnection Agent").finish(),
        }
    }
}

impl AgentType {
    pub fn select_move(&mut self, game: &ActiveGame) -> anyhow::Result<BoardPosition> {
        match (self, game) {
            (AgentType::ExplicitSets(agent), ActiveGame::ExplicitSets(game)) => {
                Ok(agent.select_move(game))
            }
            (AgentType::FixedConnection(agent), ActiveGame::FixedConnection(game)) => {
                Ok(agent.select_move(game))
            }
            _ => anyhow::bail!("agent type and game evaluator pattern are mismatched"),
        }
    }
    pub fn new_random(game: &ActiveGame) -> Self {
        match game {
            ActiveGame::ExplicitSets(_) => AgentType::ExplicitSets(Box::new(RandomAgent)),
            ActiveGame::FixedConnection(_) => AgentType::FixedConnection(Box::new(RandomAgent)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinimaxConfig {
    pub search_algorithm: SearchAlgorithm,
    pub heuristic: HeuristicConfig,
    pub depth: usize,
    pub eval_cache: bool,
    pub iter_deep: bool,
}

impl MinimaxConfig {
    pub fn create_minimax_agent(
        &self,
        game: &ActiveGame,
        search_algorithm: SearchAlgorithm,
        eval_cache: bool,
        iterative_deepening: bool,
    ) -> anyhow::Result<AgentType> {
        match game {
            ActiveGame::ExplicitSets(_) => match self.heuristic {
                HeuristicConfig::Attacker => {
                    Ok(AgentType::ExplicitSets(Box::new(MinimaxAgent::new(
                        self.depth,
                        ExplicitSetsWeightedFeatures {
                            closeness_to_sets_weight: 100,
                            opp_closeness_to_sets_weight: 10,
                            owned_intersections_weight: 100,
                            opp_owned_intersections_weight: 10,
                            empty_intersections_weight: 100,
                            opp_empty_intersections_weight: 10,
                            discarded_sets_weight: 100,
                        },
                        eval_cache,
                        iterative_deepening,
                        search_algorithm,
                    ))))
                }
                HeuristicConfig::Defender => {
                    Ok(AgentType::ExplicitSets(Box::new(MinimaxAgent::new(
                        self.depth,
                        ExplicitSetsWeightedFeatures {
                            closeness_to_sets_weight: 10,
                            opp_closeness_to_sets_weight: 100,
                            owned_intersections_weight: 10,
                            opp_owned_intersections_weight: 100,
                            empty_intersections_weight: 10,
                            opp_empty_intersections_weight: 100,
                            discarded_sets_weight: 100,
                        },
                        eval_cache,
                        iterative_deepening,
                        search_algorithm,
                    ))))
                }
                HeuristicConfig::Balanced => {
                    Ok(AgentType::ExplicitSets(Box::new(MinimaxAgent::new(
                        self.depth,
                        ExplicitSetsWeightedFeatures {
                            closeness_to_sets_weight: 50,
                            opp_closeness_to_sets_weight: 50,
                            owned_intersections_weight: 50,
                            opp_owned_intersections_weight: 50,
                            empty_intersections_weight: 50,
                            opp_empty_intersections_weight: 50,
                            discarded_sets_weight: 50,
                        },
                        eval_cache,
                        iterative_deepening,
                        search_algorithm,
                    ))))
                }
                HeuristicConfig::Custom {
                    closeness_to_sets_weight,
                    opp_closeness_to_sets_weight,
                    owned_intersections_weight,
                    opp_owned_intersections_weight,
                    empty_intersections_weight,
                    opp_empty_intersections_weight,
                    discarded_sets_weight,
                } => Ok(AgentType::ExplicitSets(Box::new(MinimaxAgent::new(
                    self.depth,
                    ExplicitSetsWeightedFeatures {
                        closeness_to_sets_weight,
                        opp_closeness_to_sets_weight,
                        owned_intersections_weight,
                        opp_owned_intersections_weight,
                        empty_intersections_weight,
                        opp_empty_intersections_weight,
                        discarded_sets_weight,
                    },
                    eval_cache,
                    iterative_deepening,
                    search_algorithm,
                )))),
            },
            ActiveGame::FixedConnection(_) => {
                anyhow::bail!("Minimax not available for this game type")
            }
        }
    }
}

impl Default for MinimaxConfig {
    fn default() -> Self {
        Self {
            search_algorithm: SearchAlgorithm::AlphaBeta,
            heuristic: HeuristicConfig::default(),
            depth: 4,
            eval_cache: false,
            iter_deep: false,
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub enum HeuristicConfig {
    #[default]
    Attacker,
    Defender,
    Balanced,
    Custom {
        closeness_to_sets_weight: i32,
        opp_closeness_to_sets_weight: i32,
        owned_intersections_weight: i32,
        opp_owned_intersections_weight: i32,
        empty_intersections_weight: i32,
        opp_empty_intersections_weight: i32,
        discarded_sets_weight: i32,
    },
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub enum PlayerControllerConfig {
    #[default]
    Human,
    Random,
    Minimax(MinimaxConfig),
}

#[derive(Debug, Default, Clone)]
pub struct ControllerSelectionState {
    pub first_player_config: Option<PlayerControllerConfig>,
    pub second_player_config: Option<PlayerControllerConfig>,
}

impl ControllerSelectionState {
    pub fn are_both_selected(&self) -> bool {
        self.first_player_config.is_some() && self.second_player_config.is_some()
    }

    pub fn player_controller_config_mut(
        &mut self,
        player_id: PlayerId,
    ) -> &mut Option<PlayerControllerConfig> {
        if player_id.is_first() {
            &mut self.first_player_config
        } else if player_id.is_second() {
            &mut self.second_player_config
        } else {
            unreachable!()
        }
    }
}

pub fn show_player_role_combobox(
    ui: &mut egui::Ui,
    player_id: PlayerId,
    player_role: &mut PlayerRole,
) {
    let label = if player_id.is_first() {
        "First Player's Role".to_string()
    } else if player_id.is_second() {
        "Second Player's Role".to_string()
    } else {
        format!("Player {player_id} Role")
    };

    egui::ComboBox::from_label(label)
        .selected_text(format! {"{player_role}"})
        .show_ui(ui, |ui| {
            ui.selectable_value(player_role, PlayerRole::Maker, "Maker");
            ui.selectable_value(player_role, PlayerRole::Breaker, "Breaker");
            ui.selectable_value(player_role, PlayerRole::Avoider, "Avoider");
            ui.selectable_value(player_role, PlayerRole::Enforcer, "Enforcer");
        });
}
