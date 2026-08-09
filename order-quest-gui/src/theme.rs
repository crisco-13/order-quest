use egui::{Color32, CornerRadius, Shadow, Stroke, Visuals, vec2};

pub mod palette {
    use egui::Color32;

    pub const BG: Color32 = Color32::from_rgb(24, 25, 28);
    pub const BG_RAISED: Color32 = Color32::from_rgb(39, 41, 46);
    pub const BG_RAISED_HOVER: Color32 = Color32::from_rgb(48, 51, 57);
    pub const BG_RAISED_ACTIVE: Color32 = Color32::from_rgb(56, 59, 65);
    pub const BG_EXTREME: Color32 = Color32::from_rgb(17, 18, 20);
    pub const BG_FAINT: Color32 = Color32::from_rgb(29, 30, 33);

    pub const BORDER: Color32 = Color32::from_rgb(52, 54, 59);

    pub const TEXT: Color32 = Color32::from_rgb(212, 214, 218);
    pub const TEXT_WEAK: Color32 = Color32::from_rgb(130, 133, 140);

    pub const ACCENT: Color32 = Color32::from_rgb(94, 158, 168);
    pub const ACCENT_BRIGHT: Color32 = Color32::from_rgb(126, 190, 200);

    pub const WARN: Color32 = Color32::from_rgb(200, 160, 70);
    pub const ERROR: Color32 = Color32::from_rgb(196, 90, 90);
}

pub mod spacing {
    pub const SPACING_SM: f32 = 8.0;
    pub const SPACING_MD: f32 = 12.0;
    pub const SPACING_LG: f32 = 20.0;
    pub const CARD_MARGIN: i8 = 96;
}

pub fn apply(ctx: &egui::Context) {
    use palette::*;
    const CORNER_RADIUS: u8 = 3;

    let mut style = (*ctx.global_style()).clone();
    let v = &mut style.visuals;
    *v = Visuals::dark();

    v.override_text_color = Some(TEXT);
    v.weak_text_color = Some(TEXT_WEAK);

    v.panel_fill = BG;
    v.window_fill = BG;
    v.extreme_bg_color = BG_EXTREME;
    v.faint_bg_color = BG_FAINT;
    v.code_bg_color = BG_EXTREME;
    v.hyperlink_color = ACCENT_BRIGHT;

    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_corner_radius = CornerRadius::same(CORNER_RADIUS);
    v.menu_corner_radius = CornerRadius::same(CORNER_RADIUS);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow {
        offset: [0, 2],
        blur: 8,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };

    v.selection.bg_fill = ACCENT.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, ACCENT);

    let w = &mut v.widgets;

    w.noninteractive.bg_fill = BG;
    w.noninteractive.weak_bg_fill = BG;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.noninteractive.corner_radius = CornerRadius::same(CORNER_RADIUS);

    w.inactive.bg_fill = BG_RAISED;
    w.inactive.weak_bg_fill = BG_RAISED;
    w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.corner_radius = CornerRadius::same(CORNER_RADIUS);

    w.hovered.bg_fill = BG_RAISED_HOVER;
    w.hovered.weak_bg_fill = BG_RAISED_HOVER;
    w.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    w.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    w.hovered.corner_radius = CornerRadius::same(CORNER_RADIUS);

    w.active.bg_fill = BG_RAISED_ACTIVE;
    w.active.weak_bg_fill = BG_RAISED_ACTIVE;
    w.active.bg_stroke = Stroke::new(1.0, ACCENT_BRIGHT);
    w.active.fg_stroke = Stroke::new(1.0, TEXT);
    w.active.corner_radius = CornerRadius::same(CORNER_RADIUS);

    w.open.bg_fill = BG_RAISED_HOVER;
    w.open.weak_bg_fill = BG_RAISED_HOVER;
    w.open.bg_stroke = Stroke::new(1.0, ACCENT);
    w.open.fg_stroke = Stroke::new(1.0, TEXT);
    w.open.corner_radius = CornerRadius::same(CORNER_RADIUS);

    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(10.0, 6.0);

    ctx.set_global_style(style);
}

pub fn panel_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(palette::BG)
        .inner_margin(egui::Margin::same(16))
}
