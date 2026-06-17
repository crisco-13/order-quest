use std::collections::HashSet;

use egui::Layout;
use poset_game::{
    game::rules::{PlayerId, PlayerRole},
    pattern::{explicit_sets::WinningSet, fixed_connection::FixedConnectionConfig},
};
use serde::{Deserialize, Serialize};

use crate::{
    board_renderer::{
        BoardConfig, BoardPosition, EvaluatorOverlay, ExplicitSetsHighlight, NodeColorMode, Poset,
        PosetRenderer, WithLayout,
    },
    game_screen::RulesConfig,
    storage::contents::{
        self, ContentLevel, DialogRequest, FileName, FileType, SaveLoadMenu, SavedFile,
    },
};

#[derive(Debug, Default, Clone)]
pub struct EditorState {
    pub poset_with_layout: WithLayout<Poset>,
    pub evaluator_config: Option<EvaluatorConfig>,
    pub first_player_role: Option<PlayerRole>,
    pub second_player_role: Option<PlayerRole>,

    pub renderer: PosetRenderer,
    pub current_level: EditorLevel,
    pub edit_mode: EditMode,

    pub save_load_menu: SaveLoadMenu,
    pub last_error: Option<String>,
}

impl EditorState {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("editing top menu panel").show_inside(ui, |ui| {
            self.show_top_menu_panel(ui);
        });

        egui::Panel::left("editing tools panel").show_inside(ui, |ui| {
            self.show_tools_panel(ui);
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let evaluator_overlay = match &self.evaluator_config {
                Some(config) => config.new_evaluator_overlay(),
                None => None,
            };

            let node_color_mode = self
                .edit_mode
                .new_node_color_mode(self.renderer.hovered_node);

            let interaction = self.renderer.show(
                ui,
                &self.poset_with_layout,
                evaluator_overlay,
                &node_color_mode,
                Some(&self.edit_mode),
            );

            if let Some(node_clicked) = interaction.clicked_node {
                match &mut self.edit_mode {
                    EditMode::AddEdge { pending_source } => match pending_source {
                        Some(source) => {
                            if let Err(e) = self.poset_with_layout.add_edge(*source, node_clicked) {
                                self.last_error = Some(e.to_string());
                            } else {
                                self.edit_mode = EditMode::AddEdge {
                                    pending_source: None,
                                }
                            }
                        }
                        None => {
                            self.edit_mode = EditMode::AddEdge {
                                pending_source: Some(node_clicked),
                            }
                        }
                    },
                    EditMode::Delete => self.poset_with_layout.delete_node(&node_clicked),
                    EditMode::Select { selected } => {
                        if selected.contains(&node_clicked) {
                            selected.remove(&node_clicked)
                        } else {
                            selected.insert(node_clicked)
                        };
                    }
                    EditMode::DefineWinningSet { current_set } => {
                        if current_set.contains(&node_clicked) {
                            current_set.remove(&node_clicked)
                        } else {
                            current_set.insert(node_clicked)
                        };
                    }
                    _ => (),
                }
            }

            if let Some(canvas_pos) = interaction.clicked_canvas {
                match self.edit_mode {
                    EditMode::PlaceNode => self.poset_with_layout.add_node(canvas_pos),
                    _ => (),
                }
            }

            if let Some((board_pos, delta)) = interaction.dragged_node {
                match self.edit_mode {
                    EditMode::MoveNode => self.poset_with_layout.move_node(&board_pos, delta),
                    _ => (),
                }
            }
        });
    }

    fn show_top_menu_panel(&mut self, ui: &mut egui::Ui) {
        self.show_save_load(ui);
    }

    fn show_tools_panel(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(Layout::top_down(egui::Align::Center), |ui| {
            match self.current_level {
                EditorLevel::Poset => self.show_poset_level_tools(ui),
                EditorLevel::Config => self.show_config_level_tools(ui),
                EditorLevel::Rules => self.show_rules_level_tools(ui),
            }
            if ui.button("Select").clicked() {
                match self.edit_mode {
                    EditMode::Select { selected: _ } => (),
                    _ => self.edit_mode.new_selection(),
                }
            }
        });
    }

    fn show_poset_level_tools(&mut self, ui: &mut egui::Ui) {
        if ui.button("Add node").clicked() {
            self.edit_mode = EditMode::PlaceNode;
        }
        if ui.button("Move node").clicked() {
            self.edit_mode = EditMode::MoveNode;
        }
        if ui.button("Add Edge").clicked() {
            self.edit_mode = EditMode::AddEdge {
                pending_source: None,
            };
        }
        if ui.button("Delete").clicked() {
            self.edit_mode = EditMode::Delete;
        }
        if ui.button("Pattern Evaluator Config").clicked() {
            self.current_level = EditorLevel::Config;
        }
    }

    fn show_config_level_tools(&mut self, ui: &mut egui::Ui) {
        let eval_config = &mut self.evaluator_config;

        let current_text = match eval_config {
            Some(EvaluatorConfig::ExplicitSets(_)) => "Explicit Sets",
            Some(EvaluatorConfig::FixedConnection(_)) => "Fixed Connection",
            None => "",
        };
        egui::ComboBox::from_label("Evaluator Config")
            .selected_text(format! {"{}", current_text})
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(
                        matches!(eval_config, Some(EvaluatorConfig::ExplicitSets(_))),
                        "Explicit Sets",
                    )
                    .clicked()
                {
                    *eval_config = Some(EvaluatorConfig::ExplicitSets(vec![]));
                    self.edit_mode.new_winning_set();
                };
                if ui
                    .selectable_label(
                        matches!(eval_config, Some(EvaluatorConfig::FixedConnection(_))),
                        "Fixed Connection",
                    )
                    .clicked()
                {
                    *eval_config = Some(EvaluatorConfig::FixedConnection(
                        FixedConnectionConfig::default(),
                    ));
                    match self.edit_mode {
                        EditMode::Select { selected: _ } => (),
                        _ => self.edit_mode.new_selection(),
                    }
                };
            });
        match &mut self.evaluator_config {
            Some(EvaluatorConfig::ExplicitSets(sets)) => {
                if ui.button("Winning set").clicked() {
                    self.edit_mode.new_winning_set();
                }
                if ui.button("Finish set").clicked() {
                    match &self.edit_mode {
                        EditMode::DefineWinningSet { current_set } => {
                            match WinningSet::try_from(current_set.clone()) {
                                Ok(set) => {
                                    sets.push(set);
                                    self.edit_mode.new_winning_set();
                                }
                                Err(_) => {}
                            }
                        }
                        _ => {}
                    }
                }
            }
            Some(EvaluatorConfig::FixedConnection(_)) => {
                if ui.button("Neighbor edge").clicked() {
                    self.edit_mode = EditMode::AddEdge {
                        pending_source: None,
                    }
                }
            }
            None => {}
        }

        if ui.button("Poset").clicked() {
            self.current_level = EditorLevel::Poset;
        }

        if ui.button("Rules").clicked() {
            self.current_level = EditorLevel::Rules;
        }
    }

    fn show_rules_level_tools(&mut self, ui: &mut egui::Ui) {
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

        if ui.button("Poset").clicked() {
            self.current_level = EditorLevel::Poset;
        }
        if ui.button("Config").clicked() {
            self.current_level = EditorLevel::Config;
        }
    }

    pub fn show_save_load(&mut self, ui: &mut egui::Ui) {
        let content_levels = ContentLevel::content_levels();
        if let Some(request) = self.save_load_menu.show(ui, &content_levels) {
            if let Err(e) = self.handle_dialog_request(request) {
                self.last_error = Some(e.to_string());
            }
        }
    }

    fn handle_dialog_request(&mut self, request: DialogRequest) -> anyhow::Result<()> {
        match request {
            DialogRequest::Save { file_type, name } => self.save_as(file_type, &name),
            DialogRequest::Load { file_type, name } => self.load_as(file_type, &name),
        }
    }

    fn save_as(&mut self, file_type: FileType, name: &FileName) -> anyhow::Result<()> {
        let metadata = contents::Metadata {
            name: name.to_string(),
            description: None,
            tags: vec![],
        };
        match (file_type.level, file_type.positioned) {
            (ContentLevel::Poset, true) => {
                let file = SavedFile::<WithLayout<Poset>> {
                    version: 1,
                    metadata,
                    data: self.poset_with_layout.clone(),
                };
                file_type.save_file(name, &file)
            }
            (ContentLevel::Poset, false) => {
                let file = SavedFile::<Poset> {
                    version: 1,
                    metadata,
                    data: self.poset_with_layout.data.clone(),
                };
                file_type.save_file(name, &file)
            }
            (ContentLevel::Board, true) => {
                let evaluator_config = self.evaluator_config.clone().ok_or_else(|| {
                    anyhow::anyhow!("define a pattern evaluator before saving a board")
                })?;
                let positioned_board = WithLayout::<BoardConfig> {
                    data: BoardConfig {
                        poset: self.poset_with_layout.data.clone(),
                        evaluator_config,
                    },
                    layout: self.poset_with_layout.layout.clone(),
                };
                let file = SavedFile::<WithLayout<BoardConfig>> {
                    version: 1,
                    metadata,
                    data: positioned_board,
                };
                file_type.save_file(name, &file)
            }
            (ContentLevel::Board, false) => {
                let evaluator_config = self.evaluator_config.clone().ok_or_else(|| {
                    anyhow::anyhow!("define a pattern evaluator before saving a board")
                })?;
                let board = BoardConfig {
                    poset: self.poset_with_layout.data.clone(),
                    evaluator_config,
                };
                let file = SavedFile::<BoardConfig> {
                    version: 1,
                    metadata,
                    data: board,
                };
                file_type.save_file(name, &file)
            }
            (ContentLevel::Rules, true) => {
                let evaluator_config = self.evaluator_config.clone().ok_or_else(|| {
                    anyhow::anyhow!("define a pattern evaluator before saving a ruleset")
                })?;
                let first_player_role = self.first_player_role.ok_or_else(|| {
                    anyhow::anyhow!("define both player roles before saving a ruleset")
                })?;
                let second_player_role = self.second_player_role.ok_or_else(|| {
                    anyhow::anyhow!("define both player roles before saving a ruleset")
                })?;
                let positioned_rules = WithLayout::<RulesConfig> {
                    data: RulesConfig {
                        board: BoardConfig {
                            poset: self.poset_with_layout.data.clone(),
                            evaluator_config,
                        },
                        first_player_role,
                        second_player_role,
                    },
                    layout: self.poset_with_layout.layout.clone(),
                };
                let file = SavedFile::<WithLayout<RulesConfig>> {
                    version: 1,
                    metadata,
                    data: positioned_rules,
                };
                file_type.save_file(name, &file)
            }
            (ContentLevel::Rules, false) => {
                let evaluator_config = self.evaluator_config.clone().ok_or_else(|| {
                    anyhow::anyhow!("define a pattern evaluator before saving a ruleset")
                })?;
                let first_player_role = self.first_player_role.ok_or_else(|| {
                    anyhow::anyhow!("define both player roles before saving a ruleset")
                })?;
                let second_player_role = self.second_player_role.ok_or_else(|| {
                    anyhow::anyhow!("define both player roles before saving a ruleset")
                })?;
                let rules = RulesConfig {
                    board: BoardConfig {
                        poset: self.poset_with_layout.data.clone(),
                        evaluator_config,
                    },
                    first_player_role,
                    second_player_role,
                };
                let file = SavedFile::<RulesConfig> {
                    version: 1,
                    metadata,
                    data: rules,
                };
                file_type.save_file(name, &file)
            }
        }
    }

    fn load_as(&mut self, file_type: FileType, name: &FileName) -> anyhow::Result<()> {
        match (file_type.level, file_type.positioned) {
            (ContentLevel::Poset, true) => {
                let file: SavedFile<WithLayout<Poset>> = file_type.load_file(name)?;
                self.poset_with_layout = file.data;
                self.evaluator_config = None;
            }
            (ContentLevel::Poset, false) => {
                let file: SavedFile<Poset> = file_type.load_file(name)?;
                self.poset_with_layout = WithLayout::<Poset>::with_default_layout(file.data);
                self.evaluator_config = None;
            }
            (ContentLevel::Board, true) => {
                let file: SavedFile<WithLayout<BoardConfig>> = file_type.load_file(name)?;
                self.poset_with_layout = WithLayout::<Poset> {
                    data: file.data.data.poset,
                    layout: file.data.layout,
                };
                self.evaluator_config = Some(file.data.data.evaluator_config);
            }
            (ContentLevel::Board, false) => {
                let file: SavedFile<BoardConfig> = file_type.load_file(name)?;
                self.poset_with_layout = WithLayout::<Poset>::with_default_layout(file.data.poset);
                self.evaluator_config = Some(file.data.evaluator_config);
            }
            (ContentLevel::Rules, true) => {
                let file: SavedFile<WithLayout<RulesConfig>> = file_type.load_file(name)?;
                self.poset_with_layout = WithLayout::<Poset> {
                    data: file.data.data.board.poset,
                    layout: file.data.layout,
                };
                self.evaluator_config = Some(file.data.data.board.evaluator_config);
                self.first_player_role = Some(file.data.data.first_player_role);
                self.second_player_role = Some(file.data.data.second_player_role);
            }
            (ContentLevel::Rules, false) => {
                let file: SavedFile<RulesConfig> = file_type.load_file(name)?;
                self.poset_with_layout =
                    WithLayout::<Poset>::with_default_layout(file.data.board.poset);
                self.evaluator_config = Some(file.data.board.evaluator_config);
                self.first_player_role = Some(file.data.first_player_role);
                self.second_player_role = Some(file.data.second_player_role);
            }
        }
        Ok(())
    }

    pub fn show_error(&self, ui: &mut egui::Ui) {
        if let Some(err) = &self.last_error {
            ui.colored_label(egui::Color32::RED, err);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorLevel {
    Poset,
    Config,
    Rules,
}

impl std::fmt::Display for EditorLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            EditorLevel::Poset => String::from("Poset"),
            EditorLevel::Config => String::from("Pattern Evaluator Config"),
            EditorLevel::Rules => String::from("Game Rules"),
        };
        write!(f, "{}", name)
    }
}

impl Default for EditorLevel {
    fn default() -> Self {
        Self::Poset
    }
}

#[derive(Debug, Clone)]
pub enum EditMode {
    // Poset level
    PlaceNode,
    MoveNode,
    AddEdge {
        pending_source: Option<BoardPosition>,
    },
    Delete,

    // Config level — varies by evaluator type
    DefineWinningSet {
        current_set: HashSet<BoardPosition>,
    },
    AssignTerminalNode {
        player_id: PlayerId,
    },
    AddNeighborEdge {
        pending_source: Option<BoardPosition>,
    },

    Select {
        selected: HashSet<BoardPosition>,
    }, // general selection, valid at any level
}

impl EditMode {
    fn new_winning_set(&mut self) {
        *self = Self::DefineWinningSet {
            current_set: HashSet::new(),
        };
    }

    fn new_selection(&mut self) {
        *self = Self::Select {
            selected: HashSet::new(),
        };
    }

    fn take_winning_set(self) -> Option<WinningSet> {
        match self {
            EditMode::DefineWinningSet { current_set } => match WinningSet::try_from(current_set) {
                Ok(set) => Some(set),
                Err(_) => None,
            },
            _ => None,
        }
    }

    fn new_node_color_mode(&self, hovered_node: Option<BoardPosition>) -> NodeColorMode<'_> {
        let selected = match self {
            EditMode::Select { selected } => Some(selected),
            _ => None,
        };
        let claimed = None;
        let source_node = match self {
            EditMode::AddEdge {
                pending_source: Some(source),
            } => Some(source),
            _ => None,
        };
        let winning_set = match self {
            EditMode::DefineWinningSet { current_set } => Some(current_set),
            _ => None,
        };

        NodeColorMode::new(hovered_node, selected, claimed, source_node, winning_set)
    }
}

impl Default for EditMode {
    fn default() -> Self {
        Self::PlaceNode
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EvaluatorConfig {
    ExplicitSets(Vec<WinningSet>),
    FixedConnection(FixedConnectionConfig),
}

impl EvaluatorConfig {
    fn new_evaluator_overlay(&self) -> Option<EvaluatorOverlay<'_>> {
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
