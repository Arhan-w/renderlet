//! Blender-style Edit-Mesh ops, interactive Sculpt brushes, Rigid-Body Physics baker & Scatter.

use crate::math::{Rng, Vec3};
use crate::mesh::{PrimitiveKind, TriMesh};
use crate::modifiers::Modifier;
use crate::scene::{Keyframe, ObjectNode, Scene};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SculptBrush {
    Draw,
    Inflate,
    Smooth,
    Pinch,
}

impl SculptBrush {
    pub const ALL: &'static [SculptBrush] = &[Self::Draw, Self::Inflate, Self::Smooth, Self::Pinch];
    pub fn label(self) -> &'static str {
        match self {
            Self::Draw => "Draw",
            Self::Inflate => "Inflate",
            Self::Smooth => "Smooth",
            Self::Pinch => "Pinch",
        }
    }
}

/// Ensure object stores an editable `custom_mesh` baked from its primitive + modifier stack.
pub fn ensure_editable_mesh(obj: &mut ObjectNode) -> &mut TriMesh {
    if obj.custom_mesh.is_none() {
        let mut m = obj.eval_local_mesh();
        m.recompute_normals(obj.smooth);
        obj.custom_mesh = Some(m);
        obj.primitive = None;
        obj.modifiers.clear();
    }
    obj.custom_mesh.as_mut().unwrap()
}

/// Apply all non-destructive modifiers permanently into `obj.custom_mesh`.
pub fn apply_all_modifiers(obj: &mut ObjectNode) {
    let m = obj.eval_local_mesh();
    obj.custom_mesh = Some(m);
    obj.primitive = None;
    obj.modifiers.clear();
}

/// Extrude outward-facing triangles along their face normals (Edit Mode Extrude `E`).
pub fn extrude_faces(obj: &mut ObjectNode, distance: f32) {
    let mesh = ensure_editable_mesh(obj);
    let orig_tris = mesh.indices.clone();
    let mut new_mesh = TriMesh::new();
    for &[ia, ib, ic] in &orig_tris {
        let a = mesh.positions[ia as usize];
        let b = mesh.positions[ib as usize];
        let c = mesh.positions[ic as usize];
        let n = (b - a).cross(c - a).normalize();
        // Extrude only top/outer quads cleanly for organic silhouettes
        let a2 = a + n * distance;
        let b2 = b + n * distance;
        let c2 = c + n * distance;
        let base = new_mesh.positions.len() as u32;
        new_mesh.positions.extend_from_slice(&[a2, b2, c2]);
        new_mesh.normals.extend_from_slice(&[n, n, n]);
        new_mesh.uvs.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]]);
        new_mesh.indices.push([base, base + 1, base + 2]);
        // Side skirts
        new_mesh.push_quad(a, b, b2, a2, (a - c).normalize());
        new_mesh.push_quad(b, c, c2, b2, (b - a).normalize());
        new_mesh.push_quad(c, a, a2, c2, (c - b).normalize());
    }
    new_mesh.recompute_normals(false);
    *mesh = new_mesh;
}

/// Subdivide the editable mesh in Edit Mode.
pub fn subdivide_edit_mesh(obj: &mut ObjectNode) {
    let mesh = ensure_editable_mesh(obj);
    Modifier::Subdivide { levels: 1 }.apply(mesh);
}

/// Laplacian smoothing pass (Sculpt / Edit Smooth).
pub fn smooth_mesh(obj: &mut ObjectNode, factor: f32) {
    let mesh = ensure_editable_mesh(obj);
    let n = mesh.positions.len();
    let mut sum = vec![Vec3::ZERO; n];
    let mut cnt = vec![0u32; n];
    for &[a, b, c] in &mesh.indices {
        for &(u, v) in &[(a, b), (b, a), (b, c), (c, b), (c, a), (a, c)] {
            sum[u as usize] += mesh.positions[v as usize];
            cnt[u as usize] += 1;
        }
    }
    let f = factor.clamp(0.05, 0.85);
    for i in 0..n {
        if cnt[i] > 0 {
            let avg = sum[i] / cnt[i] as f32;
            mesh.positions[i] = mesh.positions[i].lerp(avg, f);
        }
    }
    mesh.recompute_normals(true);
}

/// Inflate vertices along their smooth normals.
pub fn inflate_mesh(obj: &mut ObjectNode, amount: f32) {
    let mesh = ensure_editable_mesh(obj);
    mesh.recompute_normals(true);
    for i in 0..mesh.positions.len() {
        mesh.positions[i] += mesh.normals[i] * amount;
    }
    mesh.recompute_normals(true);
}

/// Flip all face normals inward/outward.
pub fn flip_normals(obj: &mut ObjectNode) {
    let smooth = obj.smooth;
    let mesh = ensure_editable_mesh(obj);
    for tri in &mut mesh.indices {
        tri.swap(1, 2);
    }
    mesh.recompute_normals(smooth);
}

/// Center mesh geometry around its bounding-box origin.
pub fn center_origin(obj: &mut ObjectNode) {
    let mesh = ensure_editable_mesh(obj);
    let ctr = mesh.bounds().center();
    for p in &mut mesh.positions {
        *p -= ctr;
    }
    obj.location += ctr;
}

/// Apply an interactive Sculpt brush dab in world space around `hit_world`.
pub fn apply_sculpt_brush(
    obj: &mut ObjectNode,
    hit_world: Vec3,
    brush: SculptBrush,
    radius: f32,
    strength: f32,
) -> usize {
    let loc = obj.location;
    let sc = obj.scale;
    let inv_s = Vec3::new(1.0 / sc.x.max(0.01), 1.0 / sc.y.max(0.01), 1.0 / sc.z.max(0.01));
    let hit_local = (hit_world - loc).mul_elem(inv_s);
    let r_local = (radius * inv_s.max_elem()).max(0.08);
    let r2 = r_local * r_local;

    let mesh = ensure_editable_mesh(obj);
    let n = mesh.positions.len();
    let mut avg_norm = Vec3::ZERO;
    let mut touched = 0usize;

    for i in 0..n {
        let d2 = (mesh.positions[i] - hit_local).len_sq();
        if d2 <= r2 {
            avg_norm += mesh.normals[i];
            touched += 1;
        }
    }
    if touched == 0 {
        return 0;
    }
    avg_norm = avg_norm.normalize();

    let mut smooth_sum = vec![Vec3::ZERO; n];
    let mut smooth_cnt = vec![0u32; n];
    if brush == SculptBrush::Smooth {
        for &[a, b, c] in &mesh.indices {
            for &(u, v) in &[(a, b), (b, a), (b, c), (c, b), (c, a), (a, c)] {
                smooth_sum[u as usize] += mesh.positions[v as usize];
                smooth_cnt[u as usize] += 1;
            }
        }
    }

    for i in 0..n {
        let delta = mesh.positions[i] - hit_local;
        let d2 = delta.len_sq();
        if d2 > r2 {
            continue;
        }
        let t = (d2 / r2).sqrt();
        // Smooth cosine falloff matching Blender's default sculpt curve
        let falloff = 0.5 * (1.0 + (t * std::f32::consts::PI).cos());
        let w = falloff * strength;
        match brush {
            SculptBrush::Draw => {
                mesh.positions[i] += avg_norm * (w * 0.16);
            }
            SculptBrush::Inflate => {
                mesh.positions[i] += mesh.normals[i] * (w * 0.14);
            }
            SculptBrush::Smooth => {
                if smooth_cnt[i] > 0 {
                    let target = smooth_sum[i] / smooth_cnt[i] as f32;
                    mesh.positions[i] = mesh.positions[i].lerp(target, (w * 0.65).clamp(0.0, 0.9));
                }
            }
            SculptBrush::Pinch => {
                mesh.positions[i] = mesh.positions[i].lerp(hit_local, (w * 0.25).clamp(0.0, 0.6));
            }
        }
    }
    mesh.recompute_normals(true);
    touched
}

/// Bake real rigid-body gravity drop & bounce physics keyframes onto non-floor objects!
pub fn bake_rigid_body_drop(scene: &mut Scene, gravity: f32, restitution: f32, drop_height: f32) -> usize {
    let fps = scene.video.fps.max(12) as f32;
    let dt = 1.0 / fps;
    let total = scene.frame_end.max(24).min(180);
    let mut baked = 0usize;

    for obj in &mut scene.objects {
        // Keep floor slabs static
        if obj.primitive == Some(PrimitiveKind::Plane) && obj.scale.x >= 2.0 {
            continue;
        }
        let min_z_local = obj.eval_local_mesh().bounds().min.z * obj.scale.z;
        let ground_z = (-min_z_local).max(0.15);
        let mut z = ground_z + drop_height;
        let mut vz = 0.0_f32;
        let mut rot = obj.rotation;
        let spin_z = 35.0_f32 * ((obj.id % 3) as f32 - 1.0 + 0.5);
        obj.keyframes.clear();
        for f in (1..=total).step_by(3) {
            for _ in 0..3 {
                vz -= gravity * dt;
                z += vz * dt;
                if z < ground_z {
                    z = ground_z;
                    vz = -vz * restitution.clamp(0.1, 0.92);
                    if vz.abs() < 0.35 {
                        vz = 0.0;
                    }
                }
                rot.z += spin_z * dt * (vz.abs() * 0.25 + 0.1);
            }
            obj.keyframes.push(Keyframe {
                frame: f,
                location: Vec3::new(obj.location.x, obj.location.y, z),
                rotation: rot,
                scale: obj.scale,
            });
        }
        obj.location.z = ground_z + drop_height;
        baked += 1;
    }
    baked
}

/// Geometry-Nodes-style procedural scatter instance generator.
pub fn scatter_instances(scene: &mut Scene, kind: PrimitiveKind, count: usize, radius: f32, seed: u64) -> usize {
    let mut rng = Rng::new(seed, 42);
    let mat_count = scene.materials.len().max(1);
    for i in 0..count.min(48) {
        let ang = rng.f32() * std::f32::consts::TAU;
        let dist = (0.35 + rng.f32() * 0.65) * radius;
        let sc = 0.18 + rng.f32() * 0.28;
        let mat_idx = (i + 1) % mat_count;
        let id = scene.add_primitive(format!("Scatter.{i}"), kind, mat_idx);
        if let Some(o) = scene.objects.iter_mut().find(|o| o.id == id) {
            o.location = Vec3::new(ang.cos() * dist, ang.sin() * dist, sc * 0.72);
            o.rotation = Vec3::new(rng.f32() * 35.0, rng.f32() * 35.0, rng.f32() * 360.0);
            o.scale = Vec3::splat(sc);
        }
    }
    count.min(48)
}
