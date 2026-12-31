//! renderlet headless CLI + Agentic MCP stdio server (Sculta-inspired ultra-lean workflow).

mod mcp;

use renderlet_core::io;
use renderlet_core::pathtracer::render_scene_rgba;
use renderlet_core::preset;
use renderlet_core::script;
use renderlet_core::video;
use renderlet_core::{Scene, VideoFormat};
use serde_json::json;
use std::env;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_help();
        return;
    }
    let json_mode = args.iter().any(|a| a == "--json");
    let res = match args[0].as_str() {
        "version" | "--version" | "-V" => {
            if json_mode { println!("{}", json!({"name":"renderlet","version":"4.1.0","ffmpeg":video::has_ffmpeg()})); }
            else { println!("renderlet 4.1.0"); }
            Ok(())
        }
        "render" => cmd_render(&args[1..], json_mode),
        "video" | "anim" | "render-anim" => cmd_video(&args[1..], json_mode),
        "import" => cmd_import(&args[1..], json_mode),
        "viewer" | "three" => cmd_viewer(&args[1..], json_mode),
        "eval" => cmd_eval(&args[1..], json_mode),
        "export" => cmd_export(&args[1..], json_mode),
        "inspect" => cmd_inspect(&args[1..]),
        "presets" => {
            if json_mode {
                println!("{}", json!({"presets":["studio","cornell","cyber","archway","gallery","cube","empty_stage"]}));
            } else {
                println!("studio\ncornell\ncyber\narchway\ngallery\ncube\nempty_stage");
            }
            Ok(())
        }
        "schema" => {
            println!("{}", serde_json::to_string_pretty(&json!({"server":"renderlet","version":"4.1.0","tools":mcp::tools_schema()})).unwrap());
            Ok(())
        }
        "mcp" => mcp::run_mcp(),
        other => Err(format!("unknown command '{other}' (run `renderlet --help`)")),
    };
    if let Err(e) = res {
        if json_mode {
            println!("{}", json!({"ok":false,"error":e}));
        } else {
            eprintln!("ERR: {e}");
        }
        std::process::exit(1);
    }
}

fn print_help() {
    println!(
        "renderlet 4.1.0 — Pure-Rust 3D suite, GLB/UV/PNG/VC importer, Three.js WebGL bridge, AgX PBR path tracer & AI MCP server

USAGE:
  renderlet render  [--preset ... | --scene file.rlet | --glb file.glb] [--size WxH] [--samples N] [--bloom F] [--exposure F] [--fog F] [--out out.png] [--hdr out.hdr] [--json]
  renderlet video   [--preset ... | --scene file.rlet | --glb file.glb] [--format mp4|gif|png|webm] [--size WxH] [--samples N] [--fps N] [--start N] [--frames N] [--turntable DEG] [--blur F] [--out out.mp4|out.gif|dir] [--json]
  renderlet import  <file.glb|obj|stl> [--out scene.rlet] [--render out.png] [--size WxH] [--samples N] [--json]
  renderlet viewer  [--glb file.glb | --scene file.rlet | --preset ...] --out <dir> [--size WxH] [--exposure F] [--three-dir path] [--interactive] [--json]
  renderlet eval    <script.rletp> [--out scene.glb|scene.obj|scene.stl] [--render out.png] [--size WxH] [--samples N] [--json]
  renderlet export  [--preset ... | --scene file.rlet | --glb file.glb] --out file.(glb|obj|stl|rlet) [--json]
  renderlet inspect <file.rlet|file.glb|preset>
  renderlet presets [--json]
  renderlet schema  (print full MCP/LLM JSON tool schema)
  renderlet mcp     (16-tool JSON-RPC 2.0 MCP server on stdio for AI agents)"
    );
}

fn flag_val(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn load_preset_or_scene(args: &[String]) -> Result<Scene, String> {
    if let Some(p) = flag_val(args, "--glb") {
        return io::import_glb(Path::new(&p));
    }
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
        "empty_stage" => Ok(preset::studio_stage()),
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

fn cmd_render(args: &[String], json_mode: bool) -> Result<(), String> {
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
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    if json_mode {
        println!("{}", json!({"ok":true,"path":out_png,"width":w,"height":h,"samples":samples,"triangles":scene.total_triangles(),"elapsed_ms":ms}));
    } else {
        println!("OK rendered {}x{} @ {} spp ({} tris) in {:.2}ms -> {}", w, h, samples, scene.total_triangles(), ms, out_png);
    }
    Ok(())
}

fn cmd_video(args: &[String], json_mode: bool) -> Result<(), String> {
    let mut scene = load_preset_or_scene(args)?;
    let (w, h) = parse_size(flag_val(args, "--size"), 640, 360);
    scene.render.width = w;
    scene.render.height = h;
    scene.render.samples = flag_val(args, "--samples").and_then(|s| s.parse().ok()).unwrap_or(20);
    if let Some(b) = flag_val(args, "--bloom").and_then(|s| s.parse().ok()) { scene.render.bloom = b; }
    if let Some(e) = flag_val(args, "--exposure").and_then(|s| s.parse().ok()) { scene.render.exposure = e; }
    if let Some(f) = flag_val(args, "--fog").and_then(|s| s.parse().ok()) { scene.world.fog_density = f; }
    if let Some(fps) = flag_val(args, "--fps").and_then(|s| s.parse().ok()) { scene.video.fps = fps; }
    let start = flag_val(args, "--start").and_then(|s| s.parse().ok()).unwrap_or(1u32);
    let frames = flag_val(args, "--frames").and_then(|s| s.parse().ok()).unwrap_or(36u32);
    scene.video.frame_start = start;
    scene.video.frame_end = start + frames.saturating_sub(1);
    if let Some(tt) = flag_val(args, "--turntable").and_then(|s| s.parse().ok()) { scene.video.turntable_deg = tt; }
    if let Some(bl) = flag_val(args, "--blur").and_then(|s| s.parse().ok()) { scene.video.shutter_blur = bl; }
    let fmt = match flag_val(args, "--format").as_deref().unwrap_or("mp4").to_lowercase().as_str() {
        "gif" => VideoFormat::Gif,
        "png" | "seq" | "sequence" => VideoFormat::PngSequence,
        "webm" => VideoFormat::Webm,
        _ => VideoFormat::Mp4,
    };
    scene.video.format = fmt;
    let default_out = match fmt {
        VideoFormat::Mp4 => "renderlet_anim.mp4",
        VideoFormat::Gif => "renderlet_anim.gif",
        VideoFormat::Webm => "renderlet_anim.webm",
        VideoFormat::PngSequence => "render_frames",
    };
    let out = flag_val(args, "--out").unwrap_or_else(|| default_out.into());
    scene.video.output_path = out.clone();
    let cancel = AtomicBool::new(false);
    let summary = video::render_animation(&scene, Path::new(&out), &cancel, |p| {
        if !json_mode {
            let pct = (p.frame_idx as f32 / p.total_frames.max(1) as f32) * 100.0;
            eprint!("\r  frame {}/{} ({:.0}%) · {:.1}s", p.frame_idx, p.total_frames, pct, p.elapsed_s);
            let _ = std::io::stderr().flush();
        }
    })?;
    if !json_mode { eprintln!(); }
    if json_mode {
        println!("{}", json!({"ok":true,"path":out,"summary":summary}));
    } else {
        println!("OK {summary}");
    }
    Ok(())
}

fn cmd_eval(args: &[String], json_mode: bool) -> Result<(), String> {
    let script_path = args.first().ok_or("missing script path")?;
    let src = std::fs::read_to_string(script_path).map_err(|e| e.to_string())?;
    let scene = script::eval_script(&src, Some(preset::studio_stage()))?;
    let mut exported = None;
    let mut rendered = None;
    if let Some(out) = flag_val(args, "--out") {
        export_by_ext(&scene, Path::new(&out))?;
        exported = Some(out.clone());
        if !json_mode { println!("OK exported -> {out}"); }
    }
    if let Some(png) = flag_val(args, "--render") {
        let (w, h) = parse_size(flag_val(args, "--size"), 640, 360);
        let spp = flag_val(args, "--samples").and_then(|s| s.parse().ok()).unwrap_or(24);
        let (_, rgba) = render_scene_rgba(&scene, w, h, spp);
        io::save_png(Path::new(&png), w, h, &rgba)?;
        rendered = Some(png.clone());
        if !json_mode { println!("OK rendered -> {png}"); }
    }
    if json_mode {
        println!("{}", json!({"ok":true,"exported":exported,"rendered":rendered,"triangles":scene.total_triangles()}));
    }
    Ok(())
}

fn cmd_export(args: &[String], json_mode: bool) -> Result<(), String> {
    let scene = load_preset_or_scene(args)?;
    let out = flag_val(args, "--out").ok_or("missing --out")?;
    export_by_ext(&scene, Path::new(&out))?;
    if json_mode {
        println!("{}", json!({"ok":true,"path":out,"objects":scene.objects.len(),"triangles":scene.total_triangles()}));
    } else {
        println!("OK exported {} objects ({} tris) -> {out}", scene.objects.len(), scene.total_triangles());
    }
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

fn cmd_import(args: &[String], json_mode: bool) -> Result<(), String> {
    let in_path = args.first().ok_or("missing input mesh path (.glb|.obj|.stl)")?;
    let ext = Path::new(in_path).extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let scene = match ext.as_str() {
        "glb" => io::import_glb(Path::new(in_path))?,
        "obj" => {
            let mut s = preset::studio_stage();
            let tm = io::import_obj(Path::new(in_path))?;
            let id = s.next_id; s.next_id += 1;
            s.objects.push(renderlet_core::ObjectNode {
                id, name: "imported_obj".into(), primitive: None, custom_mesh: Some(tm),
                location: renderlet_core::Vec3::ZERO, rotation: renderlet_core::Vec3::ZERO,
                scale: renderlet_core::Vec3::ONE, material_index: 0, modifiers: Vec::new(),
                visible: true, smooth: true, keyframes: Vec::new(),
            });
            s
        }
        "stl" => {
            let mut s = preset::studio_stage();
            let tm = io::import_stl(Path::new(in_path))?;
            let id = s.next_id; s.next_id += 1;
            s.objects.push(renderlet_core::ObjectNode {
                id, name: "imported_stl".into(), primitive: None, custom_mesh: Some(tm),
                location: renderlet_core::Vec3::ZERO, rotation: renderlet_core::Vec3::ZERO,
                scale: renderlet_core::Vec3::ONE, material_index: 0, modifiers: Vec::new(),
                visible: true, smooth: false, keyframes: Vec::new(),
            });
            s
        }
        other => return Err(format!("unsupported import extension '.{other}'")),
    };
    if let Some(out_rlet) = flag_val(args, "--out") {
        export_by_ext(&scene, Path::new(&out_rlet))?;
    }
    if let Some(out_png) = flag_val(args, "--render") {
        let (w, h) = parse_size(flag_val(args, "--size"), 640, 360);
        let spp = flag_val(args, "--samples").and_then(|s| s.parse().ok()).unwrap_or(16);
        let (_, rgba) = render_scene_rgba(&scene, w, h, spp);
        io::save_png(Path::new(&out_png), w, h, &rgba)?;
    }
    if json_mode {
        println!("{}", json!({"ok":true,"objects":scene.objects.len(),"materials":scene.materials.len(),"textures":scene.textures.len(),"triangles":scene.total_triangles()}));
    } else {
        println!("OK imported {} ({} objects, {} mats, {} textures, {} tris)", in_path, scene.objects.len(), scene.materials.len(), scene.textures.len(), scene.total_triangles());
    }
    Ok(())
}

fn cmd_viewer(args: &[String], json_mode: bool) -> Result<(), String> {
    let out_dir = flag_val(args, "--out").ok_or("missing --out <dir>")?;
    let out_p = Path::new(&out_dir);
    std::fs::create_dir_all(out_p).map_err(|e| e.to_string())?;
    let glb_buf;
    let glb_path = if let Some(p) = flag_val(args, "--glb") {
        glb_buf = std::path::PathBuf::from(p);
        glb_buf.as_path()
    } else {
        let scene = load_preset_or_scene(args)?;
        glb_buf = out_p.join("scene.glb");
        io::export_glb(&glb_buf, &scene)?;
        glb_buf.as_path()
    };
    let (w, h) = parse_size(flag_val(args, "--size"), 1080, 1920);
    let exposure = flag_val(args, "--exposure").and_then(|s| s.parse().ok()).unwrap_or(1.06);
    let headless = !args.iter().any(|a| a == "--interactive");
    let three_dir = flag_val(args, "--three-dir").map(std::path::PathBuf::from);
    let opts = renderlet_core::three::ViewerOptions { width: w, height: h, exposure, headless, three_vendor_dir: three_dir };
    let idx = renderlet_core::three::export_three_viewer(glb_path, out_p, &opts)?;
    if json_mode {
        println!("{}", json!({"ok":true,"index":idx,"glb":glb_path,"width":w,"height":h,"headless":headless}));
    } else {
        println!("OK Three.js viewer exported ({}x{}, headless={}) -> {}", w, h, headless, idx.display());
    }
    Ok(())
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
        "empty_stage" => preset::studio_stage(),
        p if p.to_lowercase().ends_with(".glb") => io::import_glb(Path::new(p))?,
        p => io::load_scene_json(Path::new(p))?,
    };
    println!("{}", serde_json::to_string_pretty(&mcp::scene_summary_json(&scene)).unwrap());
    Ok(())
}
