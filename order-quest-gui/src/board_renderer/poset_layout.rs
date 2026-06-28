use std::collections::HashMap;

use auto_enums::auto_enum;
use egui::Vec2;
use serde::{Deserialize, Serialize};

use crate::board_renderer::{
    coords::{
        CanvasPos, ScreenPos, axial_to_canvas, canvas_to_axial, canvas_to_screen,
        canvas_to_square_grid, square_grid_to_canvas,
    },
    node_shape::{HexOrientation, NodeShape, SquareOrientation},
};

pub type BoardPosition = poset_game::game::board::Position;
pub type Poset = poset_game::game::board::poset::Poset<BoardPosition>;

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
            .map(|pos| self.get_canvas_pos(pos).unwrap())
    }

    pub fn get_canvas_pos(&self, board_pos: &BoardPosition) -> Option<CanvasPos> {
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
        ui.add(egui::DragValue::new(&mut size).range(10..=200));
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
                node_shape: _,
            } => positions.iter().all(|(_, gpos)| {
                gpos != &canvas_to_square_grid(canvas_pos, *spacing, *orientation)
            }),
            PosetLayout::HexGrid {
                positions,
                spacing,
                orientation,
                node_shape: _,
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
