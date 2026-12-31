//! Three.js WebGL / D3D11 GPU viewer & headless render harness generator.
//! Bridges renderlet's pure-Rust 3D kernel & `.glb` assets directly to hardware-accelerated Three.js!

use std::fs;
use std::path::{Path, PathBuf};

const VIEWER_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<title>renderlet + Three.js Viewer</title>
<style>
*{margin:0;padding:0;box-sizing:border-box}
html,body{width:100%;height:100%;overflow:hidden;background:#162032;font-family:system-ui,-apple-system,sans-serif}
#gl{display:block;width:100%;height:100%}
#hud{position:fixed;top:12px;left:12px;padding:6px 12px;border-radius:8px;background:rgba(12,16,26,.72);color:#eef2ff;font-size:12px;pointer-events:none;backdrop-filter:blur(6px)}
</style>
<script type="importmap">{"imports":{"three":"__THREE_MAIN__","three/addons/":"__THREE_ADDONS__"}}</script>
</head>
<body>
<canvas id="gl" width="__WIDTH__" height="__HEIGHT__"></canvas>
<div id="hud">renderlet v4.1.0 + Three.js</div>
<script type="module">
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';

const W = __WIDTH__, H = __HEIGHT__, EXP = __EXPOSURE__, HEADLESS = __HEADLESS__;
if (HEADLESS) document.getElementById('hud').style.display = 'none';

const canvas = document.getElementById('gl');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance', preserveDrawingBuffer: true });
renderer.setSize(W, H, !HEADLESS);
renderer.setPixelRatio(HEADLESS ? 1 : Math.min(window.devicePixelRatio || 1, 2));
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFSoftShadowMap;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
renderer.toneMappingExposure = EXP;
renderer.outputColorSpace = THREE.SRGBColorSpace;

const scene = new THREE.Scene();
// Crisp bright sky gradient dome
const skyGeo = new THREE.SphereGeometry(400, 24, 16);
const skyMat = new THREE.ShaderMaterial({
  side: THREE.BackSide, depthWrite: false,
  vertexShader: `varying vec3 vP; void main(){ vP=normalize(position); gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.0); }`,
  fragmentShader: `varying vec3 vP; void main(){
    float h = clamp(vP.y, 0.0, 1.0);
    vec3 col = mix(vec3(0.56,0.80,0.99), vec3(0.14,0.44,0.88), smoothstep(0.0,0.58,h));
    gl_FragColor = vec4(col, 1.0);
  }`
});
scene.add(new THREE.Mesh(skyGeo, skyMat));

const hemi = new THREE.HemisphereLight('#d6ebff', '#6c7c58', 1.05);
scene.add(hemi);
const sun = new THREE.DirectionalLight('#fff3dc', 1.65);
sun.position.set(12, 24, 26);
sun.castShadow = true;
sun.shadow.mapSize.set(2048, 2048);
sun.shadow.camera.left = -28; sun.shadow.camera.right = 28; sun.shadow.camera.top = 28; sun.shadow.camera.bottom = -28;
sun.shadow.bias = -0.0006;
scene.add(sun);
const fill = new THREE.DirectionalLight('#c4dcff', 0.62);
fill.position.set(-14, 12, -16);
scene.add(fill);

const cam = new THREE.PerspectiveCamera(45, W / H, 0.05, 1200);
cam.rotation.order = 'YXZ';
const controls = HEADLESS ? null : new OrbitControls(cam, canvas);
if (controls) controls.enableDamping = true;

const loader = new GLTFLoader();
const gltf = await loader.loadAsync('./scene.glb');
const rootObj = gltf.scene;
scene.add(rootObj);

const TRUE_EMIT_RE = /(light|lamp|panel|exit|screen|glass|window|sky|neon|spark|impact|glow|gem|lantern|sign_panel|sign_rim)/i;
rootObj.traverse((o) => {
  if (o.isLight) { o.intensity = 0; o.visible = false; return; }
  if (!o.isMesh) return;
  o.castShadow = true; o.receiveShadow = true;
  const hasVC = !!(o.geometry && o.geometry.attributes && o.geometry.attributes.color);
  const ms = Array.isArray(o.material) ? o.material : [o.material];
  for (const m of ms) {
    if (!m) continue;
    if (m.map) { m.map.colorSpace = THREE.SRGBColorSpace; m.map.wrapS = m.map.wrapT = THREE.RepeatWrapping; }
    const bn = (m.name || '').split('.')[0];
    if (hasVC && /^rbx_(solid|glass|neon)/i.test(bn)) {
      m.vertexColors = true; m.color.set('#ffffff'); m.needsUpdate = true;
    }
    if (!TRUE_EMIT_RE.test(m.name || '') && !TRUE_EMIT_RE.test(bn)) {
      if (m.emissive) m.emissive.setRGB(0, 0, 0);
      m.emissiveIntensity = 0;
    }
  }
});

// Auto-frame camera cleanly onto the loaded GLB bounds
const box = new THREE.Box3().setFromObject(rootObj);
const center = box.getCenter(new THREE.Vector3());
const size = box.getSize(new THREE.Vector3());
const maxDim = Math.max(size.x, size.y, size.z, 1.0);
const dist = Math.min(Math.max(maxDim * 1.45, 3.0), 120.0);
cam.position.set(center.x + dist * 0.55, center.y + dist * 0.35, center.z + dist * 0.95);
cam.lookAt(center);
if (controls) { controls.target.copy(center); controls.update(); }

const mixer = new THREE.AnimationMixer(rootObj);
let animDur = 0;
for (const clip of gltf.animations) {
  mixer.clipAction(clip).play();
  animDur = Math.max(animDur, clip.duration || 0);
}
window.__nFrames = Math.max(1, Math.round(animDur * 24));
window.__setCamera = (pos, target, fov) => {
  cam.position.set(pos[0], pos[1], pos[2]);
  cam.lookAt(target[0], target[1], target[2]);
  if (fov) { cam.fov = fov; cam.updateProjectionMatrix(); }
};
window.__renderFrame = (fi, opts) => {
  opts = opts || {};
  if (gltf.animations.length > 0) mixer.setTime(fi / 24.0);
  if (opts.pos && opts.target) window.__setCamera(opts.pos, opts.target, opts.fov);
  if (typeof opts.exposure === 'number') renderer.toneMappingExposure = opts.exposure;
  renderer.render(scene, cam);
};

window.__renderFrame(0);
window.__ready = true;
if (!HEADLESS) {
  const clock = new THREE.Clock();
  const tick = () => {
    requestAnimationFrame(tick);
    if (gltf.animations.length > 0) mixer.update(clock.getDelta());
    controls.update();
    renderer.render(scene, cam);
  };
  tick();
}
</script></body></html>
"#;

pub struct ViewerOptions {
    pub width: u32,
    pub height: u32,
    pub exposure: f32,
    pub headless: bool,
    pub three_vendor_dir: Option<PathBuf>,
}

impl Default for ViewerOptions {
    fn default() -> Self {
        Self { width: 1080, height: 1920, exposure: 1.06, headless: true, three_vendor_dir: None }
    }
}

/// Export a self-contained Three.js WebGL viewer bundle referencing `glb_path` as `./scene.glb`.
pub fn export_three_viewer(glb_path: &Path, out_dir: &Path, opts: &ViewerOptions) -> Result<PathBuf, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir viewer: {e}"))?;
    let dst_glb = out_dir.join("scene.glb");
    if glb_path != dst_glb {
        fs::copy(glb_path, &dst_glb).map_err(|e| format!("copy glb: {e}"))?;
    }

    let (three_main, three_addons) = if let Some(ref vdir) = opts.three_vendor_dir {
        copy_local_three(vdir, out_dir)?;
        ("./vendor/three/three.module.js".to_string(), "./vendor/three/addons/".to_string())
    } else {
        (
            "https://unpkg.com/three@0.170.0/build/three.module.js".to_string(),
            "https://unpkg.com/three@0.170.0/examples/jsm/".to_string(),
        )
    };

    let html = VIEWER_HTML
        .replace("__THREE_MAIN__", &three_main)
        .replace("__THREE_ADDONS__", &three_addons)
        .replace("__WIDTH__", &opts.width.to_string())
        .replace("__HEIGHT__", &opts.height.to_string())
        .replace("__EXPOSURE__", &format!("{:.3}", opts.exposure))
        .replace("__HEADLESS__", if opts.headless { "true" } else { "false" });

    let index_path = out_dir.join("index.html");
    fs::write(&index_path, html).map_err(|e| format!("write index.html: {e}"))?;
    Ok(index_path)
}

fn copy_local_three(src_three: &Path, out_dir: &Path) -> Result<(), String> {
    let dst = out_dir.join("vendor").join("three");
    fs::create_dir_all(dst.join("addons").join("loaders")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dst.join("addons").join("controls")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dst.join("addons").join("utils")).map_err(|e| e.to_string())?;
    let pairs = [
        (src_three.join("build").join("three.module.js"), dst.join("three.module.js")),
        (src_three.join("examples").join("jsm").join("loaders").join("GLTFLoader.js"), dst.join("addons").join("loaders").join("GLTFLoader.js")),
        (src_three.join("examples").join("jsm").join("controls").join("OrbitControls.js"), dst.join("addons").join("controls").join("OrbitControls.js")),
        (src_three.join("examples").join("jsm").join("utils").join("BufferGeometryUtils.js"), dst.join("addons").join("utils").join("BufferGeometryUtils.js")),
    ];
    for (s, d) in pairs {
        if s.exists() {
            fs::copy(&s, &d).map_err(|e| format!("copy {}: {e}", s.display()))?;
        }
    }
    Ok(())
}
