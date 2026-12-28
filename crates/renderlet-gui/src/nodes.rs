//! Authentic Blender 4.x Shader Node Editor canvas with dotted grid, color-coded nodes,
//! typed sockets, and smooth cubic Bezier noodles live-synced to the active material!

use crate::theme::{BG_DEEP, BORDER, TEXT, TEXT_DIM};
use egui::{Color32, Pos2, Rect, Rounding, Stroke, Ui};
use renderlet_core::{Material, ProceduralTex};

pub fn draw_shader_node_editor(ui: &mut Ui, mat: &Material) {
    let rect = ui.available_rect_before_wrap();
    let _resp = ui.allocate_rect(rect, egui::Sense::hover());
    let p = ui.painter_at(rect);

    // Dark dotted Blender node canvas background (#1d1d1f)
    p.rect_filled(rect, Rounding::ZERO, Color32::from_rgb(27, 27, 30));
    let step = 22.0;
    let mut y = rect.top() + 8.0;
    while y < rect.bottom() {
        let mut x = rect.left() + 8.0;
        while x < rect.right() {
            p.circle_filled(Pos2::new(x, y), 1.0, Color32::from_rgb(56, 56, 62));
            x += step;
        }
        y += step;
    }

    // Subtle header badge
    p.text(
        rect.left_top() + egui::vec2(12.0, 8.0),
        egui::Align2::LEFT_TOP,
        format!("Shader Editor · Material: {}", mat.name),
        egui::FontId::proportional(11.5),
        TEXT_DIM,
    );

    let cy = rect.center().y + 6.0;
    let cx = rect.center().x;

    // 4 linked nodes laid out cleanly left-to-right
    let n_coord = Rect::from_center_size(Pos2::new(cx - 295.0, cy - 10.0), egui::vec2(138.0, 88.0));
    let n_tex = Rect::from_center_size(Pos2::new(cx - 115.0, cy - 10.0), egui::vec2(148.0, 98.0));
    let n_bsdf = Rect::from_center_size(Pos2::new(cx + 85.0, cy), egui::vec2(174.0, 152.0));
    let n_out = Rect::from_center_size(Pos2::new(cx + 295.0, cy - 22.0), egui::vec2(134.0, 80.0));

    let draw_node = |r: Rect, title: &str, hdr: Color32| {
        p.rect_filled(r.translate(egui::vec2(2.0, 3.0)), Rounding::same(6.0), Color32::from_rgba_unmultiplied(0, 0, 0, 90));
        p.rect_filled(r, Rounding::same(6.0), Color32::from_rgb(48, 48, 52));
        let hr = Rect::from_min_size(r.min, egui::vec2(r.width(), 22.0));
        p.rect_filled(hr, Rounding { nw: 6.0, ne: 6.0, sw: 0.0, se: 0.0 }, hdr);
        p.rect_stroke(r, Rounding::same(6.0), Stroke::new(1.0, BORDER));
        p.text(hr.left_center() + egui::vec2(9.0, 0.0), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(11.0), Color32::WHITE);
    };

    let sock_vec = Color32::from_rgb(104, 108, 224);
    let sock_col = Color32::from_rgb(225, 200, 62);
    let sock_flt = Color32::from_rgb(165, 165, 172);
    let sock_shd = Color32::from_rgb(102, 212, 118);

    let bezier = |a: Pos2, b: Pos2, col: Color32| {
        let dx = ((b.x - a.x).abs() * 0.45).max(38.0);
        let curve = egui::epaint::CubicBezierShape::from_points_stroke(
            [a, Pos2::new(a.x + dx, a.y), Pos2::new(b.x - dx, b.y), b],
            false,
            Color32::TRANSPARENT,
            Stroke::new(2.2, col),
        );
        p.add(curve);
    };

    // Draw Bezier noodles behind sockets
    let s_coord_out = Pos2::new(n_coord.right(), n_coord.top() + 44.0);
    let s_tex_in = Pos2::new(n_tex.left(), n_tex.top() + 44.0);
    let s_tex_out = Pos2::new(n_tex.right(), n_tex.top() + 44.0);
    let s_bsdf_col = Pos2::new(n_bsdf.left(), n_bsdf.top() + 42.0);
    let s_bsdf_out = Pos2::new(n_bsdf.right(), n_bsdf.top() + 42.0);
    let s_out_in = Pos2::new(n_out.left(), n_out.top() + 42.0);

    bezier(s_coord_out, s_tex_in, sock_vec);
    bezier(s_tex_out, s_bsdf_col, sock_col);
    bezier(s_bsdf_out, s_out_in, sock_shd);

    // 1. Texture Coordinate node
    draw_node(n_coord, "Texture Coordinate", Color32::from_rgb(140, 48, 56));
    p.text(Pos2::new(n_coord.right() - 10.0, n_coord.top() + 44.0), egui::Align2::RIGHT_CENTER, "Object", egui::FontId::proportional(10.5), TEXT);
    p.text(Pos2::new(n_coord.right() - 10.0, n_coord.top() + 64.0), egui::Align2::RIGHT_CENTER, "Generated", egui::FontId::proportional(10.5), TEXT_DIM);
    p.circle_filled(s_coord_out, 4.5, sock_vec);

    // 2. Procedural Texture / Color node
    let tex_title = match mat.procedural {
        ProceduralTex::None if !mat.checker => "RGB Color",
        ProceduralTex::Checker => "Checker Texture",
        ProceduralTex::Marble => "Noise / Marble",
        ProceduralTex::Wood => "Wave / Wood Grain",
        ProceduralTex::Brushed => "Brushed Aniso",
        _ => "Checker Texture",
    };
    draw_node(n_tex, tex_title, Color32::from_rgb(180, 102, 36));
    p.text(Pos2::new(n_tex.left() + 10.0, n_tex.top() + 44.0), egui::Align2::LEFT_CENTER, "Vector", egui::FontId::proportional(10.5), TEXT);
    p.text(Pos2::new(n_tex.right() - 10.0, n_tex.top() + 44.0), egui::Align2::RIGHT_CENTER, "Color", egui::FontId::proportional(10.5), TEXT);
    let swatch = Color32::from_rgb(
        (mat.base_color[0].clamp(0.0, 1.0) * 255.0) as u8,
        (mat.base_color[1].clamp(0.0, 1.0) * 255.0) as u8,
        (mat.base_color[2].clamp(0.0, 1.0) * 255.0) as u8,
    );
    p.rect_filled(Rect::from_min_size(Pos2::new(n_tex.left() + 10.0, n_tex.top() + 62.0), egui::vec2(n_tex.width() - 20.0, 18.0)), Rounding::same(3.0), swatch);
    p.circle_filled(s_tex_in, 4.5, sock_vec);
    p.circle_filled(s_tex_out, 4.5, sock_col);

    // 3. Principled BSDF node (live values!)
    draw_node(n_bsdf, "Principled BSDF", Color32::from_rgb(48, 114, 72));
    let rows = [
        ("Base Color", sock_col, "".to_string()),
        ("Metallic", sock_flt, format!("{:.2}", mat.metallic)),
        ("Roughness", sock_flt, format!("{:.2}", mat.roughness)),
        ("Clearcoat", sock_flt, format!("{:.2}", mat.clearcoat)),
        ("Transmission", sock_flt, format!("{:.2}", mat.transmission)),
        ("IOR", sock_flt, format!("{:.2}", mat.ior)),
    ];
    for (i, (lbl, col, val)) in rows.iter().enumerate() {
        let ry = n_bsdf.top() + 42.0 + i as f32 * 18.0;
        p.circle_filled(Pos2::new(n_bsdf.left(), ry), 4.0, *col);
        p.text(Pos2::new(n_bsdf.left() + 10.0, ry), egui::Align2::LEFT_CENTER, *lbl, egui::FontId::proportional(10.0), TEXT);
        if !val.is_empty() {
            p.rect_filled(Rect::from_min_size(Pos2::new(n_bsdf.right() - 48.0, ry - 6.5), egui::vec2(38.0, 13.0)), Rounding::same(2.0), BG_DEEP);
            p.text(Pos2::new(n_bsdf.right() - 29.0, ry), egui::Align2::CENTER_CENTER, val, egui::FontId::proportional(9.5), TEXT);
        }
    }
    p.circle_filled(s_bsdf_out, 4.5, sock_shd);

    // 4. Material Output node
    draw_node(n_out, "Material Output", Color32::from_rgb(138, 44, 58));
    p.text(Pos2::new(n_out.left() + 10.0, n_out.top() + 42.0), egui::Align2::LEFT_CENTER, "Surface", egui::FontId::proportional(10.5), TEXT);
    p.text(Pos2::new(n_out.left() + 10.0, n_out.top() + 60.0), egui::Align2::LEFT_CENTER, "Volume", egui::FontId::proportional(10.5), TEXT_DIM);
    p.circle_filled(s_out_in, 4.5, sock_shd);
}
