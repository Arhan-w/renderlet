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
    writeln!(f, "# Exported by renderlet v1.0.0").map_err(|e| e.to_string())?;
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
    let tag = b"renderlet v1.0.0 binary STL";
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
pub fn export_glb(path: &Path, scene: &Scene) -> Result<(), String> {
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views = Vec::new();
    let mut accessors = Vec::new();
    let mut meshes_json = Vec::new();
    let mut nodes_json = Vec::new();
    let mut materials_json = Vec::new();

    for mat in &scene.materials {
        materials_json.push(serde_json::json!({
            "name": mat.name,
            "pbrMetallicRoughness": {
                "baseColorFactor": [mat.base_color[0], mat.base_color[1], mat.base_color[2], 1.0],
                "metallicFactor": mat.metallic,
                "roughnessFactor": mat.roughness,
            },
            "emissiveFactor": [
                (mat.emission[0] * mat.emission_strength).min(1.0),
                (mat.emission[1] * mat.emission_strength).min(1.0),
                (mat.emission[2] * mat.emission_strength).min(1.0),
            ],
        }));
    }

    let push_bytes = |bin: &mut Vec<u8>, bytes: &[u8]| -> (usize, usize) {
        while bin.len() % 4 != 0 { bin.push(0); }
        let offset = bin.len();
        bin.extend_from_slice(bytes);
        (offset, bytes.len())
    };

    for obj in &scene.objects {
        if !obj.visible { continue; }
        let mesh = obj.eval_world_mesh();
        if mesh.indices.is_empty() { continue; }
        // Convert Z-up (Blender) -> Y-up (glTF 2.0): (x, y, z) -> (x, z, -y)
        let mut min_p = [f32::INFINITY; 3];
        let mut max_p = [f32::NEG_INFINITY; 3];
        let mut pos_bytes = Vec::with_capacity(mesh.positions.len() * 12);
        let mut nrm_bytes = Vec::with_capacity(mesh.normals.len() * 12);
        for (i, p) in mesh.positions.iter().enumerate() {
            let gy = [p.x, p.z, -p.y];
            for k in 0..3 { min_p[k] = min_p[k].min(gy[k]); max_p[k] = max_p[k].max(gy[k]); pos_bytes.extend_from_slice(&gy[k].to_le_bytes()); }
            let n = mesh.normals.get(i).copied().unwrap_or(Vec3::Z);
            for v in [n.x, n.z, -n.y] { nrm_bytes.extend_from_slice(&v.to_le_bytes()); }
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

        let (io, il) = push_bytes(&mut bin, &idx_bytes);
        let bv_idx = buffer_views.len();
        buffer_views.push(serde_json::json!({"buffer":0,"byteOffset":io,"byteLength":il,"target":34963}));
        let acc_idx = accessors.len();
        accessors.push(serde_json::json!({"bufferView":bv_idx,"componentType":5125,"count":mesh.indices.len()*3,"type":"SCALAR"}));

        let mesh_idx = meshes_json.len();
        meshes_json.push(serde_json::json!({
            "name": obj.name,
            "primitives": [{
                "attributes": {"POSITION": acc_pos, "NORMAL": acc_nrm},
                "indices": acc_idx,
                "material": obj.material_index.min(materials_json.len().saturating_sub(1)),
            }]
        }));
        nodes_json.push(serde_json::json!({"name": obj.name, "mesh": mesh_idx}));
    }

    while bin.len() % 4 != 0 { bin.push(0); }
    let root_nodes: Vec<usize> = (0..nodes_json.len()).collect();
    let gltf = serde_json::json!({
        "asset": {"version": "2.0", "generator": "renderlet v1.0.0"},
        "scene": 0,
        "scenes": [{"nodes": root_nodes}],
        "nodes": nodes_json,
        "meshes": meshes_json,
        "materials": materials_json,
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [{"byteLength": bin.len()}],
    });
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
