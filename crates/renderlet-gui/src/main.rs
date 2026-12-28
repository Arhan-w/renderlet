//! renderlet Studio — Pure-Rust 3D Modeling, Animation & Monte Carlo Path-Tracing Suite
//! featuring an authentic Blender-style dark workspace UI. Runs natively on Windows, Linux & macOS.

mod theme;
mod viewport;

use eframe::egui;
use renderlet_core::io;
use renderlet_core::pathtracer::render_scene_rgba;
use renderlet_core::{preset, LightKind, Modifier, PrimitiveKind, Scene, Vec3, WorldPreset};
use std::path::Path;
use theme::{ACCENT_BLUE, ACCENT_ORANGE, BG_DEEP, BG_PANEL, BG_SUB, BORDER, TEXT_DIM};
use viewport::{ActiveTool, ShadingMode, Viewport};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum WorkspaceTab { Layout, Modeling, Shading, Rendering, Animation }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum PropTab { Render, World, Object, Modifiers, Material, Light, Camera }

struct RenderletApp {
    scene: Scene,
    viewport: Viewport,
    workspace: WorkspaceTab,
    prop_tab: PropTab,
    selected_id: Option<u32>,
    playing: bool,
    status: String,
    export_path: String,
    render_out: String,
}

impl Default for RenderletApp {
    fn default() -> Self {
        let scene = preset::studio_still_life();
        let selected_id = scene.objects.get(1).map(|o| o.id);
        Self {
            scene,
            viewport: Viewport::default(),
            workspace: WorkspaceTab::Layout,
            prop_tab: PropTab::Material,
            selected_id,
            playing: false,
            status: "Ready · Drag to orbit · Shift+Drag to pan · Scroll to zoom · G/R/S tools".into(),
            export_path: "scene_export.glb".into(),
            render_out: "renderlet_render.png".into(),
        }
    }
}

impl RenderletApp {
    fn mark_dirty(&mut self) {
        self.viewport.mark_dirty();
    }

    fn selected_obj_mut(&mut self) -> Option<&mut renderlet_core::ObjectNode> {
        let id = self.selected_id?;
        self.scene.objects.iter_mut().find(|o| o.id == id)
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
                    ui.colored_label(ACCENT_ORANGE, egui::RichText::new("◉ renderlet").strong());
                    ui.separator();
                    ui.menu_button("File", |ui| {
                        if ui.button("New: Studio Still Life").clicked() { self.scene = preset::studio_still_life(); self.selected_id = self.scene.objects.get(1).map(|o| o.id); self.mark_dirty(); ui.close_menu(); }
                        if ui.button("New: Golden Archway").clicked() { self.scene = preset::golden_archway(); self.selected_id = self.scene.objects.get(1).map(|o| o.id); self.mark_dirty(); ui.close_menu(); }
                        if ui.button("New: Default Cube").clicked() { self.scene = preset::default_cube_scene(); self.selected_id = self.scene.objects.get(1).map(|o| o.id); self.mark_dirty(); ui.close_menu(); }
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
                    ui.menu_button("Add", |ui| {
                        for &prim in PrimitiveKind::ALL {
                            if ui.button(prim.label()).clicked() {
                                let id = self.scene.add_primitive(prim.label(), prim, 0);
                                self.selected_id = Some(id);
                                self.mark_dirty();
                                ui.close_menu();
                            }
                        }
                    });
                    ui.menu_button("Render", |ui| {
                        if ui.button("Render Image (PNG)").clicked() { self.do_final_render(false); ui.close_menu(); }
                        if ui.button("Render Image + Linear HDR").clicked() { self.do_final_render(true); ui.close_menu(); }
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
                        ui.label(egui::RichText::new("v1.0.0 · Pure Rust Path Tracer").color(TEXT_DIM).small());
                    });
                });
            });
    }

    fn draw_tool_shelf(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tool_shelf")
            .exact_width(40.0)
            .frame(egui::Frame::none().fill(BG_SUB).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(4.0, 8.0)))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    for (t, icon, tip) in [
                        (ActiveTool::Select, "⌖", "Select Box (W)"),
                        (ActiveTool::Cursor, "⊕", "3D Cursor"),
                        (ActiveTool::Move, "✥", "Move (G)"),
                        (ActiveTool::Rotate, "↻", "Rotate (R)"),
                        (ActiveTool::Scale, "⤢", "Scale (S)"),
                        (ActiveTool::Transform, "◈", "Transform"),
                        (ActiveTool::Measure, "📏", "Measure"),
                    ] {
                        let active = self.viewport.tool == t;
                        if ui.add_sized([30.0, 30.0], egui::Button::new(icon).fill(if active { ACCENT_BLUE } else { egui::Color32::from_rgb(52, 52, 52) })).on_hover_text(tip).clicked() {
                            self.viewport.tool = t;
                        }
                    }
                    ui.add_space(10.0);
                    if ui.add_sized([30.0, 30.0], egui::Button::new("+").fill(egui::Color32::from_rgb(58, 58, 58))).on_hover_text("Add Cube").clicked() {
                        let id = self.scene.add_primitive("Cube", PrimitiveKind::Cube, 0);
                        self.selected_id = Some(id);
                        self.mark_dirty();
                    }
                });
            });
    }

    fn draw_right_panels(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("right_dock")
            .exact_width(292.0)
            .frame(egui::Frame::none().fill(BG_PANEL).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::same(6.0)))
            .show(ctx, |ui| {
                // OUTLINER (Top half)
                ui.label(egui::RichText::new("Outliner · Scene Collection").strong().color(TEXT_DIM));
                egui::Frame::none().fill(BG_SUB).rounding(3.0).inner_margin(4.0).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_source("outliner_scroll").max_height(150.0).show(ui, |ui| {
                        let mut changed = false;
                        for obj in &mut self.scene.objects {
                            let is_sel = self.selected_id == Some(obj.id);
                            ui.horizontal(|ui| {
                                let eye = if obj.visible { "👁" } else { "·" };
                                if ui.small_button(eye).clicked() { obj.visible = !obj.visible; changed = true; }
                                let lbl = egui::SelectableLabel::new(is_sel, egui::RichText::new(format!("△ {}", obj.name)).color(if is_sel { ACCENT_ORANGE } else { egui::Color32::from_rgb(225, 225, 225) }));
                                if ui.add(lbl).clicked() { self.selected_id = Some(obj.id); }
                            });
                        }
                        if changed { self.mark_dirty(); }
                    });
                });

                ui.add_space(6.0);
                ui.separator();

                // PROPERTIES EDITOR (Vertical colored tab strip + editor pane)
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(30.0);
                        for (t, icon, tip) in [
                            (PropTab::Render, "📷", "Render Properties"),
                            (PropTab::World, "🌐", "World Properties"),
                            (PropTab::Object, "■", "Object Transform"),
                            (PropTab::Modifiers, "🔧", "Modifier Stack"),
                            (PropTab::Material, "◉", "Material (Principled BSDF)"),
                            (PropTab::Light, "☀", "Lights"),
                            (PropTab::Camera, "🎥", "Camera & DOF"),
                        ] {
                            let active = self.prop_tab == t;
                            if ui.add_sized([28.0, 26.0], egui::Button::new(icon).fill(if active { ACCENT_BLUE } else { BG_SUB })).on_hover_text(tip).clicked() {
                                self.prop_tab = t;
                            }
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().id_source("props_scroll").show(ui, |ui| {
                        self.draw_property_body(ui);
                    });
                });
            });
    }

    fn draw_property_body(&mut self, ui: &mut egui::Ui) {
        let mut dirty = false;
        match self.prop_tab {
            PropTab::Render => {
                ui.strong("Render Engine · Path Tracer");
                ui.horizontal(|ui| { ui.label("Width"); dirty |= ui.add(egui::DragValue::new(&mut self.scene.render.width).range(160..=3840)).changed(); });
                ui.horizontal(|ui| { ui.label("Height"); dirty |= ui.add(egui::DragValue::new(&mut self.scene.render.height).range(120..=2160)).changed(); });
                ui.horizontal(|ui| { ui.label("Samples"); dirty |= ui.add(egui::DragValue::new(&mut self.scene.render.samples).range(1..=512)).changed(); });
                ui.horizontal(|ui| { ui.label("Bounces"); dirty |= ui.add(egui::DragValue::new(&mut self.scene.render.max_bounces).range(1..=12)).changed(); });
                ui.add(egui::Slider::new(&mut self.scene.render.exposure, 0.2..=3.0).text("Exposure"));
                dirty |= ui.checkbox(&mut self.scene.render.denoise, "Edge-Aware Denoiser").changed();
                ui.text_edit_singleline(&mut self.render_out);
                if ui.button("Render PNG Now").clicked() { self.do_final_render(false); }
                if ui.button("Render PNG + HDR").clicked() { self.do_final_render(true); }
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
                if let Some(obj) = self.selected_obj_mut() {
                    ui.strong("Modifier Stack");
                    ui.menu_button("+ Add Modifier", |ui| {
                        if ui.button("Subdivision Surface").clicked() { obj.modifiers.push(Modifier::Subdivide { levels: 1 }); dirty = true; ui.close_menu(); }
                        if ui.button("Mirror (X)").clicked() { obj.modifiers.push(Modifier::Mirror { axis: 0 }); dirty = true; ui.close_menu(); }
                        if ui.button("Array (3x)").clicked() { obj.modifiers.push(Modifier::Array { count: 3, offset: Vec3::new(1.2, 0.0, 0.0) }); dirty = true; ui.close_menu(); }
                        if ui.button("Displace (Noise)").clicked() { obj.modifiers.push(Modifier::Displace { strength: 0.08, scale: 3.2 }); dirty = true; ui.close_menu(); }
                        if ui.button("Twist (45°)").clicked() { obj.modifiers.push(Modifier::Twist { angle_deg: 45.0 }); dirty = true; ui.close_menu(); }
                        if ui.button("Solidify").clicked() { obj.modifiers.push(Modifier::Solidify { thickness: 0.06 }); dirty = true; ui.close_menu(); }
                    });
                    let mut remove_idx = None;
                    for (i, m) in obj.modifiers.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(m.name());
                            if ui.small_button("✕").clicked() { remove_idx = Some(i); }
                        });
                    }
                    if let Some(i) = remove_idx { obj.modifiers.remove(i); dirty = true; }
                }
            }
            PropTab::Material => {
                if let Some(id) = self.selected_id {
                    if let Some(mi) = self.scene.objects.iter().find(|o| o.id == id).map(|o| o.material_index) {
                        if let Some(mat) = self.scene.materials.get_mut(mi) {
                            ui.strong(format!("Principled BSDF · {}", mat.name));
                            ui.horizontal(|ui| { ui.label("Base Color"); dirty |= ui.color_edit_button_rgb(&mut mat.base_color).changed(); });
                            dirty |= ui.add(egui::Slider::new(&mut mat.metallic, 0.0..=1.0).text("Metallic")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.roughness, 0.03..=1.0).text("Roughness")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.clearcoat, 0.0..=1.0).text("Clearcoat")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.transmission, 0.0..=1.0).text("Transmission")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.ior, 1.0..=2.4).text("IOR")).changed();
                            dirty |= ui.add(egui::Slider::new(&mut mat.emission_strength, 0.0..=12.0).text("Emission")).changed();
                            ui.horizontal(|ui| { ui.label("Emit Color"); dirty |= ui.color_edit_button_rgb(&mut mat.emission).changed(); });
                            dirty |= ui.checkbox(&mut mat.checker, "Procedural Checker").changed();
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
            }
        }
        if dirty { self.mark_dirty(); }
    }

    fn draw_timeline_and_status(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline")
            .exact_height(56.0)
            .frame(egui::Frame::none().fill(BG_SUB).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(8.0, 4.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(if self.playing { "⏸" } else { "▶" }).clicked() { self.playing = !self.playing; }
                    if ui.button("⏮").clicked() { self.scene.evaluate_frame(1); self.mark_dirty(); }
                    let mut f = self.scene.frame;
                    if ui.add(egui::Slider::new(&mut f, 1..=self.scene.frame_end).text("Frame")).changed() {
                        self.scene.evaluate_frame(f);
                        self.mark_dirty();
                    }
                    ui.label(egui::RichText::new(format!("End {}", self.scene.frame_end)).color(TEXT_DIM).small());
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&self.status).color(TEXT_DIM).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("Objects {} · Tris {}", self.scene.objects.len(), self.scene.total_triangles())).color(TEXT_DIM).small());
                    });
                });
            });
    }

    fn draw_viewport_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_DEEP))
            .show(ctx, |ui| {
                // Blender Viewport Header Bar (Object Mode + Shading Spheres!)
                egui::Frame::none().fill(BG_SUB).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(8.0, 3.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Object Mode").strong());
                        ui.separator();
                        ui.checkbox(&mut self.viewport.show_overlays, "Overlays");
                        ui.checkbox(&mut self.viewport.show_grid, "Grid");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            for (mode, icon, tip) in [
                                (ShadingMode::Rendered, "◉", "Rendered (Live Path Trace)"),
                                (ShadingMode::Material, "◐", "Material Preview"),
                                (ShadingMode::Solid, "●", "Solid Shading"),
                                (ShadingMode::Wireframe, "○", "Wireframe"),
                            ] {
                                let active = self.viewport.shading == mode;
                                if ui.add(egui::Button::new(icon).fill(if active { ACCENT_BLUE } else { BG_SUB })).on_hover_text(tip).clicked() {
                                    self.viewport.shading = mode;
                                }
                            }
                        });
                    });
                });
                self.viewport.draw(ui, &mut self.scene, self.selected_id);
            });
    }
}

impl eframe::App for RenderletApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
            .with_title("renderlet Studio v1.0.0 — Pure-Rust 3D & Path Tracer")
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
