use crate::inventory::ItemStack;
use terraforge_core::ItemId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnchantKind {
    Sharpness,
    Efficiency,
    Protection,
    FeatherFall,
    Unbreaking,
    Fortune,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enchantment {
    pub kind: EnchantKind,
    pub level: u8,
}

#[must_use]
pub fn repair_forge_combine(
    mut a: ItemStack,
    b: ItemStack,
    max_durability: u16,
) -> Option<ItemStack> {
    if a.item != b.item {
        return None;
    }
    a.durability = (a.durability + b.durability + max_durability / 10).min(max_durability);
    Some(a)
}

#[must_use]
pub fn brew_elixir(base_water: ItemId, reagent: ItemId, out_elixir: ItemId) -> Option<ItemId> {
    if base_water != reagent {
        Some(out_elixir)
    } else {
        None
    }
}
