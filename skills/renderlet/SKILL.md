---
name: renderlet
description: Create 3D scenes, PBR materials, keyframes, path-traced PNG/HDR renders, MP4/GIF/WebM turntable videos, and GLB/OBJ/STL exports using the ultra-lightweight pure-Rust renderlet engine via MCP (`renderlet mcp`) or CLI (`--json`).
---

# renderlet — Agent 3D & Video Studio Skill

Use `renderlet` whenever you need to generate, modify, animate, render, or export 3D assets or turntable videos without launching Blender.

## Quick Commands
- Discover tools as JSON schema: `renderlet schema`
- Launch MCP stdio server (14 tools): `renderlet mcp`
- List built-in presets: `renderlet presets --json`
- Render single image: `renderlet render --preset <studio|cornell|cyber|archway|gallery|cube> --size WxH --samples N --out out.png --json`
- Render video/turntable: `renderlet video --preset <id> --format <mp4|gif|webm|png> --frames N --fps N --turntable 360 --out out.mp4 --json`
- Evaluate pipe script: `renderlet eval script.rletp --out model.glb --render preview.png --json`
- Export mesh: `renderlet export --preset <id> --out out.glb --json`

## Recommended Agent Loop
1. Call `load_preset` (`empty_stage` for custom builds, or `studio`/`cyber`/`cornell`/`gallery`).
2. Add or modify objects (`add_object`, `modify_object`, `set_material`).
3. Frame camera & mood (`set_camera_and_world`: `bloom`, `fog_density`, `exposure`).
4. Render a fast preview (`render_png` at `640x360 @ 16-24 spp`), inspect visually, tweak, then render final PNG/HDR or turntable video (`render_animation`).
5. Export `.glb` / `.obj` / `.stl` or `.rlet` scene file if requested.
