//! renderlet headless CLI + MCP stdio server (Sculta-inspired ultra-lean workflow).

use renderlet_core::io;
use renderlet_core::pathtracer::render_scene_rgba;
use renderlet_core::preset;
use renderlet_core::script;
use renderlet_core::Scene;
use std::env;
use std::io::{BufRead, Write};
use std::path::Path;
use std::time::Instant;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_help();
        return;
    }
    let res = match args[0].as_str() {
        "version" | "--version" | "-V" => { println!("renderlet 2.0.0"); Ok(()) }
        "render" => cmd_render(&args[1..]),
        "eval" => cmd_eval(&args[1..]),
        "export" => cmd_export(&args[1..]),
        "inspect" => cmd_inspect(&args[1..]),
        "presets" => { println!("studio\ncornell\ncyber\narchway\ngallery\ncube"); Ok(()) }
        "mcp" => cmd_mcp(),
        other => Err(format!("unknown command '{other}' (run `renderlet --help`)")),
    };
    if let Err(e) = res {
        eprintln!("ERR: {e}");
        std::process::exit(1);
    }
}

fn print_help() {
    println!(
        "renderlet 2.0.0 — Pure-Rust 3D modeling & Monte Carlo PBR path tracer

USAGE:
  renderlet render [--preset studio|cornell|cyber|archway|gallery|cube | --scene file.rlet] [--size WxH] [--samples N] [--bloom F] [--exposure F] [--fog F] [--out out.png] [--hdr out.hdr]
  renderlet eval   <script.rletp> [--out scene.glb|scene.obj|scene.stl] [--render out.png] [--size WxH] [--samples N]
  renderlet export [--preset studio|cornell|cyber|archway|gallery|cube | --scene file.rlet] --out file.(glb|obj|stl|rlet)
  renderlet inspect <file.rlet|preset>
  renderlet presets
  renderlet mcp    (JSON-RPC 2.0 MCP server on stdio)"
    );
}

fn flag_val(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn load_preset_or_scene(args: &[String]) -> Result<Scene, String> {
    if let Some(p) = flag_val(args, "--scene") {
        return io::load_scene_json(Path::new(&p));
    }
    match flag_val(args, "--preset").as_deref().unwrap_or("studio") {
        "studio" => Ok(preset::studio_still_life()),
        "cornell" => Ok(preset::cornell_prism()),
        "cyber" | "neon" => Ok(preset::cyber_neon()),
        "archway" => Ok(preset::golden_archway()),
        "gallery" => Ok(preset::sculpture_gallery()),
        "cube" => Ok(preset::default_cube_scene()),
        other => Err(format!("unknown preset '{other}'")),
    }
}

fn parse_size(s: Option<String>, def_w: u32, def_h: u32) -> (u32, u32) {
    let Some(val) = s else { return (def_w, def_h); };
    if let Some((a, b)) = val.split_once('x').or_else(|| val.split_once('X')) {
        (a.parse().unwrap_or(def_w), b.parse().unwrap_or(def_h))
    } else if let Ok(n) = val.parse::<u32>() {
        (n, n)
    } else {
        (def_w, def_h)
    }
}

fn cmd_render(args: &[String]) -> Result<(), String> {
    let mut scene = load_preset_or_scene(args)?;
    let (w, h) = parse_size(flag_val(args, "--size"), scene.render.width, scene.render.height);
    let samples = flag_val(args, "--samples").and_then(|s| s.parse().ok()).unwrap_or(scene.render.samples);
    if let Some(b) = flag_val(args, "--bloom").and_then(|s| s.parse().ok()) { scene.render.bloom = b; }
    if let Some(e) = flag_val(args, "--exposure").and_then(|s| s.parse().ok()) { scene.render.exposure = e; }
    if let Some(f) = flag_val(args, "--fog").and_then(|s| s.parse().ok()) { scene.world.fog_density = f; }
    let out_png = flag_val(args, "--out").unwrap_or_else(|| "render.png".into());
    let t0 = Instant::now();
    let (fb, rgba) = render_scene_rgba(&scene, w, h, samples);
    io::save_png(Path::new(&out_png), w, h, &rgba)?;
    if let Some(hdr) = flag_val(args, "--hdr") {
        io::save_hdr(Path::new(&hdr), &fb, scene.render.exposure)?;
    }
    println!(
        "OK rendered {}x{} @ {} spp ({} tris) in {:.2}ms -> {}",
        w, h, samples, scene.total_triangles(), t0.elapsed().as_secs_f64() * 1000.0, out_png
    );
    Ok(())
}

fn cmd_eval(args: &[String]) -> Result<(), String> {
    let script_path = args.first().ok_or("missing script path")?;
    let src = std::fs::read_to_string(script_path).map_err(|e| e.to_string())?;
    let scene = script::eval_script(&src, Some(preset::studio_stage()))?;
    if let Some(out) = flag_val(args, "--out") {
        export_by_ext(&scene, Path::new(&out))?;
        println!("OK exported -> {out}");
    }
    if let Some(png) = flag_val(args, "--render") {
        let (w, h) = parse_size(flag_val(args, "--size"), 640, 360);
        let spp = flag_val(args, "--samples").and_then(|s| s.parse().ok()).unwrap_or(24);
        let (_, rgba) = render_scene_rgba(&scene, w, h, spp);
        io::save_png(Path::new(&png), w, h, &rgba)?;
        println!("OK rendered -> {png}");
    }
    Ok(())
}

fn cmd_export(args: &[String]) -> Result<(), String> {
    let scene = load_preset_or_scene(args)?;
    let out = flag_val(args, "--out").ok_or("missing --out")?;
    export_by_ext(&scene, Path::new(&out))?;
    println!("OK exported {} objects ({} tris) -> {out}", scene.objects.len(), scene.total_triangles());
    Ok(())
}

fn export_by_ext(scene: &Scene, path: &Path) -> Result<(), String> {
    match path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase().as_str() {
        "glb" => io::export_glb(path, scene),
        "obj" => io::export_obj(path, scene),
        "stl" => io::export_stl(path, scene),
        "rlet" | "json" => io::save_scene_json(path, scene),
        other => Err(format!("unsupported export extension '.{other}'")),
    }
}

fn cmd_inspect(args: &[String]) -> Result<(), String> {
    let target = args.first().map(|s| s.as_str()).unwrap_or("studio");
    let scene = match target {
        "studio" => preset::studio_still_life(),
        "cornell" => preset::cornell_prism(),
        "cyber" | "neon" => preset::cyber_neon(),
        "archway" => preset::golden_archway(),
        "gallery" => preset::sculpture_gallery(),
        "cube" => preset::default_cube_scene(),
        p => io::load_scene_json(Path::new(p))?,
    };
    let info = serde_json::json!({
        "name": scene.name,
        "objects": scene.objects.len(),
        "materials": scene.materials.len(),
        "lights": scene.lights.len(),
        "triangles": scene.total_triangles(),
        "world": format!("{:?}", scene.world.preset),
        "render": format!("{}x{} @ {} spp", scene.render.width, scene.render.height, scene.render.samples),
    });
    println!("{}", serde_json::to_string_pretty(&info).unwrap());
    Ok(())
}

fn cmd_mcp() -> Result<(), String> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut active_scene = preset::studio_still_life();

    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() { continue; }
        let req: serde_json::Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let id = req.get("id").cloned().unwrap_or(serde_json::Value::Null);
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let result = match method {
            "initialize" => serde_json::json!({
                "protocolVersion": "2024-11-05",
                "serverInfo": { "name": "renderlet", "version": "2.0.0" },
                "capabilities": { "tools": {} }
            }),
            "tools/list" => serde_json::json!({
                "tools": [
                    { "name": "eval_pipe", "description": "Evaluate renderlet-pipe scene script", "inputSchema": { "type": "object", "properties": { "code": { "type": "string" } }, "required": ["code"] } },
                    { "name": "render_png", "description": "Path-trace active scene to PNG", "inputSchema": { "type": "object", "properties": { "out": { "type": "string" }, "width": { "type": "integer" }, "height": { "type": "integer" }, "samples": { "type": "integer" } }, "required": ["out"] } },
                    { "name": "export_mesh", "description": "Export active scene to .glb/.obj/.stl/.rlet", "inputSchema": { "type": "object", "properties": { "out": { "type": "string" } }, "required": ["out"] } }
                ]
            }),
            "tools/call" => {
                let name = req["params"]["name"].as_str().unwrap_or("");
                let a = &req["params"]["arguments"];
                match name {
                    "eval_pipe" => {
                        let code = a["code"].as_str().unwrap_or("");
                        match script::eval_script(code, Some(active_scene.clone())) {
                            Ok(s) => {
                                active_scene = s;
                                serde_json::json!({"content":[{"type":"text","text":format!("OK objects={} tris={}", active_scene.objects.len(), active_scene.total_triangles())}]})
                            }
                            Err(e) => serde_json::json!({"isError":true,"content":[{"type":"text","text":e}]}),
                        }
                    }
                    "render_png" => {
                        let out = a["out"].as_str().unwrap_or("mcp_render.png");
                        let w = a["width"].as_u64().unwrap_or(640) as u32;
                        let h = a["height"].as_u64().unwrap_or(360) as u32;
                        let spp = a["samples"].as_u64().unwrap_or(24) as u32;
                        let (_, rgba) = render_scene_rgba(&active_scene, w, h, spp);
                        let _ = io::save_png(Path::new(out), w, h, &rgba);
                        serde_json::json!({"content":[{"type":"text","text":format!("OK rendered {w}x{h}@{spp} -> {out}")}]})
                    }
                    "export_mesh" => {
                        let out = a["out"].as_str().unwrap_or("mcp_out.glb");
                        match export_by_ext(&active_scene, Path::new(out)) {
                            Ok(()) => serde_json::json!({"content":[{"type":"text","text":format!("OK exported -> {out}")}]}),
                            Err(e) => serde_json::json!({"isError":true,"content":[{"type":"text","text":e}]}),
                        }
                    }
                    _ => serde_json::json!({"isError":true,"content":[{"type":"text","text":"unknown tool"}]}),
                }
            }
            _ => serde_json::json!({}),
        };
        let resp = serde_json::json!({ "jsonrpc": "2.0", "id": id, "result": result });
        writeln!(stdout, "{resp}").map_err(|e| e.to_string())?;
        let _ = stdout.flush();
    }
    Ok(())
}
