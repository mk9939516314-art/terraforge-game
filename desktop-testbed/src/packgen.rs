use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use terraforge_core::SplitMix64;
use terraforge_data::registry::ContentRegistry;

fn write_wav_stereo_i16(path: &Path, sample_rate: u32, samples: &[i16]) {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * 4;
    let file = File::create(path).expect("create wav");
    let mut w = BufWriter::with_capacity(256 * 1024, file);
    w.write_all(b"RIFF").unwrap();
    w.write_all(&riff_size.to_le_bytes()).unwrap();
    w.write_all(b"WAVEfmt ").unwrap();
    w.write_all(&16u32.to_le_bytes()).unwrap(); // PCM
    w.write_all(&1u16.to_le_bytes()).unwrap(); // Stereo = 2 below
    w.write_all(&2u16.to_le_bytes()).unwrap();
    w.write_all(&sample_rate.to_le_bytes()).unwrap();
    w.write_all(&byte_rate.to_le_bytes()).unwrap();
    w.write_all(&4u16.to_le_bytes()).unwrap();
    w.write_all(&16u16.to_le_bytes()).unwrap();
    w.write_all(b"data").unwrap();
    w.write_all(&data_bytes.to_le_bytes()).unwrap();
    // Write raw i16 slice directly
    let raw: &[u8] = bytemuck::cast_slice(samples);
    w.write_all(raw).unwrap();
    w.flush().unwrap();
}

pub fn generate_full_asset_pack(out_dir: &Path) {
    let audio_dir = out_dir.join("audio");
    let tex_dir = out_dir.join("textures");
    let data_dir = out_dir.join("data");
    fs::create_dir_all(&audio_dir).unwrap();
    fs::create_dir_all(&tex_dir).unwrap();
    fs::create_dir_all(&data_dir).unwrap();

    // 1. Export full 400+ blocks & 500+ items JSON registry
    let reg = ContentRegistry::build_default();
    fs::write(
        data_dir.join("blocks.json"),
        serde_json::to_string_pretty(&reg.blocks).unwrap(),
    )
    .unwrap();
    fs::write(
        data_dir.join("items.json"),
        serde_json::to_string_pretty(&reg.items).unwrap(),
    )
    .unwrap();

    // 2. Generate 64x64 HD RGBA texture atlases for all blocks and items (~15 MB)
    let block_atlas_bytes = reg.blocks.len() * 64 * 64 * 4;
    let mut block_atlas = vec![0u8; block_atlas_bytes];
    for (bi, _b) in reg.blocks.iter().enumerate() {
        let mut rng = SplitMix64::new(0xB10C_0001u64.wrapping_add(bi as u64 * 7919));
        let r_base = (60 + (bi * 37) % 160) as u8;
        let g_base = (60 + (bi * 59) % 160) as u8;
        let b_base = (60 + (bi * 83) % 160) as u8;
        let base_off = bi * 64 * 64 * 4;
        for px in 0..(64 * 64) {
            let d = ((rng.next_u64() % 21) as i16) - 10;
            let o = base_off + px * 4;
            block_atlas[o] = (r_base as i16 + d).clamp(0, 255) as u8;
            block_atlas[o + 1] = (g_base as i16 + d).clamp(0, 255) as u8;
            block_atlas[o + 2] = (b_base as i16 + d).clamp(0, 255) as u8;
            block_atlas[o + 3] = 255;
        }
    }
    fs::write(tex_dir.join("blocks_hd_64x64.rgba"), &block_atlas).unwrap();

    let item_atlas_bytes = reg.items.len() * 64 * 64 * 4;
    let mut item_atlas = vec![0u8; item_atlas_bytes];
    for (ii, _) in reg.items.iter().enumerate() {
        let o = ii * 64 * 64 * 4;
        item_atlas[o..o + 64 * 64 * 4].fill(200);
    }
    fs::write(tex_dir.join("items_hd_64x64.rgba"), &item_atlas).unwrap();

    // 3. Generate 16 original stereo 44.1 kHz 16-bit WAV music tracks (180s each => ~31.7 MB x 16 = ~508 MB)
    let tracks = [
        ("music_menu_horizon", 220.0f32),
        ("music_surface_dawn", 261.63),
        ("music_verdant_noon", 293.66),
        ("music_twilight_valley", 246.94),
        ("music_deep_forest", 196.00),
        ("music_golden_dunes", 277.18),
        ("music_glacial_peaks", 329.63),
        ("music_misty_fen", 185.00),
        ("music_ocean_depths", 164.81),
        ("music_crystal_grotto", 392.00),
        ("music_deep_umbra", 130.81),
        ("music_ember_depths", 146.83),
        ("music_magma_forge", 155.56),
        ("music_voidlands_drift", 349.23),
        ("music_boss_cinder", 174.61),
        ("music_boss_astral", 207.65),
    ];

    let sr = 44100u32;
    let secs = 180usize;
    let frames = sr as usize * secs;
    let mut buf = vec![0i16; frames * 2];

    for (idx, (name, root_hz)) in tracks.iter().enumerate() {
        let phase_scale = 2.0 * std::f32::consts::PI / sr as f32;
        for i in 0..frames {
            let t = i as f32 / sr as f32;
            let chord_step = ((t / 8.0) as usize + idx) % 4;
            let mult = [1.0, 1.25, 1.5, 1.125][chord_step];
            let f1 = root_hz * mult;
            let f2 = f1 * 1.5;
            let env = 0.5 + 0.5 * (t * 0.25).sin();
            let l = ((t * f1 * phase_scale * sr as f32).sin() * 0.5
                + (t * f2 * phase_scale * sr as f32).sin() * 0.3)
                * env
                * 8000.0;
            let r = ((t * f1 * 1.003 * phase_scale * sr as f32).sin() * 0.5
                + (t * f2 * 0.997 * phase_scale * sr as f32).sin() * 0.3)
                * env
                * 8000.0;
            buf[i * 2] = l as i16;
            buf[i * 2 + 1] = r as i16;
        }
        write_wav_stereo_i16(&audio_dir.join(format!("{name}.wav")), sr, &buf);
    }

    // 4. Generate 64 short SFX WAVs
    let sfx_frames = (sr as usize) / 4;
    let mut sfx_buf = vec![0i16; sfx_frames * 2];
    for s in 0..64 {
        let f = 120.0 + (s as f32) * 18.0;
        for i in 0..sfx_frames {
            let t = i as f32 / sr as f32;
            let env = (1.0 - i as f32 / sfx_frames as f32).powf(2.0);
            let v = ((2.0 * std::f32::consts::PI * f * t).sin() * env * 14000.0) as i16;
            sfx_buf[i * 2] = v;
            sfx_buf[i * 2 + 1] = v;
        }
        write_wav_stereo_i16(&audio_dir.join(format!("sfx_{s:02}.wav")), sr, &sfx_buf);
    }

    println!(
        "Generated TerraForge full asset pack at {} ({} blocks, {} items, {} music tracks, 64 SFX)",
        out_dir.display(),
        reg.blocks.len(),
        reg.items.len(),
        tracks.len()
    );
}
