//! Scene graph, Principled BSDF materials, physical world skies, lights, cameras & keyframes.

use crate::math::{Mat4, Vec3};
use crate::mesh::{PrimitiveKind, TriMesh};
use crate::modifiers::Modifier;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProceduralTex {
    #[default]
    None,
    Checker,
    Marble,
    Wood,
    Brushed,
}

impl ProceduralTex {
    pub const ALL: &'static [ProceduralTex] = &[
        Self::None, Self::Checker, Self::Marble, Self::Wood, Self::Brushed,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Solid",
            Self::Checker => "Checker",
            Self::Marble => "Marble Veins",
            Self::Wood => "Wood Grain",
            Self::Brushed => "Brushed Metal",
        }
    }
}

/// Decoded RGBA8 sRGB image texture (e.g., embedded PNG from glTF 2.0 `.glb` assets).
#[derive(Clone, Debug)]
pub struct ImageTexture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl ImageTexture {
    pub fn decode_png(bytes: &[u8]) -> Result<Self, String> {
        let mut decoder = png::Decoder::new(bytes);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|e| format!("png info: {e}"))?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).map_err(|e| format!("png decode: {e}"))?;
        let src = &buf[..info.buffer_size()];
        let pixels = (info.width * info.height) as usize;
        let mut rgba = Vec::with_capacity(pixels * 4);
        match info.color_type {
            png::ColorType::Rgba => rgba.extend_from_slice(src),
            png::ColorType::Rgb => {
                for c in src.chunks_exact(3) {
                    rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
            png::ColorType::GrayscaleAlpha => {
                for c in src.chunks_exact(2) {
                    rgba.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
                }
            }
            png::ColorType::Grayscale => {
                for &g in src {
                    rgba.extend_from_slice(&[g, g, g, 255]);
                }
            }
            other => return Err(format!("unsupported png color type: {other:?}")),
        }
        Ok(Self { width: info.width, height: info.height, rgba })
    }

    pub fn encode_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.width, self.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().map_err(|e| format!("png header: {e}"))?;
            w.write_image_data(&self.rgba).map_err(|e| format!("png encode: {e}"))?;
        }
        Ok(out)
    }

    #[inline]
    fn srgb_to_linear(c: u8) -> f32 {
        let s = c as f32 / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    }

    /// Wrap-repeat bilinear sample returning linear RGB + alpha [0..1].
    pub fn sample_uv(&self, u: f32, v: f32) -> [f32; 4] {
        if self.width == 0 || self.height == 0 || self.rgba.is_empty() {
            return [1.0, 1.0, 1.0, 1.0];
        }
        let uu = u.rem_euclid(1.0);
        let vv = v.rem_euclid(1.0);
        let fx = uu * (self.width as f32 - 1.0).max(0.0);
        let fy = vv * (self.height as f32 - 1.0).max(0.0);
        let x0 = fx.floor() as u32;
        let y0 = fy.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let fetch = |x: u32, y: u32| -> [f32; 4] {
            let i = ((y * self.width + x) * 4) as usize;
            if i + 3 >= self.rgba.len() { return [1.0, 1.0, 1.0, 1.0]; }
            [
                Self::srgb_to_linear(self.rgba[i]),
                Self::srgb_to_linear(self.rgba[i + 1]),
                Self::srgb_to_linear(self.rgba[i + 2]),
                self.rgba[i + 3] as f32 / 255.0,
            ]
        };
        let c00 = fetch(x0, y0);
        let c10 = fetch(x1, y0);
        let c01 = fetch(x0, y1);
        let c11 = fetch(x1, y1);
        let mut out = [0.0f32; 4];
        for k in 0..4 {
            let top = c00[k] + (c10[k] - c00[k]) * tx;
            let bot = c01[k] + (c11[k] - c01[k]) * tx;
            out[k] = top + (bot - top) * ty;
        }
        out
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub emission: [f32; 3],
    pub emission_strength: f32,
    pub transmission: f32, // 0..1 refractive glass
    pub ior: f32,
    pub clearcoat: f32,
    pub checker: bool, // crisp procedural studio checkerboard floor
    pub checker_color: [f32; 3],
    pub checker_scale: f32,
    #[serde(default)]
    pub procedural: ProceduralTex,
    #[serde(default)]
    pub base_color_texture: Option<usize>,
    #[serde(default)]
    pub use_vertex_colors: bool,
    #[serde(default)]
    pub double_sided: bool,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: "Principled BSDF".into(),
            base_color: [0.80, 0.80, 0.82],
            metallic: 0.0,
            roughness: 0.45,
            emission: [0.0, 0.0, 0.0],
            emission_strength: 0.0,
            transmission: 0.0,
            ior: 1.5,
            clearcoat: 0.0,
            checker: false,
            checker_color: [0.18, 0.19, 0.21],
            checker_scale: 1.0,
            procedural: ProceduralTex::None,
            base_color_texture: None,
            use_vertex_colors: false,
            double_sided: false,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightKind {
    Sun,
    Point,
    Area,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Light {
    pub name: String,
    pub kind: LightKind,
    pub position: Vec3,
    pub direction: Vec3,
    pub color: [f32; 3],
    pub energy: f32,
    pub radius: f32, // Soft shadow radius
    pub visible: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldPreset {
    StudioSoftbox,
    DaylightSky,
    GoldenHour,
    NightCity,
    SolidColor,
}

impl WorldPreset {
    pub const ALL: &'static [WorldPreset] = &[
        Self::StudioSoftbox, Self::DaylightSky, Self::GoldenHour, Self::NightCity, Self::SolidColor,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::StudioSoftbox => "Studio Softbox",
            Self::DaylightSky => "Nishita Daylight Sky",
            Self::GoldenHour => "Golden Hour Horizon",
            Self::NightCity => "Moonlit Night",
            Self::SolidColor => "Dark Solid",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldSettings {
    pub preset: WorldPreset,
    pub color: [f32; 3],
    pub strength: f32,
    pub sun_elevation_deg: f32,
    pub sun_azimuth_deg: f32,
    #[serde(default)]
    pub fog_density: f32,
    #[serde(default = "default_fog_color")]
    pub fog_color: [f32; 3],
}

fn default_fog_color() -> [f32; 3] {
    [0.08, 0.14, 0.24]
}

impl Default for WorldSettings {
    fn default() -> Self {
        Self {
            preset: WorldPreset::StudioSoftbox,
            color: [0.06, 0.07, 0.09],
            strength: 1.0,
            sun_elevation_deg: 28.0,
            sun_azimuth_deg: 135.0,
            fog_density: 0.0,
            fog_color: default_fog_color(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Camera {
    pub location: Vec3,
    pub target: Vec3,
    pub fov_deg: f32,
    pub aperture: f32, // Thin-lens DOF (0 = pinhole crisp)
    pub focus_dist: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            location: Vec3::new(4.8, -5.2, 3.1),
            target: Vec3::new(0.0, 0.0, 0.7),
            fov_deg: 38.0,
            aperture: 0.0,
            focus_dist: 7.2,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Keyframe {
    pub frame: u32,
    pub location: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ObjectNode {
    pub id: u32,
    pub name: String,
    pub primitive: Option<PrimitiveKind>,
    pub custom_mesh: Option<TriMesh>,
    pub location: Vec3,
    pub rotation: Vec3, // Euler XYZ deg
    pub scale: Vec3,
    pub material_index: usize,
    pub modifiers: Vec<Modifier>,
    pub visible: bool,
    pub smooth: bool,
    pub keyframes: Vec<Keyframe>,
}

impl ObjectNode {
    pub fn from_primitive(id: u32, name: impl Into<String>, kind: PrimitiveKind, mat_idx: usize) -> Self {
        Self {
            id,
            name: name.into(),
            primitive: Some(kind),
            custom_mesh: None,
            location: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            material_index: mat_idx,
            modifiers: Vec::new(),
            visible: true,
            smooth: matches!(kind, PrimitiveKind::UvSphere | PrimitiveKind::Icosphere | PrimitiveKind::Cylinder | PrimitiveKind::Torus | PrimitiveKind::Vase | PrimitiveKind::Helix),
            keyframes: Vec::new(),
        }
    }

    pub fn eval_local_mesh(&self) -> TriMesh {
        let mut mesh = if let Some(ref custom) = self.custom_mesh {
            custom.clone()
        } else if let Some(kind) = self.primitive {
            TriMesh::from_primitive(kind)
        } else {
            TriMesh::cube(0.5)
        };
        if self.smooth {
            mesh.recompute_normals(true);
        }
        for m in &self.modifiers {
            m.apply(&mut mesh);
        }
        mesh
    }

    pub fn eval_world_mesh(&self) -> TriMesh {
        let local = self.eval_local_mesh();
        let mat = Mat4::from_trs(self.location, self.rotation, self.scale);
        local.transformed(&mat)
    }

    pub fn apply_frame(&mut self, frame: u32) {
        if self.keyframes.is_empty() {
            return;
        }
        let mut kfs = self.keyframes.clone();
        kfs.sort_by_key(|k| k.frame);
        if frame <= kfs[0].frame {
            self.location = kfs[0].location;
            self.rotation = kfs[0].rotation;
            self.scale = kfs[0].scale;
            return;
        }
        if frame >= kfs.last().unwrap().frame {
            let k = kfs.last().unwrap();
            self.location = k.location;
            self.rotation = k.rotation;
            self.scale = k.scale;
            return;
        }
        for w in kfs.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            if frame >= a.frame && frame <= b.frame {
                let raw = (frame - a.frame) as f32 / (b.frame - a.frame).max(1) as f32;
                // Smoothstep ease-in-out
                let t = raw * raw * (3.0 - 2.0 * raw);
                self.location = a.location.lerp(b.location, t);
                self.rotation = a.rotation.lerp(b.rotation, t);
                self.scale = a.scale.lerp(b.scale, t);
                return;
            }
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToneMap {
    #[default]
    AgX,
    Aces,
    Reinhard,
}

impl ToneMap {
    pub const ALL: &'static [ToneMap] = &[Self::AgX, Self::Aces, Self::Reinhard];
    pub fn label(self) -> &'static str {
        match self {
            Self::AgX => "AgX (Blender 4.x)",
            Self::Aces => "ACES Filmic",
            Self::Reinhard => "Reinhard Soft",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenderSettings {
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    pub max_bounces: u32,
    pub exposure: f32,
    pub denoise: bool,
    #[serde(default)]
    pub bloom: f32,
    #[serde(default)]
    pub vignette: f32,
    #[serde(default)]
    pub tonemap: ToneMap,
    #[serde(default = "default_one")]
    pub contrast: f32,
    #[serde(default = "default_one")]
    pub saturation: f32,
    #[serde(default)]
    pub temperature: f32, // -1 cool .. +1 warm
    #[serde(default)]
    pub grain: f32,
}

fn default_one() -> f32 {
    1.0
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            width: 800,
            height: 450,
            samples: 64,
            max_bounces: 5,
            exposure: 1.0,
            denoise: true,
            bloom: 0.18,
            vignette: 0.18,
            tonemap: ToneMap::AgX,
            contrast: 1.0,
            saturation: 1.08,
            temperature: 0.0,
            grain: 0.0,
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoFormat {
    #[default]
    Mp4,
    Gif,
    PngSequence,
    Webm,
}

impl VideoFormat {
    pub const ALL: &'static [VideoFormat] = &[
        Self::Mp4, Self::Gif, Self::PngSequence, Self::Webm,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4 Video (H.264)",
            Self::Gif => "Animated GIF (Built-in)",
            Self::PngSequence => "PNG Image Sequence",
            Self::Webm => "WebM Video (VP9)",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Gif => "gif",
            Self::PngSequence => "",
            Self::Webm => "webm",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VideoSettings {
    pub format: VideoFormat,
    pub fps: u32,
    pub frame_start: u32,
    pub frame_end: u32,
    pub turntable_deg: f32,
    pub shutter_blur: f32,
    pub output_path: String,
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            format: VideoFormat::Mp4,
            fps: 24,
            frame_start: 1,
            frame_end: 48,
            turntable_deg: 360.0,
            shutter_blur: 0.0,
            output_path: "renderlet_anim.mp4".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub objects: Vec<ObjectNode>,
    pub materials: Vec<Material>,
    #[serde(skip)]
    pub textures: Vec<ImageTexture>,
    pub lights: Vec<Light>,
    pub world: WorldSettings,
    pub camera: Camera,
    pub render: RenderSettings,
    #[serde(default)]
    pub video: VideoSettings,
    pub frame: u32,
    pub frame_end: u32,
    pub next_id: u32,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            name: "Untitled".into(),
            objects: Vec::new(),
            materials: vec![Material::default()],
            textures: Vec::new(),
            lights: Vec::new(),
            world: WorldSettings::default(),
            camera: Camera::default(),
            render: RenderSettings::default(),
            video: VideoSettings::default(),
            frame: 1,
            frame_end: 120,
            next_id: 1,
        }
    }
}

impl Scene {
    pub fn add_primitive(&mut self, name: impl Into<String>, kind: PrimitiveKind, mat_idx: usize) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let idx = mat_idx.min(self.materials.len().saturating_sub(1));
        self.objects.push(ObjectNode::from_primitive(id, name, kind, idx));
        id
    }

    pub fn add_material(&mut self, mat: Material) -> usize {
        self.materials.push(mat);
        self.materials.len() - 1
    }

    pub fn evaluate_frame(&mut self, frame: u32) {
        self.frame = frame;
        for obj in &mut self.objects {
            obj.apply_frame(frame);
        }
    }

    pub fn total_triangles(&self) -> usize {
        self.objects.iter().filter(|o| o.visible).map(|o| o.eval_local_mesh().tri_count()).sum()
    }
}
