use serde::{Deserialize, Serialize};
use terraforge_core::ItemId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u8,
    pub durability: u16,
}

#[derive(Debug, Clone)]
pub struct Inventory {
    pub slots: Vec<Option<ItemStack>>, // 0..9 hotbar, 9..36 main
    pub selected_hotbar: usize,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            slots: vec![None; 36],
            selected_hotbar: 0,
        }
    }
}

impl Inventory {
    /// Adds `count` of `item`, returning leftover count that didn't fit.
    pub fn add_item(&mut self, item: ItemId, mut count: u8, max_stack: u8) -> u8 {
        for slot in &mut self.slots {
            if count == 0 {
                return 0;
            }
            if let Some(st) = slot
                && st.item == item
                && st.count < max_stack
            {
                let take = count.min(max_stack - st.count);
                st.count += take;
                count -= take;
            }
        }
        for slot in &mut self.slots {
            if count == 0 {
                return 0;
            }
            if slot.is_none() {
                let take = count.min(max_stack);
                *slot = Some(ItemStack {
                    item,
                    count: take,
                    durability: 100,
                });
                count -= take;
            }
        }
        count
    }

    /// Conservation-safe transfer between two slots: never duplicates or destroys items.
    pub fn transfer_slot(&mut self, from: usize, to: usize, amount: u8, max_stack: u8) -> bool {
        if from >= self.slots.len() || to >= self.slots.len() || from == to || amount == 0 {
            return false;
        }
        let Some(mut src) = self.slots[from] else {
            return false;
        };
        let move_amt = amount.min(src.count);
        match self.slots[to] {
            None => {
                src.count -= move_amt;
                self.slots[to] = Some(ItemStack {
                    item: src.item,
                    count: move_amt,
                    durability: src.durability,
                });
                self.slots[from] = (src.count > 0).then_some(src);
                true
            }
            Some(mut dst) if dst.item == src.item && dst.count < max_stack => {
                let actual = move_amt.min(max_stack - dst.count);
                dst.count += actual;
                src.count -= actual;
                self.slots[to] = Some(dst);
                self.slots[from] = (src.count > 0).then_some(src);
                actual > 0
            }
            Some(dst) if move_amt == src.count => {
                // Swap full stacks
                self.slots[to] = Some(src);
                self.slots[from] = Some(dst);
                true
            }
            _ => false,
        }
    }

    #[must_use]
    pub fn total_count(&self, item: ItemId) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count as u32)
            .sum()
    }
}

#[derive(Debug, Clone)]
pub struct CraftRecipe {
    pub id: &'static str,
    pub inputs: &'static [(ItemId, u8)],
    pub output: (ItemId, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmeltKind {
    Furnace,
    BlastFurnace,
    Smoker,
}

#[derive(Debug, Clone)]
pub struct SmeltRecipe {
    pub kind: SmeltKind,
    pub input: ItemId,
    pub output: ItemId,
    pub ticks: u32,
}

pub fn craft_from_inventory(inv: &mut Inventory, recipe: &CraftRecipe, max_stack: u8) -> bool {
    for &(item, need) in recipe.inputs {
        if inv.total_count(item) < need as u32 {
            return false;
        }
    }
    for &(item, mut need) in recipe.inputs {
        for slot in &mut inv.slots {
            if need == 0 {
                break;
            }
            if let Some(st) = slot
                && st.item == item
            {
                let take = need.min(st.count);
                st.count -= take;
                need -= take;
                if st.count == 0 {
                    *slot = None;
                }
            }
        }
    }
    let leftover = inv.add_item(recipe.output.0, recipe.output.1, max_stack);
    leftover == 0
}
