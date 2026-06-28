use serde::{Deserialize, Serialize};

use crate::board_renderer::{
    NODE_OUTLINE_WIDTH,
    coords::{
        CanvasPos, ScreenPos, point_in_circle, point_in_polygon, regular_polygon_screen_vertices,
    },
};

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
            NodeShape::Hexagon { .. } => {
                let vertices = self.canvas_vertices(center).unwrap();
                point_in_polygon(point, &vertices)
            }
        }
    }

    pub fn paint(
        &self,
        painter: &egui::Painter,
        center: ScreenPos,
        fill: egui::Color32,
        stroke: egui::Stroke,
        zoom: f32,
    ) {
        match self {
            NodeShape::Circle { radius } => {
                let screen_radius = radius * zoom - NODE_OUTLINE_WIDTH;
                painter.circle_filled(center, screen_radius, fill);
                painter.circle_stroke(center, screen_radius, stroke)
            }
            NodeShape::Square {
                apothem: _,
                orientation: _,
            } => {
                let verts = self.screen_vertices(center, zoom).unwrap();
                painter.add(egui::Shape::convex_polygon(verts, fill, stroke))
            }
            NodeShape::Hexagon {
                apothem: _,
                orientation: _,
            } => {
                let verts = self.screen_vertices(center, zoom).unwrap();
                painter.add(egui::Shape::convex_polygon(verts, fill, stroke))
            }
        };
    }
}

impl Default for NodeShape {
    fn default() -> Self {
        Self::default_circle()
    }
}
