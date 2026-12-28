# Using `renderlet` with AI Agents (MCP · CLI `--json` · Skill)

`renderlet` is built from day one so AI coding agents (**Antigravity, Claude Code, Claude Desktop, Cursor, Codex, OpenClaw, or custom Python/Node loops**) can create 3D scenes, apply PBR materials, animate keyframes, render **images + `.mp4`/`.gif` videos**, and export **`.glb`/`.obj`/`.stl`** autonomously — in a single **`~0.85 MB`** binary.

---

## 1. Connect as an MCP Server (14 Structured Tools)

`renderlet mcp` speaks strict **JSON-RPC 2.0 MCP over stdio** (`2024-11-05`).

### Antigravity / Claude Desktop / Cursor (`mcp_config.json` / `.cursor/mcp.json`)
```json
{
  "mcpServers": {
    "renderlet": {
      "command": "C:/Users/Arhan/.gemini/antigravity/scratch/renderlet/target/release/renderlet.exe",
      "args": ["mcp"]
    }
  }
}
```
*(On Linux/macOS, point `"command"` to your extracted `renderlet` binary.)*

### Codex (`~/.codex/config.toml`)
```toml
[mcp_servers.renderlet]
command = "renderlet"
args = ["mcp"]
```

### All 14 MCP Tools
| Tool | Purpose |
| :--- | :--- |
| `list_presets` | List all 7 built-in showcase scenes |
| `load_preset` | Load `studio`, `cornell`, `cyber`, `archway`, `gallery`, `cube`, or `empty_stage` |
| `inspect_scene` | Return structured JSON of objects, materials, camera, lights, render settings & FFmpeg availability |
| `add_object` | Add any of 12 primitives (`cube`, `sphere`, `icosphere`, `cylinder`, `cone`, `torus`, `plane`, `arch`, `vase`, `helix`, `diamond`, `ring`) with transform & modifiers |
| `modify_object` | Move, rotate, scale, hide/show, shade smooth, or swap material by name/id |
| `delete_object` | Remove an object by name or id |
| `set_material` | Create/edit `Principled BSDF` materials (`base_color`, `metallic`, `roughness`, `clearcoat`, `transmission`, `ior`, `emission`, `procedural`: `marble`/`wood`/`brushed`/`checker`) |
| `set_camera_and_world` | Frame camera, DOF, world preset (`studio`/`daylight`/`golden`/`night`/`solid`), volumetric fog, exposure, bloom & vignette |
| `set_keyframe` | Insert/update object transform keyframes |
| `eval_pipe` | Run compact declarative `renderlet-pipe` code |
| `render_png` | Path-trace PNG (and optional linear `.hdr`) with timing & byte-size JSON |
| `render_animation` | Render `.mp4`, `.gif` (pure-Rust, zero deps), `.webm`, or PNG sequence with turntable & motion blur |
| `export_mesh` | Export `.glb` (glTF 2.0 PBR), `.obj`, `.stl`, or `.rlet` |
| `save_or_load_scene` | Save or load `.rlet` projects across turns |

---

## 2. Shell / Tool-Calling Agents (`--json` & `schema`)

Dump the complete JSON tool schema for OpenAI/Anthropic/custom agent frameworks:
```powershell
renderlet schema
```

Run any CLI command with machine-readable `--json` output:
```powershell
renderlet presets --json
renderlet render --preset cyber --size 640x360 --samples 24 --out shot.png --json
renderlet video  --preset studio --format gif --frames 18 --fps 12 --turntable 360 --out spin.gif --json
renderlet export --preset gallery --out gallery.glb --json
```

---

## 3. Drop-In Prompt for Any Other AI Session
Paste this into another agent session:
```text
You have renderlet installed at C:/Users/Arhan/.gemini/antigravity/scratch/renderlet/target/release/renderlet.exe.
Use `renderlet mcp` (14-tool MCP stdio server) or CLI `--json` commands (`renderlet schema`, `renderlet render`, `renderlet video`, `renderlet eval`, `renderlet export`, `renderlet inspect`).
Build the requested 3D scene with PBR materials/procedural textures, render a preview PNG (or 360° turntable MP4/GIF) and visually verify it before finishing.
```
