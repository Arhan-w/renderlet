//! Triangle mesh representation, clean primitives, normals, and topology helpers.

use crate::math::{Aabb, Mat4, Vec3, PI, TAU};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrimitiveKind {
    Cube,
    UvSphere,
    Icosphere,
    Cylinder,
    Cone,
    Torus,
    Plane,
    Arch,
    Vase,
    Helix,
    Diamond,
    Ring,
}

impl PrimitiveKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cube => "Cube",
            Self::UvSphere => "UV Sphere",
            Self::Icosphere => "Icosphere",
            Self::Cylinder => "Cylinder",
            Self::Cone => "Cone",
            Self::Torus => "Torus",
            Self::Plane => "Plane",
            Self::Arch => "Roman Arch",
            Self::Vase => "Ceramic Vase",
            Self::Helix => "Helix Coil",
            Self::Diamond => "Gem Diamond",
            Self::Ring => "Bevel Ring",
        }
    }
    pub const ALL: &'static [PrimitiveKind] = &[
        Self::Cube, Self::UvSphere, Self::Icosphere, Self::Cylinder, Self::Cone,
        Self::Torus, Self::Plane, Self::Arch, Self::Vase, Self::Helix,
        Self::Diamond, Self::Ring,
    ];
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TriMesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<[u32; 3]>,
    /// Optional per-vertex linear RGB color (e.g., glTF COLOR_0 for Roblox Creator Store models).
    #[serde(default)]
    pub colors: Vec<[f32; 3]>,
}

impl TriMesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tri_count(&self) -> usize {
        self.indices.len()
    }

    pub fn vert_count(&self) -> usize {
        self.positions.len()
    }

    pub fn bounds(&self) -> Aabb {
        let mut b = Aabb::EMPTY;
        for &p in &self.positions {
            b.grow(p);
        }
        b
    }

    pub fn recompute_normals(&mut self, smooth: bool) {
        if !smooth {
            let mut pos = Vec::with_capacity(self.indices.len() * 3);
            let mut norm = Vec::with_capacity(self.indices.len() * 3);
            let mut uv = Vec::with_capacity(self.indices.len() * 3);
            let mut col = if self.colors.len() == self.positions.len() { Vec::with_capacity(self.indices.len() * 3) } else { Vec::new() };
            let mut idx = Vec::with_capacity(self.indices.len());
            for &[a, b, c] in &self.indices {
                let pa = self.positions[a as usize];
                let pb = self.positions[b as usize];
                let pc = self.positions[c as usize];
                let n = (pb - pa).cross(pc - pa).normalize();
                let base = pos.len() as u32;
                pos.extend_from_slice(&[pa, pb, pc]);
                norm.extend_from_slice(&[n, n, n]);
                uv.push(self.uvs.get(a as usize).copied().unwrap_or([0.0, 0.0]));
                uv.push(self.uvs.get(b as usize).copied().unwrap_or([1.0, 0.0]));
                uv.push(self.uvs.get(c as usize).copied().unwrap_or([0.5, 1.0]));
                if !col.is_empty() || self.colors.len() == self.positions.len() {
                    if let (Some(&ca), Some(&cb), Some(&cc)) = (self.colors.get(a as usize), self.colors.get(b as usize), self.colors.get(c as usize)) {
                        col.extend_from_slice(&[ca, cb, cc]);
                    }
                }
                idx.push([base, base + 1, base + 2]);
            }
            self.positions = pos;
            self.normals = norm;
            self.uvs = uv;
            self.colors = col;
            self.indices = idx;
            return;
        }

        self.normals.clear();
        self.normals.resize(self.positions.len(), Vec3::ZERO);
        for &[a, b, c] in &self.indices {
            let pa = self.positions[a as usize];
            let pb = self.positions[b as usize];
            let pc = self.positions[c as usize];
            let wn = (pb - pa).cross(pc - pa);
            self.normals[a as usize] += wn;
            self.normals[b as usize] += wn;
            self.normals[c as usize] += wn;
        }
        for n in &mut self.normals {
            *n = n.normalize();
        }
        if self.uvs.len() != self.positions.len() {
            self.uvs.resize(self.positions.len(), [0.0, 0.0]);
        }
    }

    pub fn transformed(&self, m: &Mat4) -> Self {
        let mut out = self.clone();
        for p in &mut out.positions {
            *p = m.transform_point(*p);
        }
        for n in &mut out.normals {
            *n = m.transform_normal(*n);
        }
        out
    }

    pub fn merge(&mut self, other: &TriMesh) {
        let offset = self.positions.len() as u32;
        let had_colors = !self.colors.is_empty() || !other.colors.is_empty();
        if had_colors && self.colors.len() < self.positions.len() {
            self.colors.resize(self.positions.len(), [1.0, 1.0, 1.0]);
        }
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        if had_colors {
            if other.colors.len() == other.positions.len() {
                self.colors.extend_from_slice(&other.colors);
            } else {
                self.colors.extend(std::iter::repeat([1.0, 1.0, 1.0]).take(other.positions.len()));
            }
        }
        for &[a, b, c] in &other.indices {
            self.indices.push([a + offset, b + offset, c + offset]);
        }
    }

    pub fn push_quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: Vec3) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&[a, b, c, d]);
        self.normals.extend_from_slice(&[n, n, n, n]);
        self.uvs.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        self.indices.push([base, base + 1, base + 2]);
        self.indices.push([base, base + 2, base + 3]);
    }

    /// Generate clean primitive mesh (Z-up, matching Blender coordinate convention!).
    pub fn from_primitive(kind: PrimitiveKind) -> Self {
        match kind {
            PrimitiveKind::Cube => Self::cube(1.0),
            PrimitiveKind::UvSphere => Self::uv_sphere(0.65, 36, 20),
            PrimitiveKind::Icosphere => Self::icosphere(0.65, 2),
            PrimitiveKind::Cylinder => Self::cylinder(0.5, 0.5, 1.2, 32),
            PrimitiveKind::Cone => Self::cylinder(0.55, 0.0, 1.2, 32),
            PrimitiveKind::Torus => Self::torus(0.55, 0.22, 40, 20),
            PrimitiveKind::Plane => Self::plane(6.0, 1),
            PrimitiveKind::Arch => Self::arch(0.85, 0.22, 0.42, 24),
            PrimitiveKind::Vase => Self::vase(36),
            PrimitiveKind::Helix => Self::helix(0.45, 0.09, 2.5, 1.4, 96, 12),
            PrimitiveKind::Diamond => Self::diamond(0.58, 0.78),
            PrimitiveKind::Ring => Self::torus(0.72, 0.065, 56, 14),
        }
    }

    pub fn diamond(radius: f32, height: f32) -> Self {
        let mut m = Self::new();
        let top = Vec3::new(0.0, 0.0, height * 0.62);
        let bot = Vec3::new(0.0, 0.0, -height * 0.78);
        let table_z = height * 0.42;
        let girdle_z = height * 0.14;
        let segs = 10usize;
        let push_tri = |mesh: &mut TriMesh, a: Vec3, b: Vec3, c: Vec3| {
            let n = (b - a).cross(c - a).normalize();
            let base = mesh.positions.len() as u32;
            mesh.positions.extend_from_slice(&[a, b, c]);
            mesh.normals.extend_from_slice(&[n, n, n]);
            mesh.uvs.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]]);
            mesh.indices.push([base, base + 1, base + 2]);
        };
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * TAU;
            let a1 = (i + 1) as f32 / segs as f32 * TAU;
            let t0 = Vec3::new(a0.cos() * radius * 0.56, a0.sin() * radius * 0.56, table_z);
            let t1 = Vec3::new(a1.cos() * radius * 0.56, a1.sin() * radius * 0.56, table_z);
            let g0 = Vec3::new(a0.cos() * radius, a0.sin() * radius, girdle_z);
            let g1 = Vec3::new(a1.cos() * radius, a1.sin() * radius, girdle_z);
            push_tri(&mut m, top, t0, t1);
            push_tri(&mut m, t0, g0, g1);
            push_tri(&mut m, t0, g1, t1);
            push_tri(&mut m, g0, bot, g1);
        }
        m
    }

    pub fn cube(half: f32) -> Self {
        let mut m = Self::new();
        let s = half;
        // 6 faces with flat outward normals (Z-up)
        m.push_quad(Vec3::new(-s, -s, s), Vec3::new(s, -s, s), Vec3::new(s, s, s), Vec3::new(-s, s, s), Vec3::Z);
        m.push_quad(Vec3::new(-s, s, -s), Vec3::new(s, s, -s), Vec3::new(s, -s, -s), Vec3::new(-s, -s, -s), -Vec3::Z);
        m.push_quad(Vec3::new(s, -s, -s), Vec3::new(s, s, -s), Vec3::new(s, s, s), Vec3::new(s, -s, s), Vec3::X);
        m.push_quad(Vec3::new(-s, s, -s), Vec3::new(-s, -s, -s), Vec3::new(-s, -s, s), Vec3::new(-s, s, s), -Vec3::X);
        m.push_quad(Vec3::new(s, s, -s), Vec3::new(-s, s, -s), Vec3::new(-s, s, s), Vec3::new(s, s, s), Vec3::Y);
        m.push_quad(Vec3::new(-s, -s, -s), Vec3::new(s, -s, -s), Vec3::new(s, -s, s), Vec3::new(-s, -s, s), -Vec3::Y);
        m
    }

    pub fn plane(half: f32, divs: usize) -> Self {
        let mut m = Self::new();
        let n = divs.max(1);
        for iy in 0..=n {
            for ix in 0..=n {
                let u = ix as f32 / n as f32;
                let v = iy as f32 / n as f32;
                m.positions.push(Vec3::new((u * 2.0 - 1.0) * half, (v * 2.0 - 1.0) * half, 0.0));
                m.normals.push(Vec3::Z);
                m.uvs.push([u, v]);
            }
        }
        let stride = (n + 1) as u32;
        for iy in 0..n as u32 {
            for ix in 0..n as u32 {
                let a = iy * stride + ix;
                let b = a + 1;
                let c = a + stride + 1;
                let d = a + stride;
                m.indices.push([a, b, c]);
                m.indices.push([a, c, d]);
            }
        }
        m
    }

    pub fn uv_sphere(r: f32, segs: usize, rings: usize) -> Self {
        let mut m = Self::new();
        for ir in 0..=rings {
            let v = ir as f32 / rings as f32;
            let phi = v * PI;
            let (sp, cp) = phi.sin_cos();
            for is in 0..=segs {
                let u = is as f32 / segs as f32;
                let theta = u * TAU;
                let (st, ct) = theta.sin_cos();
                let n = Vec3::new(sp * ct, sp * st, cp);
                m.positions.push(n * r);
                m.normals.push(n);
                m.uvs.push([u, v]);
            }
        }
        let stride = (segs + 1) as u32;
        for ir in 0..rings as u32 {
            for is in 0..segs as u32 {
                let a = ir * stride + is;
                let b = a + stride;
                let c = b + 1;
                let d = a + 1;
                if ir > 0 { m.indices.push([a, b, d]); }
                if ir + 1 < rings as u32 { m.indices.push([d, b, c]); }
            }
        }
        m
    }

    pub fn icosphere(r: f32, subdiv: u32) -> Self {
        let t = (1.0 + 5.0_f32.sqrt()) * 0.5;
        let mut verts = vec![
            Vec3::new(-1.0,  t, 0.0), Vec3::new( 1.0,  t, 0.0),
            Vec3::new(-1.0, -t, 0.0), Vec3::new( 1.0, -t, 0.0),
            Vec3::new(0.0, -1.0,  t), Vec3::new(0.0,  1.0,  t),
            Vec3::new(0.0, -1.0, -t), Vec3::new(0.0,  1.0, -t),
            Vec3::new( t, 0.0, -1.0), Vec3::new( t, 0.0,  1.0),
            Vec3::new(-t, 0.0, -1.0), Vec3::new(-t, 0.0,  1.0),
        ];
        for v in &mut verts { *v = v.normalize(); }
        let mut tris = vec![
            [0,11,5],[0,5,1],[0,1,7],[0,7,10],[0,10,11],
            [1,5,9],[5,11,4],[11,10,2],[10,7,6],[7,1,8],
            [3,9,4],[3,4,2],[3,2,6],[3,6,8],[3,8,9],
            [4,9,5],[2,4,11],[6,2,10],[8,6,7],[9,8,1],
        ];
        for _ in 0..subdiv.min(4) {
            let mut cache: HashMap<(u32, u32), u32> = HashMap::new();
            let mut next = Vec::with_capacity(tris.len() * 4);
            let mut mid = |a: u32, b: u32| -> u32 {
                let key = if a < b { (a, b) } else { (b, a) };
                if let Some(&idx) = cache.get(&key) { return idx; }
                let m = (verts[a as usize] + verts[b as usize]).normalize();
                let idx = verts.len() as u32;
                verts.push(m);
                cache.insert(key, idx);
                idx
            };
            for [a, b, c] in tris {
                let ab = mid(a, b);
                let bc = mid(b, c);
                let ca = mid(c, a);
                next.push([a, ab, ca]);
                next.push([b, bc, ab]);
                next.push([c, ca, bc]);
                next.push([ab, bc, ca]);
            }
            tris = next;
        }
        let uvs = verts.iter().map(|v| [v.x.atan2(v.y) / TAU + 0.5, v.z.acos() / PI]).collect();
        let normals = verts.clone();
        let positions = verts.into_iter().map(|v| v * r).collect();
        Self { positions, normals, uvs, indices: tris, colors: Vec::new() }
    }

    pub fn cylinder(r_bot: f32, r_top: f32, height: f32, segs: usize) -> Self {
        let mut m = Self::new();
        let hz = height * 0.5;
        let slope = (r_bot - r_top) / height.max(1e-4);
        // Side wall
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let (s, c) = (u * TAU).sin_cos();
            let n = Vec3::new(c, s, slope).normalize();
            m.positions.push(Vec3::new(c * r_bot, s * r_bot, -hz));
            m.normals.push(n);
            m.uvs.push([u, 0.0]);
            m.positions.push(Vec3::new(c * r_top, s * r_top, hz));
            m.normals.push(n);
            m.uvs.push([u, 1.0]);
        }
        for i in 0..segs as u32 {
            let a = i * 2;
            m.indices.push([a, a + 2, a + 3]);
            m.indices.push([a, a + 3, a + 1]);
        }
        // Bottom cap
        if r_bot > 1e-4 {
            let ctr = m.positions.len() as u32;
            m.positions.push(Vec3::new(0.0, 0.0, -hz));
            m.normals.push(-Vec3::Z);
            m.uvs.push([0.5, 0.5]);
            for i in 0..=segs {
                let (s, c) = (i as f32 / segs as f32 * TAU).sin_cos();
                m.positions.push(Vec3::new(c * r_bot, s * r_bot, -hz));
                m.normals.push(-Vec3::Z);
                m.uvs.push([c * 0.5 + 0.5, s * 0.5 + 0.5]);
            }
            for i in 0..segs as u32 {
                m.indices.push([ctr, ctr + 2 + i, ctr + 1 + i]);
            }
        }
        // Top cap
        if r_top > 1e-4 {
            let ctr = m.positions.len() as u32;
            m.positions.push(Vec3::new(0.0, 0.0, hz));
            m.normals.push(Vec3::Z);
            m.uvs.push([0.5, 0.5]);
            for i in 0..=segs {
                let (s, c) = (i as f32 / segs as f32 * TAU).sin_cos();
                m.positions.push(Vec3::new(c * r_top, s * r_top, hz));
                m.normals.push(Vec3::Z);
                m.uvs.push([c * 0.5 + 0.5, s * 0.5 + 0.5]);
            }
            for i in 0..segs as u32 {
                m.indices.push([ctr, ctr + 1 + i, ctr + 2 + i]);
            }
        }
        m
    }

    pub fn torus(major: f32, minor: f32, segs: usize, rings: usize) -> Self {
        let mut m = Self::new();
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let (su, cu) = (u * TAU).sin_cos();
            for j in 0..=rings {
                let v = j as f32 / rings as f32;
                let (sv, cv) = (v * TAU).sin_cos();
                let p = Vec3::new((major + minor * cv) * cu, (major + minor * cv) * su, minor * sv);
                let n = Vec3::new(cv * cu, cv * su, sv).normalize();
                m.positions.push(p);
                m.normals.push(n);
                m.uvs.push([u, v]);
            }
        }
        let stride = (rings + 1) as u32;
        for i in 0..segs as u32 {
            for j in 0..rings as u32 {
                let a = i * stride + j;
                let b = a + stride;
                let c = b + 1;
                let d = a + 1;
                m.indices.push([a, b, c]);
                m.indices.push([a, c, d]);
            }
        }
        m
    }

    pub fn revolve(profile: &[(f32, f32)], segs: usize) -> Self {
        let mut m = Self::new();
        let rows = profile.len();
        for (ir, &(r, z)) in profile.iter().enumerate() {
            let v = ir as f32 / (rows - 1).max(1) as f32;
            for is in 0..=segs {
                let u = is as f32 / segs as f32;
                let (s, c) = (u * TAU).sin_cos();
                m.positions.push(Vec3::new(c * r, s * r, z));
                m.normals.push(Vec3::new(c, s, 0.0));
                m.uvs.push([u, v]);
            }
        }
        let stride = (segs + 1) as u32;
        for ir in 0..(rows - 1) as u32 {
            for is in 0..segs as u32 {
                let a = ir * stride + is;
                let b = a + stride;
                let c = b + 1;
                let d = a + 1;
                m.indices.push([a, d, c]);
                m.indices.push([a, c, b]);
            }
        }
        m.recompute_normals(true);
        m
    }

    pub fn vase(segs: usize) -> Self {
        let profile = vec![
            (0.01, -0.65), (0.30, -0.65), (0.36, -0.60), (0.40, -0.52),
            (0.46, -0.40), (0.53, -0.27), (0.59, -0.14), (0.61,  0.00),
            (0.58,  0.14), (0.50,  0.26), (0.40,  0.37), (0.31,  0.47),
            (0.27,  0.56), (0.31,  0.63), (0.37,  0.68), (0.33,  0.70),
            (0.27,  0.66), (0.24,  0.56), (0.32,  0.38), (0.46,  0.14),
            (0.01, -0.56),
        ];
        Self::revolve(&profile, segs.max(48))
    }

    pub fn arch(radius: f32, thick: f32, depth: f32, segs: usize) -> Self {
        let mut m = Self::new();
        let hd = depth * 0.5;
        let ri = (radius - thick).max(0.05);
        for i in 0..segs {
            let a0 = PI * i as f32 / segs as f32;
            let a1 = PI * (i + 1) as f32 / segs as f32;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let o0f = Vec3::new(c0 * radius, hd, s0 * radius);
            let o1f = Vec3::new(c1 * radius, hd, s1 * radius);
            let i0f = Vec3::new(c0 * ri, hd, s0 * ri);
            let i1f = Vec3::new(c1 * ri, hd, s1 * ri);
            let o0b = Vec3::new(c0 * radius, -hd, s0 * radius);
            let o1b = Vec3::new(c1 * radius, -hd, s1 * radius);
            let i0b = Vec3::new(c0 * ri, -hd, s0 * ri);
            let i1b = Vec3::new(c1 * ri, -hd, s1 * ri);
            m.push_quad(i0f, o0f, o1f, i1f, Vec3::Y);
            m.push_quad(o0b, i0b, i1b, o1b, -Vec3::Y);
            let no = Vec3::new((c0 + c1) * 0.5, 0.0, (s0 + s1) * 0.5).normalize();
            m.push_quad(o0f, o0b, o1b, o1f, no);
            m.push_quad(i0b, i0f, i1f, i1b, -no);
        }
        m.recompute_normals(false);
        m
    }

    pub fn helix(major: f32, minor: f32, turns: f32, height: f32, steps: usize, ring: usize) -> Self {
        let mut m = Self::new();
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let ang = u * turns * TAU;
            let ctr = Vec3::new(ang.cos() * major, ang.sin() * major, (u - 0.5) * height);
            let n_out = Vec3::new(ang.cos(), ang.sin(), 0.0);
            for j in 0..=ring {
                let v = j as f32 / ring as f32;
                let (sv, cv) = (v * TAU).sin_cos();
                let n = (n_out * cv + Vec3::Z * sv).normalize();
                m.positions.push(ctr + n * minor);
                m.normals.push(n);
                m.uvs.push([u * turns, v]);
            }
        }
        let stride = (ring + 1) as u32;
        for i in 0..steps as u32 {
            for j in 0..ring as u32 {
                let a = i * stride + j;
                let b = a + stride;
                let c = b + 1;
                let d = a + 1;
                m.indices.push([a, b, c]);
                m.indices.push([a, c, d]);
            }
        }
        // Solid endcaps so helix ends look like machined metal rods
        for (idx, flip) in [(0usize, true), (steps, false)] {
            let u = idx as f32 / steps as f32;
            let ang = u * turns * TAU;
            let ctr = Vec3::new(ang.cos() * major, ang.sin() * major, (u - 0.5) * height);
            let tangent = Vec3::new(-ang.sin(), ang.cos(), 0.25).normalize();
            let cap_n = if flip { -tangent } else { tangent };
            let c_idx = m.positions.len() as u32;
            m.positions.push(ctr);
            m.normals.push(cap_n);
            m.uvs.push([0.5, 0.5]);
            let base = (idx * (ring + 1)) as u32;
            for j in 0..ring as u32 {
                if flip {
                    m.indices.push([c_idx, base + j + 1, base + j]);
                } else {
                    m.indices.push([c_idx, base + j, base + j + 1]);
                }
            }
        }
        m
    }
}
