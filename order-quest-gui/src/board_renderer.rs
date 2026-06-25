use std::collections::{HashMap, HashSet};

use auto_enums::auto_enum;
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

const POSET_EDGE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(128, 192, 128, 192);
const BASE_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(128, 128, 128, 60);
const NODE_INDEX_COLOR: Color32 = Color32::WHITE;
const HOVERED_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(50, 190, 50, 40);
const SELECTED_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(180, 150, 30, 120);
const PLAYER_ONE_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(200, 30, 30, 192);
const PLAYER_TWO_NODE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(30, 30, 200, 192);
const BASE_NOVE_OUTLINE_COLOR: Color32 = Color32::WHITE;
const SOURCE_NODE_OUTLINE_COLOR: Color32 = Color32::DARK_RED;
const WINNING_SET_NODE_OUTLINE_COLOR: Color32 = Color32::GREEN;
const SET_FILL_ALPHA: u8 = 130;
const NEIGHBOR_EDGE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(255, 165, 0, 200);
const NEIGHBOR_EDGE_WIDTH: f32 = 2.0;
const TERMINAL_NODE_RING_OFFSET: f32 = 8.0;
const TERMINAL_NODE_RING_WIDTH: f32 = 4.0;
const PLAYER_ONE_TERMINAL_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(220, 50, 50, 255);
const PLAYER_TWO_TERMINAL_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(50, 50, 220, 255);

const NODE_OUTLINE_WIDTH: f32 = 3.0;

pub type ScreenPos = Pos2;
pub type BoardPosition = board::Position;
pub type Poset = poset::Poset<BoardPosition>;

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq, PartialOrd)]
pub struct CanvasPos {
    pub x: f32,
    pub y: f32,
}

impl CanvasPos {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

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

impl From<[f32; 2]> for CanvasPos {
    fn from(p: [f32; 2]) -> Self {
        Self { x: p[0], y: p[1] }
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

pub fn screen_to_canvas(
    screen_pos: ScreenPos,
    viewport_origin: ScreenPos,
    zoom: f32,
    pan: Vec2,
) -> CanvasPos {
    ((screen_pos - viewport_origin - pan) / zoom).into()
}

pub fn canvas_to_screen(
    canvas_pos: CanvasPos,
    viewport_origin: ScreenPos,
    zoom: f32,
    pan: Vec2,
) -> ScreenPos {
    viewport_origin + pan + Vec2::from(canvas_pos) * zoom
}

fn square_grid_to_canvas(
    i: i32,
    j: i32,
    spacing: f32,
    orientation: SquareOrientation,
) -> CanvasPos {
    let (x, y) = match orientation {
        SquareOrientation::PointyTop => (
            i as f32 * spacing / 2f32.sqrt() + j as f32 * spacing / 2f32.sqrt(),
            i as f32 * spacing / 2f32.sqrt() - j as f32 * spacing / 2f32.sqrt(),
        ),
        SquareOrientation::FlatTop => (i as f32 * spacing, j as f32 * spacing),
    };

    CanvasPos::new(x, y)
}

fn canvas_to_square_grid(
    canvas_pos: CanvasPos,
    spacing: f32,
    orientation: SquareOrientation,
) -> [i32; 2] {
    match orientation {
        SquareOrientation::PointyTop => [
            (((canvas_pos.x + canvas_pos.y) * 2f32.sqrt()) / (spacing * 2.0)).round() as i32,
            (((canvas_pos.x - canvas_pos.y) * 2f32.sqrt()) / (spacing * 2.0)).round() as i32,
        ],
        SquareOrientation::FlatTop => [
            (canvas_pos.x / spacing).round() as i32,
            (canvas_pos.y / spacing).round() as i32,
        ],
    }
}

fn axial_to_canvas(q: i32, r: i32, spacing: f32, orientation: HexOrientation) -> CanvasPos {
    let (q, r) = (q as f32, r as f32);
    match orientation {
        HexOrientation::PointyTop => CanvasPos::new(
            spacing * (q + 1.0 / 2.0 * r),
            spacing * (3f32.sqrt() / 2.0 * r),
        ),
        HexOrientation::FlatTop => CanvasPos::new(
            spacing * (3f32.sqrt() / 2.0 * q),
            spacing * (1.0 / 2.0 * q + r),
        ),
    }
}

fn canvas_to_axial(canvas_pos: CanvasPos, spacing: f32, orientation: HexOrientation) -> [i32; 2] {
    let x = canvas_pos.x / spacing;
    let y = canvas_pos.y / spacing;

    let (qf, rf) = match orientation {
        HexOrientation::PointyTop => (x - y / 3f32.sqrt(), 2.0 * y / 3f32.sqrt()),
        HexOrientation::FlatTop => (2.0 * x / 3f32.sqrt(), y - x / 3f32.sqrt()),
    };

    let mut q = qf.round();
    let mut r = rf.round();
    let s = (-qf - rf).round();

    let q_diff = (q - qf).abs();
    let r_diff = (r - rf).abs();
    let s_diff = (s - (-qf - rf)).abs();

    if q_diff > r_diff && q_diff > s_diff {
        q = -r - s;
    } else if r_diff > s_diff {
        r = -q - s;
    }

    [q as i32, r as i32]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PosetLayout {
    Free {
        positions: HashMap<BoardPosition, CanvasPos>,
        node_shape: NodeShape,
    },
    SquareGrid {
        positions: HashMap<BoardPosition, [i32; 2]>,
        spacing: f32,
        orientation: SquareOrientation,
        node_shape: NodeShape,
    },
    HexGrid {
        positions: HashMap<BoardPosition, [i32; 2]>,
        spacing: f32,
        orientation: HexOrientation,
        node_shape: NodeShape,
    },
}

impl PosetLayout {
    pub fn default_free() -> Self {
        Self::Free {
            positions: HashMap::default(),
            node_shape: NodeShape::default(),
        }
    }

    pub fn default_square_grid() -> Self {
        Self::SquareGrid {
            positions: HashMap::default(),
            spacing: 1.0,
            orientation: SquareOrientation::default(),
            node_shape: NodeShape::Square {
                apothem: 0.5,
                orientation: SquareOrientation::default(),
            },
        }
    }

    pub fn default_hex_grid() -> Self {
        Self::HexGrid {
            positions: HashMap::default(),
            spacing: 1.0,
            orientation: HexOrientation::default(),
            node_shape: NodeShape::Hexagon {
                apothem: 0.5,
                orientation: HexOrientation::default(),
            },
        }
    }

    pub fn node_shape(&self) -> &NodeShape {
        match self {
            PosetLayout::Free {
                positions: _,
                node_shape,
            } => node_shape,
            PosetLayout::SquareGrid {
                positions: _,
                spacing: _,
                orientation: _,
                node_shape,
            } => node_shape,
            PosetLayout::HexGrid {
                positions: _,
                spacing: _,
                orientation: _,
                node_shape,
            } => node_shape,
        }
    }

    pub fn node_shape_mut(&mut self) -> &mut NodeShape {
        match self {
            PosetLayout::Free {
                positions: _,
                node_shape,
            } => node_shape,
            PosetLayout::SquareGrid {
                positions: _,
                spacing: _,
                orientation: _,
                node_shape,
            } => node_shape,
            PosetLayout::HexGrid {
                positions: _,
                spacing: _,
                orientation: _,
                node_shape,
            } => node_shape,
        }
    }

    #[auto_enum(Iterator)]
    pub fn board_positions(&self) -> impl Iterator<Item = &BoardPosition> {
        match self {
            PosetLayout::Free {
                positions,
                node_shape: _,
            } => positions.keys(),
            PosetLayout::SquareGrid {
                positions,
                spacing: _,
                orientation: _,
                node_shape: _,
            } => positions.keys(),
            PosetLayout::HexGrid {
                positions,
                spacing: _,
                orientation: _,
                node_shape: _,
            } => positions.keys(),
        }
    }

    pub fn canvas_positions(&self) -> impl Iterator<Item = CanvasPos> {
        self.board_positions()
            .map(|pos| self.canvas_pos(pos).unwrap())
    }

    pub fn canvas_pos(&self, board_pos: &BoardPosition) -> Option<CanvasPos> {
        match self {
            Self::Free {
                positions,
                node_shape: _,
            } => positions.get(board_pos).copied(),
            Self::SquareGrid {
                positions,
                spacing,

                orientation,
                node_shape: _,
            } => positions
                .get(board_pos)
                .map(|&[i, j]| square_grid_to_canvas(i, j, *spacing, *orientation)),
            Self::HexGrid {
                positions,
                spacing,
                orientation,
                node_shape: _,
            } => positions
                .get(board_pos)
                .map(|&[q, r]| axial_to_canvas(q, r, *spacing, *orientation)),
        }
    }

    pub fn set_canvas_pos(&mut self, board_pos: BoardPosition, canvas_pos: CanvasPos) {
        match self {
            Self::Free {
                positions,
                node_shape: _,
            } => {
                positions.insert(board_pos, canvas_pos);
            }
            Self::SquareGrid {
                positions,
                spacing,
                orientation,
                node_shape: _,
            } => {
                positions.insert(
                    board_pos,
                    canvas_to_square_grid(canvas_pos, *spacing, *orientation),
                );
            }
            Self::HexGrid {
                positions,
                spacing,
                orientation,
                node_shape: _,
            } => {
                positions.insert(
                    board_pos,
                    canvas_to_axial(canvas_pos, *spacing, *orientation),
                );
            }
        }
    }

    pub fn remove_pos(&mut self, pos: &BoardPosition) {
        match self {
            PosetLayout::Free {
                positions,
                node_shape: _,
            } => {
                positions.remove(pos);
            }
            PosetLayout::SquareGrid {
                positions,
                spacing: _,
                node_shape: _,
                orientation: _,
            } => {
                positions.remove(pos);
            }
            PosetLayout::HexGrid {
                positions,
                spacing: _,
                orientation: _,
                node_shape: _,
            } => {
                positions.remove(pos);
            }
        }
    }

    pub fn show_poset_layout_config(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            let current_text = match self {
                PosetLayout::Free {
                    positions: _,
                    node_shape: _,
                } => "Freeform layout",
                PosetLayout::SquareGrid {
                    positions: _,
                    spacing: _,
                    node_shape: _,
                    orientation: _,
                } => "Square grid",
                PosetLayout::HexGrid {
                    positions: _,
                    spacing: _,
                    orientation: _,
                    node_shape: _,
                } => "Hexagonal grid",
            };
            egui::ComboBox::from_label("Layout tyoe")
                .selected_text(current_text)
                .show_ui(ui, |ui| {
                    ui.selectable_value(self, Self::default_free(), "Freeform layout");
                    ui.selectable_value(self, Self::default_square_grid(), "Square grid");
                    ui.selectable_value(self, Self::default_hex_grid(), "Hexagonal grid");
                });
            match self {
                PosetLayout::HexGrid {
                    positions: _,
                    spacing: _,
                    orientation,
                    node_shape,
                } => {
                    ui.selectable_value(orientation, HexOrientation::PointyTop, "Pointy top");
                    ui.selectable_value(orientation, HexOrientation::FlatTop, "Flat top");
                    match node_shape {
                        NodeShape::Hexagon {
                            apothem: _,
                            orientation: shape_orientation,
                        } => *shape_orientation = orientation.clone(),
                        _ => {}
                    }
                }
                PosetLayout::SquareGrid {
                    positions: _,
                    spacing: _,
                    orientation,
                    node_shape,
                } => {
                    ui.selectable_value(orientation, SquareOrientation::PointyTop, "Pointy top");
                    ui.selectable_value(orientation, SquareOrientation::FlatTop, "Flat top");
                    match node_shape {
                        NodeShape::Square {
                            apothem: _,
                            orientation: shape_orientation,
                        } => *shape_orientation = orientation.clone(),
                        _ => {}
                    }
                }
                _ => {}
            }
            self.show_node_shape_selection(ui);
        });
    }

    pub fn show_node_shape_selection(&mut self, ui: &mut egui::Ui) {
        let current_text = match *self.node_shape_mut() {
            NodeShape::Circle { radius: _ } => "Circle",
            NodeShape::Square {
                apothem: _,
                orientation: _,
            } => "Square",
            NodeShape::Hexagon {
                apothem: _,
                orientation: _,
            } => "Hexagon",
        };

        egui::ComboBox::from_label("Node shape")
            .selected_text(current_text)
            .show_ui(ui, |ui| {
                ui.selectable_value(self.node_shape_mut(), NodeShape::default_circle(), "Circle");
                ui.selectable_value(self.node_shape_mut(), NodeShape::default_square(), "Square");
                ui.selectable_value(
                    self.node_shape_mut(),
                    NodeShape::default_hexagon(),
                    "Hexagon",
                );
            });

        let mut size = self.node_shape().size() * 100.0;
        ui.add(egui::DragValue::new(&mut size).range(10..=200));
        *self.node_shape_mut().size_mut() = size / 100.0;

        if !matches!(
            self,
            PosetLayout::HexGrid {
                positions: _,
                spacing: _,
                orientation: _,
                node_shape: _
            }
        ) {
            match self.node_shape_mut() {
                NodeShape::Hexagon {
                    apothem: _,
                    orientation,
                } => {
                    ui.horizontal(|ui| {
                        ui.selectable_value(orientation, HexOrientation::PointyTop, "Pointy top");
                        ui.selectable_value(orientation, HexOrientation::FlatTop, "Flat top");
                    });
                }
                _ => {}
            }
        }

        if !matches!(
            self,
            PosetLayout::SquareGrid {
                positions: _,
                spacing: _,
                orientation: _,
                node_shape: _
            }
        ) {
            match self.node_shape_mut() {
                NodeShape::Square {
                    apothem: _,
                    orientation,
                } => {
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            orientation,
                            SquareOrientation::PointyTop,
                            "Pointy top",
                        );
                        ui.selectable_value(orientation, SquareOrientation::FlatTop, "Flat top");
                    });
                }
                _ => {}
            }
        }
    }

    pub fn mnk_grid(m: usize, n: usize) -> Self {
        let n_positions = m * n;
        let positions = (0..n_positions)
            .map(|i| {
                let (x, y): (i32, i32) = ((i % m) as i32, (n_positions - i / m) as i32);
                (i.into(), [x, y])
            })
            .collect();

        Self::SquareGrid {
            positions,
            spacing: 1.0,
            orientation: SquareOrientation::FlatTop,
            node_shape: NodeShape::default_circle(),
        }
    }
}

impl Default for PosetLayout {
    fn default() -> Self {
        Self::Free {
            positions: HashMap::default(),
            node_shape: NodeShape::default(),
        }
    }
}

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum HexOrientation {
    #[default]
    PointyTop,
    FlatTop,
}

impl HexOrientation {
    pub fn theta(&self) -> f32 {
        match self {
            HexOrientation::PointyTop => std::f32::consts::PI / 2.0,
            HexOrientation::FlatTop => std::f32::consts::PI / 3.0,
        }
    }
}

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SquareOrientation {
    PointyTop,
    #[default]
    FlatTop,
}

impl SquareOrientation {
    pub fn theta(&self) -> f32 {
        match self {
            SquareOrientation::PointyTop => 0.0,
            SquareOrientation::FlatTop => std::f32::consts::PI / 4.0,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WithLayout<T> {
    pub data: T,
    pub poset_layout: PosetLayout,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum NodeShape {
    Circle {
        radius: f32,
    },
    Square {
        apothem: f32,
        orientation: SquareOrientation,
    },
    Hexagon {
        apothem: f32,
        orientation: HexOrientation,
    },
}

impl NodeShape {
    pub fn default_circle() -> Self {
        NodeShape::Circle { radius: 0.45 }
    }

    pub fn default_square() -> Self {
        NodeShape::Square {
            apothem: 0.5,
            orientation: SquareOrientation::default(),
        }
    }

    pub fn default_hexagon() -> Self {
        NodeShape::Hexagon {
            apothem: 0.5,
            orientation: HexOrientation::default(),
        }
    }

    pub fn screen_size(&self, zoom: f32) -> f32 {
        self.size() * zoom - NODE_OUTLINE_WIDTH
    }

    pub fn size(self) -> f32 {
        match self {
            NodeShape::Circle { radius } => radius,
            NodeShape::Square {
                apothem,
                orientation: _,
            } => apothem,
            NodeShape::Hexagon {
                apothem,
                orientation: _,
            } => apothem,
        }
    }

    pub fn size_mut(&mut self) -> &mut f32 {
        match self {
            NodeShape::Circle { radius } => radius,
            NodeShape::Square {
                apothem,
                orientation: _,
            } => apothem,
            NodeShape::Hexagon {
                apothem,
                orientation: _,
            } => apothem,
        }
    }

    pub fn screen_vertices(&self, center: ScreenPos, zoom: f32) -> Option<Vec<ScreenPos>> {
        let screen_size = self.screen_size(zoom);
        match self {
            NodeShape::Circle { .. } => None,
            NodeShape::Square { orientation, .. } => {
                let theta = orientation.theta();
                let vertices =
                    regular_polygon_screen_vertices([center.x, center.y], 4, screen_size, theta)
                        .iter()
                        .map(|&coords| ScreenPos::from(coords))
                        .collect();
                Some(vertices)
            }
            NodeShape::Hexagon { orientation, .. } => {
                let theta = orientation.theta();
                let vertices =
                    regular_polygon_screen_vertices([center.x, center.y], 6, screen_size, theta)
                        .iter()
                        .map(|&coords| ScreenPos::from(coords))
                        .collect();
                Some(vertices)
            }
        }
    }

    pub fn canvas_vertices(&self, center: CanvasPos) -> Option<Vec<CanvasPos>> {
        let canvas_size = self.size();
        match self {
            NodeShape::Circle { .. } => None,
            NodeShape::Square { orientation, .. } => {
                let theta = orientation.theta();
                let vertices =
                    regular_polygon_screen_vertices([center.x, center.y], 4, canvas_size, theta)
                        .iter()
                        .map(|&coords| CanvasPos::from(coords))
                        .collect();
                Some(vertices)
            }
            NodeShape::Hexagon { orientation, .. } => {
                let theta = orientation.theta();
                let vertices =
                    regular_polygon_screen_vertices([center.x, center.y], 6, canvas_size, theta)
                        .iter()
                        .map(|&coords| CanvasPos::from(coords))
                        .collect();
                Some(vertices)
            }
        }
    }

    pub fn shape_contains_canvas_point(&self, point: CanvasPos, center: CanvasPos) -> bool {
        match self {
            NodeShape::Circle { .. } => point_in_circle(point, center, self.size()),
            NodeShape::Square { .. } => {
                let vertices = self.canvas_vertices(center).unwrap();
                point_in_polygon(point, &vertices)
            }
            NodeShape::Hexagon { orientation, .. } => {
                let vertices = self.canvas_vertices(center).unwrap();
                point_in_polygon(point, &vertices)
            }
        }
    }

    // fn shape_contains_screen_point(&self, point: ScreenPos, center: ScreenPos, zoom: f32) -> bool {
    //     match self {
    //         NodeShape::Circle { .. } => point_in_circle(point, center, self.screen_size(zoom)),
    //         NodeShape::Square { .. } => {
    //             let vertices = self.screen_vertices(center, zoom).unwrap();
    //             screen_point_in_polygon(point, &vertices)
    //         }
    //         NodeShape::Hexagon { orientation, .. } => {
    //             let vertices = self.screen_vertices(center, zoom).unwrap();
    //             screen_point_in_polygon(point, &vertices)
    //         }
    //     }
    // }

    pub fn paint(
        &self,
        painter: &Painter,
        center: ScreenPos,
        color: Color32,
        stroke: Stroke,
        zoom: f32,
    ) {
        match self {
            NodeShape::Circle { radius } => {
                let screen_radius = radius * zoom - NODE_OUTLINE_WIDTH;
                painter.circle_filled(center, screen_radius, color);
                painter.circle_stroke(center, screen_radius, stroke)
            }
            NodeShape::Square {
                apothem: _,
                orientation: _,
            } => {
                let verts = self.screen_vertices(center, zoom).unwrap();
                painter.add(egui::Shape::convex_polygon(verts, color, stroke))
            }
            NodeShape::Hexagon {
                apothem: _,
                orientation: _,
            } => {
                let verts = self.screen_vertices(center, zoom).unwrap();
                painter.add(egui::Shape::convex_polygon(verts, color, stroke))
            }
        };
    }
}

impl Default for NodeShape {
    fn default() -> Self {
        Self::default_circle()
    }
}

fn regular_polygon_screen_vertices(
    center: [f32; 2],
    n: usize,
    screen_apothem: f32,
    theta: f32,
) -> Vec<[f32; 2]> {
    let n_f = n as f32;
    let r = screen_apothem / (std::f32::consts::PI / n_f).cos();
    let step = std::f32::consts::TAU / n_f;
    (0..n)
        .map(|k| {
            let t = theta + k as f32 * step;
            [center[0] + r * t.cos(), center[1] + r * t.sin()]
        })
        .collect()
}

fn point_in_circle(point: CanvasPos, center: CanvasPos, radius: f32) -> bool {
    point.distance(center) <= radius
}

fn point_in_polygon(point: CanvasPos, vertices: &[CanvasPos]) -> bool {
    if vertices.is_empty() {
        return false;
    }
    let mut inside = false;
    let mut j = vertices.len() - 1;
    for i in 0..vertices.len() {
        let xi = vertices[i].x;
        let yi = vertices[i].y;
        let xj = vertices[j].x;
        let yj = vertices[j].y;
        if ((yi > point.y) != (yj > point.y))
            && (point.x < (xj - xi) * (point.y - yi) / (yj - yi) + xi)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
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
        node_shape: NodeShape,
        zoom: f32,
    ) {
        let mut color = if self.selected.is_some_and(|s| s.contains(pos)) {
            SELECTED_NODE_COLOR
        } else if self.claimed.is_some_and(|m| m.contains_key(pos)) {
            let player_id = self.claimed.unwrap().get(pos).unwrap().id();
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

        if self.hovered.is_some_and(|p| &p == pos) {
            color = color.gamma_multiply(2.0);
            color = color.blend(HOVERED_NODE_COLOR);
        }

        let outline_color = if self.source_node.is_some_and(|p| p == pos) {
            SOURCE_NODE_OUTLINE_COLOR
        } else if self.winning_set.is_some_and(|s| s.contains(pos)) {
            WINNING_SET_NODE_OUTLINE_COLOR
        } else {
            BASE_NOVE_OUTLINE_COLOR
        };

        let stroke = Stroke::new(NODE_OUTLINE_WIDTH, outline_color);

        node_shape.paint(painter, screen_pos, color, stroke, zoom);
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

fn winning_set_color(index: usize) -> Color32 {
    const GOLDEN_RATIO: f32 = 0.618_033_98;
    const INITIAL_HUE: f32 = 0.13;
    let hue = (INITIAL_HUE + index as f32 * GOLDEN_RATIO) % 1.0;
    let color = egui::ecolor::Hsva::new(hue, 0.75, 0.85, 1.0);
    Color32::from(color)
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
        overlay: Option<EvaluatorOverlay<'_>>,
        color_mode: &NodeColorMode<'_>,
    ) -> PosetInteraction {
        let desired_size = ui.available_size();
        let (response, painter) = ui.allocate_painter(desired_size, egui::Sense::click_and_drag());
        let viewport_origin = response.rect.min;

        let interacted_node = self.interacted_node(viewport_origin, poset_layout, &response);

        self.hovered_node = self.find_hovered_node(viewport_origin, poset_layout, &response);

        self.paint_nodes(&painter, poset_layout, viewport_origin, color_mode);
        self.paint_edges(&painter, poset, poset_layout, viewport_origin);
        if let Some(ref ov) = overlay {
            self.paint_overlay_background(&painter, poset_layout, viewport_origin, ov);
        }
        if let Some(ref ov) = overlay {
            self.paint_overlay_foreground(&painter, poset_layout, viewport_origin, ov);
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

        poset_interaction
    }

    fn paint_nodes(
        &self,
        painter: &Painter,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
        color_mode: &NodeColorMode<'_>,
    ) {
        let node_screen_size = layout.node_shape().screen_size(self.zoom);
        for board_pos in layout.board_positions() {
            let canvas_pos = layout.canvas_pos(board_pos).unwrap();
            let screen_pos = canvas_to_screen(canvas_pos, viewport_origin, self.zoom, self.pan);
            color_mode.paint_node(
                painter,
                screen_pos,
                board_pos,
                *layout.node_shape(),
                self.zoom,
            );

            painter.text(
                screen_pos,
                egui::Align2::CENTER_CENTER,
                format!("{}", board_pos),
                egui::FontId::proportional(node_screen_size * 0.9),
                NODE_INDEX_COLOR,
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
            let a_canvas_pos = layout.canvas_pos(a).expect("node should be valid");
            let a_screen_pos = canvas_to_screen(a_canvas_pos, viewport_origin, self.zoom, self.pan);
            let b_canvas_pos = layout.canvas_pos(b).expect("node should be valid");
            let b_screen_pos = canvas_to_screen(b_canvas_pos, viewport_origin, self.zoom, self.pan);

            let vec = b_screen_pos - a_screen_pos;
            let d = vec.length() - layout.node_shape().screen_size(self.zoom);
            let vec = vec.normalized() * d;
            let origin = a_screen_pos + 0.35 * vec;

            painter.arrow(origin, vec, egui::Stroke::new(5.0, POSET_EDGE_COLOR));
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
            EvaluatorOverlay::ExplicitSets {
                winning_sets,
                highlight_mode,
            } => {
                todo!()
                // self.paint_set_fills(
                //     painter,
                //     layout,
                //     viewport_origin,
                //     winning_sets,
                //     highlight_mode,
                // );
            }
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

    fn paint_overlay_foreground(
        &self,
        painter: &Painter,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
        overlay: &EvaluatorOverlay<'_>,
    ) {
        if let EvaluatorOverlay::FixedConnection { terminal_nodes, .. } = overlay {
            self.paint_terminal_nodes(painter, layout, viewport_origin, terminal_nodes);
        }
    }

    fn paint_set_fills(
        &self,
        painter: &Painter,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
        winning_sets: &[WinningSet],
        highlight_mode: &ExplicitSetsHighlight,
    ) {
        if winning_sets.is_empty() {
            return;
        }

        let sets_to_paint: Vec<(usize, &WinningSet)> = match highlight_mode {
            ExplicitSetsHighlight::AllSets => winning_sets.iter().enumerate().collect(),
            ExplicitSetsHighlight::HoveredNode => match self.hovered_node {
                None => return,
                Some(hovered) => winning_sets
                    .iter()
                    .enumerate()
                    .filter(|(_, set)| set.contains_pos(&hovered))
                    .collect(),
            },
        };

        if sets_to_paint.is_empty() {
            return;
        }

        let node_screen_size = layout.node_shape().screen_size(self.zoom);

        for (set_idx, winning_set) in sets_to_paint {
            let color = winning_set_color(set_idx);
            for pos in winning_set.positions() {
                if let Some(canvas_pos) = layout.canvas_pos(pos) {
                    let screen_pos =
                        canvas_to_screen(canvas_pos, viewport_origin, self.zoom, self.pan);
                    painter.circle_filled(screen_pos, node_screen_size, color);
                }
            }
        }
    }

    fn paint_neighbor_edges(
        &self,
        painter: &Painter,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
        edges: &[(BoardPosition, BoardPosition)],
    ) {
        for (a, b) in edges {
            let Some(a_canvas) = layout.canvas_pos(a) else {
                continue;
            };
            let Some(b_canvas) = layout.canvas_pos(b) else {
                continue;
            };
            let a_screen = canvas_to_screen(a_canvas, viewport_origin, self.zoom, self.pan);
            let b_screen = canvas_to_screen(b_canvas, viewport_origin, self.zoom, self.pan);
            painter.line_segment(
                [a_screen, b_screen],
                Stroke::new(NEIGHBOR_EDGE_WIDTH, NEIGHBOR_EDGE_COLOR),
            );
        }
    }

    fn paint_terminal_nodes(
        &self,
        painter: &Painter,
        layout: &PosetLayout,
        viewport_origin: ScreenPos,
        terminal_nodes: &HashMap<PlayerId, HashSet<BoardPosition>>,
    ) {
        let node_screen_size = layout.node_shape().screen_size(self.zoom);
        for (player_id, positions) in terminal_nodes {
            let color = if player_id.is_first() {
                PLAYER_ONE_TERMINAL_COLOR
            } else {
                PLAYER_TWO_TERMINAL_COLOR
            };
            for pos in positions {
                if let Some(canvas_pos) = layout.canvas_pos(pos) {
                    let screen_pos =
                        canvas_to_screen(canvas_pos, viewport_origin, self.zoom, self.pan);
                    painter.circle_stroke(
                        screen_pos,
                        node_screen_size + TERMINAL_NODE_RING_OFFSET,
                        Stroke::new(TERMINAL_NODE_RING_WIDTH, color),
                    );
                }
            }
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
                node_near_in_canvas(canvas_pos, layout)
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
                node_near_in_canvas(canvas_pos, layout)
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

pub fn node_near_in_canvas(canvas_pos: CanvasPos, layout: &PosetLayout) -> Option<BoardPosition> {
    layout
        .board_positions()
        .filter_map(|pos| {
            let center = layout.canvas_pos(pos).unwrap();
            let d = canvas_pos.distance(center);
            (layout
                .node_shape()
                .shape_contains_canvas_point(canvas_pos, center))
            .then_some((d, pos))
        })
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .map(|(_, &pos)| pos)
}

pub fn canvas_position_available(canvas_pos: CanvasPos, layout: &PosetLayout) -> bool {
    match layout {
        PosetLayout::Free {
            positions,
            node_shape,
        } => {
            if let Some(vertices) = node_shape.canvas_vertices(canvas_pos) {
                positions.values().any(|&center| {
                    vertices
                        .iter()
                        .any(|&v| node_shape.shape_contains_canvas_point(v, center))
                })
            } else {
                positions
                    .values()
                    .any(|cpos| cpos.distance(canvas_pos) <= node_shape.size() * 2.0)
            }
        }
        PosetLayout::SquareGrid {
            positions,
            spacing,
            orientation,
            node_shape: _,
        } => positions
            .iter()
            .any(|(_, gpos)| gpos == &canvas_to_square_grid(canvas_pos, *spacing, *orientation)),
        PosetLayout::HexGrid {
            positions,
            spacing,
            orientation,
            node_shape: _,
        } => positions
            .iter()
            .any(|(_, gpos)| gpos == &canvas_to_axial(canvas_pos, *spacing, *orientation)),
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
