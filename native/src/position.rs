use std::ffi::CStr;

use purrnet_rust_client::{EntityKey, EntityTable};

/// Owned values from one sample-game Player component.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player {
    /// Identity from this frame's referenced entity row.
    pub key: EntityKey,
    /// Whether this machine's player owns the entity.
    pub owned: bool,
    /// The two lanes of Player.position in game units.
    pub position: [f32; 2],
}

/// A resolved Player.position field, valid for one game build.
#[repr(C)]
#[derive(Debug)]
pub struct PositionMap {
    game_hash: u64,
    type_id: u32,
    stride: u32,
    offset: u32,
}

// Match the bridge's uint64_t followed by three uint32_t values.
const _: () =
    assert!(size_of::<PositionMap>() == 24 && std::mem::offset_of!(PositionMap, offset) == 16);

unsafe extern "C" {
    fn client_resolve_position(
        json: *const u8,
        size: usize,
        out: *mut PositionMap,
        error: *mut u8,
        capacity: usize,
    ) -> bool;
}

impl PositionMap {
    /// Resolve a float2 field by name from the active host's schema JSON.
    pub fn resolve(schema: &[u8]) -> Result<Self, String> {
        let mut map = Self {
            game_hash: 0,
            type_id: 0,
            stride: 0,
            offset: 0,
        };
        let mut error = [0; 256];
        // SAFETY: C borrows the JSON and writes only the matching repr(C)
        // layout and bounded error buffer. No pointers survive the call.
        let ok = unsafe {
            client_resolve_position(
                schema.as_ptr(),
                schema.len(),
                &mut map,
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if !ok {
            return Err(CStr::from_bytes_until_nul(&error)
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|_| "invalid Player schema".into()));
        }
        if map.offset.checked_add(8).is_none_or(|end| end > map.stride) {
            return Err("Player.position exceeds the component size".into());
        }
        Ok(map)
    }

    /// Copy players in component order. An absent section gives an empty list.
    /// Resolve again with the new schema if the game hash changes.
    ///
    /// Checks section boundaries and Player contents. Other payloads are skipped.
    pub fn read(&self, frame: &[u8]) -> Result<Vec<Player>, String> {
        let table = EntityTable::parse(frame).map_err(|e| e.to_string())?;
        let hash = u64::from_le_bytes(frame[8..16].try_into().unwrap());
        if hash != self.game_hash {
            return Err("game build changed, resolve Player.position from the new schema".into());
        }

        // EntityTable checked the 48-byte header, 32-byte rows and declared size.
        // Cheetah v0.58.0 embed_game.h aligns each section header to 8 bytes.
        let mut at = 48 + table.entities().len() * 32;
        let packet = &frame[..word(frame, 16) as usize];
        let mut players = None;
        for _ in 0..word(frame, 40) {
            let (header, rest) = packet
                .get(at.next_multiple_of(8)..)
                .and_then(<[u8]>::split_first_chunk::<24>)
                .ok_or("truncated section header")?;
            let (body, remaining) = rest
                .split_at_checked(word(header, 16) as usize)
                .ok_or("section exceeds the declared packet size")?;
            at = packet.len() - remaining.len();
            const COMPONENT: u32 = 1;
            if word(header, 0) != COMPONENT || word(header, 4) != self.type_id {
                continue;
            }
            if players.is_some() {
                return Err("duplicate Player section".into());
            }
            if word(header, 12) != self.stride {
                return Err("Player stride differs from the active schema".into());
            }
            players = Some(self.decode(&table, body, word(header, 8) as usize)?);
        }
        Ok(players.unwrap_or_default())
    }

    fn decode(
        &self,
        table: &EntityTable<'_>,
        body: &[u8],
        count: usize,
    ) -> Result<Vec<Player>, String> {
        // The entity indices precede the values, with padding to 8 bytes.
        let stride = self.stride as usize;
        if count > table.entities().len() {
            return Err("more Player rows than entities".into());
        }
        let (indices, values) = body
            .split_at_checked((count * 4).next_multiple_of(8))
            .ok_or("truncated Player row indices")?;
        if count > values.len() / stride {
            return Err("truncated Player values".into());
        }
        let entities: Vec<_> = table.entities().collect();
        let offset = self.offset as usize;
        let mut players = Vec::with_capacity(count);
        for (row, value) in indices
            .as_chunks::<4>()
            .0
            .iter()
            .zip(values.chunks_exact(stride))
            .take(count)
        {
            let entity = entities
                .get(word(row, 0) as usize)
                .ok_or("Player references a missing entity")?;
            // resolve checked the eight bytes fit in one full stride.
            players.push(Player {
                key: entity.key,
                owned: entity.owned_by_me,
                position: [
                    f32::from_bits(word(value, offset)),
                    f32::from_bits(word(value, offset + 4)),
                ],
            });
        }
        Ok(players)
    }
}

// Each caller has checked that its entire header, row or value is present.
fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    unsafe extern "C" {
        fn client_position_matches(
            frame: *const u8,
            size: u32,
            map: *const PositionMap,
            count: u32,
            index: u32,
            birth: u64,
            lineage: u64,
            local: bool,
            owned: bool,
            x: f32,
            y: f32,
        ) -> bool;
    }

    fn compare(map: &PositionMap, frame: &[u8]) -> Vec<Player> {
        let players = map.read(frame).unwrap();
        assert!(!players.is_empty());
        for (i, player) in players.iter().enumerate() {
            // SAFETY: the C reader only borrows the frame and resolved layout.
            assert!(unsafe {
                client_position_matches(
                    frame.as_ptr(),
                    frame.len().try_into().unwrap(),
                    map,
                    players.len() as u32,
                    i as u32,
                    player.key.birth,
                    player.key.lineage,
                    player.key.local,
                    player.owned,
                    player.position[0],
                    player.position[1],
                )
            });
        }
        players
    }

    // Run inside the single host lifecycle test.
    pub(crate) fn compare_live(host: &mut crate::Host) {
        let map = PositionMap::resolve(host.schema().unwrap()).unwrap();
        for _ in 0..2 {
            compare(&map, host.frame(1.0 / 60.0, 800.0, 600.0, 0).unwrap());
        }
    }

    // A shifted position and nonzero type ID exercise schema-driven addressing.
    const SCHEMA: &str = r#"{
        "hash":"2a",
        "types":[
            {"name":"Clock","kind":"singleton","size":4},
            {"name":"Player","kind":"component","size":12,"fields":[
                {"name":"position","kind":"float","dim":2,"size":8,"offset":4,"shape":0}
            ]}
        ],
        "shapes":[{"type":"float2","kind":"float","dim":2,"size":8}]
    }"#;
    const TABLE: &[u8] = include_bytes!("../../tests/fixtures/player-and-item.bin");

    fn put(frame: &mut [u8], at: usize, n: u32) {
        frame[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }

    fn sample() -> Vec<u8> {
        let mut frame = TABLE.to_vec();
        let words = [
            2,
            0,
            1,
            4,
            4,
            0,
            123,
            0, // singleton, then alignment padding
            1,
            1,
            1,
            12,
            20,
            0, // Player section
            0,
            0, // entity index, padding
            999,
            1.5f32.to_bits(),
            (-2.25f32).to_bits(),
        ];
        frame.extend(words.into_iter().flat_map(u32::to_le_bytes));
        let size = frame.len() as u32;
        put(&mut frame, 16, size);
        put(&mut frame, 40, 2);
        frame
    }

    #[test]
    fn matches_c_across_a_row_swap() {
        let map = PositionMap::resolve(SCHEMA.as_bytes()).unwrap();
        assert!(map.read(TABLE).unwrap().is_empty());
        let mut frame = sample();
        let before = compare(&map, &frame);
        assert_eq!(before[0].position, [1.5, -2.25]);
        assert!(before[0].owned);

        frame[48..112].rotate_left(32);
        put(&mut frame, 48 + 24, 1); // child now points to row 1
        put(&mut frame, TABLE.len() + 32 + 24, 1); // Player moved with its key
        assert_eq!(before, compare(&map, &frame));
    }

    #[test]
    fn rejects_incompatible_layouts() {
        for schema in [
            SCHEMA.replace("Player", "Pawn"),
            SCHEMA.replace("position", "velocity"),
            SCHEMA.replace("float", "int"),
            SCHEMA.replace("\"offset\":4", "\"offset\":5"),
        ] {
            assert!(PositionMap::resolve(schema.as_bytes()).is_err());
        }
        let map = PositionMap::resolve(SCHEMA.as_bytes()).unwrap();
        let mut frame = sample();
        frame[8] ^= 1;
        assert!(map.read(&frame).unwrap_err().contains("game build changed"));
        let refreshed = PositionMap::resolve(SCHEMA.replace("2a", "2b").as_bytes()).unwrap();
        compare(&refreshed, &frame);
    }

    #[test]
    fn rejects_malformed_sections() {
        let map = PositionMap::resolve(SCHEMA.as_bytes()).unwrap();
        let section = TABLE.len() + 32;
        for (at, value) in [
            (16, section as u32 + 23), // declared size truncates the header
            (40, 3),                   // missing third section
            (section + 8, u32::MAX),   // impossible count
            (section + 12, 8),         // wrong stride
            (section + 16, 7),         // truncated rows
            (section + 16, 19),        // truncated value
            (section + 16, u32::MAX),  // body extends beyond the frame
            (section + 24, 2),         // missing entity
        ] {
            let mut frame = sample();
            put(&mut frame, at, value);
            assert!(map.read(&frame).is_err(), "accepted {value} at {at}");
        }
    }
}
