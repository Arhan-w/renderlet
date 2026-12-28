//! Real Video & Animation Renderer for renderlet v3.0:
//! - H.264 `.mp4` & VP9 `.webm` streaming pipe via FFmpeg (zero temp frame bloat on disk!)
//! - Pure-Rust zero-dependency Animated GIF89a encoder (6x6x6 + grayscale palette + LZW)
//! - Blender-style PNG Image Sequence output (`frame_0001.png`, ...)
//! - 360-degree Turntable Camera orbit & temporal sub-frame Motion Blur!

use crate::bvh::Bvh;
use crate::io::save_png;
use crate::math::Vec3;
use crate::pathtracer::{render_samples, FrameBuffer};
use crate::scene::{Scene, VideoFormat};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct AnimProgress {
    pub frame_idx: u32,
    pub total_frames: u32,
    pub frame_num: u32,
    pub elapsed_s: f32,
    pub last_rgba: Option<Vec<u8>>,
}

/// Detect whether `ffmpeg` is available on `PATH`.
pub fn has_ffmpeg() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Render an animation across `scene.video.frame_start..=scene.video.frame_end`.
pub fn render_animation<F>(
    base_scene: &Scene,
    output_path: &Path,
    cancel: &AtomicBool,
    mut on_frame: F,
) -> Result<String, String>
where
    F: FnMut(AnimProgress),
{
    let w = base_scene.render.width.max(64) & !1; // even width required by yuv420p
    let h = base_scene.render.height.max(64) & !1; // even height required by yuv420p
    let spp = base_scene.render.samples.max(1);
    let fps = base_scene.video.fps.clamp(1, 60);
    let f_start = base_scene.video.frame_start.max(1);
    let f_end = base_scene.video.frame_end.max(f_start);
    let total = f_end - f_start + 1;
    let format = base_scene.video.format;
    let turntable = base_scene.video.turntable_deg;
    let blur = base_scene.video.shutter_blur.clamp(0.0, 1.0);
    let t0 = Instant::now();

    // Base camera offset for turntable orbit
    let base_target = base_scene.camera.target;
    let base_offset = base_scene.camera.location - base_target;

    // Optional streaming FFmpeg child process (MP4 / WebM)
    let mut ff_child = match format {
        VideoFormat::Mp4 => {
            if !has_ffmpeg() {
                return Err("ffmpeg not found on PATH (choose GIF or PNG Sequence, or install ffmpeg)".into());
            }
            let mut cmd = Command::new("ffmpeg");
            cmd.args([
                "-y",
                "-f", "rawvideo",
                "-pixel_format", "rgba",
                "-video_size", &format!("{w}x{h}"),
                "-framerate", &fps.to_string(),
                "-i", "pipe:0",
                "-c:v", "libx264",
                "-preset", "medium",
                "-crf", "20",
                "-pix_fmt", "yuv420p",
                "-movflags", "+faststart",
            ])
            .arg(output_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
            Some(cmd.spawn().map_err(|e| format!("spawn ffmpeg: {e}"))?)
        }
        VideoFormat::Webm => {
            if !has_ffmpeg() {
                return Err("ffmpeg not found on PATH (choose GIF or PNG Sequence, or install ffmpeg)".into());
            }
            let mut cmd = Command::new("ffmpeg");
            cmd.args([
                "-y",
                "-f", "rawvideo",
                "-pixel_format", "rgba",
                "-video_size", &format!("{w}x{h}"),
                "-framerate", &fps.to_string(),
                "-i", "pipe:0",
                "-c:v", "libvpx-vp9",
                "-b:v", "0",
                "-crf", "28",
                "-pix_fmt", "yuv420p",
            ])
            .arg(output_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
            Some(cmd.spawn().map_err(|e| format!("spawn ffmpeg: {e}"))?)
        }
        _ => None,
    };

    if format == VideoFormat::PngSequence {
        std::fs::create_dir_all(output_path).map_err(|e| format!("mkdir seq: {e}"))?;
    }

    let mut gif_frames: Vec<Vec<u8>> = Vec::new();
    let mut rendered = 0u32;

    for idx in 0..total {
        if cancel.load(Ordering::Relaxed) {
            if let Some(mut child) = ff_child.take() {
                let _ = child.kill();
            }
            return Err("animation render cancelled".into());
        }
        let frame_num = f_start + idx;
        let sub_steps = if blur > 0.05 && total > 1 { 2u32 } else { 1u32 };
        let sub_spp = (spp / sub_steps).max(1);
        let mut accum_fb = FrameBuffer::new(w, h);

        for s in 0..sub_steps {
            let mut scene = base_scene.clone();
            let t_norm = if total > 1 {
                let sub = if sub_steps > 1 { (s as f32 / sub_steps as f32 - 0.25) * blur } else { 0.0 };
                ((idx as f32 + sub) / (total as f32)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let eval_f = f_start + ((t_norm * (total as f32 - 1.0)).round() as u32);
            scene.evaluate_frame(eval_f);

            // Smooth turntable orbit around Z axis
            if turntable.abs() > 0.01 {
                let ang = (turntable * t_norm).to_radians();
                let (sa, ca) = ang.sin_cos();
                let rx = base_offset.x * ca - base_offset.y * sa;
                let ry = base_offset.x * sa + base_offset.y * ca;
                scene.camera.location = base_target + Vec3::new(rx, ry, base_offset.z);
                scene.camera.target = base_target;
            }

            let bvh = Bvh::build_from_scene(&scene);
            render_samples(&mut accum_fb, &bvh, &scene, sub_spp);
        }

        let rgba = accum_fb.to_rgba_u8_graded(
            base_scene.render.exposure,
            base_scene.render.denoise,
            base_scene.render.bloom,
            base_scene.render.vignette,
        );

        match format {
            VideoFormat::Mp4 | VideoFormat::Webm => {
                if let Some(ref mut child) = ff_child {
                    if let Some(ref mut stdin) = child.stdin {
                        stdin.write_all(&rgba).map_err(|e| format!("ffmpeg write frame {frame_num}: {e}"))?;
                    }
                }
            }
            VideoFormat::Gif => gif_frames.push(rgba.clone()),
            VideoFormat::PngSequence => {
                let fp = output_path.join(format!("frame_{frame_num:04}.png"));
                save_png(&fp, w, h, &rgba)?;
            }
        }

        rendered += 1;
        on_frame(AnimProgress {
            frame_idx: rendered,
            total_frames: total,
            frame_num,
            elapsed_s: t0.elapsed().as_secs_f32(),
            last_rgba: Some(rgba),
        });
    }

    if let Some(mut child) = ff_child.take() {
        drop(child.stdin.take());
        let st = child.wait().map_err(|e| format!("ffmpeg wait: {e}"))?;
        if !st.success() {
            return Err(format!("ffmpeg exited with status {st}"));
        }
    } else if format == VideoFormat::Gif {
        save_animated_gif(output_path, w, h, fps, &gif_frames)?;
    }

    Ok(format!(
        "Rendered {rendered} frames ({w}x{h} @ {fps} fps, {spp} spp) in {:.1}s -> {}",
        t0.elapsed().as_secs_f32(),
        output_path.display()
    ))
}

/// Pure-Rust zero-dependency GIF89a animated encoder with 256-color palette (6x6x6 cube + 40 grays) + LZW.
pub fn save_animated_gif(path: &Path, width: u32, height: u32, fps: u32, frames: &[Vec<u8>]) -> Result<(), String> {
    if frames.is_empty() { return Err("no frames for gif".into()); }
    let mut f = BufWriter::new(File::create(path).map_err(|e| format!("create gif: {e}"))?);
    let w = width as u16;
    let h = height as u16;
    let delay_cs = (100.0 / fps.max(1) as f32).round().clamp(2.0, 200.0) as u16;

    // Header + Logical Screen Descriptor (Global Color Table, 256 colors = 2^(7+1))
    f.write_all(b"GIF89a").map_err(|e| e.to_string())?;
    f.write_all(&w.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&h.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&[0xF7, 0x00, 0x00]).map_err(|e| e.to_string())?;

    // Global Color Table: 216 RGB cube (6x6x6) + 40 smooth grays = 256 entries
    let mut gct = [0u8; 768];
    let mut idx = 0usize;
    for r in 0..6 {
        for g in 0..6 {
            for b in 0..6 {
                gct[idx] = (r * 51) as u8;
                gct[idx + 1] = (g * 51) as u8;
                gct[idx + 2] = (b * 51) as u8;
                idx += 3;
            }
        }
    }
    for i in 0..40 {
        let v = ((i as f32 / 39.0) * 255.0).round() as u8;
        gct[idx] = v;
        gct[idx + 1] = v;
        gct[idx + 2] = v;
        idx += 3;
    }
    f.write_all(&gct).map_err(|e| e.to_string())?;

    // Netscape 2.0 infinite looping extension
    f.write_all(&[0x21, 0xFF, 0x0B]).map_err(|e| e.to_string())?;
    f.write_all(b"NETSCAPE2.0").map_err(|e| e.to_string())?;
    f.write_all(&[0x03, 0x01, 0x00, 0x00, 0x00]).map_err(|e| e.to_string())?;

    // Quantize with gentle 2x2 ordered Bayer dithering -> zero banding!
    let bayer = [0.0_f32, 0.5, 0.75, 0.25];
    let mut indices = vec![0u8; (width * height) as usize];

    for rgba in frames {
        // Graphic Control Extension
        f.write_all(&[0x21, 0xF9, 0x04, 0x04]).map_err(|e| e.to_string())?;
        f.write_all(&delay_cs.to_le_bytes()).map_err(|e| e.to_string())?;
        f.write_all(&[0x00, 0x00]).map_err(|e| e.to_string())?;

        // Image Descriptor
        f.write_all(&[0x2C]).map_err(|e| e.to_string())?;
        f.write_all(&0u16.to_le_bytes()).map_err(|e| e.to_string())?;
        f.write_all(&0u16.to_le_bytes()).map_err(|e| e.to_string())?;
        f.write_all(&w.to_le_bytes()).map_err(|e| e.to_string())?;
        f.write_all(&h.to_le_bytes()).map_err(|e| e.to_string())?;
        f.write_all(&[0x00]).map_err(|e| e.to_string())?;

        for y in 0..height as usize {
            for x in 0..width as usize {
                let pi = (y * width as usize + x) * 4;
                let d = (bayer[(y & 1) * 2 + (x & 1)] - 0.5) * 32.0;
                let r = ((rgba[pi] as f32 + d).clamp(0.0, 255.0) / 51.0).round() as usize;
                let g = ((rgba[pi + 1] as f32 + d).clamp(0.0, 255.0) / 51.0).round() as usize;
                let b = ((rgba[pi + 2] as f32 + d).clamp(0.0, 255.0) / 51.0).round() as usize;
                indices[y * width as usize + x] = (r * 36 + g * 6 + b).min(215) as u8;
            }
        }

        // LZW encode with min code size 8 (clear=256, end=257)
        let lzw = lzw_encode_gif(&indices, 8);
        f.write_all(&[8u8]).map_err(|e| e.to_string())?;
        for chunk in lzw.chunks(255) {
            f.write_all(&[chunk.len() as u8]).map_err(|e| e.to_string())?;
            f.write_all(chunk).map_err(|e| e.to_string())?;
        }
        f.write_all(&[0x00]).map_err(|e| e.to_string())?;
    }

    f.write_all(&[0x3B]).map_err(|e| e.to_string())?;
    Ok(())
}

/// Compact GIF LZW encoder using periodic clear codes (fast, spec-compliant in every browser/viewer).
fn lzw_encode_gif(data: &[u8], min_code_size: u8) -> Vec<u8> {
    let clear_code: u16 = 1 << min_code_size;
    let eoi_code: u16 = clear_code + 1;
    let mut out = Vec::with_capacity(data.len() / 2);
    let mut bit_buf: u32 = 0;
    let mut bit_cnt: u8 = 0;

    let write_bits = |code: u16, bits: u8, buf: &mut u32, cnt: &mut u8, out: &mut Vec<u8>| {
        *buf |= (code as u32) << (*cnt);
        *cnt += bits;
        while *cnt >= 8 {
            out.push((*buf & 0xFF) as u8);
            *buf >>= 8;
            *cnt -= 8;
        }
    };

    // Uncompressed-dictionary GIF LZW emits clear periodically so every code fits cleanly in 9 bits (max 512)
    let code_size: u8 = min_code_size + 1;
    let mut dict: std::collections::HashMap<(u16, u8), u16> = std::collections::HashMap::new();
    let mut next_code: u16 = eoi_code + 1;
    write_bits(clear_code, code_size, &mut bit_buf, &mut bit_cnt, &mut out);

    if !data.is_empty() {
        let mut prefix: u16 = data[0] as u16;
        for &byte in &data[1..] {
            if let Some(&c) = dict.get(&(prefix, byte)) {
                prefix = c;
            } else {
                write_bits(prefix, code_size, &mut bit_buf, &mut bit_cnt, &mut out);
                // Reset BEFORE next_code reaches 511 so GIF decoders never bump code_size from 9 -> 10 bits!
                if next_code < (1 << code_size) - 2 {
                    dict.insert((prefix, byte), next_code);
                    next_code += 1;
                } else {
                    write_bits(clear_code, code_size, &mut bit_buf, &mut bit_cnt, &mut out);
                    dict.clear();
                    next_code = eoi_code + 1;
                }
                prefix = byte as u16;
            }
        }
        write_bits(prefix, code_size, &mut bit_buf, &mut bit_cnt, &mut out);
    }
    write_bits(eoi_code, code_size, &mut bit_buf, &mut bit_cnt, &mut out);
    if bit_cnt > 0 {
        out.push((bit_buf & 0xFF) as u8);
    }
    out
}
