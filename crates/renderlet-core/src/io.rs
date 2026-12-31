//! Zero-bloat real I/O: PNG, Radiance HDR (.hdr), Binary STL, Wavefront OBJ, glTF 2.0 Binary (.glb), and .rlet JSON.

use crate::math::Vec3;
use crate::mesh::TriMesh;
use crate::pathtracer::FrameBuffer;
use crate::scene::Scene;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;

pub fn save_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("create png: {e}"))?;
    let w = BufWriter::new(file);
    let mut enc = png::Encoder::new(w, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| format!("png header: {e}"))?;
    writer.write_image_data(rgba).map_err(|e| format!("png write: {e}"))
}

/// Radiance RGBE `.hdr` linear HDR export (compatible with Photoshop, Blender, DaVinci, Unreal).
pub fn save_hdr(path: &Path, fb: &FrameBuffer, exposure: f32) -> Result<(), String> {
    let mut f = BufWriter::new(File::create(path).map_err(|e| format!("create hdr: {e}"))?);
    writeln!(f, "#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n").map_err(|e| e.to_string())?;
    writeln!(f, "-Y {} +X {}", fb.height, fb.width).map_err(|e| e.to_string())?;
    for rgb in fb.to_linear_rgb(exposure) {
        let max_c = rgb[0].max(rgb[1]).max(rgb[2]);
        let px = if max_c < 1e-32 {
            [0u8, 0, 0, 0]
        } else {
            let (m, e) = frexp_approx(max_c);
            let scale = m * 256.0 / max_c;
            [
                (rgb[0] * scale).clamp(0.0, 255.0) as u8,
                (rgb[1] * scale).clamp(0.0, 255.0) as u8,
                (rgb[2] * scale).clamp(0.0, 255.0) as u8,
                (e + 128).clamp(0, 255) as u8,
            ]
        };
        f.write_all(&px).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn frexp_approx(v: f32) -> (f32, i32) {
    let e = v.log2().floor() as i32 + 1;
    (v / 2.0_f32.powi(e), e)
}

pub fn save_scene_json(path: &Path, scene: &Scene) -> Result<(), String> {
    let s = serde_json::to_string_pretty(scene).map_err(|e| e.to_string())?;
    std::fs::write(path, s).map_err(|e| e.to_string())
}

pub fn load_scene_json(path: &Path) -> Result<Scene, String> {
    let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

/// Export evaluated scene to Wavefront `.obj`.
pub fn export_obj(path: &Path, scene: &Scene) -> Result<(), String> {
    let mut f = BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
    writeln!(f, "# Exported by renderlet v3.0.0").map_err(|e| e.to_string())?;
    let mut v_off = 1usize;
    for obj in &scene.objects {
        if !obj.visible { continue; }
        let mesh = obj.eval_world_mesh();
        writeln!(f, "o {}", obj.name.replace(' ', "_")).map_err(|e| e.to_string())?;
        for p in &mesh.positions {
            writeln!(f, "v {:.5} {:.5} {:.5}", p.x, p.y, p.z).map_err(|e| e.to_string())?;
        }
        for n in &mesh.normals {
            writeln!(f, "vn {:.5} {:.5} {:.5}", n.x, n.y, n.z).map_err(|e| e.to_string())?;
        }
        for &[a, b, c] in &mesh.indices {
            writeln!(f, "f {}//{} {}//{} {}//{}", a as usize + v_off, a as usize + v_off, b as usize + v_off, b as usize + v_off, c as usize + v_off, c as usize + v_off).map_err(|e| e.to_string())?;
        }
        v_off += mesh.positions.len();
    }
    Ok(())
}

/// Import Wavefront `.obj` into a clean TriMesh.
pub fn import_obj(path: &Path) -> Result<TriMesh, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut m = TriMesh::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => {
                let x = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                let y = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                let z = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                m.positions.push(Vec3::new(x, y, z));
            }
            Some("f") => {
                let idxs: Vec<u32> = it.filter_map(|tok| {
                    tok.split('/').next()?.parse::<i32>().ok().map(|i| if i > 0 { (i - 1) as u32 } else { 0 })
                }).collect();
                for k in 1..idxs.len().saturating_sub(1) {
                    if idxs[0] < m.positions.len() as u32 && idxs[k] < m.positions.len() as u32 && idxs[k + 1] < m.positions.len() as u32 {
                        m.indices.push([idxs[0], idxs[k], idxs[k + 1]]);
                    }
                }
            }
            _ => {}
        }
    }
    m.recompute_normals(true);
    Ok(m)
}

/// Export evaluated scene to Binary `.stl` (3D printing ready!).
pub fn export_stl(path: &Path, scene: &Scene) -> Result<(), String> {
    let mut tris = Vec::new();
    for obj in &scene.objects {
        if !obj.visible { continue; }
        let mesh = obj.eval_world_mesh();
        for &[a, b, c] in &mesh.indices {
            tris.push((mesh.positions[a as usize], mesh.positions[b as usize], mesh.positions[c as usize]));
        }
    }
    let mut f = BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
    let mut header = [0u8; 80];
    let tag = b"renderlet v3.0.0 binary STL";
    header[..tag.len()].copy_from_slice(tag);
    f.write_all(&header).map_err(|e| e.to_string())?;
    f.write_all(&(tris.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
    for (a, b, c) in tris {
        let n = (b - a).cross(c - a).normalize();
        for v in [n, a, b, c] {
            f.write_all(&v.x.to_le_bytes()).map_err(|e| e.to_string())?;
            f.write_all(&v.y.to_le_bytes()).map_err(|e| e.to_string())?;
            f.write_all(&v.z.to_le_bytes()).map_err(|e| e.to_string())?;
        }
        f.write_all(&0u16.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Import Binary `.stl`.
pub fn import_stl(path: &Path) -> Result<TriMesh, String> {
    let mut buf = Vec::new();
    File::open(path).map_err(|e| e.to_string())?.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    if buf.len() < 84 { return Err("invalid STL".into()); }
    let count = u32::from_le_bytes([buf[80], buf[81], buf[82], buf[83]]) as usize;
    let mut m = TriMesh::new();
    let mut off = 84;
    for _ in 0..count {
        if off + 50 > buf.len() { break; }
        let read_v = |o: usize| {
            let x = f32::from_le_bytes([buf[o], buf[o+1], buf[o+2], buf[o+3]]);
            let y = f32::from_le_bytes([buf[o+4], buf[o+5], buf[o+6], buf[o+7]]);
            let z = f32::from_le_bytes([buf[o+8], buf[o+9], buf[o+10], buf[o+11]]);
            Vec3::new(x, y, z)
        };
        let base = m.positions.len() as u32;
        m.positions.push(read_v(off + 12));
        m.positions.push(read_v(off + 24));
        m.positions.push(read_v(off + 36));
        m.indices.push([base, base + 1, base + 2]);
        off += 50;
    }
    m.recompute_normals(false);
    Ok(m)
}

/// Pure-Rust zero-dependency glTF 2.0 Binary (`.glb`) PBR exporter (Y-up for Three.js/Blender/Unity!).
/// Preserves UVs (`TEXCOORD_0`), vertex colors (`COLOR_0`), and embedded PNG `baseColorTexture` images!
pub fn export_glb(path: &Path, scene: &Scene) -> Result<(), String> {
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views = Vec::new();
    let mut accessors = Vec::new();
    let mut images_json = Vec::new();
    let mut textures_json = Vec::new();
    let mut meshes_json = Vec::new();
    let mut nodes_json = Vec::new();
    let mut materials_json = Vec::new();

    let push_bytes = |bin: &mut Vec<u8>, bytes: &[u8]| -> (usize, usize) {
        while bin.len() % 4 != 0 { bin.push(0); }
        let offset = bin.len();
        bin.extend_from_slice(bytes);
        (offset, bytes.len())
    };

    // Embed decoded PNG textures straight into the BIN chunk
    for tex in &scene.textures {
        let png_bytes = tex.encode_png()?;
        let (off, len) = push_bytes(&mut bin, &png_bytes);
        let bv = buffer_views.len();
        buffer_views.push(serde_json::json!({"buffer":0,"byteOffset":off,"byteLength":len}));
        let img_idx = images_json.len();
        images_json.push(serde_json::json!({"bufferView":bv,"mimeType":"image/png"}));
        textures_json.push(serde_json::json!({"source":img_idx}));
    }

    for mat in &scene.materials {
        let mut pbr = serde_json::json!({
            "baseColorFactor": [mat.base_color[0], mat.base_color[1], mat.base_color[2], 1.0],
            "metallicFactor": mat.metallic,
            "roughnessFactor": mat.roughness,
        });
        if let Some(ti) = mat.base_color_texture {
            if ti < textures_json.len() {
                pbr["baseColorTexture"] = serde_json::json!({"index": ti});
            }
        }
        let mut mobj = serde_json::json!({
            "name": mat.name,
            "pbrMetallicRoughness": pbr,
            "emissiveFactor": [
                (mat.emission[0] * mat.emission_strength).min(1.0),
                (mat.emission[1] * mat.emission_strength).min(1.0),
                (mat.emission[2] * mat.emission_strength).min(1.0),
            ],
        });
        if mat.double_sided {
            mobj["doubleSided"] = serde_json::json!(true);
        }
        materials_json.push(mobj);
    }

    for obj in &scene.objects {
        if !obj.visible { continue; }
        let mesh = obj.eval_world_mesh();
        if mesh.indices.is_empty() { continue; }
        // Convert Z-up (Blender/renderlet) -> Y-up (glTF 2.0): (x, y, z) -> (x, z, -y)
        let mut min_p = [f32::INFINITY; 3];
        let mut max_p = [f32::NEG_INFINITY; 3];
        let mut pos_bytes = Vec::with_capacity(mesh.positions.len() * 12);
        let mut nrm_bytes = Vec::with_capacity(mesh.normals.len() * 12);
        let mut uv_bytes = Vec::with_capacity(mesh.positions.len() * 8);
        let has_uv = mesh.uvs.len() == mesh.positions.len();
        let has_col = mesh.colors.len() == mesh.positions.len();
        let mut col_bytes = if has_col { Vec::with_capacity(mesh.positions.len() * 12) } else { Vec::new() };
        for (i, p) in mesh.positions.iter().enumerate() {
            let gy = [p.x, p.z, -p.y];
            for k in 0..3 { min_p[k] = min_p[k].min(gy[k]); max_p[k] = max_p[k].max(gy[k]); pos_bytes.extend_from_slice(&gy[k].to_le_bytes()); }
            let n = mesh.normals.get(i).copied().unwrap_or(Vec3::Z);
            for v in [n.x, n.z, -n.y] { nrm_bytes.extend_from_slice(&v.to_le_bytes()); }
            if has_uv {
                let uv = mesh.uvs[i];
                uv_bytes.extend_from_slice(&uv[0].to_le_bytes());
                uv_bytes.extend_from_slice(&uv[1].to_le_bytes());
            }
            if has_col {
                let c = mesh.colors[i];
                col_bytes.extend_from_slice(&c[0].to_le_bytes());
                col_bytes.extend_from_slice(&c[1].to_le_bytes());
                col_bytes.extend_from_slice(&c[2].to_le_bytes());
            }
        }
        let mut idx_bytes = Vec::with_capacity(mesh.indices.len() * 12);
        for &[a, b, c] in &mesh.indices {
            for v in [a, b, c] { idx_bytes.extend_from_slice(&v.to_le_bytes()); }
        }

        let (po, pl) = push_bytes(&mut bin, &pos_bytes);
        let bv_pos = buffer_views.len();
        buffer_views.push(serde_json::json!({"buffer":0,"byteOffset":po,"byteLength":pl,"target":34962}));
        let acc_pos = accessors.len();
        accessors.push(serde_json::json!({"bufferView":bv_pos,"componentType":5126,"count":mesh.positions.len(),"type":"VEC3","min":min_p,"max":max_p}));

        let (no, nl) = push_bytes(&mut bin, &nrm_bytes);
        let bv_nrm = buffer_views.len();
        buffer_views.push(serde_json::json!({"buffer":0,"byteOffset":no,"byteLength":nl,"target":34962}));
        let acc_nrm = accessors.len();
        accessors.push(serde_json::json!({"bufferView":bv_nrm,"componentType":5126,"count":mesh.normals.len(),"type":"VEC3"}));

        let mut attrs = serde_json::json!({"POSITION": acc_pos, "NORMAL": acc_nrm});
        if has_uv {
            let (uo, ul) = push_bytes(&mut bin, &uv_bytes);
            let bv_uv = buffer_views.len();
            buffer_views.push(serde_json::json!({"buffer":0,"byteOffset":uo,"byteLength":ul,"target":34962}));
            let acc_uv = accessors.len();
            accessors.push(serde_json::json!({"bufferView":bv_uv,"componentType":5126,"count":mesh.uvs.len(),"type":"VEC2"}));
            attrs["TEXCOORD_0"] = serde_json::json!(acc_uv);
        }
        if has_col {
            let (co, cl) = push_bytes(&mut bin, &col_bytes);
            let bv_col = buffer_views.len();
            buffer_views.push(serde_json::json!({"buffer":0,"byteOffset":co,"byteLength":cl,"target":34962}));
            let acc_col = accessors.len();
            accessors.push(serde_json::json!({"bufferView":bv_col,"componentType":5126,"count":mesh.colors.len(),"type":"VEC3"}));
            attrs["COLOR_0"] = serde_json::json!(acc_col);
        }

        let (io, il) = push_bytes(&mut bin, &idx_bytes);
        let bv_idx = buffer_views.len();
        buffer_views.push(serde_json::json!({"buffer":0,"byteOffset":io,"byteLength":il,"target":34963}));
        let acc_idx = accessors.len();
        accessors.push(serde_json::json!({"bufferView":bv_idx,"componentType":5125,"count":mesh.indices.len()*3,"type":"SCALAR"}));

        let mesh_idx = meshes_json.len();
        meshes_json.push(serde_json::json!({
            "name": obj.name,
            "primitives": [{
                "attributes": attrs,
                "indices": acc_idx,
                "material": obj.material_index.min(materials_json.len().saturating_sub(1)),
            }]
        }));
        nodes_json.push(serde_json::json!({"name": obj.name, "mesh": mesh_idx}));
    }

    while bin.len() % 4 != 0 { bin.push(0); }
    let root_nodes: Vec<usize> = (0..nodes_json.len()).collect();
    let mut gltf = serde_json::json!({
        "asset": {"version": "2.0", "generator": "renderlet v4.1.0"},
        "scene": 0,
        "scenes": [{"nodes": root_nodes}],
        "nodes": nodes_json,
        "meshes": meshes_json,
        "materials": materials_json,
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [{"byteLength": bin.len()}],
    });
    if !images_json.is_empty() {
        gltf["images"] = serde_json::json!(images_json);
        gltf["textures"] = serde_json::json!(textures_json);
    }
    let mut json_bytes = serde_json::to_vec(&gltf).map_err(|e| e.to_string())?;
    while json_bytes.len() % 4 != 0 { json_bytes.push(b' '); }

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut f = BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
    f.write_all(b"glTF").map_err(|e| e.to_string())?;
    f.write_all(&2u32.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&(total_len as u32).to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&(json_bytes.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&0x4E4F534Au32.to_le_bytes()).map_err(|e| e.to_string())?; // JSON
    f.write_all(&json_bytes).map_err(|e| e.to_string())?;
    f.write_all(&(bin.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&0x004E4942u32.to_le_bytes()).map_err(|e| e.to_string())?; // BIN
    f.write_all(&bin).map_err(|e| e.to_string())?;
    Ok(())
}

/// Pure-Rust glTF 2.0 Binary (`.glb`) importer!
/// Loads full node hierarchy, Y-up -> Z-up conversion, UVs (`TEXCOORD_0`), vertex colors (`COLOR_0`),
/// embedded PNG textures (`baseColorTexture`), PBR materials, and auto-frames lighting + camera.
pub fn import_glb(path: &Path) -> Result<Scene, String> {
    let mut raw = Vec::new();
    File::open(path).map_err(|e| format!("open glb: {e}"))?.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    if raw.len() < 20 || &raw[0..4] != b"glTF" {
        return Err("invalid GLB magic".into());
    }
    let version = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
    if version != 2 {
        return Err(format!("unsupported glTF version {version}"));
    }
    let mut off = 12usize;
    let mut json_chunk: Option<&[u8]> = None;
    let mut bin_chunk: &[u8] = &[];
    while off + 8 <= raw.len() {
        let clen = u32::from_le_bytes([raw[off], raw[off+1], raw[off+2], raw[off+3]]) as usize;
        let ctype = u32::from_le_bytes([raw[off+4], raw[off+5], raw[off+6], raw[off+7]]);
        off += 8;
        if off + clen > raw.len() { break; }
        match ctype {
            0x4E4F534A => json_chunk = Some(&raw[off..off + clen]),
            0x004E4942 => bin_chunk = &raw[off..off + clen],
            _ => {}
        }
        off += clen;
    }
    let jbytes = json_chunk.ok_or("GLB missing JSON chunk")?;
    let g: serde_json::Value = serde_json::from_slice(jbytes).map_err(|e| format!("glb json: {e}"))?;

    let bvs = g["bufferViews"].as_array().cloned().unwrap_or_default();
    let accs = g["accessors"].as_array().cloned().unwrap_or_default();

    let view_slice = |bv_idx: usize| -> Option<&[u8]> {
        let bv = bvs.get(bv_idx)?;
        let bo = bv["byteOffset"].as_u64().unwrap_or(0) as usize;
        let bl = bv["byteLength"].as_u64()? as usize;
        if bo + bl <= bin_chunk.len() { Some(&bin_chunk[bo..bo + bl]) } else { None }
    };

    let read_f32_le = |s: &[u8], i: usize| f32::from_le_bytes([s[i], s[i+1], s[i+2], s[i+3]]);
    let read_u16_le = |s: &[u8], i: usize| u16::from_le_bytes([s[i], s[i+1]]);
    let read_u32_le = |s: &[u8], i: usize| u32::from_le_bytes([s[i], s[i+1], s[i+2], s[i+3]]);

    let read_accessor_vec = |acc_idx: usize, comps: usize| -> Vec<[f32; 4]> {
        let Some(acc) = accs.get(acc_idx) else { return Vec::new(); };
        let Some(bv_idx) = acc["bufferView"].as_u64().map(|v| v as usize) else { return Vec::new(); };
        let Some(bv) = bvs.get(bv_idx) else { return Vec::new(); };
        let Some(slice) = view_slice(bv_idx) else { return Vec::new(); };
        let count = acc["count"].as_u64().unwrap_or(0) as usize;
        let a_off = acc["byteOffset"].as_u64().unwrap_or(0) as usize;
        let comp_type = acc["componentType"].as_u64().unwrap_or(5126);
        let elem_sz = match comp_type { 5120 | 5121 => 1usize, 5122 | 5123 => 2, _ => 4 };
        let stride = bv["byteStride"].as_u64().map(|v| v as usize).unwrap_or(elem_sz * comps);
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let base = a_off + i * stride;
            let mut v = [0.0f32, 0.0, 0.0, 1.0];
            for k in 0..comps.min(4) {
                let p = base + k * elem_sz;
                if p + elem_sz > slice.len() { break; }
                v[k] = match comp_type {
                    5126 => read_f32_le(slice, p),
                    5121 => slice[p] as f32 / 255.0,
                    5123 => read_u16_le(slice, p) as f32 / 65535.0,
                    _ => 0.0,
                };
            }
            out.push(v);
        }
        out
    };

    let read_indices = |acc_idx: usize| -> Vec<u32> {
        let Some(acc) = accs.get(acc_idx) else { return Vec::new(); };
        let Some(bv_idx) = acc["bufferView"].as_u64().map(|v| v as usize) else { return Vec::new(); };
        let Some(slice) = view_slice(bv_idx) else { return Vec::new(); };
        let count = acc["count"].as_u64().unwrap_or(0) as usize;
        let a_off = acc["byteOffset"].as_u64().unwrap_or(0) as usize;
        let comp_type = acc["componentType"].as_u64().unwrap_or(5123);
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let v = match comp_type {
                5121 => slice.get(a_off + i).copied().unwrap_or(0) as u32,
                5123 => { let p = a_off + i * 2; if p + 2 <= slice.len() { read_u16_le(slice, p) as u32 } else { 0 } }
                5125 => { let p = a_off + i * 4; if p + 4 <= slice.len() { read_u32_le(slice, p) } else { 0 } }
                _ => 0,
            };
            out.push(v);
        }
        out
    };

    let mut scene = Scene::default();
    scene.name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("imported_glb").to_string();
    scene.materials.clear();

    // Decode embedded PNG textures (skip gracefully on unsupported mime like JPEG if any)
    let mut img_to_tex: Vec<Option<usize>> = Vec::new();
    if let Some(imgs) = g["images"].as_array() {
        for im in imgs {
            let decoded = im["bufferView"].as_u64().and_then(|bv_i| view_slice(bv_i as usize)).and_then(|bytes| {
                let mime = im["mimeType"].as_str().unwrap_or("");
                if mime.contains("png") || bytes.starts_with(b"\x89PNG") {
                    crate::scene::ImageTexture::decode_png(bytes).ok()
                } else {
                    None
                }
            });
            if let Some(tex) = decoded {
                let idx = scene.textures.len();
                scene.textures.push(tex);
                img_to_tex.push(Some(idx));
            } else {
                img_to_tex.push(None);
            }
        }
    }
    let tex_defs = g["textures"].as_array().cloned().unwrap_or_default();

    if let Some(mats) = g["materials"].as_array() {
        for (mi, m) in mats.iter().enumerate() {
            let pbr = &m["pbrMetallicRoughness"];
            let bcf = pbr["baseColorFactor"].as_array();
            let base_color = if let Some(a) = bcf {
                [
                    a.first().and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                    a.get(1).and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                    a.get(2).and_then(|v| v.as_f64()).unwrap_or(1.0) as f32,
                ]
            } else {
                [1.0, 1.0, 1.0]
            };
            let tex_idx = pbr["baseColorTexture"]["index"].as_u64().and_then(|ti| {
                let src = tex_defs.get(ti as usize)?["source"].as_u64()? as usize;
                img_to_tex.get(src).copied().flatten()
            });
            let em = m["emissiveFactor"].as_array();
            let (emission, emission_strength) = if let Some(a) = em {
                let r = a.first().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let gr = a.get(1).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let b = a.get(2).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let mx = r.max(gr).max(b);
                if mx > 0.01 { ([r / mx, gr / mx, b / mx], mx.min(2.0)) } else { ([0.0, 0.0, 0.0], 0.0) }
            } else { ([0.0, 0.0, 0.0], 0.0) };
            scene.materials.push(crate::scene::Material {
                name: m["name"].as_str().unwrap_or(&format!("mat_{mi}")).to_string(),
                base_color,
                metallic: pbr["metallicFactor"].as_f64().unwrap_or(0.0) as f32,
                roughness: pbr["roughnessFactor"].as_f64().unwrap_or(0.55) as f32,
                emission,
                emission_strength,
                base_color_texture: tex_idx,
                double_sided: m["doubleSided"].as_bool().unwrap_or(false),
                ..Default::default()
            });
        }
    }
    if scene.materials.is_empty() {
        scene.materials.push(crate::scene::Material::default());
    }

    // 4x4 column-major matrix math helpers for node hierarchy
    type M4 = [f32; 16];
    let ident: M4 = [1.0,0.0,0.0,0.0, 0.0,1.0,0.0,0.0, 0.0,0.0,1.0,0.0, 0.0,0.0,0.0,1.0];
    let mul = |a: &M4, b: &M4| -> M4 {
        let mut r = [0.0f32; 16];
        for c in 0..4 {
            for row in 0..4 {
                r[c*4+row] = a[row]*b[c*4] + a[4+row]*b[c*4+1] + a[8+row]*b[c*4+2] + a[12+row]*b[c*4+3];
            }
        }
        r
    };
    let node_mat = |n: &serde_json::Value| -> M4 {
        if let Some(arr) = n["matrix"].as_array() {
            if arr.len() == 16 {
                let mut m = ident;
                for i in 0..16 { m[i] = arr[i].as_f64().unwrap_or(0.0) as f32; }
                return m;
            }
        }
        let t = n["translation"].as_array().map(|a| [a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.0) as f32]).unwrap_or([0.0,0.0,0.0]);
        let q = n["rotation"].as_array().map(|a| [a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.0) as f32, a[3].as_f64().unwrap_or(1.0) as f32]).unwrap_or([0.0,0.0,0.0,1.0]);
        let s = n["scale"].as_array().map(|a| [a[0].as_f64().unwrap_or(1.0) as f32, a[1].as_f64().unwrap_or(1.0) as f32, a[2].as_f64().unwrap_or(1.0) as f32]).unwrap_or([1.0,1.0,1.0]);
        let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
        let xx = x*x; let yy = y*y; let zz = z*z;
        let xy = x*y; let xz = x*z; let yz = y*z;
        let wx = w*x; let wy = w*y; let wz = w*z;
        [
            (1.0 - 2.0*(yy+zz))*s[0], 2.0*(xy+wz)*s[0], 2.0*(xz-wy)*s[0], 0.0,
            2.0*(xy-wz)*s[1], (1.0 - 2.0*(xx+zz))*s[1], 2.0*(yz+wx)*s[1], 0.0,
            2.0*(xz+wy)*s[2], 2.0*(yz-wx)*s[2], (1.0 - 2.0*(xx+yy))*s[2], 0.0,
            t[0], t[1], t[2], 1.0,
        ]
    };
    let xf_pt = |m: &M4, p: [f32; 3]| -> Vec3 {
        let gx = m[0]*p[0] + m[4]*p[1] + m[8]*p[2] + m[12];
        let gy = m[1]*p[0] + m[5]*p[1] + m[9]*p[2] + m[13];
        let gz = m[2]*p[0] + m[6]*p[1] + m[10]*p[2] + m[14];
        // glTF Y-up -> renderlet Z-up: (x, y, z) -> (x, -z, y)
        Vec3::new(gx, -gz, gy)
    };
    let xf_nrm = |m: &M4, n: [f32; 3]| -> Vec3 {
        let gx = m[0]*n[0] + m[4]*n[1] + m[8]*n[2];
        let gy = m[1]*n[0] + m[5]*n[1] + m[9]*n[2];
        let gz = m[2]*n[0] + m[6]*n[1] + m[10]*n[2];
        Vec3::new(gx, -gz, gy).normalize()
    };

    let nodes = g["nodes"].as_array().cloned().unwrap_or_default();
    let meshes = g["meshes"].as_array().cloned().unwrap_or_default();
    let mut stack: Vec<(usize, M4)> = Vec::new();
    let scene_idx = g["scene"].as_u64().unwrap_or(0) as usize;
    if let Some(roots) = g["scenes"][scene_idx]["nodes"].as_array() {
        for r in roots {
            if let Some(ni) = r.as_u64() { stack.push((ni as usize, ident)); }
        }
    } else {
        for ni in 0..nodes.len() { stack.push((ni, ident)); }
    }

    let mut bounds = crate::math::Aabb::EMPTY;
    while let Some((ni, parent_m)) = stack.pop() {
        let Some(node) = nodes.get(ni) else { continue; };
        let world_m = mul(&parent_m, &node_mat(node));
        if let Some(mi) = node["mesh"].as_u64().map(|v| v as usize) {
            if let Some(mdef) = meshes.get(mi) {
                let nname = node["name"].as_str().or_else(|| mdef["name"].as_str()).unwrap_or("mesh");
                if let Some(prims) = mdef["primitives"].as_array() {
                    for (pi, pr) in prims.iter().enumerate() {
                        let Some(pos_ai) = pr["attributes"]["POSITION"].as_u64().map(|v| v as usize) else { continue; };
                        let pos_raw = read_accessor_vec(pos_ai, 3);
                        if pos_raw.is_empty() { continue; }
                        let nrm_raw = pr["attributes"]["NORMAL"].as_u64().map(|a| read_accessor_vec(a as usize, 3)).unwrap_or_default();
                        let uv_raw = pr["attributes"]["TEXCOORD_0"].as_u64().map(|a| read_accessor_vec(a as usize, 2)).unwrap_or_default();
                        let col_raw = pr["attributes"]["COLOR_0"].as_u64().map(|a| {
                            let comps = match accs.get(a as usize).and_then(|x| x["type"].as_str()) {
                                Some("VEC4") => 4, _ => 3,
                            };
                            read_accessor_vec(a as usize, comps)
                        }).unwrap_or_default();

                        let mut tm = TriMesh::new();
                        tm.positions = pos_raw.iter().map(|v| {
                            let wp = xf_pt(&world_m, [v[0], v[1], v[2]]);
                            bounds.grow(wp);
                            wp
                        }).collect();
                        if nrm_raw.len() == pos_raw.len() {
                            tm.normals = nrm_raw.iter().map(|v| xf_nrm(&world_m, [v[0], v[1], v[2]])).collect();
                        }
                        if uv_raw.len() == pos_raw.len() {
                            tm.uvs = uv_raw.iter().map(|v| [v[0], v[1]]).collect();
                        } else {
                            tm.uvs = vec![[0.0, 0.0]; pos_raw.len()];
                        }
                        if col_raw.len() == pos_raw.len() {
                            tm.colors = col_raw.iter().map(|v| [v[0], v[1], v[2]]).collect();
                        }
                        if let Some(ia) = pr["indices"].as_u64() {
                            let idxs = read_indices(ia as usize);
                            for t in idxs.chunks_exact(3) {
                                if (t[0] as usize) < tm.positions.len() && (t[1] as usize) < tm.positions.len() && (t[2] as usize) < tm.positions.len() {
                                    tm.indices.push([t[0], t[1], t[2]]);
                                }
                            }
                        } else {
                            for i in (0..tm.positions.len()).step_by(3) {
                                if i + 2 < tm.positions.len() { tm.indices.push([i as u32, (i+1) as u32, (i+2) as u32]); }
                            }
                        }
                        if tm.normals.len() != tm.positions.len() {
                            tm.recompute_normals(true);
                        }
                        let mat_idx = pr["material"].as_u64().unwrap_or(0) as usize;
                        let mat_idx = mat_idx.min(scene.materials.len().saturating_sub(1));
                        if !tm.colors.is_empty() {
                            scene.materials[mat_idx].use_vertex_colors = true;
                        }
                        let id = scene.next_id; scene.next_id += 1;
                        let oname = if prims.len() > 1 { format!("{nname}_{pi}") } else { nname.to_string() };
                        scene.objects.push(crate::scene::ObjectNode {
                            id,
                            name: oname,
                            primitive: None,
                            custom_mesh: Some(tm),
                            location: Vec3::ZERO,
                            rotation: Vec3::ZERO,
                            scale: Vec3::ONE,
                            material_index: mat_idx,
                            modifiers: Vec::new(),
                            visible: true,
                            smooth: false,
                            keyframes: Vec::new(),
                        });
                    }
                }
            }
        }
        if let Some(ch) = node["children"].as_array() {
            for c in ch {
                if let Some(ci) = c.as_u64() { stack.push((ci as usize, world_m)); }
            }
        }
    }

    // Auto-frame daylight sun & camera onto imported GLB
    scene.world.preset = crate::scene::WorldPreset::DaylightSky;
    scene.world.strength = 0.85;
    scene.lights.push(crate::scene::Light {
        name: "Key Sun".into(),
        kind: crate::scene::LightKind::Sun,
        position: Vec3::new(10.0, -18.0, 22.0),
        direction: Vec3::new(-0.4, 0.7, -0.75).normalize(),
        color: [1.0, 0.96, 0.88],
        energy: 3.0,
        radius: 0.4,
        visible: true,
    });
    if bounds.min.x.is_finite() {
        let ctr = bounds.center();
        let sz = (bounds.max - bounds.min).max_elem().clamp(2.0, 60.0);
        scene.camera.target = ctr;
        scene.camera.location = ctr + Vec3::new(sz * 0.65, -sz * 1.15, sz * 0.45);
        scene.camera.fov_deg = 45.0;
    }
    Ok(scene)
}
