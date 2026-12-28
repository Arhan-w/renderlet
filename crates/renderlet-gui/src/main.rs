//! renderlet Studio — Pure-Rust 3D Modeling, Animation & Monte Carlo Path-Tracing Suite
//! featuring an authentic Blender 4.x dark workspace UI. Runs natively on Windows, Linux & macOS.

mod theme;
mod viewport;

use eframe::egui;
use renderlet_core::io;
use renderlet_core::pathtracer::render_scene_rgba;
use renderlet_core::{preset, Keyframe, Light, LightKind, Modifier, PrimitiveKind, Scene, Vec3, WorldPreset};
use std::path::Path;
use theme::{ACCENT_BLUE, ACCENT_ORANGE, BG_DEEP, BG_PANEL, BG_SUB, BORDER, TEXT_DIM};
use viewport::{ActiveTool, PivotPoint, ShadingMode, TransformOrientation, Viewport};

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

struct RenderletApp {
    scene: Scene,
    viewport: Viewport,
    workspace: WorkspaceTab,
    prop_tab: PropTab,
    selected_id: Option<u32>,
    outliner_filter: String,
    playing: bool,
    status: String,
    export_path: String,
    render_out: String,
}

impl Default for RenderletApp {
    fn default() -> Self {
        let preset_env = std::env::var("RENDERLET_INITIAL_PRESET").unwrap_or_default().to_lowercase();
        let scene = match preset_env.as_str() {
            "archway" => preset::golden_archway(),
            "cube" => preset::default_cube_scene(),
            _ => preset::studio_still_life(),
        };
        let mut viewport = Viewport::default();
        viewport.sync_from_scene_camera(&scene);
        if let Some(sh) = ShadingMode::from_env() {
            viewport.shading = sh;
        }
        if let Some(tl) = ActiveTool::from_env() {
            viewport.tool = tl;
        }
        let prop_tab = PropTab::from_env().unwrap_or(PropTab::Material);
        let workspace = match prop_tab {
            PropTab::Modifiers => WorkspaceTab::Modeling,
            PropTab::Render => WorkspaceTab::Rendering,
            PropTab::World => WorkspaceTab::Shading,
            _ => WorkspaceTab::Layout,
        };
        let selected_id = scene.objects.get(1).map(|o| o.id);
        Self {
            scene,
            viewport,
            workspace,
            prop_tab,
            selected_id,
            outliner_filter: String::new(),
            playing: false,
            status: "Ready · Drag Orbit · Shift+Drag Pan · Scroll Zoom · G/R/S Tools · Z Shading · I Keyframe · F12 Render".into(),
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

    fn duplicate_selected(&mut self) {
        let Some(id) = self.selected_id else { return; };
        let Some(mut cloned) = self.scene.objects.iter().find(|o| o.id == id).cloned() else { return; };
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
        let (k_w, k_g, k_r, k_s, k_z, k_i, k_space, k_del, k_d_shift, k_1, k_3, k_7, k_0, k_f12) = ctx.input(|i| (
            i.key_pressed(egui::Key::W),
            i.key_pressed(egui::Key::G),
            i.key_pressed(egui::Key::R),
            i.key_pressed(egui::Key::S),
            i.key_pressed(egui::Key::Z),
            i.key_pressed(egui::Key::I),
            i.key_pressed(egui::Key::Space),
            i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::X),
            i.modifiers.shift && i.key_pressed(egui::Key::D),
            i.key_pressed(egui::Key::Num1),
            i.key_pressed(egui::Key::Num3),
            i.key_pressed(egui::Key::Num7),
            i.key_pressed(egui::Key::Num0),
            i.key_pressed(egui::Key::F12),
        ));
        if k_w { self.viewport.tool = ActiveTool::Select; }
        if k_g { self.viewport.tool = ActiveTool::Move; }
        if k_r { self.viewport.tool = ActiveTool::Rotate; }
        if k_s { self.viewport.tool = ActiveTool::Scale; }
        if k_z {
            self.viewport.shading = self.viewport.shading.next();
            self.status = format!("Viewport shading -> {:?}", self.viewport.shading);
        }
        if k_i { self.insert_keyframe(); }
        if k_space { self.playing = !self.playing; }
        if k_del { self.delete_selected(); }
        if k_d_shift { self.duplicate_selected(); }
        if k_1 { self.viewport.set_view_front(); }
        if k_3 { self.viewport.set_view_right(); }
        if k_7 { self.viewport.set_view_top(); }
        if k_0 { self.viewport.sync_from_scene_camera(&self.scene); }
        if k_f12 { self.do_final_render(false); }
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
                        if ui.button("New: Studio Still Life").clicked() {
                            self.scene = preset::studio_still_life();
                            self.viewport.sync_from_scene_camera(&self.scene);
                            self.selected_id = self.scene.objects.get(1).map(|o| o.id);
                            self.mark_dirty();
                            ui.close_menu();
                        }
                        if ui.button("New: Golden Archway").clicked() {
                            self.scene = preset::golden_archway();
                            self.viewport.sync_from_scene_camera(&self.scene);
                            self.selected_id = self.scene.objects.get(1).map(|o| o.id);
                            self.mark_dirty();
                            ui.close_menu();
                        }
                        if ui.button("New: Default Cube").clicked() {
                            self.scene = preset::default_cube_scene();
                            self.viewport.sync_from_scene_camera(&self.scene);
                            self.selected_id = self.scene.objects.get(1).map(|o| o.id);
                            self.mark_dirty();
                            ui.close_menu();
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
                        if ui.button("Duplicate Object (Shift+D)").clicked() { self.duplicate_selected(); ui.close_menu(); }
                        if ui.button("Delete Object (X)").clicked() { self.delete_selected(); ui.close_menu(); }
                        if ui.button("Insert Keyframe (I)").clicked() { self.insert_keyframe(); ui.close_menu(); }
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
                        ui.separator();
                        if ui.button("Point Light").clicked() {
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
            .exact_width(42.0)
            .frame(egui::Frame::none().fill(BG_SUB).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(5.0, 8.0)))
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
            .exact_width(304.0)
            .frame(egui::Frame::none().fill(BG_PANEL).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::same(6.0)))
            .show(ctx, |ui| {
                // OUTLINER (Top half)
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Outliner · Scene Collection").strong().color(TEXT_DIM));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("🗑").on_hover_text("Delete Selected (X)").clicked() { self.delete_selected(); }
                        if ui.small_button("⧉").on_hover_text("Duplicate Selected (Shift+D)").clicked() { self.duplicate_selected(); }
                    });
                });
                ui.add(egui::TextEdit::singleline(&mut self.outliner_filter).hint_text("Search objects...").desired_width(f32::INFINITY));
                egui::Frame::none().fill(BG_SUB).rounding(3.0).inner_margin(4.0).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_source("outliner_scroll").max_height(140.0).show(ui, |ui| {
                        let mut changed = false;
                        let filter = self.outliner_filter.to_lowercase();
                        for obj in &mut self.scene.objects {
                            if !filter.is_empty() && !obj.name.to_lowercase().contains(&filter) { continue; }
                            let is_sel = self.selected_id == Some(obj.id);
                            ui.horizontal(|ui| {
                                let eye = if obj.visible { "👁" } else { "·" };
                                if ui.small_button(eye).clicked() { obj.visible = !obj.visible; changed = true; }
                                let kf_badge = if obj.keyframes.is_empty() { "" } else { " ◆" };
                                let lbl = egui::SelectableLabel::new(
                                    is_sel,
                                    egui::RichText::new(format!("△ {}{}", obj.name, kf_badge))
                                        .color(if is_sel { ACCENT_ORANGE } else { egui::Color32::from_rgb(225, 225, 225) }),
                                );
                                if ui.add(lbl).clicked() { self.selected_id = Some(obj.id); }
                            });
                        }
                        if changed { self.mark_dirty(); }
                    });
                });

                ui.add_space(6.0);
                ui.separator();

                // PROPERTIES EDITOR (Vertical icon tab strip + editor pane)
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
                ui.horizontal(|ui| {
                    if ui.button("Render PNG").clicked() { self.do_final_render(false); }
                    if ui.button("PNG + HDR").clicked() { self.do_final_render(true); }
                });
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
                    ui.strong(format!("Modifier Stack · {}", obj.name));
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
                    if obj.modifiers.is_empty() {
                        ui.label(egui::RichText::new("No modifiers active.").color(TEXT_DIM).small());
                    }
                    if let Some(i) = remove_idx { obj.modifiers.remove(i); dirty = true; }
                }
            }
            PropTab::Material => {
                if let Some(id) = self.selected_id {
                    let current_mi = self.scene.objects.iter().find(|o| o.id == id).map(|o| o.material_index);
                    if let Some(mut mi) = current_mi {
                        let mat_names: Vec<String> = self.scene.materials.iter().map(|m| m.name.clone()).collect();
                        egui::ComboBox::from_label("Slot")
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

    fn draw_timeline_and_status(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("timeline")
            .exact_height(60.0)
            .frame(egui::Frame::none().fill(BG_SUB).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(8.0, 4.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(if self.playing { "⏸" } else { "▶" }).on_hover_text("Play/Pause (Space)").clicked() {
                        self.playing = !self.playing;
                    }
                    if ui.button("⏮").on_hover_text("Jump to Frame 1").clicked() {
                        self.scene.evaluate_frame(1);
                        self.mark_dirty();
                    }
                    if ui.button("◆").on_hover_text("Insert Keyframe (I)").clicked() {
                        self.insert_keyframe();
                    }
                    let mut f = self.scene.frame;
                    if ui.add(egui::Slider::new(&mut f, 1..=self.scene.frame_end).text("Frame")).changed() {
                        self.scene.evaluate_frame(f);
                        self.mark_dirty();
                    }
                    ui.label(egui::RichText::new(format!("End {}", self.scene.frame_end)).color(TEXT_DIM).small());
                    // Show gold keyframe badges for selected object
                    if let Some(id) = self.selected_id {
                        if let Some(obj) = self.scene.objects.iter().find(|o| o.id == id) {
                            if !obj.keyframes.is_empty() {
                                let kfs = obj.keyframes.iter().map(|k| format!("{}", k.frame)).collect::<Vec<_>>().join(", ");
                                ui.colored_label(ACCENT_ORANGE, egui::RichText::new(format!("◆ Keys: {kfs}")).small());
                            }
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&self.status).color(TEXT_DIM).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("Objects {} · Tris {} · Samples {}/{}", self.scene.objects.len(), self.scene.total_triangles(), self.viewport.sample_count(), self.scene.render.samples)).color(TEXT_DIM).small());
                    });
                });
            });
    }

    fn draw_viewport_panel(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_DEEP))
            .show(ctx, |ui| {
                // Blender Viewport Header Bar (Object Mode + Transform Orientation + Pivot + Shading Spheres)
                egui::Frame::none().fill(BG_SUB).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(8.0, 3.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Object Mode").strong());
                        ui.separator();
                        egui::ComboBox::from_id_source("orient_cb")
                            .width(68.0)
                            .selected_text(self.viewport.orientation.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.viewport.orientation, TransformOrientation::Global, "Global");
                                ui.selectable_value(&mut self.viewport.orientation, TransformOrientation::Local, "Local");
                                ui.selectable_value(&mut self.viewport.orientation, TransformOrientation::View, "View");
                            });
                        egui::ComboBox::from_id_source("pivot_cb")
                            .width(96.0)
                            .selected_text(self.viewport.pivot.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.viewport.pivot, PivotPoint::Median, "Median Point");
                                ui.selectable_value(&mut self.viewport.pivot, PivotPoint::Cursor, "3D Cursor");
                                ui.selectable_value(&mut self.viewport.pivot, PivotPoint::Origin, "Individual Origins");
                            });
                        ui.separator();
                        ui.checkbox(&mut self.viewport.show_overlays, "Overlays");
                        ui.checkbox(&mut self.viewport.show_grid, "Grid");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            for (mode, icon, tip) in [
                                (ShadingMode::Rendered, "◉", "Rendered (Live Path Trace) [Z]"),
                                (ShadingMode::Material, "◐", "Material Preview [Z]"),
                                (ShadingMode::Solid, "●", "Solid Shading [Z]"),
                                (ShadingMode::Wireframe, "○", "Wireframe [Z]"),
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
