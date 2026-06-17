use std::collections::{HashMap, HashSet};

use egui::{Color32, Painter, Pos2, Response, Stroke, Vec2};
use poset_game::{
    game::{
        board::{
            self,
            poset::{self},
        },
        rules::{Player, PlayerId},
    },
    pattern::explicit_sets::WinningSet,
};
use serde::{Deserialize, Serialize};

use crate::editor_screen::{EditMode, EvaluatorConfig};

const BASE_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(128, 128, 128, 60);
const NODE_INDEX_COLOR: Color32 = Color32::WHITE;
const HOVERED_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(50, 190, 50, 40);
const SELECTED_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(180, 150, 30, 120);
const PLAYER_ONE_NODE_COLOR: Color32 = Color32::RED;
const PLAYER_TWO_NODE_COLOR: Color32 = Color32::BLUE;
const BASE_NOVE_OUTLINE_COLOR: Color32 = Color32::WHITE;
const SOURCE_NODE_OUTLINE_COLOR: Color32 = Color32::DARK_RED;
const WINNING_SET_NODE_OUTLINE_COLOR: Color32 = Color32::GREEN;

const NODE_OUTLINE_WIDTH: f32 = 3.0;

type ScreenPos = Pos2;
pub type BoardPosition = board::Position;
pub type Poset = poset::Poset<BoardPosition>;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CanvasPos {
    x: f32,
    y: f32,
}

impl CanvasPos {
    fn distance(self, other: Self) -> f32 {
        ScreenPos::from(self).distance(ScreenPos::from(other))
    }
}

impl From<ScreenPos> for CanvasPos {
    fn from(p: ScreenPos) -> Self {
        CanvasPos { x: p.x, y: p.y }
    }
}

impl From<Vec2> for CanvasPos {
    fn from(v: Vec2) -> Self {
        Self { x: v.x, y: v.y }
    }
}

impl From<CanvasPos> for ScreenPos {
    fn from(p: CanvasPos) -> Self {
        ScreenPos { x: p.x, y: p.y }
    }
}

impl From<CanvasPos> for Vec2 {
    fn from(p: CanvasPos) -> Self {
        Self { x: p.x, y: p.y }
    }
}

fn screen_to_canvas(
    screen_pos: ScreenPos,
    viewport_origin: ScreenPos,
    zoom: f32,
    pan: Vec2,
) -> CanvasPos {
    ((screen_pos - viewport_origin - pan) / zoom).into()
}

fn canvas_to_screen(
    canvas_pos: CanvasPos,
    viewport_origin: ScreenPos,
    zoom: f32,
    pan: Vec2,
) -> ScreenPos {
    viewport_origin + pan + Vec2::from(canvas_pos) * zoom
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Layout {
    pub node_positions: HashMap<BoardPosition, CanvasPos>,
}

impl Layout {
    pub fn grid(m: usize, n: usize, size: f32, viewport_origin: ScreenPos) -> Self {
        let mut layout = HashMap::new();

        let grid_width = (n as f32) * size;
        let grid_height = (m as f32) * size;

        let bottom_left_x = viewport_origin.x - grid_width / 2.0;
        let bottom_left_y = viewport_origin.y - grid_height / 2.0;
        for i in 0..n {
            for j in 0..m {
                let index = (i * m + j).into();
                let x = bottom_left_x + (j as f32) * size;
                let y = bottom_left_y + ((n - 1 - i) as f32) * size;
                layout.insert(index, CanvasPos { x, y });
            }
        }

        Self {
            node_positions: layout,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WithLayout<T> {
    pub data: T,
    pub layout: Layout,
}

impl WithLayout<Poset> {
    pub fn add_node(&mut self, canvas_pos: CanvasPos) {
        let max_pos_index = self.layout.node_positions.keys().max();
        let board_pos = match max_pos_index {
            Some(pos) => (pos.index() + 1).into(),
            None => 0.into(),
        };
        self.data.add_element(board_pos);
        self.layout.node_positions.insert(board_pos, canvas_pos);
    }

    pub fn move_node(&mut self, board_pos: &BoardPosition, delta: Vec2) {
        if let Some(canvas_pos) = self.layout.node_positions.get_mut(board_pos) {
            canvas_pos.x += delta.x;
            canvas_pos.y += delta.y;
        }
    }

    pub fn delete_node(&mut self, board_pos: &BoardPosition) {
        self.data.remove_element(board_pos);
        self.layout.node_positions.remove(board_pos);
    }

    pub fn add_edge(&mut self, a: BoardPosition, b: BoardPosition) -> anyhow::Result<()> {
        self.data.add_cover_checked(a, b)?;
        Ok(())
    }

    pub fn with_default_layout(poset: Poset) -> Self {
        todo!()
    }
}

#[derive(Serialize, Deserialize)]
pub struct BoardConfig {
    pub poset: Poset,
    pub evaluator_config: EvaluatorConfig,
}

#[derive(Debug, Clone, Copy)]
pub enum NodeShape {
    Circle { radius: f32 },
    Square { side: f32 },
    Hexagon { side: f32 },
}

impl NodeShape {
    fn size(self) -> f32 {
        match self {
            NodeShape::Circle { radius } => radius,
            NodeShape::Square { side } => side,
            NodeShape::Hexagon { side } => side,
        }
    }
}

impl Default for NodeShape {
    fn default() -> Self {
        Self::Circle { radius: 50.0 }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct NodeColorMode<'a> {
    pub hovered: Option<BoardPosition>,
    pub selected: Option<&'a HashSet<BoardPosition>>,
    pub claimed: Option<&'a HashMap<BoardPosition, Player>>,
    pub source_node: Option<&'a BoardPosition>,
    pub winning_set: Option<&'a HashSet<BoardPosition>>,
}

impl<'a> NodeColorMode<'a> {
    pub fn new(
        hovered: Option<BoardPosition>,
        selected: Option<&'a HashSet<BoardPosition>>,
        claimed: Option<&'a HashMap<BoardPosition, Player>>,
        source_node: Option<&'a BoardPosition>,
        winning_set: Option<&'a HashSet<BoardPosition>>,
    ) -> Self {
        Self {
            hovered,
            selected,
            claimed,
            source_node,
            winning_set,
        }
    }

    fn paint_node(
        &self,
        painter: &Painter,
        screen_pos: ScreenPos,
        pos: &BoardPosition,
        shape_size: f32,
    ) {
        let mut color = if self.selected.is_some_and(|s| s.contains(pos)) {
            SELECTED_NODE_COLOR
        } else if self.claimed.is_some_and(|m| m.contains_key(pos)) {
            let player_id = self.claimed.unwrap().get(pos).unwrap().id();
            if player_id == 1.into() {
                PLAYER_ONE_NODE_COLOR
            } else if player_id == 2.into() {
                PLAYER_TWO_NODE_COLOR
            } else {
                BASE_NODE_COLOR
            }
        } else {
            BASE_NODE_COLOR
        };

        if self.hovered.is_some_and(|p| &p == pos) {
            color = color.gamma_multiply(2.0);
            color = color.blend(HOVERED_NODE_COLOR);
        }

        painter.circle_filled(screen_pos, shape_size, color);

        let outline_color = if self.source_node.is_some_and(|p| p == pos) {
            SOURCE_NODE_OUTLINE_COLOR
        } else if self.winning_set.is_some_and(|s| s.contains(pos)) {
            WINNING_SET_NODE_OUTLINE_COLOR
        } else {
            BASE_NOVE_OUTLINE_COLOR
        };

        painter.circle_stroke(
            screen_pos,
            shape_size,
            Stroke::new(NODE_OUTLINE_WIDTH, outline_color),
        );
    }
}

impl<'a> Default for NodeColorMode<'a> {
    fn default() -> Self {
        Self {
            hovered: Default::default(),
            selected: Default::default(),
            claimed: Default::default(),
            source_node: Default::default(),
            winning_set: Default::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PosetRenderer {
    pub node_shape: NodeShape,
    pub pan: Vec2,
    pub zoom: f32,
    pub hovered_node: Option<BoardPosition>,
}

impl PosetRenderer {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        poset_with_layout: &WithLayout<Poset>,
        overlay: Option<EvaluatorOverlay<'_>>,
        color_mode: &NodeColorMode<'_>,
        edit_mode: Option<&EditMode>,
    ) -> PosetInteraction {
        let mut poset_interaction = PosetInteraction::default();

        let desired_size = ui.available_size();
        let (response, painter) = ui.allocate_painter(desired_size, egui::Sense::click_and_drag());
        let viewport_origin = response.rect.min;

        let canvas_shape_size = self.node_shape.size();

        let interacted_node = self.interacted_node(
            viewport_origin,
            poset_with_layout,
            canvas_shape_size,
            &response,
        );

        self.hovered_node = self.find_hovered_node(
            viewport_origin,
            poset_with_layout,
            canvas_shape_size,
            &response,
        );

        self.paint_edges(&painter, poset_with_layout, viewport_origin);
        self.paint_nodes(
            &painter,
            poset_with_layout,
            viewport_origin,
            canvas_shape_size,
            color_mode,
        );

        if response.dragged() && interacted_node.is_some() {
            poset_interaction.dragged_node =
                Some((interacted_node.unwrap(), response.drag_delta()));
        }

        if response.dragged() && self.hovered_node.is_none() {
            self.pan += response.drag_delta();
        }

        if response.clicked() && interacted_node.is_none() {
            poset_interaction.clicked_canvas = Some(screen_to_canvas(
                response.interact_pointer_pos().unwrap(),
                viewport_origin,
                self.zoom,
                self.pan,
            ));
        }

        if response.clicked() && interacted_node.is_some() {
            poset_interaction.clicked_node = Some(interacted_node.unwrap())
        }

        poset_interaction
    }

    fn paint_nodes(
        &self,
        painter: &Painter,
        positioned_poset: &WithLayout<Poset>,
        viewport_origin: ScreenPos,
        shape_size: f32,
        color_mode: &NodeColorMode<'_>,
    ) {
        for (board_pos, canvas_pos) in positioned_poset.layout.node_positions.iter() {
            let screen_pos = canvas_to_screen(*canvas_pos, viewport_origin, self.zoom, self.pan);
            color_mode.paint_node(painter, screen_pos, board_pos, shape_size);

            painter.text(
                screen_pos,
                egui::Align2::CENTER_CENTER,
                format!("{}", board_pos),
                egui::FontId::proportional(shape_size * 0.9),
                NODE_INDEX_COLOR,
            );
        }
    }

    fn paint_edges(
        &self,
        painter: &Painter,
        positioned_poset: &WithLayout<Poset>,
        viewport_origin: ScreenPos,
    ) {
        for (a, b) in positioned_poset.data.covers() {
            let a_canvas_pos = positioned_poset
                .layout
                .node_positions
                .get(a)
                .expect("node should be valid");
            let a_screen_pos =
                canvas_to_screen(*a_canvas_pos, viewport_origin, self.zoom, self.pan);
            let b_canvas_pos = positioned_poset
                .layout
                .node_positions
                .get(b)
                .expect("node should be valid");
            let b_screen_pos =
                canvas_to_screen(*b_canvas_pos, viewport_origin, self.zoom, self.pan);

            let vec = b_screen_pos - a_screen_pos;

            painter.arrow(a_screen_pos, vec, egui::Stroke::new(3.0, Color32::WHITE));
        }
    }

    pub fn find_hovered_node(
        &self,
        viewport_origin: ScreenPos,
        positioned_poset: &WithLayout<Poset>,
        canvas_shape_size: f32,
        response: &Response,
    ) -> Option<BoardPosition> {
        let hover_pointer_canvas = match response.hover_pos() {
            Some(pointer_pos) => Some(screen_to_canvas(
                pointer_pos,
                viewport_origin,
                self.zoom,
                self.pan,
            )),
            None => None,
        };

        match hover_pointer_canvas {
            Some(pointer_canvas) => positioned_poset
                .layout
                .node_positions
                .iter()
                .find(|(_, canvas_pos)| canvas_pos.distance(pointer_canvas) <= canvas_shape_size)
                .map(|(&pos, _)| pos),
            None => None,
        }
    }

    fn interacted_node(
        &self,
        viewport_origin: ScreenPos,
        positioned_poset: &WithLayout<Poset>,
        canvas_shape_size: f32,
        response: &Response,
    ) -> Option<BoardPosition> {
        let interact_pointer_canvas = match response.interact_pointer_pos() {
            Some(pointer_pos) => Some(screen_to_canvas(
                pointer_pos,
                viewport_origin,
                self.zoom,
                self.pan,
            )),
            None => None,
        };

        match interact_pointer_canvas {
            Some(pointer_canvas) => positioned_poset
                .layout
                .node_positions
                .iter()
                .find(|(_, canvas_pos)| canvas_pos.distance(pointer_canvas) <= canvas_shape_size)
                .map(|(&pos, _)| pos),
            None => None,
        }
    }
}

impl Default for PosetRenderer {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            node_shape: Default::default(),
            pan: Default::default(),
            hovered_node: Default::default(),
        }
    }
}

#[derive(Default)]
pub struct PosetInteraction {
    pub hovered_node: Option<BoardPosition>,
    pub clicked_node: Option<BoardPosition>,
    pub clicked_canvas: Option<CanvasPos>,
    pub dragged_node: Option<(BoardPosition, Vec2)>,
}

pub enum EvaluatorOverlay<'a> {
    ExplicitSets {
        winning_sets: &'a [WinningSet],
        highlight_mode: ExplicitSetsHighlight,
    },
    FixedConnection {
        terminal_nodes: &'a HashMap<PlayerId, HashSet<BoardPosition>>,
        neighbor_edges: &'a [(BoardPosition, BoardPosition)],
        show_neighbor_edges: bool,
    },
}

pub enum ExplicitSetsHighlight {
    AllSets,
    HoveredNode,
}
