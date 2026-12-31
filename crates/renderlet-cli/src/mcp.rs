//! Strict JSON-RPC 2.0 MCP stdio server for AI agents (Claude Code, Antigravity, Cursor, Codex).
//! Provides 14 structured 3D modeling, material, camera, animation, render & export tools.

use renderlet_core::io;
use renderlet_core::pathtracer::render_scene_rgba;
use renderlet_core::preset;
use renderlet_core::script;
use renderlet_core::video;
use renderlet_core::{
    Keyframe, Material, Modifier, PrimitiveKind, ProceduralTex, Scene, Vec3, VideoFormat,
    WorldPreset,
};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

pub fn tools_schema() -> Value {
    json!([
        {
            "name": "list_presets",
            "description": "List all built-in showcase scenes available in renderlet.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "load_preset",
            "description": "Replace the active scene with a built-in preset (studio, cornell, cyber, archway, gallery, cube, empty_stage).",
            "inputSchema": {
                "type": "object",
                "properties": { "preset": { "type": "string", "enum": ["studio","cornell","cyber","archway","gallery","cube","empty_stage"] } },
                "required": ["preset"]
            }
        },
        {
            "name": "inspect_scene",
            "description": "Return structured JSON describing all objects, transforms, modifiers, materials, lights, camera, render & video settings in the active scene.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "add_object",
            "description": "Add a parametric 3D primitive with optional transform, PBR material, and modifier stack.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "primitive": { "type": "string", "enum": ["cube","sphere","icosphere","cylinder","cone","torus","plane","arch","vase","helix","diamond","ring"] },
                    "location": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "rotation": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "scale": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "material": { "type": "string", "description": "Existing material name to assign" },
                    "subdivide": { "type": "integer", "minimum": 0, "maximum": 3 },
                    "twist_deg": { "type": "number" },
                    "taper": { "type": "number" },
                    "wave_amp": { "type": "number" }
                },
                "required": ["primitive"]
            }
        },
        {
            "name": "modify_object",
            "description": "Update an existing object's transform, visibility, smooth shading, or material by name or id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": { "type": "string", "description": "Object name or numeric id" },
                    "location": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "rotation": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "scale": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "visible": { "type": "boolean" },
                    "smooth": { "type": "boolean" },
                    "material": { "type": "string" }
                },
                "required": ["target"]
            }
        },
        {
            "name": "delete_object",
            "description": "Delete an object from the active scene by name or id.",
            "inputSchema": {
                "type": "object",
                "properties": { "target": { "type": "string" } },
                "required": ["target"]
            }
        },
        {
            "name": "set_material",
            "description": "Create or update a Principled BSDF material (colors are linear/RGB 0..1). Supports procedural marble, wood, brushed metal & checker.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "base_color": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "metallic": { "type": "number", "minimum": 0, "maximum": 1 },
                    "roughness": { "type": "number", "minimum": 0.02, "maximum": 1 },
                    "clearcoat": { "type": "number", "minimum": 0, "maximum": 1 },
                    "transmission": { "type": "number", "minimum": 0, "maximum": 1 },
                    "ior": { "type": "number", "minimum": 1, "maximum": 2.6 },
                    "emission": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "emission_strength": { "type": "number", "minimum": 0 },
                    "procedural": { "type": "string", "enum": ["none","checker","marble","wood","brushed"] },
                    "assign_to": { "type": "string", "description": "Optional object name to assign this material to" }
                },
                "required": ["name"]
            }
        },
        {
            "name": "set_camera_and_world",
            "description": "Configure camera framing, depth of field, world sky preset, volumetric fog, exposure, bloom & vignette.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "camera_location": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "camera_target": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "fov_deg": { "type": "number" },
                    "aperture": { "type": "number" },
                    "focus_dist": { "type": "number" },
                    "world": { "type": "string", "enum": ["studio","daylight","golden","night","solid"] },
                    "world_strength": { "type": "number" },
                    "fog_density": { "type": "number" },
                    "fog_color": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "exposure": { "type": "number" },
                    "bloom": { "type": "number" },
                    "vignette": { "type": "number" }
                }
            }
        },
        {
            "name": "set_keyframe",
            "description": "Insert or update a transform keyframe on an object for video/animation rendering.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": { "type": "string" },
                    "frame": { "type": "integer", "minimum": 1 },
                    "location": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "rotation": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "scale": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 }
                },
                "required": ["target","frame"]
            }
        },
        {
            "name": "eval_pipe",
            "description": "Evaluate a compact declarative renderlet-pipe script (e.g. `hero = vase | move(0,0,1) | mat(0.9,0.2,0.1,0,0.2)`).",
            "inputSchema": {
                "type": "object",
                "properties": { "code": { "type": "string" } },
                "required": ["code"]
            }
        },
        {
            "name": "render_png",
            "description": "Path-trace the active scene to a PNG image (and optional linear .hdr) using Monte Carlo PBR.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "out": { "type": "string" },
                    "hdr_out": { "type": "string" },
                    "width": { "type": "integer", "minimum": 64, "maximum": 3840 },
                    "height": { "type": "integer", "minimum": 64, "maximum": 2160 },
                    "samples": { "type": "integer", "minimum": 1, "maximum": 512 }
                },
                "required": ["out"]
            }
        },
        {
            "name": "render_animation",
            "description": "Render an animation/turntable video to MP4 (H.264), GIF89a (built-in), WebM (VP9), or PNG image sequence.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "out": { "type": "string" },
                    "format": { "type": "string", "enum": ["mp4","gif","webm","png"] },
                    "width": { "type": "integer" },
                    "height": { "type": "integer" },
                    "frames": { "type": "integer", "minimum": 2, "maximum": 300 },
                    "fps": { "type": "integer", "minimum": 1, "maximum": 60 },
                    "turntable_deg": { "type": "number" },
                    "shutter_blur": { "type": "number", "minimum": 0, "maximum": 1 },
                    "samples": { "type": "integer", "minimum": 1, "maximum": 128 }
                },
                "required": ["out"]
            }
        },
        {
            "name": "export_mesh",
            "description": "Export the active scene to .glb (glTF 2.0 PBR with UVs/vertex colors/embedded PNG textures), .obj, .stl, or .rlet JSON.",
            "inputSchema": {
                "type": "object",
                "properties": { "out": { "type": "string" } },
                "required": ["out"]
            }
        },
        {
            "name": "import_mesh",
            "description": "Import a .glb (with UVs, vertex colors, embedded PNG textures & node hierarchy), .obj, or .stl mesh into the active scene.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "required": ["path"]
            }
        },
        {
            "name": "export_three_viewer",
            "description": "Export a self-contained Three.js WebGL interactive viewer and headless D3D11 render harness from the active scene or a .glb file.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "out_dir": { "type": "string" },
                    "glb_path": { "type": "string" },
                    "width": { "type": "integer" },
                    "height": { "type": "integer" },
                    "exposure": { "type": "number" },
                    "headless": { "type": "boolean" },
                    "three_dir": { "type": "string" }
                },
                "required": ["out_dir"]
            }
        },
        {
            "name": "save_or_load_scene",
            "description": "Save the active scene to a .rlet JSON file or load an existing .rlet project.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["save","load"] },
                    "path": { "type": "string" }
                },
                "required": ["action","path"]
            }
        }
    ])
}

pub fn run_mcp() -> Result<(), String> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut scene = preset::studio_still_life();

    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() { continue; }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        // Per JSON-RPC 2.0 / MCP spec: NEVER send a response for notifications (no "id").
        let Some(id) = req.get("id").cloned() else { continue; };

        let (result, is_err) = match method {
            "initialize" => (
                json!({
                    "protocolVersion": "2024-11-05",
                    "serverInfo": { "name": "renderlet", "version": "4.0.0" },
                    "capabilities": { "tools": {}, "resources": {} }
                }),
                false,
            ),
            "ping" => (json!({}), false),
            "resources/list" => (json!({ "resources": [] }), false),
            "prompts/list" => (json!({ "prompts": [] }), false),
            "tools/list" => (json!({ "tools": tools_schema() }), false),
            "tools/call" => {
                let name = req["params"]["name"].as_str().unwrap_or("");
                let args = &req["params"]["arguments"];
                match dispatch_tool(&mut scene, name, args) {
                    Ok(v) => (
                        json!({
                            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() }]
                        }),
                        false,
                    ),
                    Err(e) => (
                        json!({
                            "isError": true,
                            "content": [{ "type": "text", "text": e }]
                        }),
                        false,
                    ),
                }
            }
            _ => (json!({ "code": -32601, "message": format!("method not found: {method}") }), true),
        };

        let resp = if is_err {
            json!({ "jsonrpc": "2.0", "id": id, "error": result })
        } else {
            json!({ "jsonrpc": "2.0", "id": id, "result": result })
        };
        writeln!(stdout, "{resp}").map_err(|e| e.to_string())?;
        let _ = stdout.flush();
    }
    Ok(())
}

fn vec3_arg(v: &Value) -> Option<Vec3> {
    let a = v.as_array()?;
    if a.len() < 3 { return None; }
    Some(Vec3::new(a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32))
}

fn arr3_arg(v: &Value) -> Option<[f32; 3]> {
    vec3_arg(v).map(|p| p.to_array())
}

fn find_obj_idx(scene: &Scene, target: &str) -> Option<usize> {
    if let Ok(num) = target.parse::<u32>() {
        if let Some(i) = scene.objects.iter().position(|o| o.id == num) { return Some(i); }
    }
    let low = target.to_lowercase();
    scene.objects.iter().position(|o| o.name.to_lowercase() == low)
}

fn find_mat_idx(scene: &Scene, name: &str) -> Option<usize> {
    let low = name.to_lowercase();
    scene.materials.iter().position(|m| m.name.to_lowercase() == low)
}

fn parse_prim(name: &str) -> Result<PrimitiveKind, String> {
    match name.to_lowercase().as_str() {
        "cube" | "box" => Ok(PrimitiveKind::Cube),
        "sphere" | "uvsphere" => Ok(PrimitiveKind::UvSphere),
        "icosphere" => Ok(PrimitiveKind::Icosphere),
        "cylinder" | "cyl" => Ok(PrimitiveKind::Cylinder),
        "cone" => Ok(PrimitiveKind::Cone),
        "torus" => Ok(PrimitiveKind::Torus),
        "plane" => Ok(PrimitiveKind::Plane),
        "arch" => Ok(PrimitiveKind::Arch),
        "vase" => Ok(PrimitiveKind::Vase),
        "helix" => Ok(PrimitiveKind::Helix),
        "diamond" | "gem" => Ok(PrimitiveKind::Diamond),
        "ring" | "halo" => Ok(PrimitiveKind::Ring),
        other => Err(format!("unknown primitive '{other}'")),
    }
}

pub fn scene_summary_json(scene: &Scene) -> Value {
    json!({
        "name": scene.name,
        "triangles": scene.total_triangles(),
        "frame": scene.frame,
        "camera": {
            "location": scene.camera.location.to_array(),
            "target": scene.camera.target.to_array(),
            "fov_deg": scene.camera.fov_deg,
            "aperture": scene.camera.aperture,
            "focus_dist": scene.camera.focus_dist,
        },
        "world": {
            "preset": format!("{:?}", scene.world.preset),
            "strength": scene.world.strength,
            "fog_density": scene.world.fog_density,
        },
        "render": {
            "width": scene.render.width,
            "height": scene.render.height,
            "samples": scene.render.samples,
            "exposure": scene.render.exposure,
            "bloom": scene.render.bloom,
            "vignette": scene.render.vignette,
            "denoise": scene.render.denoise,
        },
        "ffmpeg_available": video::has_ffmpeg(),
        "objects": scene.objects.iter().map(|o| json!({
            "id": o.id,
            "name": o.name,
            "primitive": o.primitive.map(|p| p.label()),
            "visible": o.visible,
            "location": o.location.to_array(),
            "rotation": o.rotation.to_array(),
            "scale": o.scale.to_array(),
            "material": scene.materials.get(o.material_index).map(|m| m.name.clone()),
            "modifiers": o.modifiers.iter().map(|m| m.name()).collect::<Vec<_>>(),
            "keyframes": o.keyframes.len(),
        })).collect::<Vec<_>>(),
        "materials": scene.materials.iter().map(|m| json!({
            "name": m.name,
            "base_color": m.base_color,
            "metallic": m.metallic,
            "roughness": m.roughness,
            "transmission": m.transmission,
            "emission_strength": m.emission_strength,
            "procedural": format!("{:?}", m.procedural),
        })).collect::<Vec<_>>(),
    })
}

fn dispatch_tool(scene: &mut Scene, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "list_presets" => Ok(json!({
            "presets": [
                { "id": "studio", "title": "Studio Still Life" },
                { "id": "cornell", "title": "Cornell Prism GI" },
                { "id": "cyber", "title": "Neon Cyber Core" },
                { "id": "archway", "title": "Golden Archway" },
                { "id": "gallery", "title": "Sculpture Gallery" },
                { "id": "cube", "title": "Default Cube" },
                { "id": "empty_stage", "title": "Clean Studio Stage" }
            ]
        })),
        "load_preset" => {
            let p = args["preset"].as_str().unwrap_or("studio");
            *scene = match p {
                "studio" => preset::studio_still_life(),
                "cornell" => preset::cornell_prism(),
                "cyber" | "neon" => preset::cyber_neon(),
                "archway" => preset::golden_archway(),
                "gallery" => preset::sculpture_gallery(),
                "cube" => preset::default_cube_scene(),
                "empty_stage" => preset::studio_stage(),
                other => return Err(format!("unknown preset '{other}'")),
            };
            Ok(scene_summary_json(scene))
        }
        "inspect_scene" => Ok(scene_summary_json(scene)),
        "add_object" => {
            let prim = parse_prim(args["primitive"].as_str().ok_or("missing primitive")?)?;
            let obj_name = args["name"].as_str().unwrap_or(prim.label()).to_string();
            let mat_idx = args["material"].as_str().and_then(|n| find_mat_idx(scene, n)).unwrap_or(0);
            let id = scene.add_primitive(obj_name.clone(), prim, mat_idx);
            let obj = scene.objects.iter_mut().find(|o| o.id == id).unwrap();
            if let Some(p) = vec3_arg(&args["location"]) { obj.location = p; }
            if let Some(r) = vec3_arg(&args["rotation"]) { obj.rotation = r; }
            if let Some(s) = vec3_arg(&args["scale"]) { obj.scale = s; }
            if let Some(lv) = args["subdivide"].as_u64() {
                if lv > 0 { obj.modifiers.push(Modifier::Subdivide { levels: lv as u32 }); }
            }
            if let Some(tw) = args["twist_deg"].as_f64() { obj.modifiers.push(Modifier::Twist { angle_deg: tw as f32 }); }
            if let Some(tp) = args["taper"].as_f64() { obj.modifiers.push(Modifier::Taper { amount: tp as f32 }); }
            if let Some(wa) = args["wave_amp"].as_f64() { obj.modifiers.push(Modifier::Wave { amp: wa as f32, freq: 5.0 }); }
            Ok(json!({ "ok": true, "id": id, "name": obj_name, "triangles": scene.total_triangles() }))
        }
        "modify_object" => {
            let target = args["target"].as_str().ok_or("missing target")?;
            let idx = find_obj_idx(scene, target).ok_or_else(|| format!("object '{target}' not found"))?;
            let mat_override = args["material"].as_str().and_then(|n| find_mat_idx(scene, n));
            let obj = &mut scene.objects[idx];
            if let Some(p) = vec3_arg(&args["location"]) { obj.location = p; }
            if let Some(r) = vec3_arg(&args["rotation"]) { obj.rotation = r; }
            if let Some(s) = vec3_arg(&args["scale"]) { obj.scale = s; }
            if let Some(v) = args["visible"].as_bool() { obj.visible = v; }
            if let Some(sm) = args["smooth"].as_bool() { obj.smooth = sm; }
            if let Some(mi) = mat_override { obj.material_index = mi; }
            Ok(json!({ "ok": true, "id": obj.id, "name": obj.name }))
        }
        "delete_object" => {
            let target = args["target"].as_str().ok_or("missing target")?;
            let idx = find_obj_idx(scene, target).ok_or_else(|| format!("object '{target}' not found"))?;
            let removed = scene.objects.remove(idx);
            Ok(json!({ "ok": true, "deleted": removed.name }))
        }
        "set_material" => {
            let name = args["name"].as_str().ok_or("missing name")?.to_string();
            let mi = match find_mat_idx(scene, &name) {
                Some(i) => i,
                None => scene.add_material(Material { name: name.clone(), ..Default::default() }),
            };
            let m = &mut scene.materials[mi];
            if let Some(c) = arr3_arg(&args["base_color"]) { m.base_color = c; }
            if let Some(v) = args["metallic"].as_f64() { m.metallic = v as f32; }
            if let Some(v) = args["roughness"].as_f64() { m.roughness = v as f32; }
            if let Some(v) = args["clearcoat"].as_f64() { m.clearcoat = v as f32; }
            if let Some(v) = args["transmission"].as_f64() { m.transmission = v as f32; }
            if let Some(v) = args["ior"].as_f64() { m.ior = v as f32; }
            if let Some(c) = arr3_arg(&args["emission"]) { m.emission = c; }
            if let Some(v) = args["emission_strength"].as_f64() { m.emission_strength = v as f32; }
            if let Some(pt) = args["procedural"].as_str() {
                m.procedural = match pt.to_lowercase().as_str() {
                    "checker" => { m.checker = true; ProceduralTex::Checker }
                    "marble" => ProceduralTex::Marble,
                    "wood" => ProceduralTex::Wood,
                    "brushed" => ProceduralTex::Brushed,
                    _ => { m.checker = false; ProceduralTex::None }
                };
            }
            if let Some(assign) = args["assign_to"].as_str() {
                if let Some(oi) = find_obj_idx(scene, assign) {
                    scene.objects[oi].material_index = mi;
                }
            }
            Ok(json!({ "ok": true, "material": name, "index": mi }))
        }
        "set_camera_and_world" => {
            if let Some(p) = vec3_arg(&args["camera_location"]) { scene.camera.location = p; }
            if let Some(t) = vec3_arg(&args["camera_target"]) { scene.camera.target = t; }
            if let Some(v) = args["fov_deg"].as_f64() { scene.camera.fov_deg = v as f32; }
            if let Some(v) = args["aperture"].as_f64() { scene.camera.aperture = v as f32; }
            if let Some(v) = args["focus_dist"].as_f64() { scene.camera.focus_dist = v as f32; }
            if let Some(w) = args["world"].as_str() {
                scene.world.preset = match w.to_lowercase().as_str() {
                    "daylight" | "sky" => WorldPreset::DaylightSky,
                    "golden" | "sunset" => WorldPreset::GoldenHour,
                    "night" | "cyber" => WorldPreset::NightCity,
                    "solid" => WorldPreset::SolidColor,
                    _ => WorldPreset::StudioSoftbox,
                };
            }
            if let Some(v) = args["world_strength"].as_f64() { scene.world.strength = v as f32; }
            if let Some(v) = args["fog_density"].as_f64() { scene.world.fog_density = v as f32; }
            if let Some(c) = arr3_arg(&args["fog_color"]) { scene.world.fog_color = c; }
            if let Some(v) = args["exposure"].as_f64() { scene.render.exposure = v as f32; }
            if let Some(v) = args["bloom"].as_f64() { scene.render.bloom = v as f32; }
            if let Some(v) = args["vignette"].as_f64() { scene.render.vignette = v as f32; }
            Ok(json!({ "ok": true, "world": format!("{:?}", scene.world.preset), "exposure": scene.render.exposure, "bloom": scene.render.bloom }))
        }
        "set_keyframe" => {
            let target = args["target"].as_str().ok_or("missing target")?;
            let frame = args["frame"].as_u64().ok_or("missing frame")? as u32;
            let idx = find_obj_idx(scene, target).ok_or_else(|| format!("object '{target}' not found"))?;
            let obj = &mut scene.objects[idx];
            let kf = Keyframe {
                frame,
                location: vec3_arg(&args["location"]).unwrap_or(obj.location),
                rotation: vec3_arg(&args["rotation"]).unwrap_or(obj.rotation),
                scale: vec3_arg(&args["scale"]).unwrap_or(obj.scale),
            };
            if let Some(ex) = obj.keyframes.iter_mut().find(|k| k.frame == frame) {
                *ex = kf;
            } else {
                obj.keyframes.push(kf);
                obj.keyframes.sort_by_key(|k| k.frame);
            }
            Ok(json!({ "ok": true, "object": obj.name, "frame": frame, "keyframe_count": obj.keyframes.len() }))
        }
        "eval_pipe" => {
            let code = args["code"].as_str().ok_or("missing code")?;
            *scene = script::eval_script(code, Some(scene.clone()))?;
            Ok(json!({ "ok": true, "objects": scene.objects.len(), "triangles": scene.total_triangles() }))
        }
        "render_png" => {
            let out = args["out"].as_str().ok_or("missing out")?;
            let w = args["width"].as_u64().unwrap_or(scene.render.width as u64) as u32;
            let h = args["height"].as_u64().unwrap_or(scene.render.height as u64) as u32;
            let spp = args["samples"].as_u64().unwrap_or(28) as u32;
            let t0 = Instant::now();
            let (fb, rgba) = render_scene_rgba(scene, w, h, spp);
            io::save_png(Path::new(out), w, h, &rgba)?;
            if let Some(hdr) = args["hdr_out"].as_str() {
                io::save_hdr(Path::new(hdr), &fb, scene.render.exposure)?;
            }
            let bytes = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
            Ok(json!({
                "ok": true,
                "path": out,
                "width": w,
                "height": h,
                "samples": spp,
                "bytes": bytes,
                "elapsed_ms": t0.elapsed().as_millis()
            }))
        }
        "render_animation" => {
            let mut s = scene.clone();
            let out = args["out"].as_str().ok_or("missing out")?;
            if let Some(w) = args["width"].as_u64() { s.render.width = w as u32; }
            if let Some(h) = args["height"].as_u64() { s.render.height = h as u32; }
            s.video.format = match args["format"].as_str().unwrap_or("mp4").to_lowercase().as_str() {
                "gif" => VideoFormat::Gif,
                "webm" => VideoFormat::Webm,
                "png" | "seq" => VideoFormat::PngSequence,
                _ => VideoFormat::Mp4,
            };
            let frames = args["frames"].as_u64().unwrap_or(24) as u32;
            s.video.frame_start = 1;
            s.video.frame_end = frames.max(2);
            s.video.fps = args["fps"].as_u64().unwrap_or(20) as u32;
            s.video.turntable_deg = args["turntable_deg"].as_f64().unwrap_or(360.0) as f32;
            s.video.shutter_blur = args["shutter_blur"].as_f64().unwrap_or(0.0) as f32;
            s.render.samples = args["samples"].as_u64().unwrap_or(14) as u32;
            let cancel = AtomicBool::new(false);
            let msg = video::render_animation(&s, Path::new(out), &cancel, |_| {})?;
            let bytes = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
            Ok(json!({ "ok": true, "path": out, "bytes": bytes, "summary": msg }))
        }
        "export_mesh" => {
            let out = args["out"].as_str().ok_or("missing out")?;
            match Path::new(out).extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase().as_str() {
                "glb" => io::export_glb(Path::new(out), scene)?,
                "obj" => io::export_obj(Path::new(out), scene)?,
                "stl" => io::export_stl(Path::new(out), scene)?,
                "rlet" | "json" => io::save_scene_json(Path::new(out), scene)?,
                other => return Err(format!("unsupported extension '.{other}'")),
            }
            let bytes = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
            Ok(json!({ "ok": true, "path": out, "bytes": bytes, "triangles": scene.total_triangles() }))
        }
        "import_mesh" => {
            let path = args["path"].as_str().ok_or("missing path")?;
            let ext = Path::new(path).extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            match ext.as_str() {
                "glb" => { *scene = io::import_glb(Path::new(path))?; }
                "obj" => {
                    let tm = io::import_obj(Path::new(path))?;
                    let id = scene.next_id; scene.next_id += 1;
                    scene.objects.push(renderlet_core::ObjectNode {
                        id, name: "imported_obj".into(), primitive: None, custom_mesh: Some(tm),
                        location: Vec3::ZERO, rotation: Vec3::ZERO, scale: Vec3::ONE,
                        material_index: 0, modifiers: Vec::new(), visible: true, smooth: true, keyframes: Vec::new(),
                    });
                }
                "stl" => {
                    let tm = io::import_stl(Path::new(path))?;
                    let id = scene.next_id; scene.next_id += 1;
                    scene.objects.push(renderlet_core::ObjectNode {
                        id, name: "imported_stl".into(), primitive: None, custom_mesh: Some(tm),
                        location: Vec3::ZERO, rotation: Vec3::ZERO, scale: Vec3::ONE,
                        material_index: 0, modifiers: Vec::new(), visible: true, smooth: false, keyframes: Vec::new(),
                    });
                }
                other => return Err(format!("unsupported extension '.{other}'")),
            }
            Ok(json!({ "ok": true, "objects": scene.objects.len(), "materials": scene.materials.len(), "textures": scene.textures.len(), "triangles": scene.total_triangles() }))
        }
        "export_three_viewer" => {
            let out_dir = args["out_dir"].as_str().ok_or("missing out_dir")?;
            let out_p = Path::new(out_dir);
            std::fs::create_dir_all(out_p).map_err(|e| e.to_string())?;
            let glb_buf = if let Some(p) = args["glb_path"].as_str() {
                std::path::PathBuf::from(p)
            } else {
                let g = out_p.join("scene.glb");
                io::export_glb(&g, scene)?;
                g
            };
            let opts = renderlet_core::three::ViewerOptions {
                width: args["width"].as_u64().unwrap_or(1080) as u32,
                height: args["height"].as_u64().unwrap_or(1920) as u32,
                exposure: args["exposure"].as_f64().unwrap_or(1.06) as f32,
                headless: args["headless"].as_bool().unwrap_or(true),
                three_vendor_dir: args["three_dir"].as_str().map(std::path::PathBuf::from),
            };
            let idx = renderlet_core::three::export_three_viewer(&glb_buf, out_p, &opts)?;
            Ok(json!({ "ok": true, "index": idx.to_string_lossy(), "glb": glb_buf.to_string_lossy() }))
        }
        "save_or_load_scene" => {
            let action = args["action"].as_str().ok_or("missing action")?;
            let path = args["path"].as_str().ok_or("missing path")?;
            if action == "save" {
                io::save_scene_json(Path::new(path), scene)?;
                Ok(json!({ "ok": true, "action": "save", "path": path }))
            } else {
                *scene = io::load_scene_json(Path::new(path))?;
                Ok(json!({ "ok": true, "action": "load", "scene": scene_summary_json(scene) }))
            }
        }
        other => Err(format!("unknown tool '{other}'")),
    }
}
