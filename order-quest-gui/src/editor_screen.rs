use std::collections::HashSet;

use egui::{Layout, Vec2};
use poset_game::{
    game::rules::{PlayerId, PlayerRole},
    pattern::{explicit_sets::WinningSet, fixed_connection::FixedConnectionConfig},
};

use crate::{
    board_renderer::{
        BASE_NODE_OUTLINE_COLOR, BoardRenderer, EvaluatorOverlay, NODE_OUTLINE_WIDTH, NodePainter,
        PLAYER_ONE_TERMINAL_NODE_COLOR, PLAYER_TWO_TERMINAL_NODE_COLOR, PosetInteraction,
        coords::{CanvasPos, ScreenPos, canvas_to_screen},
        node_shape::{HexOrientation, NodeShape, SquareOrientation},
        paint_cover_edge, paint_neighbor_edge,
        poset_layout::{BoardPosition, PosetLayout, WithLayout},
    },
    game_screen::{BoardConfig, EvaluatorConfig, RulesConfig},
    storage::{
        self,
        contents::{ContentLevel, DialogRequest, SaveLoadMenu},
    },
};

#[derive(Debug, Default, Clone)]
pub struct EditorState {
    pub rules: WithLayout<RulesConfig>,

    pub renderer: BoardRenderer,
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
            let viewport_origin = ui.min_rect().min;

            let evaluator_overlay = self
                .rules
                .data
                .board
                .evaluator_config
                .new_evaluator_overlay();

            let node_painter = self.edit_mode.new_node_painter(self.renderer.hovered_node);

            let interaction = self.renderer.show(
                ui,
                &self.rules.data.board.poset,
                &self.rules.poset_layout,
                evaluator_overlay.as_ref(),
                &node_painter,
            );

            self.edit_mode.paint_edit_mode(
                ui,
                &interaction,
                &self.rules.poset_layout,
                viewport_origin,
                self.renderer.zoom,
                self.renderer.pan,
                &node_painter,
                evaluator_overlay.as_ref(),
            );

            if let Some(node_clicked) = interaction.clicked_node {
                match &mut self.edit_mode {
                    EditMode::AddCoverEdge { pending_source } => match pending_source {
                        Some(source) => {
                            if let Err(e) = self.rules.add_cover(*source, node_clicked) {
                                self.last_error = Some(e.to_string());
                            } else {
                                *pending_source = None;
                            }
                        }
                        None => {
                            *pending_source = Some(node_clicked);
                        }
                    },
                    EditMode::AddNeighborEdge { pending_source } => match pending_source {
                        Some(source) => {
                            if let Err(e) = self.rules.add_neighbor_edge(*source, node_clicked) {
                                self.last_error = Some(e.to_string());
                            } else {
                                *pending_source = None;
                            }
                        }
                        None => {
                            self.edit_mode = EditMode::AddNeighborEdge {
                                pending_source: Some(node_clicked),
                            }
                        }
                    },
                    EditMode::Delete => self.rules.delete_node(&node_clicked),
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
                    EditMode::MoveNode { moving_node } => {
                        if moving_node.is_none() {
                            *moving_node = Some(node_clicked);
                            self.rules.remove_node_from_layout(&node_clicked);
                        }
                    }
                    _ => (),
                }
            }

            if let Some(canvas_pos) = interaction.clicked_canvas {
                match &mut self.edit_mode {
                    EditMode::PlaceNode => {
                        if self
                            .rules
                            .poset_layout
                            .canvas_position_available(canvas_pos)
                        {
                            self.rules.add_node(canvas_pos)
                        }
                    }
                    EditMode::MoveNode { moving_node } => {
                        if let Some(node) = moving_node {
                            if self
                                .rules
                                .poset_layout
                                .canvas_position_available(canvas_pos)
                            {
                                self.rules.place_node_in_layout(*node, canvas_pos);
                                *moving_node = None;
                            }
                        }
                    }
                    EditMode::AssignTerminalNode { player_id } => {
                        if self
                            .rules
                            .poset_layout
                            .canvas_position_available(canvas_pos)
                        {
                            self.rules.assign_terminal_node(canvas_pos, *player_id);
                        }
                    }
                    EditMode::AddCoverEdge { pending_source } => *pending_source = None,
                    EditMode::AddNeighborEdge { pending_source } => *pending_source = None,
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
                EditorLevel::Evaluator => self.show_config_level_tools(ui),
                EditorLevel::Rules => self.show_rules_level_tools(ui),
            }
            ui.group(|ui| {
                if ui.button("Delete").clicked() {
                    self.edit_mode = EditMode::Delete;
                }
                if ui.button("Move node").clicked() {
                    self.edit_mode = EditMode::MoveNode { moving_node: None };
                }
                if ui.button("Select").clicked() {
                    match self.edit_mode {
                        EditMode::Select { selected: _ } => (),
                        _ => self.edit_mode.new_selection(),
                    }
                }
            });
        });
    }

    fn show_level_options(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            if ui
                .add_enabled(
                    !matches!(self.current_level, EditorLevel::Poset),
                    egui::Button::new("Poset"),
                )
                .clicked()
            {
                self.current_level = EditorLevel::Poset;
                self.edit_mode = EditMode::PlaceNode;
            }
            if ui
                .add_enabled(
                    !matches!(self.current_level, EditorLevel::Evaluator),
                    egui::Button::new("Pattern Evaluator"),
                )
                .clicked()
            {
                self.current_level = EditorLevel::Evaluator;
                self.edit_mode.new_selection();
            }
            if ui
                .add_enabled(
                    !matches!(self.current_level, EditorLevel::Rules),
                    egui::Button::new("Rules"),
                )
                .clicked()
            {
                self.current_level = EditorLevel::Rules;
                match &self.rules.data.board.evaluator_config {
                    EvaluatorConfig::ExplicitSets(_) => self.edit_mode.new_winning_set(),
                    EvaluatorConfig::FixedConnection(_) => {
                        self.edit_mode = EditMode::AddNeighborEdge {
                            pending_source: None,
                        };
                    }
                }
            }
        });
    }

    fn show_poset_level_tools(&mut self, ui: &mut egui::Ui) {
        self.show_level_options(ui);
        self.show_poset_layout_config(ui);
        ui.group(|ui| {
            if ui.button("Add node").clicked() {
                self.edit_mode = EditMode::PlaceNode;
            }
            if ui.button("Add cover").clicked() {
                self.edit_mode = EditMode::AddCoverEdge {
                    pending_source: None,
                };
            }
        });
    }

    fn show_config_level_tools(&mut self, ui: &mut egui::Ui) {
        self.show_level_options(ui);
        let eval_config = &mut self.rules.data.board.evaluator_config;

        ui.group(|ui| {
            ui.label("Select evaluator");
            if ui
                .selectable_value(
                    eval_config,
                    EvaluatorConfig::ExplicitSets(vec![]),
                    "Explicit sets",
                )
                .clicked()
            {
                self.edit_mode.new_winning_set();
            };
            if ui
                .selectable_value(
                    eval_config,
                    EvaluatorConfig::FixedConnection(FixedConnectionConfig::new_empty()),
                    "Fixed connection",
                )
                .clicked()
            {
                self.edit_mode = EditMode::AddNeighborEdge {
                    pending_source: None,
                };
            }
        });
        match &mut self.rules.data.board.evaluator_config {
            EvaluatorConfig::ExplicitSets(sets) => {
                ui.group(|ui| {
                    if ui.button("Define winning set").clicked() {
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
                });
            }
            EvaluatorConfig::FixedConnection(_) => {
                ui.group(|ui| {
                    if ui.button("Add neighbor edge").clicked() {
                        self.edit_mode = EditMode::AddNeighborEdge {
                            pending_source: None,
                        }
                    };
                    ui.group(|ui| {
                        if ui.button("Assign terminal node").clicked() {
                            self.edit_mode = EditMode::AssignTerminalNode {
                                player_id: PlayerId::first_id(),
                            };
                        }
                        match &mut self.edit_mode {
                            EditMode::AssignTerminalNode { player_id } => {
                                ui.selectable_value(
                                    player_id,
                                    PlayerId::first_id(),
                                    "First Player",
                                );
                                ui.selectable_value(
                                    player_id,
                                    PlayerId::second_id(),
                                    "Second Player",
                                );
                            }
                            _ => {}
                        }
                    });
                });
            }
        }
    }

    fn show_rules_level_tools(&mut self, ui: &mut egui::Ui) {
        self.show_level_options(ui);
        ui.group(|ui| {
            egui::ComboBox::from_label("First Player")
                .selected_text(format! {"{:?}", self.rules.data.first_player_role})
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.rules.data.first_player_role,
                        PlayerRole::Maker,
                        "Maker",
                    );
                    ui.selectable_value(
                        &mut self.rules.data.first_player_role,
                        PlayerRole::Breaker,
                        "Breaker",
                    );
                    ui.selectable_value(
                        &mut self.rules.data.first_player_role,
                        PlayerRole::Avoider,
                        "Avoider",
                    );
                    ui.selectable_value(
                        &mut self.rules.data.first_player_role,
                        PlayerRole::Enforcer,
                        "Enforcer",
                    );
                });

            egui::ComboBox::from_label("Second Player")
                .selected_text(format! {"{:?}", self.rules.data.second_player_role})
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.rules.data.second_player_role,
                        PlayerRole::Maker,
                        "Maker",
                    );
                    ui.selectable_value(
                        &mut self.rules.data.second_player_role,
                        PlayerRole::Breaker,
                        "Breaker",
                    );
                    ui.selectable_value(
                        &mut self.rules.data.second_player_role,
                        PlayerRole::Avoider,
                        "Avoider",
                    );
                    ui.selectable_value(
                        &mut self.rules.data.second_player_role,
                        PlayerRole::Enforcer,
                        "Enforcer",
                    );
                });
        });
    }

    pub fn show_poset_layout_config(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            let current_text = match self.rules.poset_layout {
                PosetLayout::Free { .. } => "Freeform layout",
                PosetLayout::SquareGrid { .. } => "Square grid",
                PosetLayout::HexGrid { .. } => "Hexagonal grid",
            };
            egui::ComboBox::from_label("Layout type")
                .selected_text(current_text)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(
                            &mut self.rules.poset_layout,
                            PosetLayout::default_free(),
                            "Freeform layout",
                        )
                        .clicked()
                    {
                        self.rules.data.board = BoardConfig::default();
                    };
                    if ui
                        .selectable_value(
                            &mut self.rules.poset_layout,
                            PosetLayout::default_square_grid(),
                            "Square grid",
                        )
                        .clicked()
                    {
                        self.rules.data.board = BoardConfig::default();
                    };
                    if ui
                        .selectable_value(
                            &mut self.rules.poset_layout,
                            PosetLayout::default_hexagonal_grid(),
                            "Hexagonal grid",
                        )
                        .clicked()
                    {
                        self.rules.data.board = BoardConfig::default();
                    };
                });
            match &mut self.rules.poset_layout {
                PosetLayout::HexGrid {
                    orientation,
                    node_shape,
                    ..
                } => {
                    ui.horizontal(|ui| {
                        ui.selectable_value(orientation, HexOrientation::PointyTop, "Pointy top");
                        ui.selectable_value(orientation, HexOrientation::FlatTop, "Flat top");
                    });
                    match node_shape {
                        NodeShape::Hexagon {
                            orientation: shape_orientation,
                            ..
                        } => *shape_orientation = orientation.clone(),
                        _ => {}
                    }
                }
                PosetLayout::SquareGrid {
                    orientation,
                    node_shape,
                    ..
                } => {
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            orientation,
                            SquareOrientation::PointyTop,
                            "Pointy top",
                        );
                        ui.selectable_value(orientation, SquareOrientation::FlatTop, "Flat top");
                    });
                    match node_shape {
                        NodeShape::Square {
                            orientation: shape_orientation,
                            ..
                        } => *shape_orientation = orientation.clone(),
                        _ => {}
                    }
                }
                _ => {}
            }
            self.rules.poset_layout.show_node_shape_selection(ui);
        });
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
            DialogRequest::Save { file_type, name } => {
                self.rules.clone().save_as(file_type, name, None, vec![])
            }
            DialogRequest::Load { file_type, name } => self.rules.load_as(file_type, &name),
        }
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
    Evaluator,
    Rules,
}

impl std::fmt::Display for EditorLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            EditorLevel::Poset => String::from("Poset"),
            EditorLevel::Evaluator => String::from("Pattern Evaluator"),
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
    MoveNode {
        moving_node: Option<BoardPosition>,
    },
    AddCoverEdge {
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

    fn new_node_painter(&self, hovered_node: Option<BoardPosition>) -> NodePainter<'_> {
        let selected = match self {
            EditMode::Select { selected } => Some(selected),
            _ => None,
        };
        let claimed = None;
        let source_node = match self {
            EditMode::AddCoverEdge { pending_source } => pending_source.as_ref(),
            EditMode::AddNeighborEdge { pending_source } => pending_source.as_ref(),
            _ => None,
        };
        let winning_set = match self {
            EditMode::DefineWinningSet { current_set } => Some(current_set),
            _ => None,
        };

        NodePainter::new(hovered_node, selected, claimed, source_node, winning_set)
    }

    fn paint_edit_mode(
        &self,
        ui: &mut egui::Ui,
        interaction: &PosetInteraction,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
        zoom: f32,
        pan: Vec2,
        node_painter: &NodePainter,
        overlay: Option<&EvaluatorOverlay>,
    ) {
        let painter = ui.painter();

        match self {
            EditMode::PlaceNode => {
                if let Some(canvas_pos) = interaction.hovered_canvas {
                    let board_pos = &next_board_pos_from_indices(
                        layout.board_positions().map(|pos| pos.index()).collect(),
                    );
                    let center = canvas_to_screen(canvas_pos, viewport_origin, zoom, pan);
                    node_painter.paint(
                        painter,
                        center,
                        board_pos,
                        layout.node_shape(),
                        zoom,
                        overlay,
                    );
                }
            }
            EditMode::MoveNode { moving_node } => {
                if let Some(node) = moving_node
                    && let Some(canvas_pos) = interaction.hovered_canvas
                {
                    ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::Grabbing);

                    let center = canvas_to_screen(canvas_pos, viewport_origin, zoom, pan);
                    node_painter.paint(painter, center, node, layout.node_shape(), zoom, overlay);
                } else {
                    ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::Grab);
                }
            }
            EditMode::AddCoverEdge { pending_source } => {
                if let Some(canvas_pos) = interaction.hovered_canvas
                    && let Some(node) = pending_source
                    && let Some(source_screen_pos) =
                        layout.get_screen_pos(node, viewport_origin, zoom, pan)
                {
                    let hovered_screen_pos =
                        canvas_to_screen(canvas_pos, viewport_origin, zoom, pan);
                    paint_cover_edge(
                        painter,
                        source_screen_pos,
                        hovered_screen_pos,
                        layout.node_shape().screen_size(zoom),
                    );
                }
            }
            EditMode::Delete => {
                if let Some(node) = interaction.hovered_node
                    && let Some(screen_pos) =
                        layout.get_screen_pos(&node, viewport_origin, zoom, pan)
                {
                    ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::NotAllowed);

                    let cross_size = layout.node_shape().screen_size(zoom) / 2.0;

                    let p0 = screen_pos + Vec2::from((-cross_size, -cross_size));
                    let p1 = screen_pos + Vec2::from((cross_size, cross_size));
                    let p2 = screen_pos + Vec2::from((-cross_size, cross_size));
                    let p3 = screen_pos + Vec2::from((cross_size, -cross_size));

                    painter.line_segment([p0, p1], egui::Stroke::new(2.0, egui::Color32::RED));
                    painter.line_segment([p2, p3], egui::Stroke::new(2.0, egui::Color32::RED));
                }
            }
            EditMode::DefineWinningSet { .. } => {}
            EditMode::AssignTerminalNode { player_id } => {
                if let Some(canvas_pos) = interaction.hovered_canvas {
                    let potential_node = layout.node_shape();
                    let center = canvas_to_screen(canvas_pos, viewport_origin, zoom, pan);
                    let color = if player_id.is_first() {
                        PLAYER_ONE_TERMINAL_NODE_COLOR.gamma_multiply(0.5)
                    } else {
                        PLAYER_TWO_TERMINAL_NODE_COLOR.gamma_multiply(0.5)
                    };
                    let stroke = if layout.canvas_position_available(canvas_pos) {
                        egui::Stroke::new(
                            NODE_OUTLINE_WIDTH,
                            BASE_NODE_OUTLINE_COLOR.gamma_multiply(0.5),
                        )
                    } else {
                        egui::Stroke::new(
                            NODE_OUTLINE_WIDTH,
                            egui::Color32::RED.gamma_multiply(0.5),
                        )
                    };
                    potential_node.paint(painter, center, color, stroke, zoom);
                }
            }
            EditMode::AddNeighborEdge { pending_source } => {
                if let Some(canvas_pos) = interaction.hovered_canvas
                    && let Some(node) = pending_source
                    && let Some(source_screen_pos) =
                        layout.get_screen_pos(node, viewport_origin, zoom, pan)
                {
                    let hovered_screen_pos =
                        canvas_to_screen(canvas_pos, viewport_origin, zoom, pan);
                    paint_neighbor_edge(painter, source_screen_pos, hovered_screen_pos);
                }
            }
            EditMode::Select { .. } => {}
        }
    }
}

impl Default for EditMode {
    fn default() -> Self {
        Self::PlaceNode
    }
}

impl WithLayout<RulesConfig> {
    pub fn add_node(&mut self, canvas_pos: CanvasPos) {
        let mut board_positions: Vec<_> = self.poset_layout.board_positions().collect();
        board_positions.sort_unstable_by_key(|pos| pos.index());
        let board_pos = next_board_pos_from_indices(
            self.data
                .board
                .poset
                .elements()
                .map(|pos| pos.index())
                .collect(),
        );

        self.poset_layout.set_canvas_pos(board_pos, canvas_pos);
        self.data.board.poset.add_element(board_pos);
    }

    pub fn place_node_in_layout(&mut self, board_pos: BoardPosition, new_canvas_pos: CanvasPos) {
        self.poset_layout.set_canvas_pos(board_pos, new_canvas_pos);
    }

    pub fn remove_node_from_layout(&mut self, board_pos: &BoardPosition) {
        self.poset_layout.remove_pos(board_pos);
    }

    pub fn delete_node(&mut self, board_pos: &BoardPosition) {
        match &mut self.data.board.evaluator_config {
            EvaluatorConfig::ExplicitSets(winning_sets) => {
                winning_sets.retain(|s| !s.contains_pos(board_pos));
            }
            EvaluatorConfig::FixedConnection(fixed_connection_config) => {
                for terminal_set in fixed_connection_config.terminal_nodes_mut().values_mut() {
                    terminal_set.remove(board_pos);
                }
            }
        }
        self.data.board.poset.remove_element(board_pos);
        self.poset_layout.remove_pos(board_pos);
    }

    pub fn add_cover(&mut self, a: BoardPosition, b: BoardPosition) -> anyhow::Result<()> {
        self.data.board.poset.add_cover_checked(a, b)?;
        Ok(())
    }

    pub fn add_neighbor_edge(&mut self, a: BoardPosition, b: BoardPosition) -> anyhow::Result<()> {
        match &mut self.data.board.evaluator_config {
            EvaluatorConfig::ExplicitSets(_) => {
                anyhow::bail!("can only add neighbor edges for fixed connection evaluators")
            }
            EvaluatorConfig::FixedConnection(fixed_connection_config) => {
                fixed_connection_config.push_edge(a, b);
            }
        }
        Ok(())
    }

    pub fn assign_terminal_node(&mut self, canvas_pos: CanvasPos, player_id: PlayerId) {
        match &mut self.data.board.evaluator_config {
            EvaluatorConfig::ExplicitSets(_) => {}
            EvaluatorConfig::FixedConnection(fixed_connection_config) => {
                let mut board_positions: Vec<_> = self.poset_layout.board_positions().collect();
                board_positions.sort_unstable_by_key(|pos| pos.index());
                let board_pos = next_board_pos_from_indices(
                    self.poset_layout
                        .board_positions()
                        .map(|pos| pos.index())
                        .collect(),
                );

                fixed_connection_config.assign_terminal_node(board_pos, player_id);
                self.poset_layout.set_canvas_pos(board_pos, canvas_pos);
            }
        }
    }

    pub fn load_from_filename(filename: &storage::contents::FileName) -> anyhow::Result<Self> {
        crate::storage::contents::FileType::new(crate::storage::contents::ContentLevel::Rules, true)
            .load_file(filename)
    }
}

fn next_board_pos_from_indices(mut idx: Vec<usize>) -> BoardPosition {
    idx.sort_unstable();

    if idx.is_empty() || idx[0] != 0 {
        return 0.into();
    }
    if idx.len() == 1 {
        return 1.into();
    }

    for w in idx.windows(2) {
        if w[0] + 1 != w[1] {
            return (w[0] + 1).into();
        }
    }

    (idx[idx.len() - 1] + 1).into()
}
