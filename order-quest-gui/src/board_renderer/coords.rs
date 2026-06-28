use egui::Vec2;
use serde::{Deserialize, Serialize};

use crate::board_renderer::node_shape::{HexOrientation, SquareOrientation};

pub type ScreenPos = egui::Pos2;

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq, PartialOrd)]
pub struct CanvasPos {
    pub x: f32,
    pub y: f32,
}

impl CanvasPos {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Self) -> f32 {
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

pub fn square_grid_to_canvas(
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

pub fn canvas_to_square_grid(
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

pub fn axial_to_canvas(q: i32, r: i32, spacing: f32, orientation: HexOrientation) -> CanvasPos {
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

pub fn canvas_to_axial(
    canvas_pos: CanvasPos,
    spacing: f32,
    orientation: HexOrientation,
) -> [i32; 2] {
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
pub fn regular_polygon_screen_vertices(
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

pub fn point_in_circle(point: CanvasPos, center: CanvasPos, radius: f32) -> bool {
    point.distance(center) <= radius
}

pub fn point_in_polygon(point: CanvasPos, vertices: &[CanvasPos]) -> bool {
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
