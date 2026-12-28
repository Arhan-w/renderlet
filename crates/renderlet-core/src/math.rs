//! Core linear algebra, ray/AABB primitives, transforms, and fast PCG32 RNG.

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

pub const EPS: f32 = 1e-5;
pub const PI: f32 = std::f32::consts::PI;
pub const TAU: f32 = std::f32::consts::TAU;

#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
    pub const ONE: Self = Self { x: 1.0, y: 1.0, z: 1.0 };
    pub const X: Self = Self { x: 1.0, y: 0.0, z: 0.0 };
    pub const Y: Self = Self { x: 0.0, y: 1.0, z: 0.0 };
    pub const Z: Self = Self { x: 0.0, y: 0.0, z: 1.0 };

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    #[inline]
    pub const fn splat(v: f32) -> Self {
        Self { x: v, y: v, z: v }
    }
    #[inline]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    #[inline]
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    #[inline]
    pub fn len_sq(self) -> f32 {
        self.dot(self)
    }
    #[inline]
    pub fn len(self) -> f32 {
        self.len_sq().sqrt()
    }
    #[inline]
    pub fn normalize(self) -> Self {
        let l = self.len();
        if l > 1e-8 { self * (1.0 / l) } else { Self::Z }
    }
    #[inline]
    pub fn min(self, o: Self) -> Self {
        Self::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    #[inline]
    pub fn max(self, o: Self) -> Self {
        Self::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
    #[inline]
    pub fn clamp(self, lo: f32, hi: f32) -> Self {
        Self::new(self.x.clamp(lo, hi), self.y.clamp(lo, hi), self.z.clamp(lo, hi))
    }
    #[inline]
    pub fn lerp(self, o: Self, t: f32) -> Self {
        self + (o - self) * t
    }
    #[inline]
    pub fn mul_elem(self, o: Self) -> Self {
        Self::new(self.x * o.x, self.y * o.y, self.z * o.z)
    }
    #[inline]
    pub fn max_elem(self) -> f32 {
        self.x.max(self.y).max(self.z)
    }
    #[inline]
    pub fn axis(self, a: usize) -> f32 {
        match a {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }
    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    #[inline]
    pub fn reflect(self, n: Self) -> Self {
        self - n * (2.0 * self.dot(n))
    }
    #[inline]
    pub fn refract(self, n: Self, eta: f32) -> Option<Self> {
        let cos_i = (-self.dot(n)).clamp(-1.0, 1.0);
        let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
        if sin2_t > 1.0 {
            return None;
        }
        let cos_t = (1.0 - sin2_t).sqrt();
        Some((self * eta + n * (eta * cos_i - cos_t)).normalize())
    }
    #[inline]
    pub fn basis(n: Self) -> (Self, Self) {
        let up = if n.z.abs() < 0.999 { Self::Z } else { Self::X };
        let t = up.cross(n).normalize();
        let b = n.cross(t).normalize();
        (t, b)
    }
    #[inline]
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
    #[inline]
    pub fn from_array(a: [f32; 3]) -> Self {
        Self::new(a[0], a[1], a[2])
    }
    #[inline]
    pub fn to_srgb_u8(self) -> [u8; 3] {
        fn enc(c: f32) -> u8 {
            let x = c.clamp(0.0, 1.0);
            let s = if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
            (s * 255.0 + 0.5).clamp(0.0, 255.0) as u8
        }
        [enc(self.x), enc(self.y), enc(self.z)]
    }
    /// Narkowicz ACES filmic tone-mapping curve (matching studio grading).
    #[inline]
    pub fn aces_filmic(self) -> Self {
        fn map(x: f32) -> f32 {
            let a = 2.51;
            let b = 0.03;
            let c = 2.43;
            let d = 0.59;
            let e = 0.14;
            ((x * (a * x + b)) / (x * (c * x + d) + e)).clamp(0.0, 1.0)
        }
        Self::new(map(self.x), map(self.y), map(self.z))
    }
}

impl Add for Vec3 { type Output = Self; #[inline] fn add(self, o: Self) -> Self { Self::new(self.x + o.x, self.y + o.y, self.z + o.z) } }
impl AddAssign for Vec3 { #[inline] fn add_assign(&mut self, o: Self) { self.x += o.x; self.y += o.y; self.z += o.z; } }
impl Sub for Vec3 { type Output = Self; #[inline] fn sub(self, o: Self) -> Self { Self::new(self.x - o.x, self.y - o.y, self.z - o.z) } }
impl SubAssign for Vec3 { #[inline] fn sub_assign(&mut self, o: Self) { self.x -= o.x; self.y -= o.y; self.z -= o.z; } }
impl Mul<f32> for Vec3 { type Output = Self; #[inline] fn mul(self, s: f32) -> Self { Self::new(self.x * s, self.y * s, self.z * s) } }
impl Div<f32> for Vec3 { type Output = Self; #[inline] fn div(self, s: f32) -> Self { Self::new(self.x / s, self.y / s, self.z / s) } }
impl Neg for Vec3 { type Output = Self; #[inline] fn neg(self) -> Self { Self::new(-self.x, -self.y, -self.z) } }

/// Compact 4x4 affine transform (column-major).
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mat4 {
    pub m: [f32; 16],
}

impl Mat4 {
    pub const IDENTITY: Self = Self {
        m: [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ],
    };

    pub fn from_trs(pos: Vec3, rot_deg: Vec3, scale: Vec3) -> Self {
        let (rx, ry, rz) = (rot_deg.x.to_radians(), rot_deg.y.to_radians(), rot_deg.z.to_radians());
        let (sx, cx) = rx.sin_cos();
        let (sy, cy) = ry.sin_cos();
        let (sz, cz) = rz.sin_cos();
        // Rz * Ry * Rx (Blender XYZ Euler order)
        let r00 = cz * cy;
        let r01 = cz * sy * sx - sz * cx;
        let r02 = cz * sy * cx + sz * sx;
        let r10 = sz * cy;
        let r11 = sz * sy * sx + cz * cx;
        let r12 = sz * sy * cx - cz * sx;
        let r20 = -sy;
        let r21 = cy * sx;
        let r22 = cy * cx;
        Self {
            m: [
                r00 * scale.x, r10 * scale.x, r20 * scale.x, 0.0,
                r01 * scale.y, r11 * scale.y, r21 * scale.y, 0.0,
                r02 * scale.z, r12 * scale.z, r22 * scale.z, 0.0,
                pos.x, pos.y, pos.z, 1.0,
            ],
        }
    }

    #[inline]
    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        let m = &self.m;
        Vec3::new(
            m[0] * p.x + m[4] * p.y + m[8] * p.z + m[12],
            m[1] * p.x + m[5] * p.y + m[9] * p.z + m[13],
            m[2] * p.x + m[6] * p.y + m[10] * p.z + m[14],
        )
    }

    #[inline]
    pub fn transform_normal(&self, n: Vec3) -> Vec3 {
        let m = &self.m;
        Vec3::new(
            m[0] * n.x + m[4] * n.y + m[8] * n.z,
            m[1] * n.x + m[5] * n.y + m[9] * n.z,
            m[2] * n.x + m[6] * n.y + m[10] * n.z,
        ).normalize()
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
    pub inv_dir: Vec3,
}

impl Ray {
    #[inline]
    pub fn new(origin: Vec3, dir: Vec3) -> Self {
        let d = dir.normalize();
        Self {
            origin,
            dir: d,
            inv_dir: Vec3::new(
                if d.x.abs() > 1e-8 { 1.0 / d.x } else { f32::INFINITY.copysign(d.x) },
                if d.y.abs() > 1e-8 { 1.0 / d.y } else { f32::INFINITY.copysign(d.y) },
                if d.z.abs() > 1e-8 { 1.0 / d.z } else { f32::INFINITY.copysign(d.z) },
            ),
        }
    }
    #[inline]
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub const EMPTY: Self = Self {
        min: Vec3::splat(f32::INFINITY),
        max: Vec3::splat(f32::NEG_INFINITY),
    };
    #[inline]
    pub fn grow(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }
    #[inline]
    pub fn union(&self, o: &Self) -> Self {
        Self { min: self.min.min(o.min), max: self.max.max(o.max) }
    }
    #[inline]
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
    #[inline]
    pub fn size(&self) -> Vec3 {
        (self.max - self.min).max(Vec3::ZERO)
    }
    #[inline]
    pub fn longest_axis(&self) -> usize {
        let s = self.size();
        if s.x >= s.y && s.x >= s.z { 0 } else if s.y >= s.z { 1 } else { 2 }
    }
    #[inline]
    pub fn hit(&self, r: &Ray, t_min: f32, t_max: f32) -> bool {
        let tx1 = (self.min.x - r.origin.x) * r.inv_dir.x;
        let tx2 = (self.max.x - r.origin.x) * r.inv_dir.x;
        let mut tmin = t_min.max(tx1.min(tx2));
        let mut tmax = t_max.min(tx1.max(tx2));

        let ty1 = (self.min.y - r.origin.y) * r.inv_dir.y;
        let ty2 = (self.max.y - r.origin.y) * r.inv_dir.y;
        tmin = tmin.max(ty1.min(ty2));
        tmax = tmax.min(ty1.max(ty2));

        let tz1 = (self.min.z - r.origin.z) * r.inv_dir.z;
        let tz2 = (self.max.z - r.origin.z) * r.inv_dir.z;
        tmin = tmin.max(tz1.min(tz2));
        tmax = tmax.min(tz1.max(tz2));
        tmax >= tmin
    }
}

/// Fast, deterministic PCG32 PRNG for reproducible Monte Carlo sampling.
#[derive(Copy, Clone, Debug)]
pub struct Rng {
    state: u64,
    inc: u64,
}

impl Rng {
    #[inline]
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut rng = Self { state: 0, inc: (stream << 1) | 1 };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(6364136223846793005).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        (xorshifted >> rot) | (xorshifted << ((!rot).wrapping_add(1) & 31))
    }
    #[inline]
    pub fn f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16777216.0)
    }
    #[inline]
    pub fn disk(&mut self) -> (f32, f32) {
        let r = self.f32().sqrt();
        let theta = self.f32() * TAU;
        (r * theta.cos(), r * theta.sin())
    }
}

/// Simple deterministic 3D value noise for procedural displacement & textures.
pub fn noise3(p: Vec3) -> f32 {
    fn hash(x: i32, y: i32, z: i32) -> f32 {
        let mut n = x.wrapping_mul(374761393)
            .wrapping_add(y.wrapping_mul(668265263))
            .wrapping_add(z.wrapping_mul(2147483647));
        n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        ((n ^ (n >> 16)) as u32 as f32) / 4294967295.0
    }
    let ix = p.x.floor() as i32;
    let iy = p.y.floor() as i32;
    let iz = p.z.floor() as i32;
    let fx = p.x - ix as f32;
    let fy = p.y - iy as f32;
    let fz = p.z - iz as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let c000 = hash(ix, iy, iz);
    let c100 = hash(ix + 1, iy, iz);
    let c010 = hash(ix, iy + 1, iz);
    let c110 = hash(ix + 1, iy + 1, iz);
    let c001 = hash(ix, iy, iz + 1);
    let c101 = hash(ix + 1, iy, iz + 1);
    let c011 = hash(ix, iy + 1, iz + 1);
    let c111 = hash(ix + 1, iy + 1, iz + 1);
    let x00 = lerp(c000, c100, ux);
    let x10 = lerp(c010, c110, ux);
    let x01 = lerp(c001, c101, ux);
    let x11 = lerp(c011, c111, ux);
    lerp(lerp(x00, x10, uy), lerp(x01, x11, uy), uz)
}
