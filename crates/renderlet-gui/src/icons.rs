//! Crisp pure-vector Blender 4.x UI icons drawn via egui::Painter (zero tofu boxes on any OS/font).

use crate::theme::{ACCENT_BLUE, ACCENT_ORANGE, BG_SUB, TEXT};
use egui::{Color32, Pos2, Rect, Response, Rounding, Sense, Stroke, Ui};

fn icon_box(ui: &mut Ui, size: [f32; 2], active: bool, tip: &str) -> (Response, Rect) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size[0], size[1]), Sense::click());
    let bg = if active {
        ACCENT_BLUE
    } else if resp.hovered() {
        Color32::from_rgb(82, 82, 86)
    } else {
        Color32::from_rgb(50, 50, 52)
    };
    ui.painter().rect_filled(rect, Rounding::same(3.0), bg);
    if active {
        ui.painter().rect_stroke(rect, Rounding::same(3.0), Stroke::new(1.0, Color32::from_rgb(104, 152, 224)));
    }
    let resp = resp.on_hover_text(tip);
    (resp, rect)
}

pub fn shading_button(ui: &mut Ui, mode: u8, active: bool, tip: &str) -> bool {
    let (resp, rect) = icon_box(ui, [26.0, 22.0], active, tip);
    let p = ui.painter();
    let c = rect.center();
    let r = 6.5;
    let stroke = Stroke::new(1.2, if active { Color32::WHITE } else { TEXT });
    match mode {
        0 => {
            // Wireframe sphere
            p.circle_stroke(c, r, stroke);
            p.line_segment([c + egui::vec2(-r, 0.0), c + egui::vec2(r, 0.0)], stroke);
            p.line_segment([c + egui::vec2(0.0, -r), c + egui::vec2(0.0, r)], stroke);
        }
        1 => {
            // Solid shaded sphere
            p.circle_filled(c, r, Color32::from_rgb(200, 200, 205));
            p.circle_filled(c + egui::vec2(-2.0, -2.0), 2.3, Color32::WHITE);
        }
        2 => {
            // Material preview (checker/split sphere)
            p.circle_filled(c, r, Color32::from_rgb(82, 82, 88));
            p.circle_stroke(c, r, stroke);
            p.rect_filled(Rect::from_min_max(c + egui::vec2(-r + 1.5, -r + 1.5), c), Rounding::ZERO, Color32::from_rgb(230, 230, 235));
            p.rect_filled(Rect::from_min_max(c, c + egui::vec2(r - 1.5, r - 1.5)), Rounding::ZERO, Color32::from_rgb(230, 230, 235));
        }
        _ => {
            // Rendered path-traced glowing sphere
            p.circle_filled(c, r, Color32::from_rgb(225, 225, 230));
            p.circle_filled(c + egui::vec2(1.8, 1.8), r * 0.62, Color32::from_rgb(95, 95, 102));
            p.circle_filled(c + egui::vec2(-2.2, -2.2), 2.2, Color32::WHITE);
            p.circle_stroke(c, r, Stroke::new(1.0, Color32::from_rgb(250, 250, 255)));
        }
    }
    resp.clicked()
}

pub fn tool_button(ui: &mut Ui, tool: u8, active: bool, tip: &str) -> bool {
    let (resp, rect) = icon_box(ui, [30.0, 28.0], active, tip);
    let p = ui.painter();
    let c = rect.center();
    let col = if active { Color32::WHITE } else { TEXT };
    let st = Stroke::new(1.4, col);
    match tool {
        0 => {
            // Select box
            let r = Rect::from_center_size(c, egui::vec2(13.0, 12.0));
            p.rect_stroke(r, Rounding::same(1.0), st);
            p.circle_filled(c + egui::vec2(4.0, 4.0), 2.0, col);
        }
        1 => {
            // 3D Cursor
            p.circle_stroke(c, 5.5, Stroke::new(1.2, ACCENT_ORANGE));
            p.line_segment([c + egui::vec2(-8.0, 0.0), c + egui::vec2(8.0, 0.0)], st);
            p.line_segment([c + egui::vec2(0.0, -8.0), c + egui::vec2(0.0, 8.0)], st);
        }
        2 => {
            // Move 4-way arrows
            p.line_segment([c + egui::vec2(-7.0, 0.0), c + egui::vec2(7.0, 0.0)], st);
            p.line_segment([c + egui::vec2(0.0, -7.0), c + egui::vec2(0.0, 7.0)], st);
            for (dx, dy) in [(-7.0, 0.0), (7.0, 0.0), (0.0, -7.0), (0.0, 7.0)] {
                p.circle_filled(c + egui::vec2(dx, dy), 2.0, col);
            }
        }
        3 => {
            // Rotate circle
            p.circle_stroke(c, 6.2, st);
            p.circle_filled(c + egui::vec2(6.2, 0.0), 2.2, ACCENT_ORANGE);
        }
        4 => {
            // Scale box + diagonal arrow
            p.rect_stroke(Rect::from_center_size(c + egui::vec2(-2.0, 2.0), egui::vec2(8.0, 8.0)), Rounding::ZERO, st);
            p.line_segment([c + egui::vec2(-2.0, 2.0), c + egui::vec2(6.5, -6.5)], st);
            p.circle_filled(c + egui::vec2(6.5, -6.5), 2.2, col);
        }
        5 => {
            // Transform gizmo
            let pts = vec![c + egui::vec2(0.0, -7.0), c + egui::vec2(7.0, 0.0), c + egui::vec2(0.0, 7.0), c + egui::vec2(-7.0, 0.0)];
            p.add(egui::Shape::closed_line(pts, st));
            p.circle_filled(c, 2.2, ACCENT_ORANGE);
        }
        _ => {
            // Measure ruler
            p.line_segment([c + egui::vec2(-7.0, 4.0), c + egui::vec2(7.0, -4.0)], st);
            p.circle_filled(c + egui::vec2(-7.0, 4.0), 1.8, col);
            p.circle_filled(c + egui::vec2(7.0, -4.0), 1.8, col);
        }
    }
    resp.clicked()
}

pub fn prop_tab_button(ui: &mut Ui, tab: u8, active: bool, tip: &str) -> bool {
    let (resp, rect) = icon_box(ui, [28.0, 26.0], active, tip);
    let p = ui.painter();
    let c = rect.center();
    let col = match tab {
        0 => Color32::from_rgb(230, 125, 110), // Render
        1 => Color32::from_rgb(130, 195, 235), // World
        2 => ACCENT_ORANGE,                    // Object
        3 => Color32::from_rgb(130, 190, 245), // Modifiers
        4 => Color32::from_rgb(235, 95, 95),   // Material
        5 => Color32::from_rgb(145, 225, 125), // Light
        _ => Color32::from_rgb(160, 215, 140), // Camera
    };
    let fg = if active { Color32::WHITE } else { col };
    let st = Stroke::new(1.4, fg);
    match tab {
        0 => {
            p.rect_stroke(Rect::from_center_size(c, egui::vec2(14.0, 10.0)), Rounding::same(2.0), st);
            p.circle_stroke(c, 2.8, st);
        }
        1 => {
            p.circle_stroke(c, 6.2, st);
            p.line_segment([c + egui::vec2(-6.2, 0.0), c + egui::vec2(6.2, 0.0)], st);
            p.line_segment([c + egui::vec2(0.0, -6.2), c + egui::vec2(0.0, 6.2)], st);
        }
        2 => {
            p.rect_filled(Rect::from_center_size(c, egui::vec2(10.0, 10.0)), Rounding::same(1.5), fg);
        }
        3 => {
            // Wrench
            p.line_segment([c + egui::vec2(-5.5, 5.5), c + egui::vec2(4.5, -4.5)], Stroke::new(2.2, fg));
            p.circle_stroke(c + egui::vec2(4.5, -4.5), 3.0, st);
        }
        4 => {
            // Material sphere
            p.circle_filled(c, 6.2, fg);
            p.circle_filled(c + egui::vec2(-2.0, -2.0), 2.2, Color32::from_rgba_unmultiplied(255, 255, 255, 190));
        }
        5 => {
            // Sun light
            p.circle_filled(c, 3.0, fg);
            for a in 0..8 {
                let ang = a as f32 * std::f32::consts::FRAC_PI_4;
                let dir = egui::vec2(ang.cos(), ang.sin());
                p.line_segment([c + dir * 4.5, c + dir * 7.2], Stroke::new(1.2, fg));
            }
        }
        _ => {
            // Camera
            p.rect_stroke(Rect::from_center_size(c + egui::vec2(-2.0, 0.0), egui::vec2(10.0, 8.0)), Rounding::same(1.0), st);
            let pts = vec![c + egui::vec2(3.0, -1.5), c + egui::vec2(7.0, -4.0), c + egui::vec2(7.0, 4.0), c + egui::vec2(3.0, 1.5)];
            p.add(egui::Shape::closed_line(pts, st));
        }
    }
    resp.clicked()
}

pub fn eye_button(ui: &mut Ui, visible: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(18.0, 16.0), Sense::click());
    let p = ui.painter();
    let c = rect.center();
    let col = if visible { Color32::from_rgb(220, 220, 225) } else { Color32::from_rgb(95, 95, 100) };
    p.circle_stroke(c, 5.0, Stroke::new(1.1, col));
    if visible {
        p.circle_filled(c, 2.2, col);
    } else {
        p.line_segment([c + egui::vec2(-4.5, -4.5), c + egui::vec2(4.5, 4.5)], Stroke::new(1.2, col));
    }
    resp.on_hover_text(if visible { "Hide object" } else { "Show object" }).clicked()
}

pub fn diamond(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
    let c = rect.center();
    let pts = vec![c + egui::vec2(0.0, -4.0), c + egui::vec2(4.0, 0.0), c + egui::vec2(0.0, 4.0), c + egui::vec2(-4.0, 0.0)];
    ui.painter().add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn mini_icon_button(ui: &mut Ui, kind: u8, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(22.0, 18.0), Sense::click());
    let bg = if resp.hovered() { Color32::from_rgb(84, 84, 88) } else { BG_SUB };
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(2.0), bg);
    let c = rect.center();
    let st = Stroke::new(1.3, TEXT);
    match kind {
        0 => {
            // Duplicate
            p.rect_stroke(Rect::from_center_size(c + egui::vec2(-2.0, 2.0), egui::vec2(7.0, 7.0)), Rounding::ZERO, st);
            p.rect_stroke(Rect::from_center_size(c + egui::vec2(2.0, -2.0), egui::vec2(7.0, 7.0)), Rounding::ZERO, st);
        }
        1 => {
            // Delete X
            p.line_segment([c + egui::vec2(-4.0, -4.0), c + egui::vec2(4.0, 4.0)], Stroke::new(1.5, Color32::from_rgb(235, 110, 110)));
            p.line_segment([c + egui::vec2(4.0, -4.0), c + egui::vec2(-4.0, 4.0)], Stroke::new(1.5, Color32::from_rgb(235, 110, 110)));
        }
        2 => {
            // Play triangle
            let pts = vec![c + egui::vec2(-3.5, -4.5), c + egui::vec2(4.5, 0.0), c + egui::vec2(-3.5, 4.5)];
            p.add(egui::Shape::convex_polygon(pts, TEXT, Stroke::NONE));
        }
        3 => {
            // Pause bars
            p.rect_filled(Rect::from_min_size(c + egui::vec2(-4.0, -4.5), egui::vec2(2.8, 9.0)), Rounding::ZERO, TEXT);
            p.rect_filled(Rect::from_min_size(c + egui::vec2(1.2, -4.5), egui::vec2(2.8, 9.0)), Rounding::ZERO, TEXT);
        }
        4 => {
            // Jump to frame 1
            p.rect_filled(Rect::from_min_size(c + egui::vec2(-5.0, -4.5), egui::vec2(2.0, 9.0)), Rounding::ZERO, TEXT);
            let pts = vec![c + egui::vec2(4.5, -4.5), c + egui::vec2(-2.0, 0.0), c + egui::vec2(4.5, 4.5)];
            p.add(egui::Shape::convex_polygon(pts, TEXT, Stroke::NONE));
        }
        _ => {
            // Insert keyframe diamond
            let pts = vec![c + egui::vec2(0.0, -4.5), c + egui::vec2(4.5, 0.0), c + egui::vec2(0.0, 4.5), c + egui::vec2(-4.5, 0.0)];
            p.add(egui::Shape::convex_polygon(pts, ACCENT_ORANGE, Stroke::NONE));
        }
    }
    resp.on_hover_text(tip).clicked()
}

pub fn mesh_badge(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(11.0, 11.0), Sense::hover());
    let c = rect.center();
    let pts = vec![
        Pos2::new(c.x, c.y - 4.5),
        Pos2::new(c.x + 4.5, c.y + 3.5),
        Pos2::new(c.x - 4.5, c.y + 3.5),
    ];
    ui.painter().add(egui::Shape::closed_line(pts, Stroke::new(1.2, color)));
}

pub fn brand_dot(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
    let c = rect.center();
    ui.painter().circle_stroke(c, 5.0, Stroke::new(1.6, ACCENT_ORANGE));
    ui.painter().circle_filled(c, 2.2, ACCENT_ORANGE);
}
