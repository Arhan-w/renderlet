//! Multi-threaded Monte Carlo PBR Path Tracer (Principled BSDF, GGX, Glass IOR,
//! Clearcoat, NEE Direct Lighting, Nishita-style Sky / Studio Softbox, Thin-Lens DOF,
//! Progressive Accumulation, Bilateral Edge-Aware Denoiser, and ACES Filmic Grading).

use crate::bvh::Bvh;
use crate::math::{noise3, Ray, Rng, Vec3, EPS, PI, TAU};
use crate::scene::{LightKind, Material, ProceduralTex, RenderSettings, Scene, ToneMap, WorldPreset, WorldSettings};
use std::thread;

#[derive(Clone)]
pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub accum: Vec<Vec3>,
    /// Accumulated primary-ray world normals (used by the AOV edge-avoiding À-Trous denoiser).
    pub normal_aov: Vec<Vec3>,
    /// Accumulated primary-ray surface albedo (preserves sharp eyes, belts & textures during denoising).
    pub albedo_aov: Vec<Vec3>,
    pub samples: u32,
}

impl FrameBuffer {
    pub fn new(width: u32, height: u32) -> Self {
        let n = (width * height) as usize;
        Self {
            width,
            height,
            accum: vec![Vec3::ZERO; n],
            normal_aov: vec![Vec3::ZERO; n],
            albedo_aov: vec![Vec3::ZERO; n],
            samples: 0,
        }
    }

    pub fn clear(&mut self) {
        self.accum.fill(Vec3::ZERO);
        self.normal_aov.fill(Vec3::ZERO);
        self.albedo_aov.fill(Vec3::ZERO);
        self.samples = 0;
    }

    pub fn to_rgba_u8(&self, exposure: f32, denoise: bool) -> Vec<u8> {
        self.to_rgba_u8_graded(exposure, denoise, 0.0, 0.0)
    }

    pub fn to_rgba_u8_graded(&self, exposure: f32, denoise: bool, bloom: f32, vignette: f32) -> Vec<u8> {
        let rs = RenderSettings { exposure, denoise, bloom, vignette, ..Default::default() };
        self.to_rgba_u8_composited(&rs)
    }

    pub fn to_rgba_u8_composited(&self, rs: &RenderSettings) -> Vec<u8> {
        let w = self.width as usize;
        let h = self.height as usize;
        let inv = if self.samples > 0 { rs.exposure / self.samples as f32 } else { 0.0 };
        let mut lin: Vec<Vec3> = self.accum.iter().map(|&c| c * inv).collect();

        if rs.denoise && self.samples >= 2 && w > 4 && h > 4 {
            // Production-grade 2-stage AOV-guided denoiser (zero deps, pure Rust):
            //   1. Robust 3x3 normal+albedo-matched firefly outlier despike (kills Monte Carlo dots!)
            //   2. 3-pass À-Trous edge-avoiding wavelet filter (step 1, 2, 4) preserving crisp edges/eyes!
            let lum = |c: Vec3| c.x * 0.2126 + c.y * 0.7152 + c.z * 0.0722;
            let inv_s = 1.0 / self.samples as f32;
            let normals: Vec<Vec3> = self.normal_aov.iter().map(|&n| {
                let v = n * inv_s;
                let l2 = v.len_sq();
                if l2 > 1e-6 { v * (1.0 / l2.sqrt()) } else { Vec3::Z }
            }).collect();
            let albedos: Vec<Vec3> = self.albedo_aov.iter().map(|&a| a * inv_s).collect();
            let has_aov = self.albedo_aov.iter().any(|a| a.max_elem() > 1e-4);

            // Stage 1: Outlier / firefly despeckle (single reused scratch buffer for low RAM!)
            let mut src = lin.clone();
            {
                let mut lums = [0.0_f32; 8];
                let mut cols = [Vec3::ZERO; 8];
                for y in 1..h - 1 {
                    for x in 1..w - 1 {
                        let idx0 = y * w + x;
                        let c0 = src[idx0];
                        let l0 = lum(c0);
                        let n0 = normals[idx0];
                        let a0 = albedos[idx0];
                        // Never touch pure emissive core pixels (keeps neon rings crisp & glowing)
                        if a0.max_elem() > 1.3 { continue; }
                        let mut cnt = 0usize;
                        for dy in -1i32..=1 {
                            for dx in -1i32..=1 {
                                if dx == 0 && dy == 0 { continue; }
                                let ni = (y as i32 + dy) as usize * w + (x as i32 + dx) as usize;
                                if has_aov {
                                    if n0.dot(normals[ni]) < 0.78 { continue; }
                                    let da = albedos[ni] - a0;
                                    if da.len_sq() > 0.14 { continue; }
                                }
                                lums[cnt] = lum(src[ni]);
                                cols[cnt] = src[ni];
                                cnt += 1;
                            }
                        }
                        if cnt >= 3 {
                            // Insertion sort by luminance to grab true robust median
                            for i in 1..cnt {
                                let kl = lums[i];
                                let kc = cols[i];
                                let mut j = i;
                                while j > 0 && lums[j - 1] > kl {
                                    lums[j] = lums[j - 1];
                                    cols[j] = cols[j - 1];
                                    j -= 1;
                                }
                                lums[j] = kl;
                                cols[j] = kc;
                            }
                            let med_l = lums[cnt / 2];
                            let med_c = cols[cnt / 2];
                            let max_ok = med_l * 1.85 + 0.10;
                            if l0 > max_ok {
                                // Smoothly pull firefly spike back onto the true surface irradiance!
                                lin[idx0] = med_c;
                            }
                        }
                    }
                }
            }

            // Stage 2: 3-pass À-Trous edge-avoiding wavelet filter (step 1, 2, 4 -> huge 9x9 receptive field!)
            let kernel = [1.0_f32 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
            let base_sigma_l = (1.65 / (self.samples as f32).sqrt()).clamp(0.18, 0.78);
            for pass in 0..3i32 {
                let step = 1i32 << pass;
                let sigma_l = base_sigma_l * (1.0 + pass as f32 * 0.45);
                let inv_sigma_l = 1.0 / sigma_l.max(0.05);
                src.copy_from_slice(&lin);
                for y in 0..h {
                    for x in 0..w {
                        let idx0 = y * w + x;
                        let c0 = src[idx0];
                        let l0 = lum(c0);
                        let n0 = normals[idx0];
                        let a0 = albedos[idx0];
                        let is_emissive = a0.max_elem() > 1.3;
                        let mut sum = Vec3::ZERO;
                        let mut wsum = 0.0_f32;
                        for ky in -2i32..=2 {
                            let sy = (y as i32 + ky * step).clamp(0, h as i32 - 1) as usize;
                            let wy = kernel[(ky + 2) as usize];
                            for kx in -2i32..=2 {
                                let sx = (x as i32 + kx * step).clamp(0, w as i32 - 1) as usize;
                                let wx = kernel[(kx + 2) as usize];
                                let ni = sy * w + sx;
                                let cn = src[ni];
                                let dl = (lum(cn) - l0).abs();
                                let wl = (-dl * inv_sigma_l).exp();
                                let wn = if has_aov {
                                    n0.dot(normals[ni]).max(0.0).powi(if is_emissive { 4 } else { 14 })
                                } else {
                                    1.0
                                };
                                let wa = if has_aov {
                                    let da = albedos[ni] - a0;
                                    (-da.len_sq() * (if is_emissive { 6.0 } else { 32.0 })).exp()
                                } else {
                                    1.0
                                };
                                let wt = wx * wy * wl * wn * wa;
                                sum += cn * wt;
                                wsum += wt;
                            }
                        }
                        if wsum > 1e-6 {
                            lin[idx0] = sum * (1.0 / wsum);
                        }
                    }
                }
            }
        }

        // Separable box-blurred highlight Bloom / Glare pass (zero deps, cinema look!)
        if rs.bloom > 0.005 && w > 8 && h > 8 {
            let threshold = 1.05;
            let mut glow: Vec<Vec3> = lin.iter().map(|&c| {
                let l = c.x * 0.2126 + c.y * 0.7152 + c.z * 0.0722;
                if l > threshold { c * ((l - threshold) / l.max(0.01)).clamp(0.0, 2.5) } else { Vec3::ZERO }
            }).collect();
            let rad = (w.min(h) / 48).clamp(3, 12) as i32;
            let mut tmp = vec![Vec3::ZERO; w * h];
            for _ in 0..2 {
                for y in 0..h {
                    let row = y * w;
                    let mut acc = Vec3::ZERO;
                    let mut cnt = 0.0_f32;
                    for x in 0..(rad as usize).min(w) { acc += glow[row + x]; cnt += 1.0; }
                    for x in 0..w {
                        let add_x = x as i32 + rad;
                        if add_x < w as i32 { acc += glow[row + add_x as usize]; cnt += 1.0; }
                        let sub_x = x as i32 - rad - 1;
                        if sub_x >= 0 { acc -= glow[row + sub_x as usize]; cnt -= 1.0; }
                        tmp[row + x] = acc * (1.0 / cnt.max(1.0));
                    }
                }
                for x in 0..w {
                    let mut acc = Vec3::ZERO;
                    let mut cnt = 0.0_f32;
                    for y in 0..(rad as usize).min(h) { acc += tmp[y * w + x]; cnt += 1.0; }
                    for y in 0..h {
                        let add_y = y as i32 + rad;
                        if add_y < h as i32 { acc += tmp[add_y as usize * w + x]; cnt += 1.0; }
                        let sub_y = y as i32 - rad - 1;
                        if sub_y >= 0 { acc -= tmp[sub_y as usize * w + x]; cnt -= 1.0; }
                        glow[y * w + x] = acc * (1.0 / cnt.max(1.0));
                    }
                }
            }
            for i in 0..lin.len() {
                lin[i] += glow[i] * rs.bloom;
            }
        }

        let mut out = Vec::with_capacity(w * h * 4);
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let inv_r = 1.0 / (cx * cx + cy * cy).sqrt().max(1.0);
        let temp_r = (1.0 + rs.temperature * 0.22).clamp(0.7, 1.35);
        let temp_b = (1.0 - rs.temperature * 0.22).clamp(0.7, 1.35);
        let mut grain_rng = Rng::new(0x51A7_C0DE, self.samples as u64 + 17);

        for y in 0..h {
            for x in 0..w {
                let mut c = lin[y * w + x];
                // White balance temperature
                if rs.temperature.abs() > 0.005 {
                    c = Vec3::new(c.x * temp_r, c.y, c.z * temp_b);
                }
                if rs.vignette > 0.005 {
                    let dx = x as f32 - cx;
                    let dy = y as f32 - cy;
                    let d = (dx * dx + dy * dy).sqrt() * inv_r;
                    let fall = (1.0 - rs.vignette * (d * d)).clamp(0.38, 1.0);
                    c = c * fall;
                }
                // View Transform (AgX / ACES / Reinhard)
                let mut mapped = match rs.tonemap {
                    ToneMap::AgX => agx_tonemap(c),
                    ToneMap::Aces => c.aces_filmic(),
                    ToneMap::Reinhard => Vec3::new(c.x / (1.0 + c.x), c.y / (1.0 + c.y), c.z / (1.0 + c.z)),
                };
                // Compositor Contrast & Saturation
                if (rs.contrast - 1.0).abs() > 0.005 {
                    mapped = Vec3::new(
                        ((mapped.x - 0.5) * rs.contrast + 0.5).clamp(0.0, 1.0),
                        ((mapped.y - 0.5) * rs.contrast + 0.5).clamp(0.0, 1.0),
                        ((mapped.z - 0.5) * rs.contrast + 0.5).clamp(0.0, 1.0),
                    );
                }
                if (rs.saturation - 1.0).abs() > 0.005 {
                    let l = mapped.x * 0.2126 + mapped.y * 0.7152 + mapped.z * 0.0722;
                    let gray = Vec3::splat(l);
                    mapped = gray.lerp(mapped, rs.saturation).clamp(0.0, 1.0);
                }
                if rs.grain > 0.002 {
                    let g = (grain_rng.f32() - 0.5) * rs.grain * 0.14;
                    mapped = (mapped + Vec3::splat(g)).clamp(0.0, 1.0);
                }
                let srgb = mapped.to_srgb_u8();
                out.extend_from_slice(&[srgb[0], srgb[1], srgb[2], 255]);
            }
        }
        out
    }

    pub fn to_linear_rgb(&self, exposure: f32) -> Vec<[f32; 3]> {
        let inv = if self.samples > 0 { exposure / self.samples as f32 } else { 0.0 };
        self.accum.iter().map(|&c| (c * inv).to_array()).collect()
    }
}

/// Evaluate world sky / studio HDR environment radiance.
pub fn sample_environment(dir: Vec3, world: &WorldSettings) -> Vec3 {
    let d = dir.normalize();
    let s = world.strength;
    match world.preset {
        WorldPreset::StudioSoftbox => {
            // Moody luxury photography cyclorama with crisp softbox rim strips (zero blowout!)
            let grad = d.z.clamp(-0.2, 1.0) * 0.5 + 0.5;
            let mut col = Vec3::new(0.035, 0.038, 0.048).lerp(Vec3::new(0.11, 0.125, 0.155), grad);
            let key_dir = Vec3::new(0.68, -0.45, 0.58).normalize();
            let k = d.dot(key_dir).max(0.0);
            if k > 0.90 {
                col += Vec3::new(4.2, 3.7, 3.0) * ((k - 0.90) / 0.10).clamp(0.0, 1.0).powf(0.5);
            }
            let fill_dir = Vec3::new(-0.78, -0.35, 0.52).normalize();
            let f = d.dot(fill_dir).max(0.0);
            if f > 0.87 {
                col += Vec3::new(1.5, 2.0, 2.9) * ((f - 0.87) / 0.13).clamp(0.0, 1.0).powf(0.55);
            }
            if d.z > 0.91 {
                col += Vec3::new(1.2, 1.3, 1.6) * ((d.z - 0.91) / 0.09);
            }
            col * s
        }
        WorldPreset::DaylightSky | WorldPreset::GoldenHour => {
            let elev = if world.preset == WorldPreset::GoldenHour { 10.0_f32 } else { world.sun_elevation_deg };
            let (se, ce) = elev.to_radians().sin_cos();
            let (sa, ca) = world.sun_azimuth_deg.to_radians().sin_cos();
            let sun_dir = Vec3::new(ce * ca, ce * sa, se).normalize();
            let h = d.z.max(0.0);
            let mut sky = if world.preset == WorldPreset::GoldenHour {
                Vec3::new(1.05, 0.52, 0.25).lerp(Vec3::new(0.18, 0.30, 0.58), h.powf(0.42))
            } else {
                Vec3::new(0.75, 0.84, 0.96).lerp(Vec3::new(0.14, 0.38, 0.85), h.powf(0.48))
            };
            let mu = d.dot(sun_dir).max(0.0);
            let sun_col = if world.preset == WorldPreset::GoldenHour {
                Vec3::new(1.0, 0.65, 0.32)
            } else {
                Vec3::new(1.0, 0.96, 0.88)
            };
            sky += sun_col * (mu.powf(12.0) * 0.45 + if mu > 0.9992 { 38.0 } else { 0.0 });
            if d.z < 0.0 {
                sky = sky.lerp(Vec3::new(0.14, 0.13, 0.12), (-d.z * 3.0).clamp(0.0, 1.0));
            }
            sky * s
        }
        WorldPreset::NightCity => {
            let h = d.z.max(0.0);
            let mut col = Vec3::new(0.08, 0.07, 0.14).lerp(Vec3::new(0.01, 0.02, 0.06), h.powf(0.5));
            let rim = Vec3::new(-0.5, 0.6, 0.55).normalize();
            col += Vec3::new(0.35, 0.58, 1.0) * d.dot(rim).max(0.0).powf(24.0) * 3.2;
            col * s
        }
        WorldPreset::SolidColor => Vec3::from_array(world.color) * s,
    }
}

/// Progressive camera ray basis.
struct CamBasis {
    origin: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    half_h: f32,
    half_w: f32,
    aperture: f32,
    focus_dist: f32,
}

impl CamBasis {
    fn from_scene(scene: &Scene, width: u32, height: u32) -> Self {
        let forward = (scene.camera.target - scene.camera.location).normalize();
        let right = forward.cross(Vec3::Z).normalize();
        let up = right.cross(forward).normalize();
        let aspect = width as f32 / height.max(1) as f32;
        let half_h = (scene.camera.fov_deg.to_radians() * 0.5).tan();
        Self {
            origin: scene.camera.location,
            forward,
            right,
            up,
            half_h,
            half_w: half_h * aspect,
            aperture: scene.camera.aperture,
            focus_dist: scene.camera.focus_dist.max(0.1),
        }
    }

    fn make_ray(&self, u: f32, v: f32, rng: &mut Rng) -> Ray {
        let dir = (self.forward + self.right * ((u * 2.0 - 1.0) * self.half_w) + self.up * ((1.0 - v * 2.0) * self.half_h)).normalize();
        if self.aperture > 1e-4 {
            let focus_pt = self.origin + dir * self.focus_dist;
            let (dx, dy) = rng.disk();
            let offset = (self.right * dx + self.up * dy) * self.aperture;
            Ray::new(self.origin + offset, focus_pt - (self.origin + offset))
        } else {
            Ray::new(self.origin, dir)
        }
    }
}

fn cosine_hemisphere(n: Vec3, rng: &mut Rng) -> Vec3 {
    let r1 = rng.f32();
    let r2 = rng.f32();
    let r = r1.sqrt();
    let phi = r2 * TAU;
    let (t, b) = Vec3::basis(n);
    (t * (r * phi.cos()) + b * (r * phi.sin()) + n * (1.0 - r1).max(0.0).sqrt()).normalize()
}

fn schlick(cosine: f32, f0: f32) -> f32 {
    f0 + (1.0 - f0) * (1.0 - cosine).clamp(0.0, 1.0).powi(5)
}

fn schlick_vec(cosine: f32, f0: Vec3) -> Vec3 {
    let p = (1.0 - cosine).clamp(0.0, 1.0).powi(5);
    f0 + (Vec3::ONE - f0) * p
}

fn ggx_d(ndh: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = ndh * ndh * (a2 - 1.0) + 1.0;
    a2 / (PI * d * d + 1e-6)
}

fn eval_albedo(mat: &Material, pos: Vec3, uv: [f32; 2], vcol: [f32; 3], has_vcol: bool, textures: &[crate::scene::ImageTexture]) -> Vec3 {
    let mut base = Vec3::from_array(mat.base_color);
    if let Some(ti) = mat.base_color_texture {
        if let Some(tex) = textures.get(ti) {
            let s = tex.sample_uv(uv[0], uv[1]);
            base = base.mul_elem(Vec3::new(s[0], s[1], s[2]));
        }
    }
    if mat.use_vertex_colors && has_vcol {
        base = base.mul_elem(Vec3::from_array(vcol));
    }
    let alt = Vec3::from_array(mat.checker_color);
    let tex = if mat.procedural != ProceduralTex::None {
        mat.procedural
    } else if mat.checker {
        ProceduralTex::Checker
    } else {
        ProceduralTex::None
    };
    let s = mat.checker_scale.max(0.05);
    match tex {
        ProceduralTex::None => base,
        ProceduralTex::Checker => {
            let cx = (pos.x * s).floor() as i32;
            let cy = (pos.y * s).floor() as i32;
            if (cx + cy) & 1 == 0 { base } else { alt }
        }
        ProceduralTex::Marble => {
            let n = noise3(pos * (s * 1.9)) + noise3(pos * (s * 4.2)) * 0.45;
            let vein = ((pos.x * s * 2.2 + pos.y * s * 1.4 + n * 4.2).sin() * 0.5 + 0.5).powf(0.45);
            alt.lerp(base, vein)
        }
        ProceduralTex::Wood => {
            let r = (pos.x * pos.x + pos.y * pos.y).sqrt() * s * 3.8 + noise3(pos * (s * 2.4)) * 1.4;
            let ring = r.fract();
            let grain = (ring * TAU).sin() * 0.5 + 0.5;
            base.lerp(base * 0.48, grain * 0.65)
        }
        ProceduralTex::Brushed => {
            let streak = noise3(Vec3::new(pos.x * s * 18.0, pos.y * s * 2.2, pos.z * s * 18.0));
            base * (0.86 + streak * 0.24)
        }
    }
}

/// Lightweight virtual soft-light proxy derived from emissive scene objects for dot-free NEE!
#[derive(Copy, Clone)]
struct EmissiveProxy {
    pos: Vec3,
    color: Vec3,
    energy: f32,
    radius: f32,
}

fn collect_emissive_proxies(scene: &Scene) -> Vec<EmissiveProxy> {
    let mut proxies = Vec::new();
    for obj in &scene.objects {
        if !obj.visible { continue; }
        let Some(mat) = scene.materials.get(obj.material_index) else { continue; };
        if mat.emission_strength <= 0.65 { continue; }
        let e_col = Vec3::from_array(mat.emission);
        if e_col.max_elem() <= 0.05 { continue; }
        let r = obj.scale.x.max(obj.scale.y).max(obj.scale.z).clamp(0.18, 2.2) * 0.72;
        let power = (mat.emission_strength * r * r * 0.42).clamp(0.4, 9.5);
        proxies.push(EmissiveProxy {
            pos: obj.location,
            color: e_col,
            energy: power,
            radius: r.max(0.45),
        });
    }
    // Keep top-10 strongest emissive proxies so NEE stays ultra-fast
    proxies.sort_by(|a, b| b.energy.partial_cmp(&a.energy).unwrap_or(std::cmp::Ordering::Equal));
    proxies.truncate(10);
    proxies
}

fn pixel_hash(x: usize, y: usize) -> (f32, f32) {
    let mut h = (x as u32).wrapping_mul(374_761_393).wrapping_add((y as u32).wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    let h1 = h ^ (h >> 16);
    let mut g = h1.wrapping_mul(2_246_822_519);
    g = (g ^ (g >> 15)).wrapping_mul(3_266_489_917);
    let h2 = g ^ (g >> 16);
    ((h1 & 0xFFFF) as f32 / 65536.0, (h2 & 0xFFFF) as f32 / 65536.0)
}

fn trace_ray(
    mut ray: Ray,
    bvh: &Bvh,
    scene: &Scene,
    proxies: &[EmissiveProxy],
    max_bounces: u32,
    rng: &mut Rng,
) -> (Vec3, Vec3, Vec3) {
    let mut radiance = Vec3::ZERO;
    let mut throughput = Vec3::ONE;
    let mut out_normal = Vec3::Z;
    let mut out_albedo = Vec3::ZERO;

    for bounce in 0..=max_bounces {
        let Some(hit) = bvh.intersect(&ray, EPS * 4.0, 1e6) else {
            let env = sample_environment(ray.dir, &scene.world);
            if bounce == 0 {
                out_normal = -ray.dir;
                out_albedo = Vec3::new(env.x.min(1.0), env.y.min(1.0), env.z.min(1.0));
                radiance += throughput.mul_elem(env);
            } else {
                radiance += throughput.mul_elem(env.clamp(0.0, 2.5));
            }
            break;
        };

        // Subtle atmospheric / volumetric distance fog on primary rays
        if bounce == 0 && scene.world.fog_density > 0.0005 {
            let fog_t = (1.0 - (-hit.t * scene.world.fog_density).exp()).clamp(0.0, 0.88);
            let fog_col = Vec3::from_array(scene.world.fog_color);
            radiance += throughput.mul_elem(fog_col) * fog_t;
            throughput = throughput * (1.0 - fog_t * 0.85);
        }

        let mat = scene.materials.get(hit.mat_index).cloned().unwrap_or_default();
        let albedo = eval_albedo(&mat, hit.pos, hit.uv, hit.vcol, hit.has_vcol, &scene.textures);
        let rough = mat.roughness.clamp(0.03, 1.0);
        let alpha = rough * rough;
        let metal = mat.metallic.clamp(0.0, 1.0);
        let emit = Vec3::from_array(mat.emission) * mat.emission_strength;

        if bounce == 0 {
            out_normal = hit.normal;
            // Mark strong emissive surfaces (>1.3) in albedo AOV so denoiser preserves neon crisply!
            out_albedo = if mat.emission_strength > 0.65 {
                Vec3::splat(2.0) + albedo.clamp(0.0, 1.0)
            } else {
                albedo.clamp(0.0, 1.0)
            };
        }

        if emit.max_elem() > 0.0 {
            if bounce == 0 {
                // Full HDR emissive brightness on primary camera hits (glows beautifully with bloom!)
                radiance += throughput.mul_elem(emit);
            } else {
                // Indirect bounce hit on emissive surface: smoothly capped to prevent violent firefly dots!
                // (Primary soft illumination comes cleanly from EmissiveProxy NEE below!)
                radiance += throughput.mul_elem((emit * 0.24).clamp(0.0, 1.25));
            }
            if mat.transmission < 0.05 && mat.emission_strength > 0.5 {
                break;
            }
        }

        let n = hit.normal;
        let v = -ray.dir;
        let ndv = n.dot(v).max(1e-4);

        // Refractive Dielectric Glass (IOR + Fresnel reflection/refraction + Beer-Lambert tint!)
        if mat.transmission > 0.05 && rng.f32() < mat.transmission {
            let eta = if hit.front_face { 1.0 / mat.ior.max(1.01) } else { mat.ior.max(1.01) };
            let f0 = ((1.0 - mat.ior) / (1.0 + mat.ior)).powi(2);
            let refl_prob = schlick(ndv, f0);
            let jitter = (Vec3::new(rng.f32() - 0.5, rng.f32() - 0.5, rng.f32() - 0.5)) * (rough * 0.16);
            let new_dir = if rng.f32() < refl_prob {
                (ray.dir.reflect(n) + jitter).normalize()
            } else {
                match ray.dir.refract(n, eta) {
                    Some(refr) => (refr + jitter).normalize(),
                    None => ray.dir.reflect(n),
                }
            };
            if !hit.front_face {
                let sigma = (Vec3::ONE - albedo.clamp(0.05, 0.99)) * 0.65;
                let atten = Vec3::new((-sigma.x * hit.t).exp(), (-sigma.y * hit.t).exp(), (-sigma.z * hit.t).exp());
                throughput = throughput.mul_elem(atten);
            } else {
                throughput = throughput.mul_elem(albedo.lerp(Vec3::ONE, 0.45));
            }
            let bias = if new_dir.dot(hit.geom_normal) >= 0.0 { hit.geom_normal } else { -hit.geom_normal };
            ray = Ray::new(hit.pos + bias * 0.0025, new_dir);
            continue;
        }

        // Next-Event Estimation (Direct Illumination with soft shadows!)
        let f0 = Vec3::splat(0.04).lerp(albedo, metal);
        let mut direct = Vec3::ZERO;
        for light in &scene.lights {
            if !light.visible { continue; }
            let (l_dir, dist, li) = match light.kind {
                LightKind::Sun => {
                    let jitter = Vec3::new(rng.f32() - 0.5, rng.f32() - 0.5, rng.f32() - 0.5) * (light.radius * 0.06);
                    let ld = (-light.direction + jitter).normalize();
                    (ld, 1e5, Vec3::from_array(light.color) * light.energy)
                }
                LightKind::Point | LightKind::Area => {
                    let j = Vec3::new(rng.f32() - 0.5, rng.f32() - 0.5, rng.f32() - 0.5) * light.radius;
                    let to_l = (light.position + j) - hit.pos;
                    let d2 = to_l.len_sq().max(0.08);
                    let d = d2.sqrt();
                    (to_l * (1.0 / d), d - 0.02, Vec3::from_array(light.color) * (light.energy / (d2 * 0.35 + 1.0)))
                }
            };
            let ndl = n.dot(l_dir);
            if ndl <= 0.0 { continue; }
            if bvh.occluded(hit.pos + hit.geom_normal * 0.003, l_dir, dist) { continue; }

            let h = (v + l_dir).normalize();
            let ndh = n.dot(h).max(0.0);
            let fres = schlick_vec(v.dot(h).max(0.0), f0);
            let spec_d = ggx_d(ndh, alpha).min(18.0);
            let spec = fres * (spec_d * 0.25 / (ndv * ndl + 0.14));
            let diff = albedo * ((1.0 - metal) / PI);
            direct += (diff + spec).mul_elem(li) * ndl;
        }

        // Emissive Soft-Proxy NEE (eliminates neon fireflies with silky real-time glow bounce!)
        for px in proxies {
            let j = Vec3::new(rng.f32() - 0.5, rng.f32() - 0.5, rng.f32() - 0.5) * px.radius;
            let to_l = (px.pos + j) - hit.pos;
            let d2 = to_l.len_sq().max(0.35);
            let d = d2.sqrt();
            if d < 0.08 { continue; }
            let l_dir = to_l * (1.0 / d);
            let ndl = n.dot(l_dir);
            if ndl <= 0.0 { continue; }
            // Skip shadow test if very close inside own glow ring so rings smoothly illuminate nearby boots!
            if d > px.radius * 1.15 && bvh.occluded(hit.pos + hit.geom_normal * 0.004, l_dir, (d - px.radius * 0.65).max(0.05)) {
                continue;
            }
            let li = px.color * (px.energy / (d2 * 0.55 + 1.0));
            let diff = albedo * ((1.0 - metal) / PI);
            direct += diff.mul_elem(li) * ndl;
        }

        radiance += throughput.mul_elem(direct);

        // Indirect bounce selection (Diffuse / Specular / Clearcoat)
        let f_spec = schlick_vec(ndv, f0).max_elem().clamp(0.08, 0.94);
        let spec_prob = f_spec.max(metal * 0.82).max(mat.clearcoat * 0.42);
        let next_dir;
        if rng.f32() < spec_prob {
            let r_eff = if mat.clearcoat > 0.35 && rng.f32() < 0.4 { 0.06 } else { rough };
            let refl = ray.dir.reflect(n);
            let cone = cosine_hemisphere(refl, rng);
            next_dir = refl.lerp(cone, (r_eff * r_eff).clamp(0.0, 1.0)).normalize();
            if next_dir.dot(hit.geom_normal) <= 0.0 { break; }
            let tint = if metal > 0.5 { albedo } else { Vec3::ONE };
            throughput = throughput.mul_elem(tint) * (0.92 / spec_prob.max(0.24));
        } else {
            next_dir = cosine_hemisphere(n, rng);
            throughput = throughput.mul_elem(albedo) * ((1.0 - metal) / (1.0 - spec_prob).max(0.24));
        }

        // Clamp indirect throughput tightly to eliminate bright speckle amplification
        throughput = throughput.clamp(0.0, 2.2);

        // Russian roulette termination after bounce 2
        if bounce >= 2 {
            let p = throughput.max_elem().clamp(0.12, 0.92);
            if rng.f32() > p { break; }
            throughput = throughput * (1.0 / p);
        }
        ray = Ray::new(hit.pos + hit.geom_normal * 0.0025, next_dir);
    }

    // Final safety clamp against single-sample fireflies/NaNs
    let final_c = if !radiance.is_finite() { Vec3::ZERO } else { radiance.clamp(0.0, 8.5) };
    (final_c, out_normal, out_albedo)
}

/// Render `add_samples` multi-threaded Monte Carlo passes directly into `fb` (with AOV guides!).
pub fn render_samples(fb: &mut FrameBuffer, bvh: &Bvh, scene: &Scene, add_samples: u32) {
    let w = fb.width as usize;
    let h = fb.height as usize;
    let cam = CamBasis::from_scene(scene, fb.width, fb.height);
    let proxies = collect_emissive_proxies(scene);
    let max_bounces = scene.render.max_bounces;
    let start_sample = fb.samples;
    // Cap worker threads to 4 to keep stack & commit RAM low on 4 GB laptops
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4);
    let rows_per_chunk = (h + threads - 1) / threads;

    thread::scope(|scope| {
        let accum_chunks = fb.accum.chunks_mut(rows_per_chunk * w);
        let norm_chunks = fb.normal_aov.chunks_mut(rows_per_chunk * w);
        let alb_chunks = fb.albedo_aov.chunks_mut(rows_per_chunk * w);
        for (ti, ((chunk, nchunk), achunk)) in accum_chunks.zip(norm_chunks).zip(alb_chunks).enumerate() {
            let y0 = ti * rows_per_chunk;
            let bvh_ref = bvh;
            let cam_ref = &cam;
            let px_ref = &proxies;
            scope.spawn(move || {
                let mut rng = Rng::new(0x9E37_79B9_u64 ^ (ti as u64 + 1) * 7919, (start_sample as u64) + 1);
                let chunk_rows = chunk.len() / w;
                for ly in 0..chunk_rows {
                    let y = y0 + ly;
                    for x in 0..w {
                        let (ox, oy) = pixel_hash(x, y);
                        let mut sum = Vec3::ZERO;
                        let mut nsum = Vec3::ZERO;
                        let mut asum = Vec3::ZERO;
                        for s in 0..add_samples {
                            // Blue-noise-like decorrelated Cranley-Patterson R2 sequence
                            let n = (start_sample + s) as f32;
                            let jx = if start_sample + s == 0 {
                                0.5
                            } else {
                                (0.7548777 * n + ox).fract()
                            };
                            let jy = if start_sample + s == 0 {
                                0.5
                            } else {
                                (0.5698403 * n + oy).fract()
                            };
                            let u = (x as f32 + jx) / w as f32;
                            let v = (y as f32 + jy) / h as f32;
                            let ray = cam_ref.make_ray(u, v, &mut rng);
                            let (c, nr, al) = trace_ray(ray, bvh_ref, scene, px_ref, max_bounces, &mut rng);
                            sum += c;
                            nsum += nr;
                            asum += al;
                        }
                        let i = ly * w + x;
                        chunk[i] += sum;
                        nchunk[i] += nsum;
                        achunk[i] += asum;
                    }
                }
            });
        }
    });

    fb.samples += add_samples;
}

/// Compact Blender 4.x AgX highlight-preserving view transform approximation.
fn agx_tonemap(c: Vec3) -> Vec3 {
    let r = 0.842479 * c.x + 0.078434 * c.y + 0.079224 * c.z;
    let g = 0.042328 * c.x + 0.878469 * c.y + 0.079166 * c.z;
    let b = 0.042376 * c.x + 0.078434 * c.y + 0.879143 * c.z;
    let enc = |v: f32| {
        let lv = (v.max(1e-6).log2() + 12.47393) / (4.026069 + 12.47393);
        let x = lv.clamp(0.0, 1.0);
        // Sigmoid contrast approximation (Blender AgX punchy look)
        let x2 = x * x;
        let y = (15.5 * x2 * x2 * x2 - 40.14 * x2 * x2 * x + 31.96 * x2 * x2 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232).clamp(0.0, 1.0);
        y * y
    };
    let (ar, ag, ab) = (enc(r), enc(g), enc(b));
    let or = 1.196879 * ar - 0.098021 * ag - 0.099029 * ab;
    let og = -0.052897 * ar + 1.151903 * ag - 0.098961 * ab;
    let ob = -0.052972 * ar - 0.098043 * ag + 1.151074 * ab;
    Vec3::new(or, og, ob).clamp(0.0, 1.0)
}

/// Fast headless render returning RGBA8 buffer with full Compositor & View Transform grading.
pub fn render_scene_rgba(scene: &Scene, width: u32, height: u32, samples: u32) -> (FrameBuffer, Vec<u8>) {
    let bvh = Bvh::build_from_scene(scene);
    let mut fb = FrameBuffer::new(width, height);
    render_samples(&mut fb, &bvh, scene, samples.max(1));
    let rgba = fb.to_rgba_u8_composited(&scene.render);
    (fb, rgba)
}

/// Instant analytic sphere shader preview thumbnail for the Properties Material tab (Blender-exact!).
pub fn render_material_preview(mat: &Material, size: u32) -> Vec<u8> {
    let s = size.clamp(32, 128);
    let mut out = Vec::with_capacity((s * s * 4) as usize);
    let key = Vec3::new(0.62, -0.58, 0.53).normalize();
    let rim = Vec3::new(-0.72, 0.45, 0.52).normalize();
    let view = Vec3::new(0.0, -1.0, 0.0);
    for y in 0..s {
        for x in 0..s {
            let nx = (x as f32 + 0.5) / s as f32 * 2.0 - 1.0;
            let nz = 1.0 - (y as f32 + 0.5) / s as f32 * 2.0;
            let r2 = nx * nx + nz * nz;
            if r2 > 0.88 {
                let bg = if ((x / 8) + (y / 8)) & 1 == 0 { 42 } else { 52 };
                out.extend_from_slice(&[bg, bg, bg + 2, 255]);
                continue;
            }
            let z_norm = (0.88 - r2).sqrt();
            let n = Vec3::new(nx, -z_norm, nz).normalize();
            let pos = n * 1.4;
            let albedo = eval_albedo(mat, pos, [0.5, 0.5], [1.0, 1.0, 1.0], false, &[]);
            let rough = mat.roughness.clamp(0.04, 1.0);
            let alpha = rough * rough;
            let metal = mat.metallic.clamp(0.0, 1.0);
            let ndv = n.dot(view).max(0.01);
            let f0 = Vec3::splat(0.04).lerp(albedo, metal);
            let h = (view + key).normalize();
            let ndl = n.dot(key).max(0.0);
            let spec = schlick_vec(view.dot(h).max(0.0), f0) * (ggx_d(n.dot(h).max(0.0), alpha) * 0.35);
            let diff = albedo * ((1.0 - metal) * (ndl * 0.92 + 0.14));
            let rim_lit = Vec3::new(0.55, 0.72, 1.0) * (n.dot(rim).max(0.0).powf(2.2) * (0.28 + metal * 0.5));
            let coat = Vec3::ONE * (mat.clearcoat * n.dot(h).max(0.0).powf(64.0) * 1.6);
            let glass = if mat.transmission > 0.1 {
                let fres = schlick(ndv, 0.04);
                let inner = albedo.lerp(Vec3::new(0.75, 0.88, 1.0), 0.35) * (0.35 + (1.0 - r2) * 0.65);
                inner * (1.0 - fres) + Vec3::ONE * fres * 1.2
            } else {
                Vec3::ZERO
            };
            let emit = Vec3::from_array(mat.emission) * (mat.emission_strength * 0.55);
            let base = (diff + spec + rim_lit + coat).lerp(glass, mat.transmission.clamp(0.0, 0.9)) + emit;
            let srgb = (base * 1.05).aces_filmic().to_srgb_u8();
            out.extend_from_slice(&[srgb[0], srgb[1], srgb[2], 255]);
        }
    }
    out
}
