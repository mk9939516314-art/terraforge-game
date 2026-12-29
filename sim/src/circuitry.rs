use glam::IVec3;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalComponent {
    Wire { power: u8 },
    Torch { lit: bool },
    Repeater { delay: u8, output: bool },
    Comparator { subtract: bool, output: u8 },
    Piston { sticky: bool, extended: bool },
    Observer { triggered: bool },
    Lever { on: bool },
}

#[derive(Default)]
pub struct CircuitWorld {
    pub nodes: HashMap<IVec3, SignalComponent>,
}

impl CircuitWorld {
    /// Deterministic signal propagation tick (fixed neighbor order).
    pub fn tick(&mut self) {
        let mut next_power: HashMap<IVec3, u8> = HashMap::new();
        let dirs = [
            IVec3::X,
            IVec3::NEG_X,
            IVec3::Z,
            IVec3::NEG_Z,
            IVec3::Y,
            IVec3::NEG_Y,
        ];

        for (&pos, comp) in &self.nodes {
            let emitted = match *comp {
                SignalComponent::Lever { on: true } | SignalComponent::Torch { lit: true } => 15,
                SignalComponent::Repeater { output: true, .. } => 15,
                SignalComponent::Comparator { output, .. } => output,
                SignalComponent::Observer { triggered: true } => 15,
                _ => 0,
            };
            if emitted > 0 {
                for d in dirs {
                    let np = pos + d;
                    let e = next_power.entry(np).or_insert(0);
                    *e = (*e).max(emitted);
                }
            }
        }

        // Propagate through SignalWire up to 15 steps
        for _ in 0..15 {
            let snapshot = next_power.clone();
            let mut changed = false;
            for (&pos, &pwr) in &snapshot {
                if pwr <= 1 {
                    continue;
                }
                if matches!(self.nodes.get(&pos), Some(SignalComponent::Wire { .. })) {
                    for d in &dirs[..4] {
                        let np = pos + *d;
                        if self.nodes.contains_key(&np) {
                            let e = next_power.entry(np).or_insert(0);
                            if *e < pwr - 1 {
                                *e = pwr - 1;
                                changed = true;
                            }
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }

        for (pos, comp) in &mut self.nodes {
            let pwr = *next_power.get(pos).unwrap_or(&0);
            match comp {
                SignalComponent::Wire { power } => *power = pwr,
                SignalComponent::Piston { extended, .. } => *extended = pwr > 0,
                SignalComponent::Repeater { output, .. } => *output = pwr > 0,
                _ => {}
            }
        }
    }
}
