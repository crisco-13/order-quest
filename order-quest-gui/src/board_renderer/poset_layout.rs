use std::collections::HashMap;

use auto_enums::auto_enum;
use egui::Vec2;
use poset_game::game::board::poset::{LayerNode, LayeringGraph};
use serde::{Deserialize, Serialize};

use crate::board_renderer::{
    coords::{
        CanvasPos, ScreenPos, axial_to_canvas, canvas_to_axial, canvas_to_screen,
        canvas_to_square_grid, square_grid_to_canvas,
    },
    node_shape::{HexOrientation, NodeShape, SquareOrientation},
};

const NODE_SPACING: f32 = 1.0;
const LAYER_SPACING: f32 = 1.0;
const COMPONENT_SPACING: f32 = 1.0;
const TARGET_ASPECT: f32 = 1.6;
const ORDERING_ITERATIONS: usize = 8;

pub type BoardPosition = poset_game::game::board::Position;
pub type Poset = poset_game::game::board::poset::Poset<BoardPosition>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PosetLayout {
    Free {
        positions: HashMap<BoardPosition, CanvasPos>,
        node_shape: NodeShape,
        edge_bends: HashMap<(BoardPosition, BoardPosition), Vec<CanvasPos>>,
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
            edge_bends: HashMap::default(),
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

    pub fn default_hexagonal_grid() -> Self {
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

    pub fn default_from_poset(poset: &Poset) -> Self {
        let mut components = poset.layering_graph();
        for component in &mut components {
            component.order_layering(ORDERING_ITERATIONS);
        }

        let footprints: Vec<(f32, f32)> = components.iter().map(component_footprint).collect();
        let target_width = estimate_target_width(&footprints);
        let mut packer = ShelfPacker::new(target_width);

        let mut positions = HashMap::new();
        let mut edge_bends = HashMap::new();

        for (component, &(width, height)) in components.iter().zip(&footprints) {
            let local_coords = assign_local_coordinates(component);
            let offset = packer.place(width, height);

            let global_coords: HashMap<LayerNode<BoardPosition>, CanvasPos> = local_coords
                .into_iter()
                .map(|(node, pos)| (node, CanvasPos::new(pos.x + offset.x, pos.y + offset.y)))
                .collect();

            for (node, &pos) in &global_coords {
                if let LayerNode::Real(board_pos) = node {
                    positions.insert(*board_pos, pos);
                }
            }

            edge_bends.extend(extract_edge_bends(component, &global_coords));
        }

        PosetLayout::Free {
            positions,
            node_shape: NodeShape::default_circle(),
            edge_bends,
        }
    }

    pub fn node_shape(&self) -> &NodeShape {
        match self {
            PosetLayout::Free { node_shape, .. } => node_shape,
            PosetLayout::SquareGrid { node_shape, .. } => node_shape,
            PosetLayout::HexGrid { node_shape, .. } => node_shape,
        }
    }

    pub fn node_shape_mut(&mut self) -> &mut NodeShape {
        match self {
            PosetLayout::Free { node_shape, .. } => node_shape,
            PosetLayout::SquareGrid { node_shape, .. } => node_shape,
            PosetLayout::HexGrid { node_shape, .. } => node_shape,
        }
    }

    #[auto_enum(Iterator)]
    pub fn board_positions(&self) -> impl Iterator<Item = &BoardPosition> {
        match self {
            PosetLayout::Free { positions, .. } => positions.keys(),
            PosetLayout::SquareGrid { positions, .. } => positions.keys(),
            PosetLayout::HexGrid { positions, .. } => positions.keys(),
        }
    }

    pub fn get_edge_bend(&self, a: &BoardPosition, b: &BoardPosition) -> Option<&Vec<CanvasPos>> {
        match self {
            PosetLayout::Free { edge_bends, .. } => edge_bends.get(&(*a, *b)),
            _ => None,
        }
    }

    pub fn canvas_positions(&self) -> impl Iterator<Item = CanvasPos> {
        self.board_positions()
            .map(|pos| self.get_canvas_pos(pos).unwrap())
    }

    pub fn get_canvas_pos(&self, board_pos: &BoardPosition) -> Option<CanvasPos> {
        match self {
            Self::Free { positions, .. } => positions.get(board_pos).copied(),
            Self::SquareGrid {
                positions,
                spacing,

                orientation,
                ..
            } => positions
                .get(board_pos)
                .map(|&[i, j]| square_grid_to_canvas(i, j, *spacing, *orientation)),
            Self::HexGrid {
                positions,
                spacing,
                orientation,
                ..
            } => positions
                .get(board_pos)
                .map(|&[q, r]| axial_to_canvas(q, r, *spacing, *orientation)),
        }
    }

    pub fn set_canvas_pos(&mut self, board_pos: BoardPosition, canvas_pos: CanvasPos) {
        match self {
            Self::Free { positions, .. } => {
                positions.insert(board_pos, canvas_pos);
            }
            Self::SquareGrid {
                positions,
                spacing,
                orientation,
                ..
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
                ..
            } => {
                positions.insert(
                    board_pos,
                    canvas_to_axial(canvas_pos, *spacing, *orientation),
                );
            }
        }
    }

    pub fn get_screen_pos(
        &self,
        board_pos: &BoardPosition,
        viewport_origin: ScreenPos,
        zoom: f32,
        pan: Vec2,
    ) -> Option<ScreenPos> {
        self.get_canvas_pos(board_pos)
            .map(|cpos| canvas_to_screen(cpos, viewport_origin, zoom, pan))
    }

    pub fn remove_pos(&mut self, pos: &BoardPosition) {
        match self {
            PosetLayout::Free { positions, .. } => {
                positions.remove(pos);
            }
            PosetLayout::SquareGrid { positions, .. } => {
                positions.remove(pos);
            }
            PosetLayout::HexGrid { positions, .. } => {
                positions.remove(pos);
            }
        }
    }

    pub fn show_node_shape_selection(&mut self, ui: &mut egui::Ui) {
        let current_text = match *self.node_shape_mut() {
            NodeShape::Circle { .. } => "Circle",
            NodeShape::Square { .. } => "Square",
            NodeShape::Hexagon { .. } => "Hexagon",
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
        ui.horizontal(|ui| {
            ui.label("Node size:");
            ui.add(egui::DragValue::new(&mut size).range(10..=200));
        });
        *self.node_shape_mut().size_mut() = size / 100.0;

        if !matches!(self, PosetLayout::HexGrid { .. }) {
            match self.node_shape_mut() {
                NodeShape::Hexagon { orientation, .. } => {
                    ui.horizontal(|ui| {
                        ui.selectable_value(orientation, HexOrientation::PointyTop, "Pointy top");
                        ui.selectable_value(orientation, HexOrientation::FlatTop, "Flat top");
                    });
                }
                _ => {}
            }
        }

        if !matches!(self, PosetLayout::SquareGrid { .. }) {
            match self.node_shape_mut() {
                NodeShape::Square { orientation, .. } => {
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

    pub fn node_near_in_canvas(&self, canvas_pos: CanvasPos) -> Option<BoardPosition> {
        self.board_positions()
            .filter_map(|pos| {
                let center = self.get_canvas_pos(pos).unwrap();
                let d = canvas_pos.distance(center);
                (self
                    .node_shape()
                    .shape_contains_canvas_point(canvas_pos, center))
                .then_some((d, pos))
            })
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
            .map(|(_, &pos)| pos)
    }

    pub fn canvas_position_available(&self, canvas_pos: CanvasPos) -> bool {
        match self {
            PosetLayout::Free {
                positions,
                node_shape,
                ..
            } => {
                if let Some(vertices) = node_shape.canvas_vertices(canvas_pos) {
                    positions.values().all(|&center| {
                        vertices
                            .iter()
                            .all(|&v| !node_shape.shape_contains_canvas_point(v, center))
                    })
                } else {
                    positions
                        .values()
                        .all(|cpos| cpos.distance(canvas_pos) > node_shape.size() * 2.0)
                }
            }
            PosetLayout::SquareGrid {
                positions,
                spacing,
                orientation,
                ..
            } => positions.iter().all(|(_, gpos)| {
                gpos != &canvas_to_square_grid(canvas_pos, *spacing, *orientation)
            }),
            PosetLayout::HexGrid {
                positions,
                spacing,
                orientation,
                ..
            } => positions
                .iter()
                .all(|(_, gpos)| gpos != &canvas_to_axial(canvas_pos, *spacing, *orientation)),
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

    pub fn hex_game_grid(n: usize) -> Self {
        let n_positions = n * n;
        let mut positions: HashMap<BoardPosition, [i32; 2]> = (0..n_positions)
            .map(|i| {
                let (q, r): (i32, i32) = ((i % n) as i32, (i / n) as i32);
                (i.into(), [q, r])
            })
            .collect();

        let left_terminal = n_positions.into();
        let right_terminal = (n_positions + 1).into();
        let top_terminal = (n_positions + 2).into();
        let bottom_terminal = (n_positions + 3).into();

        let left_term_coords = [-1, (n / 2) as i32];
        let right_term_coords = [n as i32, (n / 2) as i32];
        let top_term_coords = [(n / 2) as i32, -1];
        let bottom_term_coords = [(n / 2) as i32, n as i32];

        positions.insert(left_terminal, left_term_coords);
        positions.insert(right_terminal, right_term_coords);
        positions.insert(top_terminal, top_term_coords);
        positions.insert(bottom_terminal, bottom_term_coords);

        Self::HexGrid {
            positions,
            spacing: 1.0,
            orientation: HexOrientation::PointyTop,
            node_shape: NodeShape::default_hexagon(),
        }
    }
}

impl Default for PosetLayout {
    fn default() -> Self {
        Self::default_square_grid()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WithLayout<T> {
    pub data: T,
    pub poset_layout: PosetLayout,
}

fn assign_local_coordinates(
    component: &LayeringGraph<BoardPosition>,
) -> HashMap<LayerNode<BoardPosition>, CanvasPos> {
    let layers = component.layering().layers();
    let height = layers.len();
    let mut coords = HashMap::with_capacity(layers.iter().map(Vec::len).sum());

    for (layer_idx, layer) in layers.iter().enumerate() {
        let n = layer.len();
        // Rank 0 at the bottom (largest y), matching the existing gravity-board
        // convention (see mnk_grid). Each layer is independently centered on x = 0.
        let y = (height - 1 - layer_idx) as f32 * LAYER_SPACING;
        for (pos_in_layer, node) in layer.iter().enumerate() {
            let x = (pos_in_layer as f32 - n.saturating_sub(1) as f32 / 2.0) * NODE_SPACING;
            coords.insert(node.clone(), CanvasPos::new(x, y));
        }
    }

    coords
}

/// (width, height) reserved for a component when packing. Uses the
/// dummy-node-inclusive layer sizes from `LayeringGraph`, since a dummy node
/// occupies horizontal room in the drawing just like a real one — this is
/// deliberately not `Poset`'s own pre-dummy width, which is a different
/// number for a different consumer (heuristics, via `component_layers`
/// called directly, bypassing dummy-node insertion entirely).
fn component_footprint(component: &LayeringGraph<BoardPosition>) -> (f32, f32) {
    let layering = component.layering();
    let width =
        (layering.width_lower_bound().saturating_sub(1) as f32 * NODE_SPACING).max(NODE_SPACING);
    let height = (layering.height().saturating_sub(1) as f32 * LAYER_SPACING).max(NODE_SPACING);
    (width, height)
}

/// Naive shelf packer: places components left-to-right, wrapping onto a new
/// row once the running width would exceed `target_width`.
struct ShelfPacker {
    target_width: f32,
    cursor_x: f32,
    shelf_y: f32,
    shelf_height: f32,
    started_shelf: bool,
}

impl ShelfPacker {
    fn new(target_width: f32) -> Self {
        Self {
            target_width,
            cursor_x: 0.0,
            shelf_y: 0.0,
            shelf_height: 0.0,
            started_shelf: false,
        }
    }

    /// Reserves a `width` x `height` box, returns the offset to add to that
    /// component's own locally-centered coordinates.
    fn place(&mut self, width: f32, height: f32) -> CanvasPos {
        if self.started_shelf && self.cursor_x + width > self.target_width {
            self.shelf_y += self.shelf_height + COMPONENT_SPACING;
            self.cursor_x = 0.0;
            self.shelf_height = 0.0;
        }

        let offset = CanvasPos::new(self.cursor_x + width / 2.0, self.shelf_y);

        self.cursor_x += width + COMPONENT_SPACING;
        self.shelf_height = self.shelf_height.max(height);
        self.started_shelf = true;

        offset
    }
}

/// Estimates a target row width from total component area, so packing lands
/// near `TARGET_ASPECT`. Spacing is folded into each component's reserved
/// area — omitting it originally caused a real bug: with spacing equal to
/// node size, each item's true footprint is ~4x its raw area, so a
/// spacing-blind estimate wrapped rows after 3 items instead of ~6.
fn estimate_target_width(footprints: &[(f32, f32)]) -> f32 {
    let total_area: f32 = footprints
        .iter()
        .map(|(w, h)| (w + COMPONENT_SPACING) * (h + COMPONENT_SPACING))
        .sum();
    (total_area * TARGET_ASPECT).sqrt().max(NODE_SPACING)
}

/// For every cover edge spanning more than one layer, walks the chain of
/// dummy nodes inserted for it and returns the intermediate points to bend
/// the drawn edge through. Edges spanning exactly one layer get no entry —
/// callers should read a missing entry as "draw a straight line."
fn extract_edge_bends(
    component: &LayeringGraph<BoardPosition>,
    global_coords: &HashMap<LayerNode<BoardPosition>, CanvasPos>,
) -> HashMap<(BoardPosition, BoardPosition), Vec<CanvasPos>> {
    let mut bends = HashMap::new();
    let successors = component.successors();

    for (from, tos) in successors {
        let LayerNode::Real(a) = from else { continue };

        for to in tos {
            let LayerNode::Virtual(_) = to else { continue };

            let mut path = Vec::new();
            let mut current = to.clone();
            let real_b = loop {
                let pos = global_coords
                    .get(&current)
                    .expect("virtual node should have assigned coordinates");
                path.push(*pos);

                let next_nodes = successors
                    .get(&current)
                    .expect("virtual node should have exactly one successor");
                debug_assert_eq!(next_nodes.len(), 1);

                match &next_nodes[0] {
                    LayerNode::Real(b) => break *b,
                    LayerNode::Virtual(_) => current = next_nodes[0].clone(),
                }
            };

            bends.insert((*a, real_b), path);
        }
    }

    bends
}
