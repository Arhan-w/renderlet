# renderlet v3.1.0 — Pure-Rust 3D Modeling, PBR Path Tracer, Video Studio & AI MCP Server

**A zero-bloat, ultra-lightweight pure-Rust 3D studio, animation video renderer & headless path-tracing engine inspired by [Sculta](https://github.com/wrong-nebula/sculta), featuring an authentic Blender 4.x dark desktop workspace.**

| 360° Turntable Video — Neon Cyber Core (H.264 `.mp4` + Bloom + Fog) | Pure-Rust Animated GIF89a — Studio Still Life (Zero FFmpeg Needed!) |
| :---: | :---: |
| ![Cyber Turntable](docs/videos/cyber_turntable.gif) | ![Studio Turntable](docs/videos/studio_turntable.gif) |

> *Both 360° turntable animations above were path-traced directly by `renderlet.exe` v3.0.0 (`0.80 MB` CPU binary!). Download the raw H.264 video: [`docs/videos/cyber_turntable.mp4`](docs/videos/cyber_turntable.mp4) (`398 KB`, `640×360 @ 20 fps`).*

- **Tiny binary footprint:** `renderlet.exe` CLI compiles to **`0.80 MB`** (`837,120` bytes stripped release — **~1,100× smaller** than Blender's 953 MB install).
- **Real Video & Animation Output (like Blender!):**
  - **H.264 `.mp4` & VP9 `.webm`** streamed directly to `ffmpeg` over raw RGBA stdin pipe (zero temp-frame disk bloat!).
  - **Built-in Pure-Rust GIF89a** animated encoder (256-color palette, Bayer ordered dithering, LZW — zero external tools required!).
  - **PNG Image Sequence** (`frame_0001.png`, ...).
  - **360° Turntable Camera Orbit** + **Temporal Motion Blur** (`Ctrl+F12` in Studio or `renderlet video` on CLI!).
- **Low-RAM cross-platform GUI:** `eframe` / OpenGL `glow` with **100% custom vector Blender icons** (zero Electron, zero Chromium, zero tofu boxes).
- **Monte Carlo PBR Path Tracer v3:** Low-discrepancy R2 subpixel jitter, BVH acceleration, `Principled BSDF` (Base Color, Metallic, Roughness, Clearcoat, Beer–Lambert Glass IOR, Emission), procedural **Marble / Wood / Brushed / Checker**, **Bloom/Glare**, **Vignette**, **Volumetric Distance Fog**, thin-lens **DOF**, 2-pass bilateral denoiser, **ACES Filmic tone mapping**, and linear **`.hdr`** output.

---

## Real `renderlet-studio` v3.0 Desktop Screenshots (Captured on Linux Xvfb in CI)

| Render & Video Output Panel (`Ctrl+F12` · MP4/GIF/WebM/Seq + FFmpeg Status) | Studio Still Life — Live Path Tracer + Shader Sphere Preview |
| :---: | :---: |
| ![v3 Render Output](docs/screenshots/v3-render-output.png) | ![Studio Rendered](docs/screenshots/v2-studio-rendered.png) |

| Cornell Prism GI — Color Bleeding + Post-FX Panel | Modeling Workspace — Solid Shading, Rotate Rings & `N` Sidebar |
| :---: | :---: |
| ![Cornell Prism GI](docs/screenshots/v2-cornell-gi.png) | ![Modeling Solid](docs/screenshots/v2-modeling-solid.png) |

| Material Preview — Sculpture Gallery, Move Arrows & `N` Sidebar | Golden Archway — Wireframe Mode, Scale Gizmo & Camera/DOF Panel |
| :---: | :---: |
| ![Gallery Material](docs/screenshots/v2-gallery-material.png) | ![Archway Wireframe](docs/screenshots/v2-archway-wireframe.png) |

---

## High-Res CPU Path-Traced Showcase Renders (`renderlet.exe` — Zero GPU)

| Neon Cyber Core (Bloom + Volumetric Haze + Obsidian Reflections) | Cornell Prism GI (Red/Teal GI + Glass + Diamond) |
| :---: | :---: |
| ![Neon Cyber Render](docs/renders/cyber_neon.png) | ![Cornell Prism Render](docs/renders/cornell_prism.png) |

| Sculpture Gallery (Marble + Walnut Wood + Jade + Bronze + Prism) | Studio Still Life (Gold + Optical Glass + Ceramic + Chrome) |
| :---: | :---: |
| ![Sculpture Gallery Render](docs/renders/sculpture_gallery.png) | ![Studio Still Life Render](docs/renders/studio_still_life.png) |

| Golden Archway (Low Sun + Twisted Amber Glass) | Declarative `renderlet-pipe` Script (`examples/sculpture.rletp`) |
| :---: | :---: |
| ![Golden Archway Render](docs/renders/golden_archway.png) | ![Script Sculpture Render](docs/renders/script_sculpture.png) |

---

## CLI & MCP Usage (`renderlet` v3.0.0)
```powershell
# Render a 360-degree H.264 MP4 turntable video (streams directly to ffmpeg)
renderlet video --preset cyber --format mp4 --size 640x360 --fps 20 --frames 36 --samples 16 --turntable 360 --out cyber.mp4

# Render a looping Animated GIF using the built-in pure-Rust GIF89a encoder (no ffmpeg needed!)
renderlet video --preset studio --format gif --size 420x236 --fps 12 --frames 18 --samples 10 --turntable 360 --out studio.gif

# Render with temporal motion blur to PNG image sequence
renderlet video --preset archway --format png --frames 24 --blur 0.5 --turntable 180 --out frames_dir

# Single high-res path-traced render + linear HDR
renderlet render --preset cornell --size 960x540 --samples 64 --out cornell.png --hdr cornell.hdr

# Evaluate declarative script -> GLB + PNG | inspect JSON | run MCP stdio server
renderlet eval examples/sculpture.rletp --out sculpture.glb --render sculpture.png --samples 36
renderlet presets
renderlet mcp
```

### Keyboard Shortcuts (`renderlet-studio`)
| Key | Action |
| :---: | :--- |
| `F12` / `Ctrl+F12` | Render Image (PNG) / Render Animation Video (MP4/GIF/WebM/Seq) |
| `W` / `G` / `R` / `S` | Select / Move arrows / Rotate rings / Scale handles |
| `Z` | Cycle Shading (`Wireframe` → `Solid` → `Material` → `Rendered`) |
| `N` | Toggle floating Item Transform sidebar |
| `1` / `3` / `7` / `0` | Front / Right / Top / Camera view |
| `I` / `Space` | Insert Keyframe / Play-Pause timeline |
| `Shift+D` / `X` | Duplicate / Delete selected object |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / Redo |

---

## Use with AI Agents (MCP Server · `schema` · `--json` · Skill)
Plug `renderlet` straight into **Antigravity, Claude Code, Claude Desktop, Cursor, or Codex** via the built-in **14-tool JSON-RPC 2.0 MCP server** (`renderlet mcp`), machine-readable `--json` CLI output, full tool schema (`renderlet schema`), and ready-to-install skill ([`skills/renderlet/SKILL.md`](skills/renderlet/SKILL.md)):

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
See full copy-paste configs & all 14 tool specs in [`docs/AGENT_GUIDE.md`](docs/AGENT_GUIDE.md).

---

## Download `v3.1.0` (Windows · Linux · macOS)
Pre-built release archives (`renderlet` CLI + `renderlet-studio` GUI) from [Releases (`v3.0.0`)](https://github.com/Arhan-w/renderlet/releases/tag/v3.0.0):
- `renderlet-windows-x86_64.zip`
- `renderlet-linux-x86_64.tar.gz`
- `renderlet-macos-arm64.tar.gz` *(attached by `build-macos` CI job)*
- `renderlet-macos-x86_64.tar.gz` *(attached by `build-macos` CI job)*
- `SHA256SUMS.txt`

## Honest Scope Note
`renderlet` is an independent, ultra-lean pure-Rust 3D studio, path tracer & animation renderer inspired by Blender's workflow and Sculta's architecture. It does **not** yet include full 30-year Blender subsystems such as Grease Pencil, Mantaflow fluid/smoke simulation, Geometry Nodes, UV unwrapping/texture painting, sculpting brushes, armature rigging, or the Video Sequence Editor.

## License
MIT — see [LICENSE-MIT](LICENSE-MIT).
