//! Fast flat BVH acceleration structure with Möller–Trumbore ray-triangle intersection.

use crate::math::{Aabb, Ray, Vec3, EPS};
use crate::scene::Scene;

#[derive(Copy, Clone, Debug)]
pub struct Tri {
    pub v0: Vec3,
    pub e1: Vec3,
    pub e2: Vec3,
    pub n0: Vec3,
    pub n1: Vec3,
    pub n2: Vec3,
    pub uv0: [f32; 2],
    pub uv1: [f32; 2],
    pub uv2: [f32; 2],
    pub c0: [f32; 3],
    pub c1: [f32; 3],
    pub c2: [f32; 3],
    pub has_vcol: bool,
    pub mat_index: u32,
    pub obj_id: u32,
    pub centroid: Vec3,
    pub bbox: Aabb,
}

#[derive(Copy, Clone, Debug)]
pub struct Hit {
    pub t: f32,
    pub pos: Vec3,
    pub normal: Vec3,
    pub geom_normal: Vec3,
    pub uv: [f32; 2],
    pub vcol: [f32; 3],
    pub has_vcol: bool,
    pub mat_index: usize,
    pub obj_id: u32,
    pub front_face: bool,
}

struct BvhNode {
    bbox: Aabb,
    left_or_first: u32,
    count: u32, // >0 = leaf, 0 = inner (left = left_or_first, right = left_or_first + 1)
}

pub struct Bvh {
    pub tris: Vec<Tri>,
    nodes: Vec<BvhNode>,
}

impl Bvh {
    pub fn build_from_scene(scene: &Scene) -> Self {
        let mut tris = Vec::new();
        for obj in &scene.objects {
            if !obj.visible {
                continue;
            }
            let mesh = obj.eval_world_mesh();
            for &[ia, ib, ic] in &mesh.indices {
                let v0 = mesh.positions[ia as usize];
                let v1 = mesh.positions[ib as usize];
                let v2 = mesh.positions[ic as usize];
                let e1 = v1 - v0;
                let e2 = v2 - v0;
                if e1.cross(e2).len_sq() < 1e-12 {
                    continue;
                }
                let mut bbox = Aabb::EMPTY;
                bbox.grow(v0);
                bbox.grow(v1);
                bbox.grow(v2);
                let has_vcol = mesh.colors.len() == mesh.positions.len();
                tris.push(Tri {
                    v0,
                    e1,
                    e2,
                    n0: mesh.normals.get(ia as usize).copied().unwrap_or(Vec3::Z),
                    n1: mesh.normals.get(ib as usize).copied().unwrap_or(Vec3::Z),
                    n2: mesh.normals.get(ic as usize).copied().unwrap_or(Vec3::Z),
                    uv0: mesh.uvs.get(ia as usize).copied().unwrap_or([0.0, 0.0]),
                    uv1: mesh.uvs.get(ib as usize).copied().unwrap_or([0.0, 0.0]),
                    uv2: mesh.uvs.get(ic as usize).copied().unwrap_or([0.0, 0.0]),
                    c0: if has_vcol { mesh.colors[ia as usize] } else { [1.0, 1.0, 1.0] },
                    c1: if has_vcol { mesh.colors[ib as usize] } else { [1.0, 1.0, 1.0] },
                    c2: if has_vcol { mesh.colors[ic as usize] } else { [1.0, 1.0, 1.0] },
                    has_vcol,
                    mat_index: obj.material_index as u32,
                    obj_id: obj.id,
                    centroid: (v0 + v1 + v2) * (1.0 / 3.0),
                    bbox,
                });
            }
        }
        let mut bvh = Self { tris, nodes: Vec::new() };
        if !bvh.tris.is_empty() {
            let count = bvh.tris.len() as u32;
            bvh.nodes.push(BvhNode { bbox: Aabb::EMPTY, left_or_first: 0, count });
            bvh.subdivide(0);
        }
        bvh
    }

    fn subdivide(&mut self, node_idx: usize) {
        let first = self.nodes[node_idx].left_or_first as usize;
        let count = self.nodes[node_idx].count as usize;
        let mut bbox = Aabb::EMPTY;
        let mut cbox = Aabb::EMPTY;
        for tri in &self.tris[first..first + count] {
            bbox = bbox.union(&tri.bbox);
            cbox.grow(tri.centroid);
        }
        self.nodes[node_idx].bbox = bbox;
        if count <= 4 {
            return;
        }
        let axis = cbox.longest_axis();
        let split_pos = cbox.center().axis(axis);
        let mut i = first;
        let mut j = first + count - 1;
        while i <= j {
            if self.tris[i].centroid.axis(axis) < split_pos {
                i += 1;
            } else {
                self.tris.swap(i, j);
                if j == 0 { break; }
                j -= 1;
            }
        }
        let left_count = i - first;
        if left_count == 0 || left_count == count {
            // Fallback median split
            let mid = first + count / 2;
            self.tris[first..first + count].select_nth_unstable_by(count / 2, |a, b| {
                a.centroid.axis(axis).partial_cmp(&b.centroid.axis(axis)).unwrap_or(std::cmp::Ordering::Equal)
            });
            let left_idx = self.nodes.len() as u32;
            self.nodes.push(BvhNode { bbox: Aabb::EMPTY, left_or_first: first as u32, count: (mid - first) as u32 });
            self.nodes.push(BvhNode { bbox: Aabb::EMPTY, left_or_first: mid as u32, count: (first + count - mid) as u32 });
            self.nodes[node_idx].left_or_first = left_idx;
            self.nodes[node_idx].count = 0;
            self.subdivide(left_idx as usize);
            self.subdivide(left_idx as usize + 1);
            return;
        }
        let left_idx = self.nodes.len() as u32;
        self.nodes.push(BvhNode { bbox: Aabb::EMPTY, left_or_first: first as u32, count: left_count as u32 });
        self.nodes.push(BvhNode { bbox: Aabb::EMPTY, left_or_first: i as u32, count: (count - left_count) as u32 });
        self.nodes[node_idx].left_or_first = left_idx;
        self.nodes[node_idx].count = 0;
        self.subdivide(left_idx as usize);
        self.subdivide(left_idx as usize + 1);
    }

    pub fn intersect(&self, ray: &Ray, t_min: f32, mut t_max: f32) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut stack = [0u32; 64];
        let mut sp = 1usize;
        let mut best: Option<(f32, f32, f32, usize)> = None;

        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp] as usize];
            if !node.bbox.hit(ray, t_min, t_max) {
                continue;
            }
            if node.count > 0 {
                let start = node.left_or_first as usize;
                let end = start + node.count as usize;
                for ti in start..end {
                    let tri = &self.tris[ti];
                    let pvec = ray.dir.cross(tri.e2);
                    let det = tri.e1.dot(pvec);
                    if det.abs() < 1e-8 { continue; }
                    let inv_det = 1.0 / det;
                    let tvec = ray.origin - tri.v0;
                    let u = tvec.dot(pvec) * inv_det;
                    if !(0.0..=1.0).contains(&u) { continue; }
                    let qvec = tvec.cross(tri.e1);
                    let v = ray.dir.dot(qvec) * inv_det;
                    if v < 0.0 || u + v > 1.0 { continue; }
                    let t = tri.e2.dot(qvec) * inv_det;
                    if t > t_min && t < t_max {
                        t_max = t;
                        best = Some((t, u, v, ti));
                    }
                }
            } else if sp + 2 <= 64 {
                stack[sp] = node.left_or_first;
                stack[sp + 1] = node.left_or_first + 1;
                sp += 2;
            }
        }

        best.map(|(t, u, v, ti)| {
            let tri = &self.tris[ti];
            let w = 1.0 - u - v;
            let geom_n = tri.e1.cross(tri.e2).normalize();
            let mut n = (tri.n0 * w + tri.n1 * u + tri.n2 * v).normalize();
            if n.dot(geom_n) < 0.0 {
                n = -n;
            }
            let front_face = ray.dir.dot(geom_n) < 0.0;
            if !front_face {
                n = -n;
            }
            Hit {
                t,
                pos: ray.at(t),
                normal: n,
                geom_normal: if front_face { geom_n } else { -geom_n },
                uv: [
                    tri.uv0[0] * w + tri.uv1[0] * u + tri.uv2[0] * v,
                    tri.uv0[1] * w + tri.uv1[1] * u + tri.uv2[1] * v,
                ],
                vcol: [
                    tri.c0[0] * w + tri.c1[0] * u + tri.c2[0] * v,
                    tri.c0[1] * w + tri.c1[1] * u + tri.c2[1] * v,
                    tri.c0[2] * w + tri.c1[2] * u + tri.c2[2] * v,
                ],
                has_vcol: tri.has_vcol,
                mat_index: tri.mat_index as usize,
                obj_id: tri.obj_id,
                front_face,
            }
        })
    }

    #[inline]
    pub fn occluded(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> bool {
        let ray = Ray::new(origin, dir);
        self.intersect(&ray, EPS * 4.0, max_dist).is_some()
    }
}
