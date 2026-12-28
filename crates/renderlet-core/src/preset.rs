//! Photorealistic built-in showcase scenes demonstrating glass, brass, ceramic, clearcoat & GI.

use crate::math::Vec3;
use crate::mesh::PrimitiveKind;
use crate::modifiers::Modifier;
use crate::scene::{Camera, Keyframe, Light, LightKind, Material, RenderSettings, Scene, WorldPreset, WorldSettings};

pub fn studio_still_life() -> Scene {
    let mut s = Scene {
        name: "Studio Still Life".into(),
        world: WorldSettings {
            preset: WorldPreset::StudioSoftbox,
            strength: 0.95,
            ..Default::default()
        },
        camera: Camera {
            location: Vec3::new(4.9, -5.8, 2.35),
            target: Vec3::new(0.05, 0.15, 0.82),
            fov_deg: 35.0,
            aperture: 0.025,
            focus_dist: 7.4,
        },
        render: RenderSettings {
            width: 960,
            height: 540,
            samples: 48,
            max_bounces: 6,
            exposure: 0.62,
            denoise: true,
        },
        materials: Vec::new(),
        ..Default::default()
    };

    let m_floor = s.add_material(Material {
        name: "Studio Checker".into(),
        base_color: [0.16, 0.17, 0.19],
        checker: true,
        checker_color: [0.06, 0.065, 0.075],
        checker_scale: 0.85,
        roughness: 0.34,
        ..Default::default()
    });
    let m_gold = s.add_material(Material {
        name: "Brushed Gold".into(),
        base_color: [0.95, 0.72, 0.24],
        metallic: 1.0,
        roughness: 0.14,
        ..Default::default()
    });
    let m_glass = s.add_material(Material {
        name: "Optical Glass".into(),
        base_color: [0.90, 0.97, 1.0],
        roughness: 0.025,
        transmission: 0.95,
        ior: 1.52,
        ..Default::default()
    });
    let m_ceramic = s.add_material(Material {
        name: "Crimson Ceramic".into(),
        base_color: [0.58, 0.06, 0.055],
        roughness: 0.15,
        clearcoat: 0.95,
        ..Default::default()
    });
    let m_chrome = s.add_material(Material {
        name: "Mirror Chrome".into(),
        base_color: [0.92, 0.94, 0.96],
        metallic: 1.0,
        roughness: 0.04,
        ..Default::default()
    });
    let m_glow = s.add_material(Material {
        name: "Warm Filament".into(),
        base_color: [1.0, 0.85, 0.55],
        emission: [1.0, 0.65, 0.24],
        emission_strength: 6.0,
        roughness: 0.2,
        ..Default::default()
    });

    // Studio floor
    let fl = s.add_primitive("StudioFloor", PrimitiveKind::Plane, m_floor);
    s.objects.iter_mut().find(|o| o.id == fl).unwrap().scale = Vec3::new(3.5, 3.5, 1.0);

    // Centerpiece Crimson Glazed Vase (smooth subdivided!)
    let vase = s.add_primitive("CeramicVase", PrimitiveKind::Vase, m_ceramic);
    {
        let o = s.objects.iter_mut().find(|o| o.id == vase).unwrap();
        o.location = Vec3::new(-0.05, 0.15, 0.92);
        o.scale = Vec3::splat(1.42);
        o.keyframes = vec![
            Keyframe { frame: 1, location: o.location, rotation: Vec3::ZERO, scale: o.scale },
            Keyframe { frame: 60, location: o.location + Vec3::new(0.0, 0.0, 0.18), rotation: Vec3::new(0.0, 0.0, 180.0), scale: o.scale },
            Keyframe { frame: 120, location: o.location, rotation: Vec3::new(0.0, 0.0, 360.0), scale: o.scale },
        ];
    }

    // Optical Refractive Glass Sphere (cleanly separated from vase!)
    let sph = s.add_primitive("GlassSphere", PrimitiveKind::UvSphere, m_glass);
    {
        let o = s.objects.iter_mut().find(|o| o.id == sph).unwrap();
        o.location = Vec3::new(1.52, -0.92, 0.68);
        o.scale = Vec3::splat(1.04);
    }

    // Brushed Gold Torus Sculpt
    let tor = s.add_primitive("GoldTorus", PrimitiveKind::Torus, m_gold);
    {
        let o = s.objects.iter_mut().find(|o| o.id == tor).unwrap();
        o.location = Vec3::new(-1.62, -0.52, 0.74);
        o.rotation = Vec3::new(58.0, 14.0, -25.0);
        o.scale = Vec3::splat(1.16);
        o.keyframes = vec![
            Keyframe { frame: 1, location: o.location, rotation: o.rotation, scale: o.scale },
            Keyframe { frame: 120, location: o.location, rotation: Vec3::new(58.0, 14.0, 335.0), scale: o.scale },
        ];
    }

    // Mirror Chrome Helix Coil
    let hx = s.add_primitive("ChromeHelix", PrimitiveKind::Helix, m_chrome);
    {
        let o = s.objects.iter_mut().find(|o| o.id == hx).unwrap();
        o.location = Vec3::new(1.38, 1.38, 0.80);
        o.scale = Vec3::splat(1.12);
    }

    // Warm Floating Filament Orb
    let gl = s.add_primitive("FilamentOrb", PrimitiveKind::UvSphere, m_glow);
    {
        let o = s.objects.iter_mut().find(|o| o.id == gl).unwrap();
        o.location = Vec3::new(-1.05, 1.75, 1.42);
        o.scale = Vec3::splat(0.32);
    }

    // Balanced dramatic 3-point studio lighting (deep shadows + silky speculars!)
    s.lights = vec![
        Light { name: "Key Light".into(), kind: LightKind::Point, position: Vec3::new(5.2, -3.8, 5.4), direction: Vec3::ZERO, color: [1.0, 0.91, 0.78], energy: 22.0, radius: 1.4, visible: true },
        Light { name: "Fill Light".into(), kind: LightKind::Point, position: Vec3::new(-5.5, -2.5, 3.6), direction: Vec3::ZERO, color: [0.58, 0.78, 1.0], energy: 10.5, radius: 2.2, visible: true },
        Light { name: "Rim Light".into(), kind: LightKind::Point, position: Vec3::new(-1.2, 5.6, 4.6), direction: Vec3::ZERO, color: [1.0, 0.94, 0.86], energy: 16.0, radius: 1.5, visible: true },
    ];
    s
}

pub fn default_cube_scene() -> Scene {
    let mut s = Scene {
        name: "Default Cube".into(),
        world: WorldSettings { preset: WorldPreset::DaylightSky, ..Default::default() },
        camera: Camera {
            location: Vec3::new(5.2, -5.8, 3.4),
            target: Vec3::new(0.0, 0.0, 0.85),
            fov_deg: 38.0,
            aperture: 0.0,
            focus_dist: 7.8,
        },
        materials: Vec::new(),
        ..Default::default()
    };
    let m_ground = s.add_material(Material {
        name: "Grid Floor".into(),
        base_color: [0.46, 0.47, 0.49],
        checker: true,
        checker_color: [0.28, 0.29, 0.31],
        checker_scale: 0.5,
        roughness: 0.65,
        ..Default::default()
    });
    let m_cube = s.add_material(Material {
        name: "Material.001".into(),
        base_color: [0.80, 0.80, 0.82],
        roughness: 0.42,
        ..Default::default()
    });
    let fl = s.add_primitive("Ground", PrimitiveKind::Plane, m_ground);
    s.objects.iter_mut().find(|o| o.id == fl).unwrap().scale = Vec3::new(3.0, 3.0, 1.0);
    let cube = s.add_primitive("Cube", PrimitiveKind::Cube, m_cube);
    s.objects.iter_mut().find(|o| o.id == cube).unwrap().location = Vec3::new(0.0, 0.0, 1.0);
    s.lights = vec![
        Light { name: "Sun".into(), kind: LightKind::Sun, position: Vec3::new(4.0, -4.0, 6.0), direction: Vec3::new(-0.55, 0.42, -0.72), color: [1.0, 0.96, 0.88], energy: 3.2, radius: 0.6, visible: true },
        Light { name: "Light".into(), kind: LightKind::Point, position: Vec3::new(4.0, 1.0, 5.9), direction: Vec3::ZERO, color: [1.0, 0.95, 0.9], energy: 28.0, radius: 1.0, visible: true },
    ];
    s
}

pub fn studio_stage() -> Scene {
    let mut s = Scene {
        name: "Studio Stage".into(),
        world: WorldSettings { preset: WorldPreset::StudioSoftbox, strength: 0.95, ..Default::default() },
        camera: Camera {
            location: Vec3::new(4.9, -5.8, 2.35),
            target: Vec3::new(0.0, 0.0, 0.85),
            fov_deg: 35.0,
            aperture: 0.02,
            focus_dist: 7.4,
        },
        render: RenderSettings { width: 800, height: 450, samples: 40, max_bounces: 6, exposure: 0.62, denoise: true },
        materials: Vec::new(),
        ..Default::default()
    };
    let m_floor = s.add_material(Material {
        name: "Studio Checker".into(),
        base_color: [0.16, 0.17, 0.19],
        checker: true,
        checker_color: [0.06, 0.065, 0.075],
        checker_scale: 0.85,
        roughness: 0.34,
        ..Default::default()
    });
    let fl = s.add_primitive("StudioFloor", PrimitiveKind::Plane, m_floor);
    s.objects.iter_mut().find(|o| o.id == fl).unwrap().scale = Vec3::new(3.5, 3.5, 1.0);
    s.lights = vec![
        Light { name: "Key Light".into(), kind: LightKind::Point, position: Vec3::new(5.2, -3.8, 5.4), direction: Vec3::ZERO, color: [1.0, 0.91, 0.78], energy: 22.0, radius: 1.4, visible: true },
        Light { name: "Fill Light".into(), kind: LightKind::Point, position: Vec3::new(-5.5, -2.5, 3.6), direction: Vec3::ZERO, color: [0.58, 0.78, 1.0], energy: 10.5, radius: 2.2, visible: true },
        Light { name: "Rim Light".into(), kind: LightKind::Point, position: Vec3::new(-1.2, 5.6, 4.6), direction: Vec3::ZERO, color: [1.0, 0.94, 0.86], energy: 16.0, radius: 1.5, visible: true },
    ];
    s
}

pub fn golden_archway() -> Scene {
    let mut s = Scene {
        name: "Golden Archway".into(),
        world: WorldSettings { preset: WorldPreset::GoldenHour, sun_azimuth_deg: 58.0, strength: 0.78, ..Default::default() },
        camera: Camera {
            location: Vec3::new(4.6, -6.2, 1.9),
            target: Vec3::new(0.0, 0.0, 1.25),
            fov_deg: 40.0,
            aperture: 0.025,
            focus_dist: 7.8,
        },
        render: RenderSettings { width: 960, height: 540, samples: 48, max_bounces: 6, exposure: 0.48, denoise: true },
        materials: Vec::new(),
        ..Default::default()
    };
    let m_sand = s.add_material(Material { name: "Travertine".into(), base_color: [0.80, 0.72, 0.58], roughness: 0.78, ..Default::default() });
    let m_stone = s.add_material(Material { name: "Limestone".into(), base_color: [0.86, 0.81, 0.71], roughness: 0.72, ..Default::default() });
    let m_gold = s.add_material(Material { name: "Polished Brass".into(), base_color: [0.95, 0.74, 0.30], metallic: 1.0, roughness: 0.14, ..Default::default() });
    let m_glass = s.add_material(Material { name: "Amber Glass".into(), base_color: [1.0, 0.86, 0.65], transmission: 0.9, roughness: 0.05, ior: 1.5, ..Default::default() });

    let fl = s.add_primitive("Courtyard", PrimitiveKind::Plane, m_sand);
    s.objects.iter_mut().find(|o| o.id == fl).unwrap().scale = Vec3::new(4.0, 4.0, 1.0);

    let arch = s.add_primitive("RomanArch", PrimitiveKind::Arch, m_stone);
    {
        let o = s.objects.iter_mut().find(|o| o.id == arch).unwrap();
        o.location = Vec3::new(0.0, 0.6, 1.1);
        o.scale = Vec3::splat(2.15);
    }
    for x in [-1.55, 1.55] {
        let p = s.add_primitive("Pillar", PrimitiveKind::Cylinder, m_stone);
        let o = s.objects.iter_mut().find(|o| o.id == p).unwrap();
        o.location = Vec3::new(x, 0.6, 0.55);
        o.scale = Vec3::new(0.95, 0.95, 0.92);
    }
    let orb = s.add_primitive("BrassSphere", PrimitiveKind::UvSphere, m_gold);
    s.objects.iter_mut().find(|o| o.id == orb).unwrap().location = Vec3::new(0.0, 0.6, 0.68);
    let glass_t = s.add_primitive("TwistedCrystal", PrimitiveKind::Cube, m_glass);
    {
        let o = s.objects.iter_mut().find(|o| o.id == glass_t).unwrap();
        o.location = Vec3::new(0.0, -1.6, 0.72);
        o.scale = Vec3::new(0.45, 0.45, 0.72);
        o.modifiers.push(Modifier::Subdivide { levels: 1 });
        o.modifiers.push(Modifier::Twist { angle_deg: 65.0 });
    }
    s.lights = vec![
        Light { name: "Low Sun".into(), kind: LightKind::Sun, position: Vec3::new(8.0, 5.0, 3.0), direction: Vec3::new(-0.72, -0.52, -0.26), color: [1.0, 0.70, 0.36], energy: 4.2, radius: 0.9, visible: true },
    ];
    s
}
