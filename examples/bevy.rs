//! Mirror two frames from one session in a Bevy world, without opening a window.
use std::collections::{HashMap, HashSet};

use bevy_ecs::prelude::*;
use purrnet_rust_client::{EntityKey, EntityTable, ReadError};

const FIRST: &[u8] = include_bytes!("../tests/fixtures/player-and-item.bin");
const SECOND: &[u8] = include_bytes!("../tests/fixtures/player.bin");

#[derive(Component)]
struct ControlledHere(bool);

#[derive(Default)]
struct Mirror {
    entities: HashMap<EntityKey, Entity>,
}

impl Mirror {
    // The mirror owns these entities for one session. Drop it with the world.
    fn apply(&mut self, world: &mut World, bytes: &[u8]) -> Result<(), ReadError> {
        let frame = EntityTable::parse(bytes)?;
        let mut visible = HashSet::new();
        let mut spawned = 0;
        for row in frame.entities() {
            visible.insert(row.key);
            let entity = self.entities.entry(row.key).or_insert_with(|| {
                spawned += 1;
                world.spawn_empty().id()
            });
            world
                .entity_mut(*entity)
                .insert(ControlledHere(row.owned_by_me));
        }
        let mut removed = 0;
        self.entities.retain(|key, &mut entity| {
            if visible.contains(key) {
                return true;
            }
            world.despawn(entity);
            removed += 1;
            false
        });
        let owned = world
            .query::<&ControlledHere>()
            .iter(world)
            .filter(|c| c.0)
            .count();
        println!(
            "Tick {} | visible {} | spawned {spawned} | removed {removed} | owned here {owned}",
            frame.tick,
            self.entities.len()
        );
        Ok(())
    }
}

fn main() -> Result<(), ReadError> {
    let mut world = World::new();
    let mut mirror = Mirror::default();
    mirror.apply(&mut world, FIRST)?;
    mirror.apply(&mut world, SECOND)
}

#[test]
fn player_keeps_its_bevy_entity_when_the_item_disappears() {
    let mut world = World::new();
    let mut mirror = Mirror::default();
    mirror.apply(&mut world, FIRST).unwrap();
    let player = EntityTable::parse(FIRST)
        .unwrap()
        .entities()
        .next()
        .unwrap()
        .key;
    let original = mirror.entities[&player];
    assert_eq!(world.query::<&ControlledHere>().iter(&world).count(), 2);
    mirror.apply(&mut world, SECOND).unwrap();
    assert_eq!(mirror.entities[&player], original);
    assert!(world.get::<ControlledHere>(original).unwrap().0);
    assert_eq!(world.query::<&ControlledHere>().iter(&world).count(), 1);
}

#[test]
fn both_entities_keep_their_bevy_ids_and_ownership_when_rows_swap() {
    const HEADER_BYTES: usize = 48;
    const ROW_BYTES: usize = 32;
    const PARENT_OFFSET: usize = HEADER_BYTES + 24;

    let first = EntityTable::parse(FIRST).unwrap();
    let mut rows = first.entities();
    let player = rows.next().unwrap();
    let item = rows.next().unwrap();

    let mut reversed = FIRST.to_vec();
    reversed[HEADER_BYTES..HEADER_BYTES + 2 * ROW_BYTES].rotate_left(ROW_BYTES);
    reversed[PARENT_OFFSET..PARENT_OFFSET + 4].copy_from_slice(&1u32.to_le_bytes());

    let second = EntityTable::parse(&reversed).unwrap();
    let mut rows = second.entities();
    let child = rows.next().unwrap();
    let parent = rows.next().unwrap();
    assert_eq!((child.key, parent.key), (item.key, player.key));
    assert_eq!(child.parent_row, Some(1));
    assert_eq!(parent.parent_row, None);

    let mut world = World::new();
    let mut mirror = Mirror::default();
    mirror.apply(&mut world, FIRST).unwrap();
    let player_id = mirror.entities[&player.key];
    let item_id = mirror.entities[&item.key];
    assert_ne!(player_id, item_id);
    assert!(world.get::<ControlledHere>(player_id).unwrap().0);
    assert!(!world.get::<ControlledHere>(item_id).unwrap().0);

    let before = world.entities().len();
    mirror.apply(&mut world, &reversed).unwrap();
    assert_eq!(mirror.entities[&player.key], player_id);
    assert_eq!(mirror.entities[&item.key], item_id);
    assert!(world.get::<ControlledHere>(player_id).unwrap().0);
    assert!(!world.get::<ControlledHere>(item_id).unwrap().0);
    assert_eq!(mirror.entities.len(), 2);
    assert_eq!(world.entities().len(), before);
    assert_eq!(world.query::<&ControlledHere>().iter(&world).count(), 2);
}
