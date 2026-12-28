//! Exact Blender 4.x Dark Workspace Theme (#1d1d1d, #282828, #303030, #3d3d3d, #e87d0d, #4772b3).

use egui::{Color32, Rounding, Stroke, Visuals};

pub const BG_DEEP: Color32 = Color32::from_rgb(24, 24, 24);        // #181818 top bar / status
pub const BG_PANEL: Color32 = Color32::from_rgb(48, 48, 48);       // #303030 properties / outliner
pub const BG_SUB: Color32 = Color32::from_rgb(38, 38, 38);         // #262626 headers / tool shelf
pub const BG_VIEWPORT: Color32 = Color32::from_rgb(58, 58, 58);    // #3a3a3a solid viewport sky
pub const BG_WIDGET: Color32 = Color32::from_rgb(84, 84, 84);      // #545454 buttons / sliders
pub const BORDER: Color32 = Color32::from_rgb(28, 28, 28);         // crisp dark hairline
pub const TEXT: Color32 = Color32::from_rgb(230, 230, 230);        // #e6e6e6
pub const TEXT_DIM: Color32 = Color32::from_rgb(160, 160, 160);    // #a0a0a0
pub const ACCENT_ORANGE: Color32 = Color32::from_rgb(232, 125, 13);// #e87d0d Blender selection orange!
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(71, 114, 179);  // #4772b3 Blender active tab/toggle
pub const AXIS_X: Color32 = Color32::from_rgb(235, 82, 92);
pub const AXIS_Y: Color32 = Color32::from_rgb(132, 206, 62);
pub const AXIS_Z: Color32 = Color32::from_rgb(66, 150, 238);

pub fn apply_blender_theme(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_PANEL;
    v.extreme_bg_color = BG_DEEP;
    v.faint_bg_color = BG_SUB;
    v.override_text_color = Some(TEXT);
    v.window_rounding = Rounding::same(4.0);
    v.menu_rounding = Rounding::same(4.0);
    v.window_stroke = Stroke::new(1.0, BORDER);

    v.widgets.noninteractive.bg_fill = BG_PANEL;
    v.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.rounding = Rounding::same(3.0);

    v.widgets.inactive.bg_fill = Color32::from_rgb(70, 70, 70);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(64, 64, 64);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(42, 42, 42));
    v.widgets.inactive.rounding = Rounding::same(3.0);

    v.widgets.hovered.bg_fill = Color32::from_rgb(98, 98, 98);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(92, 92, 92);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(120, 120, 120));
    v.widgets.hovered.rounding = Rounding::same(3.0);

    v.widgets.active.bg_fill = ACCENT_BLUE;
    v.widgets.active.weak_bg_fill = ACCENT_BLUE;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_BLUE);
    v.widgets.active.rounding = Rounding::same(3.0);

    v.selection.bg_fill = ACCENT_BLUE;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);

    ctx.set_visuals(v);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(5.0, 4.0);
    style.spacing.button_padding = egui::vec2(7.0, 3.0);
    style.spacing.window_margin = egui::Margin::same(6.0);
    style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(12.0));
    style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(12.0));
    style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(10.5));
    ctx.set_style(style);
}
