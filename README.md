# renderlet v4.0.0 — Pure-Rust Blender-Style 3D Suite, Path Tracer, Video Studio & AI MCP Server

**An ultra-lightweight, zero-bloat pure-Rust 3D modeling, sculpting, shader-node, physics, animation video, and Monte Carlo PBR path-tracing suite inspired by [Sculta](https://github.com/wrong-nebula/sculta) — with an authentic Blender 4.x dark workspace.**

### Featured Cinematic Animation: *"The Final Fall"* (Dark Fantasy · `AgX` + Bloom + Volumetric Fog)
![The Final Fall — Dark Fantasy Path-Traced Animation](docs/videos/the_final_fall.gif)

> *100% path-traced on CPU by **`renderlet.exe` v4.0.0 (`0.86 MB`)** — 49 objects, `37,878` triangles, 30 frames, rising embers, flickering bonfire sword, ruined Gothic colonnade, burning eclipse & wet basalt reflections. Download the H.264 video: [`docs/videos/the_final_fall.mp4`](docs/videos/the_final_fall.mp4) (`460 KB`, `640×360 @ 16 fps`) · Editable scene: [`docs/scenes/the_final_fall.rlet`](docs/scenes/the_final_fall.rlet).*

![renderlet v4.0 — Live Path-Traced Viewport + Blender Shader Node Editor](docs/screenshots/v4-shading-nodes.png)

| 360° Turntable Video — Neon Cyber Core (H.264 `.mp4` + Bloom + Fog) | Pure-Rust Animated GIF89a — Studio Still Life (Zero FFmpeg Needed!) |
| :---: | :---: |
| ![Cyber Turntable](docs/videos/cyber_turntable.gif) | ![Studio Turntable](docs/videos/studio_turntable.gif) |

- **Tiny binary footprint:**
  - `renderlet.exe` CLI + 14-tool MCP Server: **`0.86 MB`** (`905,216` bytes stripped — **~1,050× smaller** than Blender's 953 MB install!)
  - Full Desktop Bundle (`renderlet` CLI + `renderlet-studio` GUI): **`2.22 MB` ZIP (Windows)** · **`3.07 MB` (Linux)** *(macOS builds attach automatically via non-blocking CI job)*
- **Blender 4.x Workflows in Pure Rust:**
  - **`Object` / `Edit` / `Sculpt` Mode (`Tab`):** Real vertex editing (`Extrude`, `Subdivide`, `Smooth`, `Inflate`, `Flip Normals`, `Center Origin`, `Apply All Modifiers`) & interactive cosine-falloff Sculpt brushes (`Draw`, `Inflate`, `Smooth`, `Pinch`).
  - **Shader Node Editor (`Shading` Workspace):** Live dotted canvas with color-coded nodes (`Texture Coordinate` → `Procedural/RGB` → `Principled BSDF` → `Material Output`) and cubic Bezier noodles synced to the active material.
  - **Blender 4.x `AgX` View Transform & Compositor:** `AgX` / `ACES Filmic` / `Reinhard`, Exposure, Contrast, Saturation, White-Balance Temperature, Bloom/Glare, Vignette, Film Grain, and 2-pass Edge-Aware Bilateral Denoiser.
  - **Physics & Scatter:** Rigid-body gravity drop & bounce keyframe baker + Geometry-Nodes-style procedural diamond scatter.
  - **Real Video Rendering (`Ctrl+F12`):** Streaming H.264 `.mp4` & VP9 `.webm` (via `ffmpeg`), built-in pure-Rust **GIF89a** animated encoder, PNG image sequences, **360° Turntable**, and temporal **Motion Blur**.
  - **AI Agent Ready (`renderlet mcp`):** Strict **14-tool JSON-RPC 2.0 MCP stdio server**, `renderlet schema`, `--json` CLI output, [`docs/AGENT_GUIDE.md`](docs/AGENT_GUIDE.md), and [`skills/renderlet/SKILL.md`](skills/renderlet/SKILL.md).

---

## Real `renderlet-studio` v4.0 Desktop Screenshots (Linux CI Xvfb — 0-Byte Error Logs)

| Edit Mode — Vertex Dots, Orange Mesh, Move Gizmo & `N` Sidebar | Sculpt Mode — Active Brush Ring, Edit Ops & Physics/Scatter |
| :---: | :---: |
| ![Edit Mode](docs/screenshots/v4-edit-mode.png) | ![Sculpt Mode](docs/screenshots/v4-sculpt-mode.png) |

| `AgX` View Transform + Compositor & Video Output (`Ctrl+F12`) | Render & Video Output Panel (`FFmpeg Ready` · MP4/GIF/WebM/Seq) |
| :---: | :---: |
| ![AgX & Compositor](docs/screenshots/v4-physics-agx.png) | ![v3 Render Output](docs/screenshots/v3-render-output.png) |

---

## High-Res CPU Path-Traced Showcase Renders (`renderlet.exe` — Zero GPU)

| Neon Cyber Core (`AgX` Tone Mapping + Bloom + Volumetric Haze) | Cornell Prism GI (Red/Teal GI + Glass + Diamond) |
| :---: | :---: |
| ![Cyber AgX](docs/renders/v4_cyber_agx.png) | ![Cornell Prism](docs/renders/cornell_prism.png) |

| AI-Agent MCP Build (`mcp_agent_scene.png` — 100% Built via MCP!) | Sculpture Gallery (Marble + Walnut Wood + Jade + Bronze) |
| :---: | :---: |
| ![MCP Agent Scene](docs/renders/mcp_agent_scene.png) | ![Sculpture Gallery](docs/renders/sculpture_gallery.png) |

| Studio Still Life (Gold + Optical Glass + Ceramic + Chrome) | Golden Archway (Low Sun + Twisted Amber Glass) |
| :---: | :---: |
| ![Studio Still Life](docs/renders/studio_still_life.png) | ![Golden Archway](docs/renders/golden_archway.png) |

---

## Use with AI Agents (MCP Server · `schema` · `--json`)
Connect `renderlet` straight into **Antigravity, Claude Code, Claude Desktop, Cursor, or Codex**:
```json
{
  "mcpServers": {
    "renderlet": {
      "command": "renderlet",
      "args": ["mcp"]
    }
  }
}
```
Full 14-tool reference & drop-in prompt: [`docs/AGENT_GUIDE.md`](docs/AGENT_GUIDE.md) · Agent skill: [`skills/renderlet/SKILL.md`](skills/renderlet/SKILL.md).

## CLI Quick Reference
```powershell
# Render 360° H.264 MP4 turntable video (streams directly to ffmpeg)
renderlet video --preset cyber --format mp4 --size 640x360 --fps 20 --frames 36 --samples 16 --turntable 360 --out cyber.mp4

# Built-in pure-Rust animated GIF89a (no ffmpeg needed!)
renderlet video --preset studio --format gif --size 420x236 --fps 12 --frames 18 --samples 10 --turntable 360 --out studio.gif

# High-res AgX path-traced render + linear HDR (machine-readable --json output)
renderlet render --preset cornell --size 960x540 --samples 64 --out cornell.png --hdr cornell.hdr --json

# Print full 14-tool JSON schema / run MCP stdio server
renderlet schema
renderlet mcp
```

### Keyboard Shortcuts (`renderlet-studio`)
| Key | Action |
| :---: | :--- |
| `Tab` | Cycle **`Object Mode` → `Edit Mode` → `Sculpt Mode`** |
| `W` / `G` / `R` / `S` | Select / Move arrows / Rotate trackball rings / Scale handles |
| `Z` | Cycle Shading (`Wireframe` → `Solid` → `Material` → `Rendered`) |
| `N` | Toggle floating Item Transform sidebar |
| `1` / `3` / `7` / `0` | Front / Right / Top / Camera view |
| `I` / `Space` | Insert Keyframe / Play-Pause timeline |
| `Shift+D` / `X` | Duplicate / Delete selected object |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / Redo |
| `F12` / `Ctrl+F12` | Render Image (PNG) / Render Animation Video (MP4/GIF/WebM/Seq) |

---

## Download `v4.0.0` (Windows · Linux · macOS)
Pre-built release archives (`renderlet` CLI + `renderlet-studio` GUI) from [Releases (`v4.0.0`)](https://github.com/Arhan-w/renderlet/releases/tag/v4.0.0):

| Platform | Archive | Size |
| :--- | :--- | ---: |
| Windows x86_64 | `renderlet-windows-x86_64.zip` | `2.22 MB` |
| Linux x86_64 | `renderlet-linux-x86_64.tar.gz` | `3.07 MB` |
| Checksums | `SHA256SUMS.txt` | `191 B` |
| macOS ARM64 / Intel | Attached by non-blocking `build-macos` CI job *(all 4 binaries also available in `v2.0.0`)* | — |

## Honest Scope Note
`renderlet` is an independent, ultra-lean pure-Rust 3D suite designed to pack core Blender workflows (modeling, editing, sculpting, shader nodes, PBR path tracing, `AgX` compositing, rigid-body bounce physics, scatter, animation video rendering, and AI MCP control) into **~1–3 MB**. It does **not** implement Blender's full 30-year C++ codebase (e.g., Grease Pencil, Mantaflow fluid/smoke simulation, full arbitrary Geometry Nodes evaluation, UV unwrapping/texture painting, skeletal armature rigging/IK, or the Video Sequence Editor).

## License
MIT — see [LICENSE-MIT](LICENSE-MIT).
