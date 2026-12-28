//! Declarative pipe DSL ("renderlet-pipe") for headless CLI & AI agent scripting.

use crate::math::Vec3;
use crate::mesh::PrimitiveKind;
use crate::modifiers::Modifier;
use crate::scene::{Material, Scene};

pub fn eval_script(src: &str, base: Option<Scene>) -> Result<Scene, String> {
    let mut scene = base.unwrap_or_else(crate::preset::studio_still_life);
    for (ln, raw) in src.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() { continue; }
        let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
        let (name, prim_expr) = if let Some((lhs, rhs)) = parts[0].split_once('=') {
            (lhs.trim().to_string(), rhs.trim())
        } else {
            (format!("Obj{}", scene.next_id), parts[0])
        };

        let kind = match prim_expr.to_lowercase().as_str() {
            "cube" | "box" => PrimitiveKind::Cube,
            "sphere" | "uvsphere" => PrimitiveKind::UvSphere,
            "icosphere" => PrimitiveKind::Icosphere,
            "cylinder" | "cyl" => PrimitiveKind::Cylinder,
            "cone" => PrimitiveKind::Cone,
            "torus" => PrimitiveKind::Torus,
            "plane" => PrimitiveKind::Plane,
            "arch" => PrimitiveKind::Arch,
            "vase" => PrimitiveKind::Vase,
            "helix" => PrimitiveKind::Helix,
            "diamond" | "gem" => PrimitiveKind::Diamond,
            "ring" | "halo" => PrimitiveKind::Ring,
            other => return Err(format!("line {}: unknown primitive '{other}'", ln + 1)),
        };

        let id = scene.add_primitive(name, kind, 0);
        for op in &parts[1..] {
            let nums = parse_nums(op);
            let op_name = op.split('(').next().unwrap_or("").trim().to_lowercase();
            let obj = scene.objects.iter_mut().find(|o| o.id == id).unwrap();
            match op_name.as_str() {
                "move" | "loc" if nums.len() >= 3 => obj.location = Vec3::new(nums[0], nums[1], nums[2]),
                "rot" if nums.len() >= 3 => obj.rotation = Vec3::new(nums[0], nums[1], nums[2]),
                "scale" if nums.len() == 1 => obj.scale = Vec3::splat(nums[0]),
                "scale" if nums.len() >= 3 => obj.scale = Vec3::new(nums[0], nums[1], nums[2]),
                "subdiv" | "subsurf" => obj.modifiers.push(Modifier::Subdivide { levels: nums.first().copied().unwrap_or(1.0) as u32 }),
                "twist" => obj.modifiers.push(Modifier::Twist { angle_deg: nums.first().copied().unwrap_or(45.0) }),
                "mirror" => obj.modifiers.push(Modifier::Mirror { axis: nums.first().copied().unwrap_or(0.0) as u8 }),
                "displace" => obj.modifiers.push(Modifier::Displace { strength: nums.first().copied().unwrap_or(0.1), scale: nums.get(1).copied().unwrap_or(3.0) }),
                "mat" | "color" if nums.len() >= 3 => {
                    let mat = Material {
                        name: format!("Mat_{}", scene.materials.len()),
                        base_color: [nums[0], nums[1], nums[2]],
                        metallic: nums.get(3).copied().unwrap_or(0.0),
                        roughness: nums.get(4).copied().unwrap_or(0.35),
                        transmission: nums.get(5).copied().unwrap_or(0.0),
                        ..Default::default()
                    };
                    let mi = scene.add_material(mat);
                    scene.objects.iter_mut().find(|o| o.id == id).unwrap().material_index = mi;
                }
                _ => return Err(format!("line {}: invalid op '{op}'", ln + 1)),
            }
        }
    }
    Ok(scene)
}

fn parse_nums(s: &str) -> Vec<f32> {
    let Some(start) = s.find('(') else { return Vec::new(); };
    let end = s.rfind(')').unwrap_or(s.len());
    s[start + 1..end].split(',').filter_map(|t| t.trim().parse::<f32>().ok()).collect()
}
