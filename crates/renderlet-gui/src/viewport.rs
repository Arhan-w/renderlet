//! Interactive 3D Viewport supporting:
//! - Blender Z-up infinite ground grid + X (red) / Y (green) / Z (blue) axis gizmo
//! - Orbit (Middle Drag / Left Drag), Pan (Shift+Drag), Zoom (Scroll)
//! - 4 Viewport Shading modes: Wireframe, Solid, Material Preview, Rendered (live progressive BVH path-tracer!)
//! - Blender orange active-object silhouette / bounding wire

use crate::theme::{ACCENT_ORANGE, AXIS_X, AXIS_Y, AXIS_Z, BG_VIEWPORT};
use egui::{Color32, ColorImage, Painter, Pos2, Rect, Stroke, TextureHandle, TextureOptions};
use renderlet_core::pathtracer::{render_samples, FrameBuffer};
use renderlet_core::{Bvh, Scene, Vec3};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ShadingMode {
    Wireframe,
    Solid,
    Material,
    Rendered,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ActiveTool {
    Select,
    Cursor,
    Move,
    Rotate,
    Scale,
    Transform,
    Measure,
}

pub struct Viewport {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    pub shading: ShadingMode,
    pub tool: ActiveTool,
    pub show_overlays: bool,
    pub show_grid: bool,
    // Progressive path-tracer cache
    pt_bvh: Option<Bvh>,
    pt_fb: Option<FrameBuffer>,
    pt_tex: Option<TextureHandle>,
    pt_dirty: bool,
    pt_width: u32,
    pt_height: u32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            yaw: -0.82,
            pitch: 0.34,
            distance: 7.4,
            target: Vec3::new(0.0, 0.0, 0.85),
            shading: ShadingMode::Rendered,
            tool: ActiveTool::Select,
            show_overlays: true,
            show_grid: true,
            pt_bvh: None,
            pt_fb: None,
            pt_tex: None,
            pt_dirty: true,
            pt_width: 480,
            pt_height: 270,
        }
    }
}

impl Viewport {
    pub fn mark_dirty(&mut self) {
        self.pt_dirty = true;
    }

    pub fn eye_pos(&self) -> Vec3 {
        let (sp, cp) = self.pitch.sin_cos();
        let (sy, cy) = self.yaw.sin_cos();
        self.target + Vec3::new(cp * sy, -cp * cy, sp) * self.distance
    }

    pub fn sample_count(&self) -> u32 {
        self.pt_fb.as_ref().map(|f| f.samples).unwrap_or(0)
    }

    pub fn sync_camera_to_scene(&self, scene: &mut Scene) {
        scene.camera.location = self.eye_pos();
        scene.camera.target = self.target;
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        scene: &mut Scene,
        selected_id: Option<u32>,
    ) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());

        // Camera orbit / pan / zoom
        if resp.dragged() {
            let delta = resp.drag_delta();
            if ui.input(|i| i.modifiers.shift) {
                let fwd = (self.target - self.eye_pos()).normalize();
                let right = fwd.cross(Vec3::Z).normalize();
                let up = right.cross(fwd).normalize();
                let spd = self.distance * 0.0018;
                self.target -= right * (delta.x * spd) - up * (delta.y * spd);
            } else {
                self.yaw += delta.x * 0.008;
                self.pitch = (self.pitch + delta.y * 0.008).clamp(-1.35, 1.48);
            }
            self.pt_dirty = true;
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if scroll.abs() > 0.01 {
                self.distance = (self.distance * (1.0 - scroll * 0.0015)).clamp(1.6, 36.0);
                self.pt_dirty = true;
            }
        }

        let painter = ui.painter_at(rect);

        // Background
        painter.rect_filled(rect, 0.0, BG_VIEWPORT);

        if self.shading == ShadingMode::Rendered {
            self.draw_rendered(&painter, rect, ui.ctx(), scene);
        } else {
            self.draw_raster(&painter, rect, scene, selected_id);
        }

        // Overlays: Grid + Axes + Blender Navigation Gizmo Orb
        if self.show_overlays {
            if self.show_grid && self.shading != ShadingMode::Rendered {
                self.draw_grid(&painter, rect);
            }
            self.draw_gizmo_orb(&painter, rect);
            self.draw_stats_overlay(&painter, rect, scene);
        }
    }

    fn draw_rendered(&mut self, painter: &Painter, rect: Rect, ctx: &egui::Context, scene: &mut Scene) {
        let aspect = (rect.width() / rect.height().max(1.0)).clamp(0.5, 3.0);
        let tw = 460u32;
        let th = ((tw as f32 / aspect) as u32).clamp(160, 460);

        if self.pt_dirty || self.pt_fb.is_none() || self.pt_width != tw || self.pt_height != th {
            self.sync_camera_to_scene(scene);
            self.pt_bvh = Some(Bvh::build_from_scene(scene));
            self.pt_fb = Some(FrameBuffer::new(tw, th));
            self.pt_width = tw;
            self.pt_height = th;
            self.pt_dirty = false;
        }

        let target_spp = scene.render.samples.max(4);
        if let (Some(fb), Some(bvh)) = (&mut self.pt_fb, &self.pt_bvh) {
            if fb.samples < target_spp {
                let step = if fb.samples == 0 { 1 } else if fb.samples < 8 { 2 } else { 4 };
                render_samples(fb, bvh, scene, step.min(target_spp - fb.samples));
                let rgba = fb.to_rgba_u8(scene.render.exposure, scene.render.denoise && fb.samples >= 4);
                let img = ColorImage::from_rgba_unmultiplied([fb.width as usize, fb.height as usize], &rgba);
                match &mut self.pt_tex {
                    Some(tex) => tex.set(img, TextureOptions::LINEAR),
                    None => self.pt_tex = Some(ctx.load_texture("viewport_pt", img, TextureOptions::LINEAR)),
                }
                if fb.samples < target_spp {
                    ctx.request_repaint();
                }
            }
        }

        if let Some(tex) = &self.pt_tex {
            painter.image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }

    fn project(&self, p: Vec3, rect: Rect) -> Option<(Pos2, f32)> {
        let eye = self.eye_pos();
        let fwd = (self.target - eye).normalize();
        let right = fwd.cross(Vec3::Z).normalize();
        let up = right.cross(fwd).normalize();
        let rel = p - eye;
        let z = rel.dot(fwd);
        if z <= 0.1 { return None; }
        let x = rel.dot(right);
        let y = rel.dot(up);
        let fov = 38.0_f32.to_radians();
        let f = (rect.height() * 0.5) / (fov * 0.5).tan();
        Some((Pos2::new(rect.center().x + x / z * f, rect.center().y - y / z * f), z))
    }

    fn draw_grid(&self, painter: &Painter, rect: Rect) {
        let line_col = Color32::from_rgba_unmultiplied(110, 110, 110, 90);
        for i in -6..=6 {
            let v = i as f32;
            let cx = if i == 0 { AXIS_Y } else { line_col };
            let cy = if i == 0 { AXIS_X } else { line_col };
            if let (Some((a, _)), Some((b, _))) = (self.project(Vec3::new(v, -6.0, 0.0), rect), self.project(Vec3::new(v, 6.0, 0.0), rect)) {
                painter.line_segment([a, b], Stroke::new(if i == 0 { 1.6 } else { 0.8 }, cx));
            }
            if let (Some((a, _)), Some((b, _))) = (self.project(Vec3::new(-6.0, v, 0.0), rect), self.project(Vec3::new(6.0, v, 0.0), rect)) {
                painter.line_segment([a, b], Stroke::new(if i == 0 { 1.6 } else { 0.8 }, cy));
            }
        }
    }

    fn draw_raster(&self, painter: &Painter, rect: Rect, scene: &Scene, selected_id: Option<u32>) {
        // Subtle Blender gradient sky in Solid / Material Preview
        let bg_top = Color32::from_rgb(52, 54, 58);
        let bg_bot = Color32::from_rgb(76, 78, 82);
        painter.rect_filled(rect, 0.0, bg_top);
        painter.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), rect.center().y), rect.max), 0.0, bg_bot);

        let sun = Vec3::new(0.55, -0.45, 0.72).normalize();
        let mut tris: Vec<(f32, [Pos2; 3], Color32, bool)> = Vec::new();
        let eye = self.eye_pos();

        for obj in &scene.objects {
            if !obj.visible { continue; }
            let mesh = obj.eval_world_mesh();
            let mat = scene.materials.get(obj.material_index);
            let base = if self.shading == ShadingMode::Material {
                mat.map(|m| m.base_color).unwrap_or([0.75, 0.75, 0.78])
            } else {
                [0.74, 0.74, 0.76]
            };
            let is_sel = selected_id == Some(obj.id);
            for &[ia, ib, ic] in &mesh.indices {
                let pa = mesh.positions[ia as usize];
                let pb = mesh.positions[ib as usize];
                let pc = mesh.positions[ic as usize];
                let n = (pb - pa).cross(pc - pa).normalize();
                let center = (pa + pb + pc) * (1.0 / 3.0);
                if n.dot(eye - center) < 0.0 && self.shading != ShadingMode::Wireframe { continue; }
                let (Some((sa, za)), Some((sb, zb)), Some((sc, zc))) =
                    (self.project(pa, rect), self.project(pb, rect), self.project(pc, rect))
                else { continue; };
                let ndl = (n.dot(sun) * 0.55 + 0.45).clamp(0.18, 1.0);
                let col = Color32::from_rgb(
                    (base[0] * ndl * 255.0).clamp(0.0, 255.0) as u8,
                    (base[1] * ndl * 255.0).clamp(0.0, 255.0) as u8,
                    (base[2] * ndl * 255.0).clamp(0.0, 255.0) as u8,
                );
                tris.push(((za + zb + zc) / 3.0, [sa, sb, sc], col, is_sel));
            }
        }
        tris.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        for (_, pts, col, is_sel) in tris {
            if self.shading == ShadingMode::Wireframe {
                let wc = if is_sel { ACCENT_ORANGE } else { Color32::from_rgb(20, 20, 20) };
                painter.add(egui::Shape::closed_line(pts.to_vec(), Stroke::new(if is_sel { 1.1 } else { 0.65 }, wc)));
            } else {
                let outline = if is_sel { Stroke::new(0.6, Color32::from_rgba_unmultiplied(232, 125, 13, 140)) } else { Stroke::NONE };
                painter.add(egui::Shape::convex_polygon(pts.to_vec(), col, outline));
            }
        }
    }

    fn draw_gizmo_orb(&self, painter: &Painter, rect: Rect) {
        let ctr = Pos2::new(rect.right() - 52.0, rect.top() + 56.0);
        painter.circle_filled(ctr, 34.0, Color32::from_rgba_unmultiplied(28, 28, 28, 165));
        let fwd = (self.target - self.eye_pos()).normalize();
        let right = fwd.cross(Vec3::Z).normalize();
        let up = right.cross(fwd).normalize();
        for (axis, col, lbl) in [(Vec3::X, AXIS_X, "X"), (Vec3::Y, AXIS_Y, "Y"), (Vec3::Z, AXIS_Z, "Z")] {
            let sx = axis.dot(right) * 24.0;
            let sy = -axis.dot(up) * 24.0;
            let end = Pos2::new(ctr.x + sx, ctr.y + sy);
            painter.line_segment([ctr, end], Stroke::new(2.0, col));
            painter.circle_filled(end, 7.5, col);
            painter.text(end, egui::Align2::CENTER_CENTER, lbl, egui::FontId::proportional(9.5), Color32::from_rgb(20, 20, 20));
        }
    }

    fn draw_stats_overlay(&self, painter: &Painter, rect: Rect, scene: &Scene) {
        let pos = Pos2::new(rect.left() + 10.0, rect.top() + 10.0);
        let mode = match self.shading {
            ShadingMode::Wireframe => "Wireframe",
            ShadingMode::Solid => "Solid",
            ShadingMode::Material => "Material Preview",
            ShadingMode::Rendered => "Path Traced (Rendered)",
        };
        let extra = if self.shading == ShadingMode::Rendered {
            format!(" | Samples {}/{}", self.sample_count(), scene.render.samples)
        } else {
            String::new()
        };
        let text = format!("User Perspective\n{} | Tris {}{}", mode, scene.total_triangles(), extra);
        painter.text(pos, egui::Align2::LEFT_TOP, text, egui::FontId::proportional(11.0), Color32::from_rgb(225, 225, 225));
    }
}
