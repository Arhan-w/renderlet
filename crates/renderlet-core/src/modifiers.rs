//! Non-destructive Blender-style Modifier Stack applied on evaluated mesh geometry.

use crate::math::{noise3, Mat4, Vec3};
use crate::mesh::TriMesh;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Modifier {
    Subdivide { levels: u32 },
    Mirror { axis: u8 }, // 0=X, 1=Y, 2=Z
    Array { count: u32, offset: Vec3 },
    Displace { strength: f32, scale: f32 },
    Twist { angle_deg: f32 },
    Solidify { thickness: f32 },
    Taper { amount: f32 },
    Wave { amp: f32, freq: f32 },
    SmoothNormals { smooth: bool },
}

impl Modifier {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Subdivide { .. } => "Subdivision Surface",
            Self::Mirror { .. } => "Mirror",
            Self::Array { .. } => "Array",
            Self::Displace { .. } => "Displace",
            Self::Twist { .. } => "Simple Deform (Twist)",
            Self::Solidify { .. } => "Solidify",
            Self::Taper { .. } => "Simple Deform (Taper)",
            Self::Wave { .. } => "Wave Ripple",
            Self::SmoothNormals { .. } => "Shade Smooth / Flat",
        }
    }

    pub fn apply(&self, mesh: &mut TriMesh) {
        match *self {
            Self::Subdivide { levels } => {
                for _ in 0..levels.min(3) {
                    subdivide_midpoint(mesh);
                }
            }
            Self::Mirror { axis } => {
                let mut dup = mesh.clone();
                for p in &mut dup.positions {
                    match axis {
                        0 => p.x = -p.x,
                        1 => p.y = -p.y,
                        _ => p.z = -p.z,
                    }
                }
                for n in &mut dup.normals {
                    match axis {
                        0 => n.x = -n.x,
                        1 => n.y = -n.y,
                        _ => n.z = -n.z,
                    }
                }
                for tri in &mut dup.indices {
                    tri.swap(1, 2);
                }
                mesh.merge(&dup);
            }
            Self::Array { count, offset } => {
                let base = mesh.clone();
                for i in 1..count.min(32) {
                    let t = Mat4::from_trs(offset * i as f32, Vec3::ZERO, Vec3::ONE);
                    mesh.merge(&base.transformed(&t));
                }
            }
            Self::Displace { strength, scale } => {
                for i in 0..mesh.positions.len() {
                    let p = mesh.positions[i];
                    let n = mesh.normals.get(i).copied().unwrap_or(Vec3::Z);
                    let d = (noise3(p * scale) * 2.0 - 1.0) * strength;
                    mesh.positions[i] = p + n * d;
                }
                mesh.recompute_normals(true);
            }
            Self::Twist { angle_deg } => {
                let b = mesh.bounds();
                let hz = b.size().z.max(1e-4);
                let z0 = b.min.z;
                for p in &mut mesh.positions {
                    let t = (p.z - z0) / hz;
                    let a = (angle_deg * t).to_radians();
                    let (s, c) = a.sin_cos();
                    let (x, y) = (p.x * c - p.y * s, p.x * s + p.y * c);
                    p.x = x;
                    p.y = y;
                }
                mesh.recompute_normals(true);
            }
            Self::Solidify { thickness } => {
                let mut inner = mesh.clone();
                for i in 0..inner.positions.len() {
                    let n = inner.normals.get(i).copied().unwrap_or(Vec3::Z);
                    inner.positions[i] -= n * thickness;
                    if let Some(nn) = inner.normals.get_mut(i) {
                        *nn = -*nn;
                    }
                }
                for tri in &mut inner.indices {
                    tri.swap(1, 2);
                }
                mesh.merge(&inner);
            }
            Self::Taper { amount } => {
                let b = mesh.bounds();
                let hz = b.size().z.max(1e-4);
                let z0 = b.min.z;
                for p in &mut mesh.positions {
                    let t = ((p.z - z0) / hz).clamp(0.0, 1.0);
                    let s = (1.0 - amount * t).max(0.08);
                    p.x *= s;
                    p.y *= s;
                }
                mesh.recompute_normals(true);
            }
            Self::Wave { amp, freq } => {
                for p in &mut mesh.positions {
                    let r = (p.x * p.x + p.y * p.y).sqrt();
                    p.z += (r * freq).sin() * amp;
                }
                mesh.recompute_normals(true);
            }
            Self::SmoothNormals { smooth } => {
                mesh.recompute_normals(smooth);
            }
        }
    }
}

fn subdivide_midpoint(mesh: &mut TriMesh) {
    let mut cache: HashMap<(u32, u32), u32> = HashMap::new();
    let mut new_indices = Vec::with_capacity(mesh.indices.len() * 4);
    let mut get_mid = |a: u32, b: u32, pos: &mut Vec<Vec3>, norm: &mut Vec<Vec3>, uvs: &mut Vec<[f32; 2]>| -> u32 {
        let key = if a < b { (a, b) } else { (b, a) };
        if let Some(&idx) = cache.get(&key) {
            return idx;
        }
        let pm = (pos[a as usize] + pos[b as usize]) * 0.5;
        let nm = (norm[a as usize] + norm[b as usize]).normalize();
        let ua = uvs.get(a as usize).copied().unwrap_or([0.0, 0.0]);
        let ub = uvs.get(b as usize).copied().unwrap_or([0.0, 0.0]);
        let idx = pos.len() as u32;
        pos.push(pm);
        norm.push(nm);
        uvs.push([(ua[0] + ub[0]) * 0.5, (ua[1] + ub[1]) * 0.5]);
        cache.insert(key, idx);
        idx
    };

    for &[a, b, c] in &mesh.indices {
        let ab = get_mid(a, b, &mut mesh.positions, &mut mesh.normals, &mut mesh.uvs);
        let bc = get_mid(b, c, &mut mesh.positions, &mut mesh.normals, &mut mesh.uvs);
        let ca = get_mid(c, a, &mut mesh.positions, &mut mesh.normals, &mut mesh.uvs);
        new_indices.push([a, ab, ca]);
        new_indices.push([b, bc, ab]);
        new_indices.push([c, ca, bc]);
        new_indices.push([ab, bc, ca]);
    }
    mesh.indices = new_indices;
    // Gentle Laplacian vertex smoothing pass to approximate Catmull-Clark curvature
    let mut sum = vec![Vec3::ZERO; mesh.positions.len()];
    let mut cnt = vec![0u32; mesh.positions.len()];
    for &[a, b, c] in &mesh.indices {
        for &(u, v) in &[(a, b), (b, a), (b, c), (c, b), (c, a), (a, c)] {
            sum[u as usize] += mesh.positions[v as usize];
            cnt[u as usize] += 1;
        }
    }
    for i in 0..mesh.positions.len() {
        if cnt[i] > 0 {
            let avg = sum[i] / cnt[i] as f32;
            mesh.positions[i] = mesh.positions[i].lerp(avg, 0.35);
        }
    }
    mesh.recompute_normals(true);
}
