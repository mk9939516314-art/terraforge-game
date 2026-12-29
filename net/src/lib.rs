use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use terraforge_core::TerraError;

pub const PROTOCOL_VERSION: u32 = 1;
pub const DEFAULT_PORT: u16 = 25575;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionLevel {
    Visitor,
    Member,
    Operator,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetMessage {
    Handshake {
        protocol: u32,
        player_name: String,
    },
    Welcome {
        player_id: u32,
        permission: PermissionLevel,
    },
    MoveInput {
        player_id: u32,
        seq: u32,
        dx: i16,
        dy: i16,
        dz: i16,
    },
    StateSnapshot {
        tick: u64,
        players: Vec<(u32, i32, i32, i32)>,
    },
    Chat {
        sender: String,
        text: String,
    },
    Ping(u64),
    Pong(u64),
}

pub fn encode_packet(msg: &NetMessage) -> Vec<u8> {
    let payload = serde_json::to_vec(msg).unwrap_or_default();
    let crc = crc32fast::hash(&payload);
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&payload);
    out
}

pub fn decode_packet(bytes: &[u8]) -> Result<NetMessage, TerraError> {
    if bytes.len() < 8 {
        return Err(TerraError::Corrupt("Packet too short".to_owned()));
    }
    let crc = u32::from_le_bytes(bytes[0..4].try_into().expect("4 bytes"));
    let len = u32::from_le_bytes(bytes[4..8].try_into().expect("4 bytes")) as usize;
    if bytes.len() < 8 + len {
        return Err(TerraError::Corrupt("Truncated packet".to_owned()));
    }
    let payload = &bytes[8..8 + len];
    if crc32fast::hash(payload) != crc {
        return Err(TerraError::Corrupt("Packet CRC mismatch".to_owned()));
    }
    serde_json::from_slice(payload).map_err(|e| TerraError::Corrupt(e.to_string()))
}

#[derive(Default)]
pub struct DedicatedServerSim {
    pub tick: u64,
    pub players: HashMap<u32, (String, i32, i32, i32, PermissionLevel)>,
    next_id: u32,
}

impl DedicatedServerSim {
    pub fn handle_handshake(&mut self, name: String) -> NetMessage {
        self.next_id += 1;
        let id = self.next_id;
        self.players
            .insert(id, (name, 0, 70, 0, PermissionLevel::Member));
        NetMessage::Welcome {
            player_id: id,
            permission: PermissionLevel::Member,
        }
    }

    pub fn apply_move(&mut self, player_id: u32, dx: i16, dy: i16, dz: i16) {
        if let Some(p) = self.players.get_mut(&player_id) {
            p.1 += i32::from(dx);
            p.2 += i32::from(dy);
            p.3 += i32::from(dz);
        }
    }

    pub fn step_and_snapshot(&mut self) -> NetMessage {
        self.tick += 1;
        let players = self
            .players
            .iter()
            .map(|(&id, (_, x, y, z, _))| (id, *x, *y, *z))
            .collect();
        NetMessage::StateSnapshot {
            tick: self.tick,
            players,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_constants() {
        assert_eq!(PROTOCOL_VERSION, 1);
        assert_eq!(DEFAULT_PORT, 25575);
    }

    #[test]
    fn two_client_server_sim() {
        let mut srv = DedicatedServerSim::default();
        let w1 = srv.handle_handshake("Aarav".to_owned());
        let w2 = srv.handle_handshake("Meera".to_owned());
        let (
            NetMessage::Welcome { player_id: id1, .. },
            NetMessage::Welcome { player_id: id2, .. },
        ) = (w1, w2)
        else {
            panic!("Expected Welcome");
        };
        srv.apply_move(id1, 3, 0, -2);
        srv.apply_move(id2, -1, 1, 4);
        let snap = srv.step_and_snapshot();
        let pkt = encode_packet(&snap);
        let decoded = decode_packet(&pkt).expect("valid CRC packet");
        assert_eq!(decoded, snap);
    }
}
