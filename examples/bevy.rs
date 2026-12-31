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
