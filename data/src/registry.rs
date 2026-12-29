use serde::{Deserialize, Serialize};
use terraforge_core::{BlockId, ItemId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolKind {
    None,
    Pickaxe,
    Axe,
    Shovel,
    Hoe,
    Sword,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockEntry {
    pub id: BlockId,
    pub key: String,
    pub name_en: String,
    pub name_hi: String,
    pub solid: bool,
    pub transparent: bool,
    pub gravity: bool,
    pub hardness: f32,
    pub preferred_tool: ToolKind,
    pub min_tool_tier: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemCategory {
    Block,
    Tool,
    Weapon,
    Armor,
    Food,
    Material,
    Utility,
    Elixir,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemEntry {
    pub id: ItemId,
    pub key: String,
    pub name_en: String,
    pub name_hi: String,
    pub category: ItemCategory,
    pub max_stack: u8,
    pub tier: u8,
    pub tool_kind: ToolKind,
    pub block_id: Option<BlockId>,
}

pub struct ContentRegistry {
    pub blocks: Vec<BlockEntry>,
    pub items: Vec<ItemEntry>,
}

impl ContentRegistry {
    #[must_use]
    pub fn build_default() -> Self {
        let mut blocks = Vec::with_capacity(450);
        let mut items = Vec::with_capacity(560);

        let mut push_block = |key: &str,
                              en: &str,
                              hi: &str,
                              solid: bool,
                              transparent: bool,
                              gravity: bool,
                              hardness: f32,
                              tool: ToolKind,
                              tier: u8|
         -> BlockId {
            let id = BlockId(blocks.len() as u16);
            blocks.push(BlockEntry {
                id,
                key: key.to_owned(),
                name_en: en.to_owned(),
                name_hi: hi.to_owned(),
                solid,
                transparent,
                gravity,
                hardness,
                preferred_tool: tool,
                min_tool_tier: tier,
            });
            if id != BlockId::AIR {
                let item_id = ItemId(items.len() as u16);
                items.push(ItemEntry {
                    id: item_id,
                    key: format!("block.{key}"),
                    name_en: en.to_owned(),
                    name_hi: hi.to_owned(),
                    category: ItemCategory::Block,
                    max_stack: 64,
                    tier: 0,
                    tool_kind: ToolKind::None,
                    block_id: Some(id),
                });
            }
            id
        };

        // Core terrain blocks (IDs 0..=15 align with mesher/terrain)
        push_block(
            "air",
            "Air",
            "हवा",
            false,
            true,
            false,
            0.0,
            ToolKind::None,
            0,
        );
        push_block(
            "stone",
            "Slate Stone",
            "स्लेट पत्थर",
            true,
            false,
            false,
            1.5,
            ToolKind::Pickaxe,
            1,
        );
        push_block(
            "turf",
            "Verdant Turf",
            "हरी घास",
            true,
            false,
            false,
            0.6,
            ToolKind::Shovel,
            0,
        );
        push_block(
            "loam",
            "Rich Loam",
            "उपजाऊ मिट्टी",
            true,
            false,
            false,
            0.5,
            ToolKind::Shovel,
            0,
        );
        push_block(
            "sand",
            "Golden Sand",
            "सुनहरी रेत",
            true,
            false,
            true,
            0.5,
            ToolKind::Shovel,
            0,
        );
        push_block(
            "timber_log",
            "Oakwood Log",
            "ओक लट्ठा",
            true,
            false,
            false,
            2.0,
            ToolKind::Axe,
            0,
        );
        push_block(
            "leaves",
            "Canopy Leaves",
            "पत्तियाँ",
            true,
            true,
            false,
            0.2,
            ToolKind::Hoe,
            0,
        );
        push_block(
            "ore_copper",
            "Copper Ore",
            "तांबा अयस्क",
            true,
            false,
            false,
            3.0,
            ToolKind::Pickaxe,
            1,
        );
        push_block(
            "water",
            "Clear Water",
            "साफ पानी",
            false,
            true,
            false,
            100.0,
            ToolKind::None,
            99,
        );
        push_block(
            "bedrock",
            "Deep Bedrock",
            "आधार शिला",
            true,
            false,
            false,
            -1.0,
            ToolKind::None,
            99,
        );
        push_block(
            "planks",
            "Oakwood Planks",
            "ओक तख्ते",
            true,
            false,
            false,
            2.0,
            ToolKind::Axe,
            0,
        );
        push_block(
            "torch_ember",
            "Ember Torch",
            "अंगार मशाल",
            false,
            true,
            false,
            0.1,
            ToolKind::None,
            0,
        );
        push_block(
            "lava",
            "Molten Magma",
            "पिघला लावा",
            false,
            true,
            false,
            100.0,
            ToolKind::None,
            99,
        );
        push_block(
            "glow_crystal",
            "Lumina Crystal",
            "ल्यूमिना क्रिस्टल",
            true,
            false,
            false,
            1.2,
            ToolKind::Pickaxe,
            0,
        );
        push_block(
            "gravel",
            "River Gravel",
            "नदी कंकड़",
            true,
            false,
            true,
            0.6,
            ToolKind::Shovel,
            0,
        );
        push_block(
            "ash_sand",
            "Cinder Ash",
            "राख रेत",
            true,
            false,
            true,
            0.5,
            ToolKind::Shovel,
            0,
        );

        // 8 Wood sets x 10 variants = 80 blocks
        let woods = [
            ("oakwood", "Oakwood"),
            ("birchwood", "Birchwood"),
            ("pinewood", "Pinewood"),
            ("ashwood", "Ashwood"),
            ("willow", "Willow"),
            ("palm", "Palm"),
            ("blossom", "Blossom"),
            ("cinderwood", "Cinderwood"),
        ];
        let wood_variants = [
            "log",
            "stripped_log",
            "planks",
            "stairs",
            "slab",
            "fence",
            "wall",
            "door",
            "trapdoor",
            "leaves",
        ];
        for (wk, wn) in woods {
            for var in wood_variants {
                push_block(
                    &format!("{wk}_{var}"),
                    &format!("{wn} {var}"),
                    &format!("{wn} {var}"),
                    true,
                    var == "leaves" || var == "door" || var == "trapdoor",
                    false,
                    1.8,
                    ToolKind::Axe,
                    0,
                );
            }
        }

        // 12 Stone families x 8 variants = 96 blocks
        let stones = [
            "basalt",
            "granite",
            "marble",
            "sandstone",
            "limestone",
            "obsidian",
            "umbra_stone",
            "astral_stone",
            "cinder_stone",
            "cobble",
            "mossy_cobble",
            "deepslate",
        ];
        let stone_variants = [
            "raw", "polished", "bricks", "chiseled", "stairs", "slab", "wall", "pillar",
        ];
        for st in stones {
            for var in stone_variants {
                push_block(
                    &format!("{st}_{var}"),
                    &format!("{st} {var}"),
                    &format!("{st} {var}"),
                    true,
                    false,
                    false,
                    if st == "obsidian" { 30.0 } else { 2.0 },
                    ToolKind::Pickaxe,
                    if st == "obsidian" { 4 } else { 1 },
                );
            }
        }

        // 16 Dye colors x 8 material families = 128 blocks
        let colors = [
            "ivory", "crimson", "ochre", "amber", "emerald", "teal", "cerulean", "indigo",
            "violet", "magenta", "rose", "charcoal", "silver", "slate", "umber", "coral",
        ];
        let color_mats = [
            "wool",
            "terracotta",
            "glazed_tile",
            "glass",
            "glass_pane",
            "carpet",
            "concrete",
            "banner",
        ];
        for c in colors {
            for m in color_mats {
                push_block(
                    &format!("{c}_{m}"),
                    &format!("{c} {m}"),
                    &format!("{c} {m}"),
                    m != "carpet" && m != "banner",
                    m.contains("glass") || m == "carpet" || m == "banner",
                    false,
                    0.8,
                    ToolKind::Pickaxe,
                    0,
                );
            }
        }

        // Ores (16), Crops & Plants (24), Functional & Circuitry & Portal blocks (64)
        let ores = [
            "iron_ore",
            "silver_ore",
            "gold_ore",
            "cobalt_ore",
            "astral_ore",
            "ember_ore",
            "coal_ore",
            "quartz_ore",
            "deep_iron_ore",
            "deep_cobalt_ore",
            "deep_gold_ore",
            "deep_coal_ore",
            "copper_block",
            "iron_block",
            "cobalt_block",
            "astral_block",
        ];
        for o in ores {
            push_block(o, o, o, true, false, false, 3.5, ToolKind::Pickaxe, 1);
        }

        let plants_and_crops = [
            "wheat_stage0",
            "wheat_stage1",
            "wheat_stage2",
            "wheat_stage3",
            "berry_bush_0",
            "berry_bush_1",
            "berry_bush_2",
            "glow_reed",
            "crystal_fungus",
            "ember_root",
            "tall_grass",
            "wildflower_gold",
            "wildflower_azure",
            "wildflower_crimson",
            "lily_pad",
            "sea_kelp",
            "coral_fan_red",
            "coral_fan_blue",
            "coral_block_pink",
            "moss_carpet",
            "vine_hanging",
            "cactus_spire",
            "bamboo_stalk",
            "sugar_cane",
        ];
        for p in plants_and_crops {
            push_block(p, p, p, false, true, false, 0.1, ToolKind::None, 0);
        }

        let functional = [
            "workbench",
            "furnace",
            "furnace_lit",
            "blast_furnace",
            "smoker",
            "repair_forge",
            "rune_table",
            "alchemy_stand",
            "chest",
            "trapped_chest",
            "barrel",
            "crate",
            "signal_wire_0",
            "signal_wire_1",
            "signal_wire_15",
            "signal_torch_on",
            "signal_torch_off",
            "repeater_1",
            "repeater_2",
            "repeater_3",
            "repeater_4",
            "comparator_cmp",
            "comparator_sub",
            "piston",
            "sticky_piston",
            "piston_head",
            "observer",
            "hopper",
            "dispenser",
            "dropper",
            "lever_off",
            "lever_on",
            "button_stone",
            "button_wood",
            "pressure_plate_wood",
            "pressure_plate_stone",
            "rail_straight",
            "rail_powered",
            "rail_detector",
            "rail_activator",
            "bed_head",
            "bed_foot",
            "respawn_beacon",
            "ignition_gate_frame",
            "ignition_gate_portal",
            "starlight_arch_frame",
            "starlight_arch_portal",
            "lantern",
            "campfire",
            "bell",
            "lectern",
            "loom",
            "stonecutter",
            "composter",
            "beehive",
            "sponge",
            "wet_sponge",
            "ice_packed",
            "ice_blue",
            "snow_layer",
            "snow_block",
            "farmland_dry",
            "farmland_wet",
            "tnt_charge",
        ];
        for f in functional {
            push_block(
                f,
                f,
                f,
                !f.contains("portal") && !f.contains("rail"),
                f.contains("portal"),
                false,
                1.5,
                ToolKind::Pickaxe,
                0,
            );
        }

        // Now add non-block items: 6 tiers x 9 gear = 54 items, plus weapons, food, dyes, materials, elixirs
        let mut push_item =
            |key: &str, en: &str, cat: ItemCategory, stack: u8, tier: u8, tk: ToolKind| {
                let id = ItemId(items.len() as u16);
                items.push(ItemEntry {
                    id,
                    key: key.to_owned(),
                    name_en: en.to_owned(),
                    name_hi: en.to_owned(),
                    category: cat,
                    max_stack: stack,
                    tier,
                    tool_kind: tk,
                    block_id: None,
                });
            };

        let tiers = [
            ("wood", 1u8),
            ("stone", 2),
            ("copper", 2),
            ("iron", 3),
            ("cobalt", 4),
            ("astral", 5),
        ];
        let gear = [
            ("pickaxe", ItemCategory::Tool, ToolKind::Pickaxe),
            ("axe", ItemCategory::Tool, ToolKind::Axe),
            ("shovel", ItemCategory::Tool, ToolKind::Shovel),
            ("hoe", ItemCategory::Tool, ToolKind::Hoe),
            ("sword", ItemCategory::Weapon, ToolKind::Sword),
            ("helmet", ItemCategory::Armor, ToolKind::None),
            ("chestplate", ItemCategory::Armor, ToolKind::None),
            ("leggings", ItemCategory::Armor, ToolKind::None),
            ("boots", ItemCategory::Armor, ToolKind::None),
        ];
        for (tn, tv) in tiers {
            for (gn, cat, tk) in gear {
                push_item(&format!("{tn}_{gn}"), &format!("{tn} {gn}"), cat, 1, tv, tk);
            }
        }

        let extras = [
            ("shortbow", ItemCategory::Weapon, 1u8),
            ("crossbow", ItemCategory::Weapon, 1),
            ("arrow_flint", ItemCategory::Weapon, 64),
            ("arrow_ember", ItemCategory::Weapon, 64),
            ("shield_oak", ItemCategory::Armor, 1),
            ("glide_wing", ItemCategory::Armor, 1),
            ("fishing_rod", ItemCategory::Utility, 1),
            ("bucket_empty", ItemCategory::Utility, 16),
            ("bucket_water", ItemCategory::Utility, 1),
            ("bucket_lava", ItemCategory::Utility, 1),
            ("compass", ItemCategory::Utility, 1),
            ("clock", ItemCategory::Utility, 1),
            ("atlas_map", ItemCategory::Utility, 1),
            ("flint_spark", ItemCategory::Utility, 1),
            ("saddle", ItemCategory::Utility, 1),
            ("mount_armor_iron", ItemCategory::Armor, 1),
            ("mount_armor_cobalt", ItemCategory::Armor, 1),
            ("mount_armor_astral", ItemCategory::Armor, 1),
            ("boat_oakwood", ItemCategory::Utility, 1),
            ("boat_birchwood", ItemCategory::Utility, 1),
            ("minecart", ItemCategory::Utility, 1),
            ("minecart_chest", ItemCategory::Utility, 1),
            ("minecart_hopper", ItemCategory::Utility, 1),
            ("raw_beef", ItemCategory::Food, 64),
            ("cooked_beef", ItemCategory::Food, 64),
            ("raw_poultry", ItemCategory::Food, 64),
            ("cooked_poultry", ItemCategory::Food, 64),
            ("bread_loaf", ItemCategory::Food, 64),
            ("berry_tart", ItemCategory::Food, 64),
            ("golden_fruit", ItemCategory::Food, 64),
            ("mushroom_stew", ItemCategory::Food, 1),
            ("fish_raw", ItemCategory::Food, 64),
            ("fish_grilled", ItemCategory::Food, 64),
            ("coal_lump", ItemCategory::Material, 64),
            ("stick", ItemCategory::Material, 64),
            ("copper_ingot", ItemCategory::Material, 64),
            ("iron_ingot", ItemCategory::Material, 64),
            ("silver_ingot", ItemCategory::Material, 64),
            ("gold_ingot", ItemCategory::Material, 64),
            ("cobalt_gem", ItemCategory::Material, 64),
            ("astral_gem", ItemCategory::Material, 64),
            ("ember_shard", ItemCategory::Material, 64),
            ("resonance_eye", ItemCategory::Material, 16),
            ("signal_dust", ItemCategory::Material, 64),
            ("elixir_healing", ItemCategory::Elixir, 1),
            ("elixir_swiftness", ItemCategory::Elixir, 1),
            ("elixir_fire_ward", ItemCategory::Elixir, 1),
            ("elixir_night_sight", ItemCategory::Elixir, 1),
            ("elixir_strength", ItemCategory::Elixir, 1),
            ("elixir_regeneration", ItemCategory::Elixir, 1),
        ];
        for (k, c, s) in extras {
            push_item(k, k, c, s, 0, ToolKind::None);
        }

        // 16 Dyes + 16 Music/Rune Scrolls to exceed 520+ items cleanly
        for c in colors {
            push_item(
                &format!("dye_{c}"),
                &format!("{c} Dye"),
                ItemCategory::Material,
                64,
                0,
                ToolKind::None,
            );
            push_item(
                &format!("rune_scroll_{c}"),
                &format!("{c} Rune Scroll"),
                ItemCategory::Material,
                16,
                0,
                ToolKind::None,
            );
        }

        Self { blocks, items }
    }
}
