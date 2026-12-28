//! renderlet Studio v2.0.0 — Pure-Rust 3D Modeling, Animation & Monte Carlo Path-Tracing Suite
//! featuring an authentic Blender 4.x dark workspace UI, live shader sphere previews, N-panel,
//! Undo/Redo, bloom/vignette/volumetric fog, visual keyframe timeline & 6 showcase presets.

mod icons;
mod nodes;
mod theme;
mod viewport;

use eframe::egui;
use renderlet_core::io;
use renderlet_core::pathtracer::{render_material_preview, render_scene_rgba};
use renderlet_core::sculpt_physics::{
    apply_all_modifiers, bake_rigid_body_drop, center_origin, extrude_faces, flip_normals,
    inflate_mesh, scatter_instances, smooth_mesh, subdivide_edit_mesh,
};
use renderlet_core::video::{has_ffmpeg, render_animation, AnimProgress};
use renderlet_core::{
    preset, Keyframe, Light, LightKind, Modifier, PrimitiveKind, ProceduralTex, Scene, SculptBrush,
    ToneMap, Vec3, VideoFormat, WorldPreset,
};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use theme::{ACCENT_BLUE, ACCENT_ORANGE, BG_DEEP, BG_PANEL, BG_SUB, BORDER, TEXT_DIM};
use viewport::{ActiveTool, InteractionMode, PivotPoint, ShadingMode, TransformOrientation, Viewport};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum WorkspaceTab { Layout, Modeling, Shading, Rendering, Animation }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum PropTab { Render, World, Object, Modifiers, Material, Light, Camera }

impl PropTab {
    fn from_env() -> Option<Self> {
        match std::env::var("RENDERLET_INITIAL_PROP").ok()?.to_lowercase().as_str() {
            "render" => Some(Self::Render),
            "world" => Some(Self::World),
            "object" => Some(Self::Object),
            "modifiers" | "mod" => Some(Self::Modifiers),
            "material" | "mat" => Some(Self::Material),
            "light" => Some(Self::Light),
            "camera" | "cam" => Some(Self::Camera),
            _ => None,
        }
    }
}

fn load_preset(name: &str) -> Scene {
    match name {
        "cornell" => preset::cornell_prism(),
        "cyber" | "neon" => preset::cyber_neon(),
        "archway" => preset::golden_archway(),
        "gallery" => preset::sculpture_gallery(),
        "cube" => preset::default_cube_scene(),
        _ => preset::studio_still_life(),
    }
}

struct RenderletApp {
    scene: Scene,
    preset_key: String,
    viewport: Viewport,
    workspace: WorkspaceTab,
    prop_tab: PropTab,
    selected_id: Option<u32>,
    outliner_filter: String,
    show_n_panel: bool,
    playing: bool,
    status: String,
    export_path: String,
    render_out: String,
    undo_stack: Vec<Scene>,
    redo_stack: Vec<Scene>,
    mat_preview_tex: Option<egui::TextureHandle>,
    mat_preview_hash: u64,
    ffmpeg_ready: bool,
    anim_rx: Option<mpsc::Receiver<Result<AnimProgress, Result<String, String>>>>,
    anim_cancel: Arc<AtomicBool>,
    anim_progress: Option<(u32, u32, f32)>,
    anim_preview_tex: Option<egui::TextureHandle>,
}

impl Default for RenderletApp {
    fn default() -> Self {
        let preset_env = std::env::var("RENDERLET_INITIAL_PRESET").unwrap_or_else(|_| "studio".into()).to_lowercase();
        let scene = load_preset(&preset_env);
        let mut viewport = Viewport::default();
        viewport.sync_from_scene_camera(&scene);
        if let Some(sh) = ShadingMode::from_env() {
            viewport.shading = sh;
        }
        if let Some(tl) = ActiveTool::from_env() {
            viewport.tool = tl;
        }
        let prop_tab = PropTab::from_env().unwrap_or(PropTab::Material);
        let ws_env = std::env::var("RENDERLET_INITIAL_WORKSPACE").unwrap_or_default().to_lowercase();
        let workspace = match ws_env.as_str() {
            "modeling" => WorkspaceTab::Modeling,
            "shading" => WorkspaceTab::Shading,
            "rendering" => WorkspaceTab::Rendering,
            "animation" => WorkspaceTab::Animation,
            "layout" => WorkspaceTab::Layout,
            _ => match prop_tab {
                PropTab::Modifiers => WorkspaceTab::Modeling,
                PropTab::Render => WorkspaceTab::Rendering,
                PropTab::World => WorkspaceTab::Shading,
                _ => WorkspaceTab::Layout,
            },
        };
        let show_n_panel = matches!(std::env::var("RENDERLET_INITIAL_NPANEL").as_deref(), Ok("1") | Ok("true"));
        let selected_id = match preset_env.as_str() {
            "cornell" => scene.objects.iter().find(|o| o.name.contains("Diamond")).or_else(|| scene.objects.get(1)).map(|o| o.id),
            "cyber" | "neon" => scene.objects.iter().find(|o| o.name.contains("CyanHalo")).or_else(|| scene.objects.get(1)).map(|o| o.id),
            "gallery" => scene.objects.iter().find(|o| o.name.contains("JadeVase")).or_else(|| scene.objects.get(1)).map(|o| o.id),
            _ => scene.objects.get(1).map(|o| o.id),
        };
        Self {
            scene,
            preset_key: preset_env,
            viewport,
            workspace,
            prop_tab,
            selected_id,
            outliner_filter: String::new(),
            show_n_panel,
            playing: false,
            status: "v4.0 Ready · Tab Mode · G/R/S · Z Shading · N Sidebar · Ctrl+Z Undo · F12 Image · Ctrl+F12 Video".into(),
            export_path: "scene_export.glb".into(),
            render_out: "renderlet_render.png".into(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            mat_preview_tex: None,
            mat_preview_hash: 0,
            ffmpeg_ready: has_ffmpeg(),
            anim_rx: None,
            anim_cancel: Arc::new(AtomicBool::new(false)),
            anim_progress: None,
            anim_preview_tex: None,
        }
    }
}

impl RenderletApp {
    fn push_undo(&mut self) {
        self.undo_stack.push(self.scene.clone());
        if self.undo_stack.len() > 24 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.scene.clone());
            self.scene = prev;
            self.status = "Undo".into();
            self.mark_dirty();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.scene.clone());
            self.scene = next;
            self.status = "Redo".into();
            self.mark_dirty();
        }
    }

    fn switch_preset(&mut self, key: &str) {
        self.push_undo();
        self.preset_key = key.into();
        self.scene = load_preset(key);
        self.viewport.sync_from_scene_camera(&self.scene);
        self.selected_id = self.scene.objects.get(1).map(|o| o.id);
        self.status = format!("Loaded preset: {}", self.scene.name);
        self.mat_preview_hash = 0;
        self.mark_dirty();
    }

    fn mark_dirty(&mut self) {
        self.viewport.mark_dirty();
    }

    fn selected_obj_mut(&mut self) -> Option<&mut renderlet_core::ObjectNode> {
        let id = self.selected_id?;
        self.scene.objects.iter_mut().find(|o| o.id == id)
    }

    fn duplicate_selected(&mut self) {
        let Some(id) = self.selected_id else { return; };
        let Some(mut cloned) = self.scene.objects.iter().find(|o| o.id == id).cloned() else { return; };
        self.push_undo();
        let new_id = self.scene.next_id;
        self.scene.next_id += 1;
        cloned.id = new_id;
        cloned.name = format!("{}.copy", cloned.name);
        cloned.location += Vec3::new(0.85, 0.0, 0.0);
        self.scene.objects.push(cloned);
        self.selected_id = Some(new_id);
        self.status = format!("Duplicated object -> id {new_id}");
        self.mark_dirty();
    }

    fn delete_selected(&mut self) {
        let Some(id) = self.selected_id else { return; };
        self.push_undo();
        let prev_len = self.scene.objects.len();
        self.scene.objects.retain(|o| o.id != id);
        if self.scene.objects.len() < prev_len {
            self.selected_id = self.scene.objects.first().map(|o| o.id);
            self.status = "Deleted object".into();
            self.mark_dirty();
        }
    }

    fn insert_keyframe(&mut self) {
        let frame = self.scene.frame;
        if let Some(obj) = self.selected_obj_mut() {
            let kf = Keyframe { frame, location: obj.location, rotation: obj.rotation, scale: obj.scale };
            if let Some(existing) = obj.keyframes.iter_mut().find(|k| k.frame == frame) {
                *existing = kf;
            } else {
                obj.keyframes.push(kf);
                obj.keyframes.sort_by_key(|k| k.frame);
            }
            let name = obj.name.clone();
            self.status = format!("Inserted keyframe on '{name}' at frame {frame}");
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() { return; }
        let (k_tab, k_w, k_g, k_r, k_s, k_z, k_n, k_i, k_space, k_del, k_d_shift, k_undo, k_redo, k_1, k_3, k_7, k_0, k_f12, k_anim) = ctx.input(|i| (
            i.key_pressed(egui::Key::Tab),
            i.key_pressed(egui::Key::W),
            i.key_pressed(egui::Key::G),
            i.key_pressed(egui::Key::R),
            i.key_pressed(egui::Key::S),
            !i.modifiers.ctrl && i.key_pressed(egui::Key::Z),
            i.key_pressed(egui::Key::N),
            i.key_pressed(egui::Key::I),
            i.key_pressed(egui::Key::Space),
            i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::X),
            i.modifiers.shift && i.key_pressed(egui::Key::D),
            i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
            i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Z),
            i.key_pressed(egui::Key::Num1),
            i.key_pressed(egui::Key::Num3),
            i.key_pressed(egui::Key::Num7),
            i.key_pressed(egui::Key::Num0),
            !i.modifiers.ctrl && i.key_pressed(egui::Key::F12),
            i.modifiers.ctrl && i.key_pressed(egui::Key::F12),
        ));
        if k_tab {
            self.viewport.mode = match self.viewport.mode {
                InteractionMode::Object => InteractionMode::Edit,
                InteractionMode::Edit => InteractionMode::Sculpt,
                InteractionMode::Sculpt => InteractionMode::Object,
            };
            self.status = format!("Switched to {}", self.viewport.mode.label());
        }
        if k_w { self.viewport.tool = ActiveTool::Select; }
        if k_g { self.viewport.tool = ActiveTool::Move; }
        if k_r { self.viewport.tool = ActiveTool::Rotate; }
        if k_s { self.viewport.tool = ActiveTool::Scale; }
        if k_z {
            self.viewport.shading = self.viewport.shading.next();
            self.status = format!("Viewport shading -> {:?}", self.viewport.shading);
        }
        if k_n { self.show_n_panel = !self.show_n_panel; }
        if k_i { self.insert_keyframe(); }
        if k_space { self.playing = !self.playing; }
        if k_del { self.delete_selected(); }
        if k_d_shift { self.duplicate_selected(); }
        if k_undo { self.undo(); }
        if k_redo { self.redo(); }
        if k_1 { self.viewport.set_view_front(); }
        if k_3 { self.viewport.set_view_right(); }
        if k_7 { self.viewport.set_view_top(); }
        if k_0 { self.viewport.sync_from_scene_camera(&self.scene); }
        if k_f12 { self.do_final_render(false); }
        if k_anim { self.start_animation_render(); }
    }

    fn start_animation_render(&mut self) {
        if self.anim_rx.is_some() { return; }
        self.viewport.sync_camera_to_scene(&mut self.scene);
        let scene_clone = self.scene.clone();
        let out_path = std::path::PathBuf::from(&self.scene.video.output_path);
        let cancel = Arc::new(AtomicBool::new(false));
        self.anim_cancel = cancel.clone();
        let (tx, rx) = mpsc::channel();
        self.anim_rx = Some(rx);
        self.anim_progress = Some((0, scene_clone.video.frame_end.saturating_sub(scene_clone.video.frame_start) + 1, 0.0));
        self.status = format!("Rendering animation -> {}...", out_path.display());
        std::thread::spawn(move || {
            let res = render_animation(&scene_clone, &out_path, &cancel, |prog| {
                let _ = tx.send(Ok(prog));
            });
            let _ = tx.send(Err(res));
        });
    }

    fn poll_animation_render(&mut self, ctx: &egui::Context) {
        let mut finished = false;
        if let Some(rx) = &self.anim_rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    Ok(p) => {
                        self.anim_progress = Some((p.frame_idx, p.total_frames, p.elapsed_s));
                        if let Some(rgba) = p.last_rgba {
                            let w = (self.scene.render.width.max(64) & !1) as usize;
                            let h = (self.scene.render.height.max(64) & !1) as usize;
                            if rgba.len() == w * h * 4 {
                                let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                                match &mut self.anim_preview_tex {
                                    Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                                    None => self.anim_preview_tex = Some(ctx.load_texture("anim_prev", img, egui::TextureOptions::LINEAR)),
                                }
                            }
                        }
                        self.status = format!("Video render: frame {}/{} ({:.1}s)", p.frame_idx, p.total_frames, p.elapsed_s);
                    }
                    Err(done) => {
                        self.status = match done { Ok(m) => m, Err(e) => format!("Video error: {e}") };
                        finished = true;
                    }
                }
            }
            ctx.request_repaint();
        }
        if finished {
            self.anim_rx = None;
            self.anim_progress = None;
        }
    }

    fn do_final_render(&mut self, save_hdr: bool) {
        self.viewport.sync_camera_to_scene(&mut self.scene);
        let w = self.scene.render.width;
        let h = self.scene.render.height;
        let spp = self.scene.render.samples;
        let t0 = std::time::Instant::now();
        let (fb, rgba) = render_scene_rgba(&self.scene, w, h, spp);
        let out = self.render_out.clone();
        match io::save_png(Path::new(&out), w, h, &rgba) {
            Ok(()) => {
                if save_hdr {
                    let hdr = out.replace(".png", ".hdr");
                    let _ = io::save_hdr(Path::new(&hdr), &fb, self.scene.render.exposure);
                }
                self.status = format!("Rendered {w}x{h} @ {spp} spp in {:.2}s -> {out}", t0.elapsed().as_secs_f32());
            }
            Err(e) => self.status = format!("Render failed: {e}"),
        }
    }

    fn draw_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_menu")
            .exact_height(28.0)
            .frame(egui::Frame::none().fill(BG_DEEP).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(8.0, 2.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    icons::brand_dot(ui);
                    ui.colored_label(ACCENT_ORANGE, egui::RichText::new("renderlet").strong());
                    ui.separator();
                    ui.menu_button("File", |ui| {
                        for (k, lbl) in [
                            ("studio", "New: Studio Still Life"),
                            ("cornell", "New: Cornell Prism GI"),
                            ("cyber", "New: Neon Cyber Core"),
                            ("archway", "New: Golden Archway"),
                            ("gallery", "New: Sculpture Gallery"),
                            ("cube", "New: Default Cube"),
                        ] {
                            if ui.button(lbl).clicked() { self.switch_preset(k); ui.close_menu(); }
                        }
                        ui.separator();
                        if ui.button("Save Scene (.rlet)").clicked() {
                            let _ = io::save_scene_json(Path::new("scene.rlet"), &self.scene);
                            self.status = "Saved scene.rlet".into();
                            ui.close_menu();
                        }
                        if ui.button("Export GLB (.glb)").clicked() {
                            match io::export_glb(Path::new(&self.export_path), &self.scene) {
                                Ok(()) => self.status = format!("Exported {}", self.export_path),
                                Err(e) => self.status = format!("Export error: {e}"),
                            }
                            ui.close_menu();
                        }
                        if ui.button("Export OBJ (.obj)").clicked() {
                            let _ = io::export_obj(Path::new("scene_export.obj"), &self.scene);
                            self.status = "Exported scene_export.obj".into();
                            ui.close_menu();
                        }
                        if ui.button("Export STL (.stl)").clicked() {
                            let _ = io::export_stl(Path::new("scene_export.stl"), &self.scene);
                            self.status = "Exported scene_export.stl".into();
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Edit", |ui| {
                        if ui.button("Undo (Ctrl+Z)").clicked() { self.undo(); ui.close_menu(); }
                        if ui.button("Redo (Ctrl+Shift+Z)").clicked() { self.redo(); ui.close_menu(); }
                        ui.separator();
                        if ui.button("Duplicate Object (Shift+D)").clicked() { self.duplicate_selected(); ui.close_menu(); }
                        if ui.button("Delete Object (X)").clicked() { self.delete_selected(); ui.close_menu(); }
                        if ui.button("Insert Keyframe (I)").clicked() { self.insert_keyframe(); ui.close_menu(); }
                        ui.separator();
                        if ui.button("Toggle Transform Sidebar (N)").clicked() { self.show_n_panel = !self.show_n_panel; ui.close_menu(); }
                    });
                    ui.menu_button("Add", |ui| {
                        for &prim in PrimitiveKind::ALL {
                            if ui.button(prim.label()).clicked() {
                                self.push_undo();
                                let id = self.scene.add_primitive(prim.label(), prim, 0);
                                self.selected_id = Some(id);
                                self.mark_dirty();
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button("Point Light").clicked() {
                            self.push_undo();
                            self.scene.lights.push(Light {
                                name: format!("Point.{}", self.scene.lights.len() + 1),
                                kind: LightKind::Point,
                                position: Vec3::new(2.0, -2.0, 4.0),
                                direction: Vec3::ZERO,
                                color: [1.0, 0.96, 0.90],
                                energy: 18.0,
                                radius: 0.8,
                                visible: true,
                            });
                            self.mark_dirty();
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Render", |ui| {
                        if ui.button("Render Image (F12)").clicked() { self.do_final_render(false); ui.close_menu(); }
                        if ui.button("Render Image + Linear HDR").clicked() { self.do_final_render(true); ui.close_menu(); }
                        ui.separator();
                        if ui.button("Render Animation Video (Ctrl+F12)").clicked() { self.start_animation_render(); ui.close_menu(); }
                    });
                    ui.separator();
                    for (tab, lbl) in [
                        (WorkspaceTab::Layout, "Layout"),
                        (WorkspaceTab::Modeling, "Modeling"),
                        (WorkspaceTab::Shading, "Shading"),
                        (WorkspaceTab::Rendering, "Rendering"),
                        (WorkspaceTab::Animation, "Animation"),
                    ] {
                        let active = self.workspace == tab;
                        let btn = egui::Button::new(lbl).fill(if active { ACCENT_BLUE } else { BG_SUB });
                        if ui.add(btn).clicked() {
                            self.workspace = tab;
                            match tab {
                                WorkspaceTab::Modeling => { self.viewport.shading = ShadingMode::Solid; self.prop_tab = PropTab::Modifiers; }
                                WorkspaceTab::Shading => { self.viewport.shading = ShadingMode::Material; self.prop_tab = PropTab::Material; }
                                WorkspaceTab::Rendering => { self.viewport.shading = ShadingMode::Rendered; self.prop_tab = PropTab::Render; }
                                _ => {}
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("v4.0.0 · Pure Rust Blender Suite").color(TEXT_DIM).small());
                    });
                });
            });
    }

    fn draw_tool_shelf(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tool_shelf")
            .exact_width(42.0)
            .frame(egui::Frame::none().fill(BG_SUB).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(5.0, 8.0)))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    for (t, idx, tip) in [
                        (ActiveTool::Select, 0u8, "Select Box (W)"),
                        (ActiveTool::Cursor, 1, "3D Cursor"),
                        (ActiveTool::Move, 2, "Move (G)"),
                        (ActiveTool::Rotate, 3, "Rotate (R)"),
                        (ActiveTool::Scale, 4, "Scale (S)"),
                        (ActiveTool::Transform, 5, "Transform"),
                        (ActiveTool::Measure, 6, "Measure"),
                    ] {
                        if icons::tool_button(ui, idx, self.viewport.tool == t, tip) {
                            self.viewport.tool = t;
                        }
                    }
                    ui.add_space(10.0);
                    if ui.add_sized([30.0, 28.0], egui::Button::new("+").fill(egui::Color32::from_rgb(58, 58, 58))).on_hover_text("Add Cube").clicked() {
                        self.push_undo();
                        let id = self.scene.add_primitive("Cube", PrimitiveKind::Cube, 0);
                        self.selected_id = Some(id);
                        self.mark_dirty();
                    }
                });
            });
    }

    fn ensure_mat_preview(&mut self, ctx: &egui::Context, mat: &renderlet_core::Material) {
        let mut h: u64 = 1469598103934665603;
        let mix = |h: &mut u64, v: u64| { *h = (*h ^ v).wrapping_mul(1099511628211); };
        for c in mat.base_color { mix(&mut h, (c * 1000.0) as u64); }
        for c in mat.emission { mix(&mut h, (c * 1000.0) as u64); }
        for c in mat.checker_color { mix(&mut h, (c * 1000.0) as u64); }
        mix(&mut h, (mat.metallic * 1000.0) as u64);
        mix(&mut h, (mat.roughness * 1000.0) as u64);
        mix(&mut h, (mat.clearcoat * 1000.0) as u64);
        mix(&mut h, (mat.transmission * 1000.0) as u64);
        mix(&mut h, (mat.emission_strength * 100.0) as u64);
        mix(&mut h, mat.procedural as u64);
        mix(&mut h, mat.checker as u64);
        if self.mat_preview_hash != h || self.mat_preview_tex.is_none() {
            let rgba = render_material_preview(mat, 72);
            let img = egui::ColorImage::from_rgba_unmultiplied([72, 72], &rgba);
            match &mut self.mat_preview_tex {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.mat_preview_tex = Some(ctx.load_texture("mat_preview_sph", img, egui::TextureOptions::LINEAR)),
            }
            self.mat_preview_hash = h;
        }
    }

    fn draw_right_panels(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("right_dock")
            .exact_width(312.0)
            .frame(egui::Frame::none().fill(BG_PANEL).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::same(6.0)))
            .show(ctx, |ui| {
                // OUTLINER (Top section)
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Outliner · {}", self.scene.name)).strong().color(TEXT_DIM));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::mini_icon_button(ui, 1, "Delete Selected (X)") { self.delete_selected(); }
                        if icons::mini_icon_button(ui, 0, "Duplicate Selected (Shift+D)") { self.duplicate_selected(); }
                    });
                });
                ui.add(egui::TextEdit::singleline(&mut self.outliner_filter).hint_text("Search objects...").desired_width(f32::INFINITY));
                egui::Frame::none().fill(BG_SUB).rounding(3.0).inner_margin(4.0).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_source("outliner_scroll").max_height(132.0).show(ui, |ui| {
                        let mut changed = false;
                        let filter = self.outliner_filter.to_lowercase();
                        for obj in &mut self.scene.objects {
                            if !filter.is_empty() && !obj.name.to_lowercase().contains(&filter) { continue; }
                            let is_sel = self.selected_id == Some(obj.id);
                            ui.horizontal(|ui| {
                                if icons::eye_button(ui, obj.visible) { obj.visible = !obj.visible; changed = true; }
                                icons::mesh_badge(ui, if is_sel { ACCENT_ORANGE } else { egui::Color32::from_rgb(155, 210, 155) });
                                let lbl = egui::SelectableLabel::new(
                                    is_sel,
                                    egui::RichText::new(&obj.name)
                                        .color(if is_sel { ACCENT_ORANGE } else { egui::Color32::from_rgb(225, 225, 225) }),
                                );
                                if ui.add(lbl).clicked() { self.selected_id = Some(obj.id); }
                                if !obj.keyframes.is_empty() {
                                    icons::diamond(ui, ACCENT_ORANGE);
                                }
                            });
                        }
                        if changed { self.mark_dirty(); }
                    });
                });

                ui.add_space(6.0);
                ui.separator();

                // PROPERTIES EDITOR (Vertical icon tab strip + vertical editor pane!)
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(30.0);
                        for (t, idx, tip) in [
                            (PropTab::Render, 0u8, "Render & Post-FX"),
                            (PropTab::World, 1, "World & Volumetric Fog"),
                            (PropTab::Object, 2, "Object Transform"),
                            (PropTab::Modifiers, 3, "Modifier Stack"),
                            (PropTab::Material, 4, "Material (Principled BSDF)"),
                            (PropTab::Light, 5, "Lights"),
                            (PropTab::Camera, 6, "Camera & DOF"),
                        ] {
                            if icons::prop_tab_button(ui, idx, self.prop_tab == t, tip) {
                                self.prop_tab = t;
                            }
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical().id_source("props_scroll").show(ui, |ui| {
                            self.draw_property_body(ctx, ui);
                        });
                    });
                });
            });
    }

    fn draw_property_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut dirty = false;
        match self.prop_tab {
            PropTab::Render => {
                ui.strong("Render Engine · Path Tracer v4");
                ui.horizontal(|ui| { ui.label("Width"); dirty |= ui.add(egui::DragValue::new(&mut self.scene.render.width).range(160..=3840)).changed(); });
                ui.horizontal(|ui| { ui.label("Height"); dirty |= ui.add(egui::DragValue::new(&mut self.scene.render.height).range(120..=2160)).changed(); });
                ui.horizontal(|ui| { ui.label("Samples"); dirty |= ui.add(egui::DragValue::new(&mut self.scene.render.samples).range(1..=512)).changed(); });
                ui.horizontal(|ui| { ui.label("Bounces"); dirty |= ui.add(egui::DragValue::new(&mut self.scene.render.max_bounces).range(1..=12)).changed(); });
                ui.separator();
                ui.strong("Compositor & Color Grading");
                egui::ComboBox::from_id_source("tonemap_cb")
                    .selected_text(self.scene.render.tonemap.label())
                    .show_ui(ui, |ui| {
                        for &tm in ToneMap::ALL {
                            dirty |= ui.selectable_value(&mut self.scene.render.tonemap, tm, tm.label()).changed();
                        }
                    });
                dirty |= ui.add(egui::Slider::new(&mut self.scene.render.exposure, 0.2..=2.5).text("Exposure")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.render.contrast, 0.6..=1.6).text("Contrast")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.render.saturation, 0.0..=1.8).text("Saturation")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.render.temperature, -1.0..=1.0).text("Temp")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.render.bloom, 0.0..=1.2).text("Bloom")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.render.vignette, 0.0..=0.8).text("Vignette")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.render.grain, 0.0..=0.6).text("Film Grain")).changed();
                dirty |= ui.checkbox(&mut self.scene.render.denoise, "Edge-Aware Denoiser").changed();
                ui.text_edit_singleline(&mut self.render_out);
                ui.horizontal(|ui| {
                    if ui.button("Render PNG").clicked() { self.do_final_render(false); }
                    if ui.button("PNG + HDR").clicked() { self.do_final_render(true); }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.strong("Output · Video / Animation");
                    ui.colored_label(
                        if self.ffmpeg_ready { egui::Color32::from_rgb(120, 220, 130) } else { ACCENT_ORANGE },
                        egui::RichText::new(if self.ffmpeg_ready { "FFmpeg Ready" } else { "GIF/PNG Only" }).small(),
                    );
                });
                egui::ComboBox::from_id_source("video_fmt_cb")
                    .selected_text(self.scene.video.format.label())
                    .show_ui(ui, |ui| {
                        for &fmt in VideoFormat::ALL {
                            if ui.selectable_value(&mut self.scene.video.format, fmt, fmt.label()).changed() {
                                if !fmt.ext().is_empty() {
                                    self.scene.video.output_path = format!("renderlet_anim.{}", fmt.ext());
                                } else {
                                    self.scene.video.output_path = "render_frames".into();
                                }
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    ui.label("FPS");
                    ui.add(egui::DragValue::new(&mut self.scene.video.fps).range(1..=60));
                    ui.label("Start");
                    ui.add(egui::DragValue::new(&mut self.scene.video.frame_start).range(1..=500));
                    ui.label("End");
                    ui.add(egui::DragValue::new(&mut self.scene.video.frame_end).range(1..=500));
                });
                ui.add(egui::Slider::new(&mut self.scene.video.turntable_deg, 0.0..=360.0).text("Turntable °"));
                ui.add(egui::Slider::new(&mut self.scene.video.shutter_blur, 0.0..=1.0).text("Motion Blur"));
                ui.text_edit_singleline(&mut self.scene.video.output_path);
                if let Some((done, tot, elapsed)) = self.anim_progress {
                    let frac = done as f32 / tot.max(1) as f32;
                    ui.add(egui::ProgressBar::new(frac).text(format!("Frame {done}/{tot} · {elapsed:.1}s")));
                    if ui.button("Cancel Render").clicked() {
                        self.anim_cancel.store(true, Ordering::Relaxed);
                    }
                } else {
                    if ui.add(egui::Button::new("Render Video (Ctrl+F12)").fill(ACCENT_BLUE)).clicked() {
                        self.start_animation_render();
                    }
                }
            }
            PropTab::World => {
                ui.strong("World · Physical Sky & Studio");
                for &preset in WorldPreset::ALL {
                    if ui.selectable_label(self.scene.world.preset == preset, preset.label()).clicked() {
                        self.scene.world.preset = preset;
                        dirty = true;
                    }
                }
                dirty |= ui.add(egui::Slider::new(&mut self.scene.world.strength, 0.1..=3.0).text("Strength")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.world.sun_elevation_deg, -5.0..=85.0).text("Sun Elev")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.world.sun_azimuth_deg, 0.0..=360.0).text("Sun Azim")).changed();
                dirty |= ui.color_edit_button_rgb(&mut self.scene.world.color).changed();
                ui.separator();
                ui.strong("Atmosphere · Volumetric Fog");
                dirty |= ui.add(egui::Slider::new(&mut self.scene.world.fog_density, 0.0..=0.12).text("Fog Density")).changed();
                ui.horizontal(|ui| { ui.label("Fog Color"); dirty |= ui.color_edit_button_rgb(&mut self.scene.world.fog_color).changed(); });
            }
            PropTab::Object => {
                if let Some(obj) = self.selected_obj_mut() {
                    ui.strong(format!("Object · {}", obj.name));
                    ui.text_edit_singleline(&mut obj.name);
                    ui.label("Location");
                    ui.horizontal(|ui| {
                        dirty |= ui.add(egui::DragValue::new(&mut obj.location.x).speed(0.05).prefix("X ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.location.y).speed(0.05).prefix("Y ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.location.z).speed(0.05).prefix("Z ")).changed();
                    });
                    ui.label("Rotation (°)");
                    ui.horizontal(|ui| {
                        dirty |= ui.add(egui::DragValue::new(&mut obj.rotation.x).speed(1.0).prefix("X ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.rotation.y).speed(1.0).prefix("Y ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.rotation.z).speed(1.0).prefix("Z ")).changed();
                    });
                    ui.label("Scale");
                    ui.horizontal(|ui| {
                        dirty |= ui.add(egui::DragValue::new(&mut obj.scale.x).speed(0.02).prefix("X ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.scale.y).speed(0.02).prefix("Y ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.scale.z).speed(0.02).prefix("Z ")).changed();
                    });
                    dirty |= ui.checkbox(&mut obj.smooth, "Shade Smooth").changed();
                } else {
                    ui.label("No object selected.");
                }
            }
            PropTab::Modifiers => {
                if let Some(id) = self.selected_id {
                    let obj_name = self.scene.objects.iter().find(|o| o.id == id).map(|o| o.name.clone()).unwrap_or_default();
                    ui.strong(format!("Modifier Stack · {obj_name}"));
                    let mut add_mod: Option<Modifier> = None;
                    ui.menu_button("+ Add Modifier", |ui| {
                        if ui.button("Subdivision Surface").clicked() { add_mod = Some(Modifier::Subdivide { levels: 1 }); ui.close_menu(); }
                        if ui.button("Mirror (X)").clicked() { add_mod = Some(Modifier::Mirror { axis: 0 }); ui.close_menu(); }
                        if ui.button("Array (3x)").clicked() { add_mod = Some(Modifier::Array { count: 3, offset: Vec3::new(1.2, 0.0, 0.0) }); ui.close_menu(); }
                        if ui.button("Displace (Noise)").clicked() { add_mod = Some(Modifier::Displace { strength: 0.08, scale: 3.2 }); ui.close_menu(); }
                        if ui.button("Twist (45°)").clicked() { add_mod = Some(Modifier::Twist { angle_deg: 45.0 }); ui.close_menu(); }
                        if ui.button("Taper (40%)").clicked() { add_mod = Some(Modifier::Taper { amount: 0.4 }); ui.close_menu(); }
                        if ui.button("Wave Ripple").clicked() { add_mod = Some(Modifier::Wave { amp: 0.08, freq: 6.0 }); ui.close_menu(); }
                        if ui.button("Solidify").clicked() { add_mod = Some(Modifier::Solidify { thickness: 0.06 }); ui.close_menu(); }
                    });
                    if let Some(m) = add_mod {
                        self.push_undo();
                        if let Some(obj) = self.scene.objects.iter_mut().find(|o| o.id == id) {
                            obj.modifiers.push(m);
                        }
                        dirty = true;
                    }
                    if let Some(obj) = self.scene.objects.iter_mut().find(|o| o.id == id) {
                        let mut remove_idx = None;
                        for (i, m) in obj.modifiers.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(m.name());
                                if ui.small_button("X").clicked() { remove_idx = Some(i); }
                            });
                        }
                        if obj.modifiers.is_empty() {
                            ui.label(egui::RichText::new("No modifiers active.").color(TEXT_DIM).small());
                        }
                        if let Some(i) = remove_idx { obj.modifiers.remove(i); dirty = true; }
                    }
                    ui.separator();
                    ui.strong("Edit Mesh & Sculpt Tools");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Apply All").clicked() {
                            self.push_undo();
                            if let Some(o) = self.scene.objects.iter_mut().find(|o| o.id == id) { apply_all_modifiers(o); }
                            dirty = true;
                        }
                        if ui.button("Extrude").clicked() {
                            self.push_undo();
                            if let Some(o) = self.scene.objects.iter_mut().find(|o| o.id == id) { extrude_faces(o, 0.08); }
                            dirty = true;
                        }
                        if ui.button("Subdivide").clicked() {
                            self.push_undo();
                            if let Some(o) = self.scene.objects.iter_mut().find(|o| o.id == id) { subdivide_edit_mesh(o); }
                            dirty = true;
                        }
                        if ui.button("Smooth").clicked() {
                            self.push_undo();
                            if let Some(o) = self.scene.objects.iter_mut().find(|o| o.id == id) { smooth_mesh(o, 0.45); }
                            dirty = true;
                        }
                        if ui.button("Inflate").clicked() {
                            self.push_undo();
                            if let Some(o) = self.scene.objects.iter_mut().find(|o| o.id == id) { inflate_mesh(o, 0.05); }
                            dirty = true;
                        }
                        if ui.button("Flip Normals").clicked() {
                            if let Some(o) = self.scene.objects.iter_mut().find(|o| o.id == id) { flip_normals(o); }
                            dirty = true;
                        }
                        if ui.button("Center Origin").clicked() {
                            if let Some(o) = self.scene.objects.iter_mut().find(|o| o.id == id) { center_origin(o); }
                            dirty = true;
                        }
                    });
                    ui.separator();
                    ui.strong("Physics & Scatter");
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(egui::Button::new("Bake Gravity Drop").fill(ACCENT_BLUE)).clicked() {
                            self.push_undo();
                            let n = bake_rigid_body_drop(&mut self.scene, 9.81, 0.62, 1.8);
                            self.status = format!("Baked rigid-body bounce physics on {n} objects!");
                            dirty = true;
                        }
                        if ui.button("Scatter 8 Gems").clicked() {
                            self.push_undo();
                            let n = scatter_instances(&mut self.scene, PrimitiveKind::Diamond, 8, 2.8, 1337);
                            self.status = format!("Scattered {n} diamond instances!");
                            dirty = true;
                        }
                    });
                }
            }
            PropTab::Material => {
                if let Some(id) = self.selected_id {
                    let current_mi = self.scene.objects.iter().find(|o| o.id == id).map(|o| o.material_index);
                    if let Some(mut mi) = current_mi {
                        let mat_names: Vec<String> = self.scene.materials.iter().map(|m| m.name.clone()).collect();
                        // Real-time shaded material preview sphere thumbnail!
                        if let Some(mat_snap) = self.scene.materials.get(mi).cloned() {
                            self.ensure_mat_preview(ctx, &mat_snap);
                            ui.horizontal(|ui| {
                                if let Some(tex) = &self.mat_preview_tex {
                                    ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(64.0, 64.0)).rounding(4.0));
                                }
                                ui.vertical(|ui| {
                                    ui.strong(&mat_snap.name);
                                    egui::ComboBox::from_id_source("mat_slot_cb")
                                        .width(135.0)
                                        .selected_text(mat_names.get(mi).cloned().unwrap_or_default())
                                        .show_ui(ui, |ui| {
                                            for (idx, name) in mat_names.iter().enumerate() {
                                                if ui.selectable_value(&mut mi, idx, name).changed() {
                                                    if let Some(obj) = self.scene.objects.iter_mut().find(|o| o.id == id) {
                                                        obj.material_index = mi;
                                                        dirty = true;
                                                    }
                                                }
                                            }
                                        });
                                    ui.label(egui::RichText::new("Principled BSDF").color(TEXT_DIM).small());
                                });
                            });
                        }
                        ui.add_space(4.0);
                        if let Some(mat) = self.scene.materials.get_mut(mi) {
                            ui.horizontal(|ui| { ui.label("Base Color"); dirty |= ui.color_edit_button_rgb(&mut mat.base_color).changed(); });
                            dirty |= ui.add(egui::Slider::new(&mut mat.metallic, 0.0..=1.0).text("Metallic")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.roughness, 0.03..=1.0).text("Roughness")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.clearcoat, 0.0..=1.0).text("Clearcoat")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.transmission, 0.0..=1.0).text("Transmission")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.ior, 1.0..=2.4).text("IOR")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.emission_strength, 0.0..=12.0).text("Emission")).changed();
                            ui.horizontal(|ui| { ui.label("Emit Color"); dirty |= ui.color_edit_button_rgb(&mut mat.emission).changed(); });
                            egui::ComboBox::from_label("Pattern")
                                .selected_text(mat.procedural.label())
                                .show_ui(ui, |ui| {
                                    for &pt in ProceduralTex::ALL {
                                        if ui.selectable_value(&mut mat.procedural, pt, pt.label()).changed() {
                                            mat.checker = pt == ProceduralTex::Checker;
                                            dirty = true;
                                        }
                                    }
                                });
                            if mat.procedural != ProceduralTex::None || mat.checker {
                                dirty |= ui.add(egui::Slider::new(&mut mat.checker_scale, 0.2..=4.0).text("Scale")).changed();
                            }
                        }
                    }
                }
            }
            PropTab::Light => {
                ui.strong("Scene Lights");
                for l in &mut self.scene.lights {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            dirty |= ui.checkbox(&mut l.visible, &l.name).changed();
                            dirty |= ui.color_edit_button_rgb(&mut l.color).changed();
                        });
                        dirty |= ui.add(egui::Slider::new(&mut l.energy, 0.0..=120.0).text("Power")).changed();
                        dirty |= ui.add(egui::Slider::new(&mut l.radius, 0.05..=5.0).text("Soft Radius")).changed();
                        if l.kind != LightKind::Sun {
                            ui.horizontal(|ui| {
                                dirty |= ui.add(egui::DragValue::new(&mut l.position.x).speed(0.1).prefix("X ")).changed();
                                dirty |= ui.add(egui::DragValue::new(&mut l.position.y).speed(0.1).prefix("Y ")).changed();
                                dirty |= ui.add(egui::DragValue::new(&mut l.position.z).speed(0.1).prefix("Z ")).changed();
                            });
                        }
                    });
                }
            }
            PropTab::Camera => {
                ui.strong("Camera & Depth of Field");
                dirty |= ui.add(egui::Slider::new(&mut self.scene.camera.fov_deg, 18.0..=90.0).text("FOV °")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.camera.aperture, 0.0..=0.25).text("Aperture")).changed();
                dirty |= ui.add(egui::Slider::new(&mut self.scene.camera.focus_dist, 1.0..=25.0).text("Focus Dist")).changed();
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Front (1)").clicked() { self.viewport.set_view_front(); }
                    if ui.button("Right (3)").clicked() { self.viewport.set_view_right(); }
                    if ui.button("Top (7)").clicked() { self.viewport.set_view_top(); }
                    if ui.button("Cam (0)").clicked() { self.viewport.sync_from_scene_camera(&self.scene); }
                });
            }
        }
        if dirty { self.mark_dirty(); }
    }

    fn draw_n_panel(&mut self, ui: &mut egui::Ui, vp_rect: egui::Rect) {
        if !self.show_n_panel { return; }
        let panel_rect = egui::Rect::from_min_size(
            egui::pos2(vp_rect.right() - 214.0, vp_rect.top() + 98.0),
            egui::vec2(204.0, 224.0),
        );
        let mut dirty = false;
        let area_ui = ui.child_ui(panel_rect, egui::Layout::top_down(egui::Align::LEFT), None);
        let mut area_ui = area_ui;
        egui::Frame::none()
            .fill(egui::Color32::from_rgba_unmultiplied(36, 36, 40, 232))
            .stroke(egui::Stroke::new(1.0, BORDER))
            .rounding(4.0)
            .inner_margin(8.0)
            .show(&mut area_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(ACCENT_ORANGE, egui::RichText::new("Item Transform (N)").strong().small());
                });
                ui.separator();
                if let Some(obj) = self.selected_obj_mut() {
                    ui.label(egui::RichText::new(&obj.name).strong().small());
                    ui.label(egui::RichText::new("Location").color(TEXT_DIM).small());
                    ui.horizontal(|ui| {
                        dirty |= ui.add(egui::DragValue::new(&mut obj.location.x).speed(0.04).prefix("X ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.location.y).speed(0.04).prefix("Y ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.location.z).speed(0.04).prefix("Z ")).changed();
                    });
                    ui.label(egui::RichText::new("Rotation (°)").color(TEXT_DIM).small());
                    ui.horizontal(|ui| {
                        dirty |= ui.add(egui::DragValue::new(&mut obj.rotation.x).speed(1.0).prefix("X ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.rotation.y).speed(1.0).prefix("Y ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.rotation.z).speed(1.0).prefix("Z ")).changed();
                    });
                    ui.label(egui::RichText::new("Scale").color(TEXT_DIM).small());
                    ui.horizontal(|ui| {
                        dirty |= ui.add(egui::DragValue::new(&mut obj.scale.x).speed(0.02).prefix("X ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.scale.y).speed(0.02).prefix("Y ")).changed();
                        dirty |= ui.add(egui::DragValue::new(&mut obj.scale.z).speed(0.02).prefix("Z ")).changed();
                    });
                    ui.separator();
                    let mesh = obj.eval_local_mesh();
                    ui.label(egui::RichText::new(format!("Verts {} · Tris {}", mesh.vert_count(), mesh.tri_count())).color(TEXT_DIM).small());
                } else {
                    ui.label(egui::RichText::new("No active object").color(TEXT_DIM).small());
                }
            });
        if dirty { self.mark_dirty(); }
    }

    fn draw_timeline_and_status(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline")
            .exact_height(78.0)
            .frame(egui::Frame::none().fill(BG_SUB).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(8.0, 4.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if icons::mini_icon_button(ui, if self.playing { 3 } else { 2 }, "Play/Pause (Space)") {
                        self.playing = !self.playing;
                    }
                    if icons::mini_icon_button(ui, 4, "Jump to Frame 1") {
                        self.scene.evaluate_frame(1);
                        self.mark_dirty();
                    }
                    if icons::mini_icon_button(ui, 5, "Insert Keyframe (I)") {
                        self.insert_keyframe();
                    }
                    let mut f = self.scene.frame;
                    if ui.add(egui::DragValue::new(&mut f).range(1..=self.scene.frame_end).prefix("Frame ")).changed() {
                        self.scene.evaluate_frame(f);
                        self.mark_dirty();
                    }
                    ui.label(egui::RichText::new(format!("/ {}", self.scene.frame_end)).color(TEXT_DIM).small());
                    if let Some(id) = self.selected_id {
                        if let Some(obj) = self.scene.objects.iter().find(|o| o.id == id) {
                            if !obj.keyframes.is_empty() {
                                icons::diamond(ui, ACCENT_ORANGE);
                                let kfs = obj.keyframes.iter().map(|k| format!("{}", k.frame)).collect::<Vec<_>>().join(", ");
                                ui.colored_label(ACCENT_ORANGE, egui::RichText::new(format!("Keys: {kfs}")).small());
                            }
                        }
                    }
                });
                // Visual Blender-style interactive timeline ruler with gold keyframe diamonds!
                let (track, track_resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::click_and_drag());
                if track_resp.clicked() || track_resp.dragged() {
                    if let Some(pos) = track_resp.interact_pointer_pos() {
                        let t = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
                        let new_f = (1.0 + t * (self.scene.frame_end - 1) as f32).round() as u32;
                        self.scene.evaluate_frame(new_f);
                        self.mark_dirty();
                    }
                }
                let tp = ui.painter();
                tp.rect_filled(track, egui::Rounding::same(3.0), BG_DEEP);
                for tick in (0..=self.scene.frame_end).step_by(10) {
                    let x = track.left() + (tick as f32 / self.scene.frame_end.max(1) as f32) * track.width();
                    tp.line_segment([egui::pos2(x, track.top()), egui::pos2(x, track.top() + 6.0)], egui::Stroke::new(1.0, egui::Color32::from_rgb(76, 76, 82)));
                }
                // Gold diamond markers for selected object keyframes
                if let Some(id) = self.selected_id {
                    if let Some(obj) = self.scene.objects.iter().find(|o| o.id == id) {
                        for kf in &obj.keyframes {
                            let x = track.left() + ((kf.frame.saturating_sub(1)) as f32 / self.scene.frame_end.saturating_sub(1).max(1) as f32) * track.width();
                            let c = egui::pos2(x, track.center().y + 2.0);
                            tp.add(egui::Shape::convex_polygon(vec![c + egui::vec2(0.0, -5.0), c + egui::vec2(5.0, 0.0), c + egui::vec2(0.0, 5.0), c + egui::vec2(-5.0, 0.0)], ACCENT_ORANGE, egui::Stroke::NONE));
                        }
                    }
                }
                // Blue playhead line
                let px = track.left() + ((self.scene.frame.saturating_sub(1)) as f32 / self.scene.frame_end.saturating_sub(1).max(1) as f32) * track.width();
                tp.line_segment([egui::pos2(px, track.top()), egui::pos2(px, track.bottom())], egui::Stroke::new(2.0, ACCENT_BLUE));
                tp.rect_filled(egui::Rect::from_center_size(egui::pos2(px, track.top() + 4.0), egui::vec2(14.0, 9.0)), egui::Rounding::same(2.0), ACCENT_BLUE);

                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&self.status).color(TEXT_DIM).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let tris = self.viewport.cached_tri_count(&self.scene);
                        ui.label(egui::RichText::new(format!("Objects {} · Tris {} · Samples {}/{}", self.scene.objects.len(), tris, self.viewport.sample_count(), self.scene.render.samples)).color(TEXT_DIM).small());
                    });
                });
            });
    }

    fn draw_viewport_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_DEEP))
            .show(ctx, |ui| {
                // Blender Viewport Header Bar (Object / Edit / Sculpt Mode + Preset + Shading Spheres)
                egui::Frame::none().fill(BG_SUB).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(8.0, 3.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_source("mode_cb")
                            .width(96.0)
                            .selected_text(self.viewport.mode.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.viewport.mode, InteractionMode::Object, "Object Mode");
                                ui.selectable_value(&mut self.viewport.mode, InteractionMode::Edit, "Edit Mode");
                                ui.selectable_value(&mut self.viewport.mode, InteractionMode::Sculpt, "Sculpt Mode");
                            });
                        if self.viewport.mode == InteractionMode::Sculpt {
                            egui::ComboBox::from_id_source("brush_cb")
                                .width(68.0)
                                .selected_text(self.viewport.sculpt_brush.label())
                                .show_ui(ui, |ui| {
                                    for &b in SculptBrush::ALL {
                                        ui.selectable_value(&mut self.viewport.sculpt_brush, b, b.label());
                                    }
                                });
                            ui.add(egui::Slider::new(&mut self.viewport.sculpt_radius, 0.2..=1.2).text("R"));
                        }
                        ui.separator();
                        let mut next_preset = None;
                        egui::ComboBox::from_id_source("preset_cb")
                            .width(126.0)
                            .selected_text(&self.scene.name)
                            .show_ui(ui, |ui| {
                                for (k, lbl) in [
                                    ("studio", "Studio Still Life"),
                                    ("cornell", "Cornell Prism GI"),
                                    ("cyber", "Neon Cyber Core"),
                                    ("archway", "Golden Archway"),
                                    ("gallery", "Sculpture Gallery"),
                                    ("cube", "Default Cube"),
                                ] {
                                    if ui.selectable_label(self.preset_key == k, lbl).clicked() {
                                        next_preset = Some(k);
                                    }
                                }
                            });
                        if let Some(k) = next_preset { self.switch_preset(k); }
                        egui::ComboBox::from_id_source("orient_cb")
                            .width(64.0)
                            .selected_text(self.viewport.orientation.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.viewport.orientation, TransformOrientation::Global, "Global");
                                ui.selectable_value(&mut self.viewport.orientation, TransformOrientation::Local, "Local");
                                ui.selectable_value(&mut self.viewport.orientation, TransformOrientation::View, "View");
                            });
                        egui::ComboBox::from_id_source("pivot_cb")
                            .width(92.0)
                            .selected_text(self.viewport.pivot.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.viewport.pivot, PivotPoint::Median, "Median Point");
                                ui.selectable_value(&mut self.viewport.pivot, PivotPoint::Cursor, "3D Cursor");
                                ui.selectable_value(&mut self.viewport.pivot, PivotPoint::Origin, "Individual Origins");
                            });
                        ui.checkbox(&mut self.viewport.show_overlays, "Overlays");
                        ui.checkbox(&mut self.viewport.show_grid, "Grid");
                        ui.toggle_value(&mut self.show_n_panel, "N");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            for (mode, idx, tip) in [
                                (ShadingMode::Rendered, 3u8, "Rendered (Live Path Trace) [Z]"),
                                (ShadingMode::Material, 2, "Material Preview [Z]"),
                                (ShadingMode::Solid, 1, "Solid Shading [Z]"),
                                (ShadingMode::Wireframe, 0, "Wireframe [Z]"),
                            ] {
                                if icons::shading_button(ui, idx, self.viewport.shading == mode, tip) {
                                    self.viewport.shading = mode;
                                }
                            }
                        });
                    });
                });
                // In Shading workspace, split bottom half with the live Blender Shader Node Editor!
                if self.workspace == WorkspaceTab::Shading {
                    let avail = ui.available_rect_before_wrap();
                    let top_h = (avail.height() * 0.56).max(200.0);
                    let top_rect = egui::Rect::from_min_size(avail.min, egui::vec2(avail.width(), top_h));
                    let bot_rect = egui::Rect::from_min_max(egui::pos2(avail.left(), top_rect.bottom() + 2.0), avail.max);
                    let mut top_ui = ui.child_ui(top_rect, egui::Layout::top_down(egui::Align::LEFT), None);
                    self.viewport.draw(&mut top_ui, &mut self.scene, self.selected_id);
                    self.draw_n_panel(&mut top_ui, top_rect);
                    let active_mat = self.selected_id
                        .and_then(|id| self.scene.objects.iter().find(|o| o.id == id))
                        .and_then(|o| self.scene.materials.get(o.material_index))
                        .or_else(|| self.scene.materials.first());
                    if let Some(mat) = active_mat {
                        let mut bot_ui = ui.child_ui(bot_rect, egui::Layout::top_down(egui::Align::LEFT), None);
                        nodes::draw_shader_node_editor(&mut bot_ui, mat);
                    }
                } else {
                    let vp_rect = ui.available_rect_before_wrap();
                    self.viewport.draw(ui, &mut self.scene, self.selected_id);
                    self.draw_n_panel(ui, vp_rect);
                }
            });
    }
}

impl eframe::App for RenderletApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_animation_render(ctx);
        self.handle_shortcuts(ctx);
        if self.playing {
            let next = if self.scene.frame >= self.scene.frame_end { 1 } else { self.scene.frame + 1 };
            self.scene.evaluate_frame(next);
            self.mark_dirty();
            ctx.request_repaint();
        }
        self.draw_top_bar(ctx);
        self.draw_tool_shelf(ctx);
        self.draw_right_panels(ctx);
        self.draw_timeline_and_status(ctx);
        self.draw_viewport_panel(ctx);
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("renderlet Studio v4.0.1 — Pure-Rust Blender Suite")
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([860.0, 520.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "renderlet Studio",
        options,
        Box::new(|cc| {
            theme::apply_blender_theme(&cc.egui_ctx);
            Ok(Box::new(RenderletApp::default()))
        }),
    )
}
