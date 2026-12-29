use terraforge_core::SplitMix64;

pub const TEX_SIZE: usize = 16;
pub const TEX_BYTES: usize = TEX_SIZE * TEX_SIZE * 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum TextureLayer {
    Stone = 0,
    TurfTop = 1,
    TurfSide = 2,
    Loam = 3,
    Sand = 4,
    TimberBark = 5,
    TimberTop = 6,
    Leaves = 7,
    Water = 8,
    OreCopper = 9,
    Bedrock = 10,
    Planks = 11,
    Count = 12,
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> [u8; 4] {
    [r, g, b, a]
}

fn jitter(base: [u8; 4], rng: &mut SplitMix64, amount: i16) -> [u8; 4] {
    let d = ((rng.next_u64() % (amount as u64 * 2 + 1)) as i16) - amount;
    let clamp_u8 = |v: i16| v.clamp(0, 255) as u8;
    [
        clamp_u8(base[0] as i16 + d),
        clamp_u8(base[1] as i16 + d),
        clamp_u8(base[2] as i16 + d),
        base[3],
    ]
}

/// Generates crisp, original 16x16 RGBA8 textures for all core terrain layers.
#[must_use]
pub fn generate_core_texture_array() -> Vec<u8> {
    let count = TextureLayer::Count as usize;
    let mut out = vec![0u8; count * TEX_BYTES];

    for layer_idx in 0..count {
        let mut rng =
            SplitMix64::new(0x7E22_A409_0000_0001u64.wrapping_add(layer_idx as u64 * 997));
        let slice = &mut out[layer_idx * TEX_BYTES..(layer_idx + 1) * TEX_BYTES];
        for y in 0..TEX_SIZE {
            for x in 0..TEX_SIZE {
                let px = match layer_idx {
                    0 => {
                        // Stone: layered slate grey with subtle strata
                        let strata = if (y + (x / 4)) % 5 == 0 { -8 } else { 0 };
                        let base = rgba(
                            (118 + strata) as u8,
                            (122 + strata) as u8,
                            (128 + strata) as u8,
                            255,
                        );
                        jitter(base, &mut rng, 10)
                    }
                    1 => {
                        // TurfTop: lush emerald-sage grass blades
                        let blade = if (x * 3 + y * 5) % 7 == 0 { 14 } else { 0 };
                        jitter(rgba(72 + blade, 148 + blade, 62, 255), &mut rng, 12)
                    }
                    2 => {
                        // TurfSide: grass overhang on top 3-4 rows (v=1 is top in Y-up)
                        let overhang = 3 + ((x * 7) % 2);
                        if y >= TEX_SIZE - overhang {
                            jitter(rgba(74, 150, 64, 255), &mut rng, 10)
                        } else {
                            jitter(rgba(126, 88, 56, 255), &mut rng, 11)
                        }
                    }
                    3 => jitter(rgba(126, 88, 56, 255), &mut rng, 12), // Loam
                    4 => {
                        // Sand: warm golden dunes with ripple
                        let ripple = if y % 4 == 0 { 8 } else { 0 };
                        jitter(rgba(218 + ripple, 198 + ripple, 138, 255), &mut rng, 8)
                    }
                    5 => {
                        // TimberBark: vertical grain
                        let grain = if x % 3 == 0 { -14 } else { 4 };
                        jitter(
                            rgba((102 + grain) as u8, (70 + grain / 2) as u8, 44, 255),
                            &mut rng,
                            7,
                        )
                    }
                    6 => {
                        // TimberTop: concentric rings
                        let dx = (x as i32 - 8).abs();
                        let dy = (y as i32 - 8).abs();
                        let ring = dx.max(dy);
                        if ring >= 6 {
                            jitter(rgba(96, 66, 40, 255), &mut rng, 6)
                        } else if ring % 2 == 0 {
                            jitter(rgba(176, 136, 86, 255), &mut rng, 6)
                        } else {
                            jitter(rgba(154, 114, 68, 255), &mut rng, 6)
                        }
                    }
                    7 => {
                        // Leaves: rich forest canopy with darker pockets
                        if (x + y * 3) % 5 == 0 {
                            jitter(rgba(44, 102, 42, 255), &mut rng, 8)
                        } else {
                            jitter(rgba(62, 132, 54, 255), &mut rng, 12)
                        }
                    }
                    8 => {
                        // Water: translucent cerulean with shimmer
                        let wave = if (x + y) % 6 == 0 { 18 } else { 0 };
                        jitter(rgba(36 + wave, 118 + wave, 198, 200), &mut rng, 6)
                    }
                    9 => {
                        // OreCopper: stone with warm copper-teal flecks
                        if (x == 4 || x == 5) && (y == 4 || y == 5)
                            || (x == 10 || x == 11) && (y == 9 || y == 10)
                        {
                            jitter(rgba(208, 112, 64, 255), &mut rng, 10)
                        } else {
                            jitter(rgba(116, 120, 126, 255), &mut rng, 10)
                        }
                    }
                    10 => {
                        // Bedrock: dark obsidian-basalt pattern
                        let ridge = if (x * 5 + y * 7) % 6 == 0 { 16 } else { 0 };
                        jitter(rgba(38 + ridge, 38 + ridge, 44 + ridge, 255), &mut rng, 8)
                    }
                    _ => {
                        // Planks: horizontal plank seams
                        if y % 4 == 0 {
                            rgba(112, 80, 46, 255)
                        } else {
                            jitter(rgba(168, 124, 74, 255), &mut rng, 8)
                        }
                    }
                };
                let idx = (y * TEX_SIZE + x) * 4;
                slice[idx..idx + 4].copy_from_slice(&px);
            }
        }
    }

    out
}
