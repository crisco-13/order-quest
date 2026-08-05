use std::collections::{HashMap, HashSet};

use egui::{Color32, Painter, Pos2, Response, Stroke, Vec2};
use poset_game::{
    game::rules::{Player, PlayerId},
    pattern::explicit_sets::WinningSet,
};

use crate::board_renderer::{
    coords::{CanvasPos, ScreenPos, canvas_to_screen, screen_to_canvas},
    node_shape::NodeShape,
    poset_layout::{BoardPosition, Poset, PosetLayout},
};

pub mod coords;
pub mod node_shape;
pub mod poset_layout;

pub const COVER_EDGE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(150, 154, 160, 200);
pub const NEIGHBOR_EDGE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(200, 160, 70, 200);

pub const NODE_INDEX_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(212, 214, 218, 255);

pub const BASE_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(120, 122, 128, 50);
const HOVERED_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(94, 158, 168, 60);
const SELECTED_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(200, 160, 70, 110);

const PLAYER_ONE_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(196, 98, 90, 200);
const PLAYER_TWO_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(94, 140, 196, 200);
pub const PLAYER_ONE_TERMINAL_NODE_COLOR: Color32 =
    Color32::from_rgba_unmultiplied_const(206, 108, 100, 255);
pub const PLAYER_TWO_TERMINAL_NODE_COLOR: Color32 =
    Color32::from_rgba_unmultiplied_const(104, 150, 206, 255);

pub const BASE_NODE_OUTLINE_COLOR: Color32 =
    Color32::from_rgba_unmultiplied_const(212, 214, 218, 255);
const SOURCE_NODE_OUTLINE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(196, 90, 90, 255);
const WINNING_SET_NODE_OUTLINE_COLOR: Color32 =
    Color32::from_rgba_unmultiplied_const(126, 190, 200, 255);

pub const NODE_OUTLINE_WIDTH: f32 = 3.0;
pub const COVER_EDGE_WIDTH: f32 = 5.0;
pub const NEIGHBOR_EDGE_WIDTH: f32 = 2.0;

#[derive(Clone, Copy, PartialEq)]
pub struct NodePainter<'a> {
    pub hovered: Option<BoardPosition>,
    pub selected: Option<&'a HashSet<BoardPosition>>,
    pub claimed: Option<&'a HashMap<BoardPosition, Player>>,
    pub source_node: Option<&'a BoardPosition>,
    pub winning_set: Option<&'a HashSet<BoardPosition>>,
}

impl<'a> NodePainter<'a> {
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

    fn node_fill_color(
        &self,
        board_pos: &BoardPosition,
        overlay: Option<&EvaluatorOverlay>,
    ) -> Color32 {
        let mut color =
            if let Some(Some(player_id)) = overlay.map(|oe| oe.terminal_node_for(board_pos)) {
                if player_id.is_first() {
                    PLAYER_ONE_TERMINAL_NODE_COLOR
                } else {
                    PLAYER_TWO_TERMINAL_NODE_COLOR
                }
            } else if self.selected.is_some_and(|s| s.contains(board_pos)) {
                SELECTED_NODE_COLOR
            } else if self.claimed.is_some_and(|m| m.contains_key(board_pos)) {
                let player_id = self.claimed.unwrap().get(board_pos).unwrap().id();
                if player_id.is_first() {
                    PLAYER_ONE_NODE_COLOR
                } else if player_id.is_second() {
                    PLAYER_TWO_NODE_COLOR
                } else {
                    BASE_NODE_COLOR
                }
            } else {
                BASE_NODE_COLOR
            };

        if self.hovered.is_some_and(|p| &p == board_pos) {
            color = color.gamma_multiply(2.0);
            color = color.blend(HOVERED_NODE_COLOR);
        }

        color
    }

    fn node_outline_color(
        &self,
        board_pos: &BoardPosition,
        overlay: Option<&EvaluatorOverlay>,
    ) -> Color32 {
        if let Some(EvaluatorOverlay::ExplicitSets {
            winning_sets,
            highlight_mode,
        }) = overlay
            && matches!(highlight_mode, ExplicitSetsHighlight::HoveredNode)
            && let Some(hovered) = self.hovered
            && winning_sets
                .iter()
                .any(|set| set.contains_pos(board_pos) && set.contains_pos(&hovered))
        {
            return WINNING_SET_NODE_OUTLINE_COLOR;
        }
        if self.source_node.is_some_and(|p| p == board_pos) {
            SOURCE_NODE_OUTLINE_COLOR
        } else if self.winning_set.is_some_and(|s| s.contains(board_pos)) {
            WINNING_SET_NODE_OUTLINE_COLOR
        } else {
            BASE_NODE_OUTLINE_COLOR
        }
    }

    pub fn paint(
        &self,
        painter: &Painter,
        center: ScreenPos,
        board_pos: &BoardPosition,
        node_shape: &NodeShape,
        zoom: f32,
        overlay: Option<&EvaluatorOverlay>,
    ) {
        let fill = self.node_fill_color(board_pos, overlay);

        let outline_color = self.node_outline_color(board_pos, overlay);

        let stroke = Stroke::new(NODE_OUTLINE_WIDTH, outline_color);

        node_shape.paint(painter, center, fill, stroke, zoom);

        let node_screen_size = node_shape.screen_size(zoom);

        let node_text = if overlay.is_some_and(|oe| oe.terminal_node_for(board_pos).is_some()) {
            "".to_string()
        } else {
            board_pos.to_string()
        };
        let text_color = NODE_INDEX_COLOR;

        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            format!("{node_text}"),
            egui::FontId::proportional(node_screen_size * 0.7),
            text_color,
        );
    }
}

impl<'a> Default for NodePainter<'a> {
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
pub struct BoardRenderer {
    pub pan: Vec2,
    pub zoom: f32,
    pub hovered_node: Option<BoardPosition>,
}

impl BoardRenderer {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        poset: &Poset,
        poset_layout: &PosetLayout,
        overlay: Option<&EvaluatorOverlay<'_>>,
        node_painter: &NodePainter<'_>,
    ) -> PosetInteraction {
        let desired_size = ui.available_size();
        let (response, painter) = ui.allocate_painter(desired_size, egui::Sense::click_and_drag());
        let viewport_origin = response.rect.min;

        let interacted_node = self.interacted_node(viewport_origin, poset_layout, &response);

        self.hovered_node = self.find_hovered_node(viewport_origin, poset_layout, &response);

        self.paint_nodes(
            &painter,
            poset_layout,
            viewport_origin,
            node_painter,
            overlay,
        );
        self.paint_edges(&painter, poset, poset_layout, viewport_origin);
        if let Some(ref ov) = overlay {
            self.paint_overlay_background(&painter, poset_layout, viewport_origin, ov);
        }

        self.zoom(ui, &response, viewport_origin);
        if response.dragged() && self.hovered_node.is_none() {
            self.pan += response.drag_delta();
        }

        let mut poset_interaction = PosetInteraction::default();

        poset_interaction.hovered_node = self.hovered_node;

        if response.dragged() && self.hovered_node.is_some() {
            poset_interaction.dragged_node =
                Some((interacted_node.unwrap(), response.drag_delta()));
        }

        if response.clicked() && self.hovered_node.is_none() {
            poset_interaction.clicked_canvas = Some(screen_to_canvas(
                response.interact_pointer_pos().unwrap(),
                viewport_origin,
                self.zoom,
                self.pan,
            ));
        }

        if response.clicked() && self.hovered_node.is_some() {
            poset_interaction.clicked_node = Some(interacted_node.unwrap())
        }

        poset_interaction.hovered_canvas = response
            .hover_pos()
            .map(|spos| screen_to_canvas(spos, viewport_origin, self.zoom, self.pan));

        poset_interaction
    }

    fn paint_nodes(
        &self,
        painter: &Painter,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
        node_painter: &NodePainter<'_>,
        overlay: Option<&EvaluatorOverlay<'_>>,
    ) {
        for board_pos in layout.board_positions() {
            let canvas_pos = layout.get_canvas_pos(board_pos).unwrap();
            let screen_pos = canvas_to_screen(canvas_pos, viewport_origin, self.zoom, self.pan);
            node_painter.paint(
                painter,
                screen_pos,
                board_pos,
                layout.node_shape(),
                self.zoom,
                overlay,
            );
        }
    }

    fn paint_edges(
        &self,
        painter: &Painter,
        poset: &Poset,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
    ) {
        for (a, b) in poset.covers() {
            let Some(a_screen_pos) = layout.get_screen_pos(a, viewport_origin, self.zoom, self.pan)
            else {
                continue;
            };
            let Some(b_screen_pos) = layout.get_screen_pos(b, viewport_origin, self.zoom, self.pan)
            else {
                continue;
            };

            let mut path = vec![a_screen_pos];
            if let Some(bends) = layout.get_edge_bend(a, b) {
                path.extend(
                    bends
                        .iter()
                        .map(|&cpos| canvas_to_screen(cpos, viewport_origin, self.zoom, self.pan)),
                );
            }
            path.push(b_screen_pos);

            paint_cover_edge_path(painter, &path, layout.node_shape().screen_size(self.zoom));
        }
    }

    fn paint_overlay_background(
        &self,
        painter: &Painter,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
        overlay: &EvaluatorOverlay<'_>,
    ) {
        match overlay {
            EvaluatorOverlay::ExplicitSets { .. } => {}
            EvaluatorOverlay::FixedConnection {
                neighbor_edges,
                show_neighbor_edges,
                ..
            } => {
                if *show_neighbor_edges {
                    self.paint_neighbor_edges(painter, layout, viewport_origin, neighbor_edges);
                }
            }
        }
    }

    fn paint_neighbor_edges(
        &self,
        painter: &Painter,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
        edges: &[[BoardPosition; 2]],
    ) {
        for [a, b] in edges {
            let Some(a_canvas) = layout.get_canvas_pos(a) else {
                continue;
            };
            let Some(b_canvas) = layout.get_canvas_pos(b) else {
                continue;
            };
            let a_screen = canvas_to_screen(a_canvas, viewport_origin, self.zoom, self.pan);
            let b_screen = canvas_to_screen(b_canvas, viewport_origin, self.zoom, self.pan);
            paint_neighbor_edge(painter, a_screen, b_screen);
        }
    }

    pub fn find_hovered_node(
        &self,
        viewport_origin: ScreenPos,
        layout: &PosetLayout,
        response: &Response,
    ) -> Option<BoardPosition> {
        match response.hover_pos() {
            Some(pointer_pos) => {
                let canvas_pos =
                    screen_to_canvas(pointer_pos, viewport_origin, self.zoom, self.pan);
                layout.node_near_in_canvas(canvas_pos)
            }
            None => None,
        }
    }

    fn interacted_node(
        &self,
        viewport_origin: ScreenPos,
        layout: &PosetLayout,
        response: &Response,
    ) -> Option<BoardPosition> {
        match response.interact_pointer_pos() {
            Some(pointer_pos) => {
                let canvas_pos =
                    screen_to_canvas(pointer_pos, viewport_origin, self.zoom, self.pan);
                layout.node_near_in_canvas(canvas_pos)
            }
            None => None,
        }
    }

    fn zoom(&mut self, ui: &mut egui::Ui, response: &Response, viewport_origin: ScreenPos) {
        if let Some(pointer_screen) = response.hover_pos() {
            let scroll = ui.input(|i| i.zoom_delta());
            if scroll != 1.0 {
                self.pan =
                    self.pan + (pointer_screen - viewport_origin - self.pan) * (1.0 - scroll);
                self.zoom *= scroll;
            }
        }
    }

    pub fn fit_to_viewport(&mut self, layout: &PosetLayout, viewport_size: Vec2) {
        let positions: Vec<CanvasPos> = layout.canvas_positions().collect();
        if positions.is_empty() {
            return;
        }

        let min_x = positions.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        let max_x = positions.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        let min_y = positions.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let max_y = positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);

        let content_width = max_x - min_x;
        let content_height = max_y - min_y;

        if content_width == 0.0 && content_height == 0.0 {
            return;
        }

        let zoom_x = if content_width > 0.0 {
            viewport_size.x * 0.8 / content_width
        } else {
            f32::MAX
        };
        let zoom_y = if content_height > 0.0 {
            viewport_size.y * 0.8 / content_height
        } else {
            f32::MAX
        };
        self.zoom = zoom_x.min(zoom_y);

        let center_canvas = Pos2::new((min_x + max_x) / 2.0, (min_y + max_y) / 2.0);
        self.pan = viewport_size / 2.0 - Vec2::from((center_canvas.x, center_canvas.y)) * self.zoom;
    }
}

impl Default for BoardRenderer {
    fn default() -> Self {
        Self {
            zoom: 80.0,
            pan: Default::default(),
            hovered_node: Default::default(),
        }
    }
}

pub fn paint_cover_edge_path(painter: &Painter, points: &[ScreenPos], node_screen_size: f32) {
    if points.len() < 2 {
        return;
    }

    for pair in points[..points.len() - 1].windows(2) {
        painter.line_segment(
            [pair[0], pair[1]],
            egui::Stroke::new(COVER_EDGE_WIDTH, COVER_EDGE_COLOR),
        );
    }

    let last_a = points[points.len() - 2];
    let last_b = points[points.len() - 1];
    paint_cover_edge(painter, last_a, last_b, node_screen_size);
}

pub fn paint_cover_edge(
    painter: &Painter,
    a_screen_pos: ScreenPos,
    b_screen_pos: ScreenPos,
    node_screen_size: f32,
) {
    let vec = b_screen_pos - a_screen_pos;
    let d = vec.length() - node_screen_size;
    let vec = vec.normalized() * d;
    let origin = a_screen_pos + 0.25 * vec;

    painter.arrow(
        origin,
        vec,
        egui::Stroke::new(COVER_EDGE_WIDTH, COVER_EDGE_COLOR),
    );
}

pub fn paint_neighbor_edge(painter: &Painter, a_screen_pos: ScreenPos, b_screen_pos: ScreenPos) {
    painter.line_segment(
        [a_screen_pos, b_screen_pos],
        Stroke::new(NEIGHBOR_EDGE_WIDTH, NEIGHBOR_EDGE_COLOR),
    );
}

pub enum EvaluatorOverlay<'a> {
    ExplicitSets {
        winning_sets: &'a [WinningSet],
        highlight_mode: ExplicitSetsHighlight,
    },
    FixedConnection {
        terminal_nodes: &'a HashMap<PlayerId, HashSet<BoardPosition>>,
        neighbor_edges: &'a Vec<[BoardPosition; 2]>,
        show_neighbor_edges: bool,
    },
}

impl<'a> EvaluatorOverlay<'a> {
    pub fn terminal_node_for(&self, board_pos: &BoardPosition) -> Option<&PlayerId> {
        match self {
            EvaluatorOverlay::ExplicitSets { .. } => None,
            EvaluatorOverlay::FixedConnection { terminal_nodes, .. } => terminal_nodes
                .iter()
                .find_map(|(pl, ts)| ts.contains(board_pos).then_some(pl)),
        }
    }
}

#[derive(Default)]
pub enum ExplicitSetsHighlight {
    AllSets,
    #[default]
    HoveredNode,
    None,
}

#[derive(Default)]
pub struct PosetInteraction {
    pub hovered_node: Option<BoardPosition>,
    pub clicked_node: Option<BoardPosition>,
    pub hovered_canvas: Option<CanvasPos>,
    pub clicked_canvas: Option<CanvasPos>,
    pub dragged_node: Option<(BoardPosition, Vec2)>,
}
