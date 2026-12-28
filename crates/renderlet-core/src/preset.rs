//! Photorealistic built-in showcase scenes demonstrating glass, brass, ceramic, clearcoat & GI.

use crate::math::Vec3;
use crate::mesh::PrimitiveKind;
use crate::modifiers::Modifier;
use crate::scene::{Camera, Keyframe, Light, LightKind, Material, ProceduralTex, RenderSettings, Scene, WorldPreset, WorldSettings};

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
            bloom: 0.22,
            vignette: 0.16,
            ..Default::default()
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
        render: RenderSettings { width: 800, height: 450, samples: 40, max_bounces: 6, exposure: 0.62, denoise: true, bloom: 0.18, vignette: 0.14, ..Default::default() },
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
        render: RenderSettings { width: 960, height: 540, samples: 48, max_bounces: 6, exposure: 0.48, denoise: true, bloom: 0.20, vignette: 0.14, ..Default::default() },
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

/// Classic Cornell Prism — physically-based red/teal GI color-bleeding stress test with glass & chrome.
pub fn cornell_prism() -> Scene {
    let mut s = Scene {
        name: "Cornell Prism GI".into(),
        world: WorldSettings {
            preset: WorldPreset::SolidColor,
            color: [0.015, 0.016, 0.02],
            strength: 1.0,
            ..Default::default()
        },
        camera: Camera {
            location: Vec3::new(0.0, -5.65, 1.55),
            target: Vec3::new(0.0, 0.35, 1.35),
            fov_deg: 40.0,
            aperture: 0.015,
            focus_dist: 6.0,
        },
        render: RenderSettings {
            width: 960,
            height: 540,
            samples: 64,
            max_bounces: 5,
            exposure: 0.24,
            denoise: true,
            bloom: 0.08,
            vignette: 0.20,
            ..Default::default()
        },
        materials: Vec::new(),
        ..Default::default()
    };

    let m_white = s.add_material(Material { name: "Matte Plaster".into(), base_color: [0.80, 0.78, 0.75], roughness: 0.88, ..Default::default() });
    let m_red = s.add_material(Material { name: "Vermilion Wall".into(), base_color: [0.78, 0.09, 0.08], roughness: 0.82, ..Default::default() });
    let m_teal = s.add_material(Material { name: "Teal Wall".into(), base_color: [0.07, 0.56, 0.54], roughness: 0.82, ..Default::default() });
    let m_floor = s.add_material(Material { name: "Check Marble".into(), base_color: [0.76, 0.75, 0.72], checker_color: [0.22, 0.23, 0.25], procedural: ProceduralTex::Marble, checker_scale: 0.75, roughness: 0.28, ..Default::default() });
    let m_glass = s.add_material(Material { name: "Aqua Crystal".into(), base_color: [0.78, 0.96, 1.0], roughness: 0.02, transmission: 0.96, ior: 1.54, ..Default::default() });
    let m_gold = s.add_material(Material { name: "Mirror Gold".into(), base_color: [0.98, 0.76, 0.26], metallic: 1.0, roughness: 0.09, ..Default::default() });
    let m_chrome = s.add_material(Material { name: "Chrome".into(), base_color: [0.94, 0.96, 0.99], metallic: 1.0, roughness: 0.03, ..Default::default() });
    let m_lamp = s.add_material(Material { name: "Softbox Panel".into(), base_color: [1.0, 0.95, 0.86], emission: [1.0, 0.92, 0.78], emission_strength: 4.5, roughness: 0.4, ..Default::default() });

    // Enclosure box walls
    let fl = s.add_primitive("Floor", PrimitiveKind::Plane, m_floor);
    s.objects.iter_mut().find(|o| o.id == fl).unwrap().scale = Vec3::new(0.45, 0.45, 1.0);

    let back = s.add_primitive("BackWall", PrimitiveKind::Cube, m_white);
    { let o = s.objects.iter_mut().find(|o| o.id == back).unwrap(); o.location = Vec3::new(0.0, 2.5, 1.7); o.scale = Vec3::new(2.8, 0.12, 1.9); }

    let ceil = s.add_primitive("Ceiling", PrimitiveKind::Cube, m_white);
    { let o = s.objects.iter_mut().find(|o| o.id == ceil).unwrap(); o.location = Vec3::new(0.0, 0.2, 3.45); o.scale = Vec3::new(2.8, 2.6, 0.12); }

    let lw = s.add_primitive("LeftWall_Red", PrimitiveKind::Cube, m_red);
    { let o = s.objects.iter_mut().find(|o| o.id == lw).unwrap(); o.location = Vec3::new(-2.45, 0.2, 1.7); o.scale = Vec3::new(0.12, 2.6, 1.9); }

    let rw = s.add_primitive("RightWall_Teal", PrimitiveKind::Cube, m_teal);
    { let o = s.objects.iter_mut().find(|o| o.id == rw).unwrap(); o.location = Vec3::new(2.45, 0.2, 1.7); o.scale = Vec3::new(0.12, 2.6, 1.9); }

    let panel = s.add_primitive("CeilingLight", PrimitiveKind::Cube, m_lamp);
    { let o = s.objects.iter_mut().find(|o| o.id == panel).unwrap(); o.location = Vec3::new(0.0, 0.35, 3.30); o.scale = Vec3::new(1.05, 0.85, 0.04); }

    // Pedestal + faceted diamond prism
    let ped = s.add_primitive("GoldPedestal", PrimitiveKind::Cube, m_gold);
    { let o = s.objects.iter_mut().find(|o| o.id == ped).unwrap(); o.location = Vec3::new(-0.92, 0.82, 0.56); o.rotation = Vec3::new(0.0, 0.0, 26.0); o.scale = Vec3::new(0.55, 0.55, 0.56); }

    let gem = s.add_primitive("CrystalDiamond", PrimitiveKind::Diamond, m_glass);
    { let o = s.objects.iter_mut().find(|o| o.id == gem).unwrap(); o.location = Vec3::new(-0.92, 0.82, 1.66); o.rotation = Vec3::new(8.0, 0.0, 18.0); o.scale = Vec3::splat(0.95); }

    // Refractive sphere
    let sph = s.add_primitive("GlassSphere", PrimitiveKind::UvSphere, m_glass);
    { let o = s.objects.iter_mut().find(|o| o.id == sph).unwrap(); o.location = Vec3::new(0.88, -0.05, 0.72); o.scale = Vec3::splat(1.12); }

    // Mirror chrome torus behind
    let ico = s.add_primitive("ChromeSculpt", PrimitiveKind::Icosphere, m_chrome);
    { let o = s.objects.iter_mut().find(|o| o.id == ico).unwrap(); o.location = Vec3::new(0.12, 1.38, 0.66); o.scale = Vec3::splat(1.02); }

    s.lights = vec![
        Light { name: "Overhead Area".into(), kind: LightKind::Point, position: Vec3::new(0.0, 0.35, 3.05), direction: Vec3::ZERO, color: [1.0, 0.93, 0.82], energy: 14.0, radius: 1.8, visible: true },
        Light { name: "Front Fill".into(), kind: LightKind::Point, position: Vec3::new(0.0, -3.5, 2.2), direction: Vec3::ZERO, color: [0.85, 0.92, 1.0], energy: 2.2, radius: 2.5, visible: true },
    ];
    s
}

/// Neon Cyber Core — moody night cyclorama, volumetric blue haze, emissive halo rings & bloom!
pub fn cyber_neon() -> Scene {
    let mut s = Scene {
        name: "Neon Cyber Core".into(),
        world: WorldSettings {
            preset: WorldPreset::NightCity,
            strength: 0.65,
            fog_density: 0.048,
            fog_color: [0.03, 0.06, 0.14],
            ..Default::default()
        },
        camera: Camera {
            location: Vec3::new(4.2, -5.8, 1.85),
            target: Vec3::new(0.0, 0.25, 1.15),
            fov_deg: 38.0,
            aperture: 0.03,
            focus_dist: 7.2,
        },
        render: RenderSettings {
            width: 960,
            height: 540,
            samples: 56,
            max_bounces: 5,
            exposure: 0.74,
            denoise: true,
            bloom: 0.38,
            vignette: 0.30,
            ..Default::default()
        },
        materials: Vec::new(),
        ..Default::default()
    };

    let m_asphalt = s.add_material(Material { name: "Wet Slate".into(), base_color: [0.09, 0.10, 0.13], checker_color: [0.03, 0.035, 0.05], procedural: ProceduralTex::Checker, checker_scale: 1.1, metallic: 0.25, roughness: 0.12, clearcoat: 1.0, ..Default::default() });
    let m_cyan = s.add_material(Material { name: "Cyan Neon".into(), base_color: [0.22, 0.92, 1.0], emission: [0.12, 0.88, 1.0], emission_strength: 5.8, roughness: 0.2, ..Default::default() });
    let m_magenta = s.add_material(Material { name: "Magenta Neon".into(), base_color: [1.0, 0.20, 0.70], emission: [1.0, 0.14, 0.64], emission_strength: 5.4, roughness: 0.2, ..Default::default() });
    let m_amber = s.add_material(Material { name: "Solar Core".into(), base_color: [1.0, 0.70, 0.22], emission: [1.0, 0.52, 0.14], emission_strength: 5.2, roughness: 0.15, ..Default::default() });
    let m_obsidian = s.add_material(Material { name: "Obsidian Metal".into(), base_color: [0.18, 0.20, 0.26], metallic: 1.0, roughness: 0.08, procedural: ProceduralTex::Brushed, checker_scale: 1.6, ..Default::default() });
    let m_chrome = s.add_material(Material { name: "Mirror Chrome".into(), base_color: [0.94, 0.97, 1.0], metallic: 1.0, roughness: 0.035, ..Default::default() });

    let fl = s.add_primitive("WetFloor", PrimitiveKind::Plane, m_asphalt);
    s.objects.iter_mut().find(|o| o.id == fl).unwrap().scale = Vec3::new(3.8, 3.8, 1.0);

    // Outer Cyan Neon Ring
    let r1 = s.add_primitive("CyanHalo", PrimitiveKind::Ring, m_cyan);
    { let o = s.objects.iter_mut().find(|o| o.id == r1).unwrap(); o.location = Vec3::new(0.0, 0.35, 1.48); o.rotation = Vec3::new(90.0, 0.0, -18.0); o.scale = Vec3::splat(2.15); }

    // Inner Magenta Ring
    let r2 = s.add_primitive("MagentaHalo", PrimitiveKind::Ring, m_magenta);
    { let o = s.objects.iter_mut().find(|o| o.id == r2).unwrap(); o.location = Vec3::new(0.0, 0.35, 1.48); o.rotation = Vec3::new(72.0, 28.0, 14.0); o.scale = Vec3::splat(1.52); }

    // Floating Chrome Core Sphere + Glowing Diamond Heart
    let core = s.add_primitive("SolarDiamond", PrimitiveKind::Diamond, m_amber);
    { let o = s.objects.iter_mut().find(|o| o.id == core).unwrap(); o.location = Vec3::new(0.0, 0.35, 1.50); o.scale = Vec3::splat(0.75); o.keyframes = vec![
        Keyframe { frame: 1, location: o.location, rotation: Vec3::ZERO, scale: o.scale },
        Keyframe { frame: 120, location: o.location + Vec3::new(0.0, 0.0, 0.14), rotation: Vec3::new(0.0, 0.0, 360.0), scale: o.scale },
    ]; }

    // Flanking Obsidian Monoliths
    for (x, rot) in [(-2.35, 18.0), (2.35, -18.0)] {
        let m = s.add_primitive("Monolith", PrimitiveKind::Cube, m_obsidian);
        let o = s.objects.iter_mut().find(|o| o.id == m).unwrap();
        o.location = Vec3::new(x, 1.45, 1.55);
        o.rotation = Vec3::new(0.0, 0.0, rot);
        o.scale = Vec3::new(0.36, 0.36, 1.55);
    }

    // Mirror Chrome Spheres reflecting neon halos
    for (x, y, sc) in [(-1.38, -0.78, 0.62), (1.42, -0.62, 0.50)] {
        let sp = s.add_primitive("ChromeOrb", PrimitiveKind::UvSphere, m_chrome);
        let o = s.objects.iter_mut().find(|o| o.id == sp).unwrap();
        o.location = Vec3::new(x, y, sc * 0.65);
        o.scale = Vec3::splat(sc);
    }

    s.lights = vec![
        Light { name: "Cyan Key".into(), kind: LightKind::Point, position: Vec3::new(-3.2, -2.5, 2.8), direction: Vec3::ZERO, color: [0.2, 0.9, 1.0], energy: 26.0, radius: 1.6, visible: true },
        Light { name: "Magenta Rim".into(), kind: LightKind::Point, position: Vec3::new(3.4, 2.2, 3.0), direction: Vec3::ZERO, color: [1.0, 0.25, 0.72], energy: 28.0, radius: 1.6, visible: true },
        Light { name: "Warm Core".into(), kind: LightKind::Point, position: Vec3::new(0.0, 0.35, 1.5), direction: Vec3::ZERO, color: [1.0, 0.68, 0.28], energy: 14.0, radius: 0.6, visible: true },
    ];
    s
}

/// Sculpture Gallery — Daylight architectural showcase featuring marble, wood, jade & brushed bronze!
pub fn sculpture_gallery() -> Scene {
    let mut s = Scene {
        name: "Sculpture Gallery".into(),
        world: WorldSettings {
            preset: WorldPreset::DaylightSky,
            sun_elevation_deg: 34.0,
            sun_azimuth_deg: 118.0,
            strength: 0.85,
            fog_density: 0.012,
            fog_color: [0.68, 0.78, 0.92],
            ..Default::default()
        },
        camera: Camera {
            location: Vec3::new(5.1, -6.1, 2.45),
            target: Vec3::new(0.0, 0.2, 1.05),
            fov_deg: 36.0,
            aperture: 0.02,
            focus_dist: 8.1,
        },
        render: RenderSettings {
            width: 960,
            height: 540,
            samples: 56,
            max_bounces: 6,
            exposure: 0.44,
            denoise: true,
            bloom: 0.14,
            vignette: 0.12,
            ..Default::default()
        },
        materials: Vec::new(),
        ..Default::default()
    };

    let m_marble = s.add_material(Material { name: "Carrara Marble".into(), base_color: [0.92, 0.90, 0.87], checker_color: [0.46, 0.47, 0.50], procedural: ProceduralTex::Marble, checker_scale: 0.9, roughness: 0.18, clearcoat: 0.65, ..Default::default() });
    let m_walnut = s.add_material(Material { name: "Walnut Plinth".into(), base_color: [0.44, 0.24, 0.12], procedural: ProceduralTex::Wood, checker_scale: 1.4, roughness: 0.36, clearcoat: 0.35, ..Default::default() });
    let m_jade = s.add_material(Material { name: "Imperial Jade".into(), base_color: [0.09, 0.54, 0.38], roughness: 0.12, clearcoat: 0.9, ..Default::default() });
    let m_bronze = s.add_material(Material { name: "Antique Bronze".into(), base_color: [0.76, 0.54, 0.28], metallic: 1.0, roughness: 0.22, procedural: ProceduralTex::Brushed, checker_scale: 1.4, ..Default::default() });
    let m_glass = s.add_material(Material { name: "Prism Glass".into(), base_color: [0.94, 0.97, 1.0], transmission: 0.94, roughness: 0.03, ior: 1.56, ..Default::default() });

    let fl = s.add_primitive("MarbleFloor", PrimitiveKind::Plane, m_marble);
    s.objects.iter_mut().find(|o| o.id == fl).unwrap().scale = Vec3::new(3.8, 3.8, 1.0);

    // Centerpiece Walnut Plinth + Jade Vase
    let p1 = s.add_primitive("WalnutPlinth", PrimitiveKind::Cube, m_walnut);
    { let o = s.objects.iter_mut().find(|o| o.id == p1).unwrap(); o.location = Vec3::new(0.0, 0.25, 0.48); o.scale = Vec3::new(0.68, 0.68, 0.48); }

    let vase = s.add_primitive("JadeVase", PrimitiveKind::Vase, m_jade);
    { let o = s.objects.iter_mut().find(|o| o.id == vase).unwrap(); o.location = Vec3::new(0.0, 0.25, 1.85); o.scale = Vec3::splat(1.38); }

    // Left Bronze Helix + Right Glass Diamond
    let hx = s.add_primitive("BronzeHelix", PrimitiveKind::Helix, m_bronze);
    { let o = s.objects.iter_mut().find(|o| o.id == hx).unwrap(); o.location = Vec3::new(-1.85, 0.1, 1.05); o.scale = Vec3::splat(1.32); }

    let dm = s.add_primitive("PrismGem", PrimitiveKind::Diamond, m_glass);
    { let o = s.objects.iter_mut().find(|o| o.id == dm).unwrap(); o.location = Vec3::new(1.78, -0.35, 1.08); o.scale = Vec3::splat(1.22); }

    // Rear Architectural Arch
    let arch = s.add_primitive("GalleryArch", PrimitiveKind::Arch, m_marble);
    { let o = s.objects.iter_mut().find(|o| o.id == arch).unwrap(); o.location = Vec3::new(0.0, 2.25, 0.05); o.scale = Vec3::new(3.2, 1.6, 3.1); }

    s.lights = vec![
        Light { name: "Gallery Sun".into(), kind: LightKind::Sun, position: Vec3::new(6.0, -4.0, 8.0), direction: Vec3::new(-0.52, 0.45, -0.72), color: [1.0, 0.94, 0.84], energy: 3.6, radius: 0.7, visible: true },
        Light { name: "Sky Bounce".into(), kind: LightKind::Point, position: Vec3::new(-4.5, -3.5, 4.2), direction: Vec3::ZERO, color: [0.68, 0.84, 1.0], energy: 14.0, radius: 2.8, visible: true },
    ];
    s
}
