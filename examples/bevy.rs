//! Mirror two frames from one session in a Bevy world, without opening a window.
use std::collections::HashMap;

use bevy_ecs::prelude::*;
use purrnet_rust_client::{EntityKey, EntityTable};

const FIRST: &[u8] = include_bytes!("../tests/fixtures/player-and-item.bin");
const SECOND: &[u8] = include_bytes!("../tests/fixtures/player.bin");

#[derive(Component)]
struct ControlledHere(bool);

#[derive(Default)]
struct Mirrored {
    id: Option<Entity>,
    owned: bool,
    next_owned: Option<bool>,
}

#[derive(Default)]
struct Mirror {
    entities: HashMap<EntityKey, Mirrored>,
}

impl Mirror {
    // The mirror owns these entities for one session. Drop it with the world.
    fn apply(&mut self, world: &mut World, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
        let frame = EntityTable::parse(bytes)?;
        // Stage ownership on the existing map. A second write to the same
        // key invalidates the frame before any Bevy entity has changed.
        for row in frame.entities() {
            let entry = self.entities.entry(row.key).or_default();
            if entry.next_owned.replace(row.owned_by_me).is_some() {
                self.entities.retain(|_, entry| {
                    entry.next_owned = None;
                    entry.id.is_some()
                });
                return Err("duplicate entity key in view".into());
            }
        }
        let mut spawned = 0;
        let mut removed = 0;
        let mut owned = 0;
        self.entities.retain(|_, entry| {
            let Some(next) = entry.next_owned.take() else {
                // Only previously spawned entities can be absent this frame.
                world.despawn(entry.id.unwrap());
                removed += 1;
                return false;
            };
            if let Some(id) = entry.id {
                if entry.owned != next {
                    world.get_mut::<ControlledHere>(id).unwrap().0 = next;
                }
            } else {
                entry.id = Some(world.spawn(ControlledHere(next)).id());
                spawned += 1;
            }
            entry.owned = next;
            owned += usize::from(next);
            true
        });
        println!(
            "Tick {} | visible {} | spawned {spawned} | removed {removed} | owned here {owned}",
            frame.tick,
            self.entities.len()
        );
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut world = World::new();
    let mut mirror = Mirror::default();
    mirror.apply(&mut world, FIRST)?;
    mirror.apply(&mut world, SECOND)
}

#[test]
fn conflicting_keys_leave_the_previous_scene_intact() {
    let mut world = World::new();
    let mut mirror = Mirror::default();
    mirror.apply(&mut world, SECOND).unwrap();
    let id = mirror.entities.values().next().unwrap().id.unwrap();
    let mut duplicate = FIRST.to_vec();
    duplicate.copy_within(48..64, 80);
    duplicate[48 + 16] &= !1;
    assert!(mirror.apply(&mut world, &duplicate).is_err());
    assert!(world.get::<ControlledHere>(id).unwrap().0);
    mirror.apply(&mut world, FIRST).unwrap();
    assert_eq!(mirror.entities.len(), 2);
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
    let original = mirror.entities[&player].id.unwrap();
    assert_eq!(world.query::<&ControlledHere>().iter(&world).count(), 2);
    mirror.apply(&mut world, SECOND).unwrap();
    assert_eq!(mirror.entities[&player].id.unwrap(), original);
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
    let player_id = mirror.entities[&player.key].id.unwrap();
    let item_id = mirror.entities[&item.key].id.unwrap();
    assert_ne!(player_id, item_id);
    assert!(world.get::<ControlledHere>(player_id).unwrap().0);
    assert!(!world.get::<ControlledHere>(item_id).unwrap().0);

    let before = world.entities().len();
    mirror.apply(&mut world, &reversed).unwrap();
    assert_eq!(mirror.entities[&player.key].id.unwrap(), player_id);
    assert_eq!(mirror.entities[&item.key].id.unwrap(), item_id);
    assert!(world.get::<ControlledHere>(player_id).unwrap().0);
    assert!(!world.get::<ControlledHere>(item_id).unwrap().0);
    assert_eq!(mirror.entities.len(), 2);
    assert_eq!(world.entities().len(), before);
    assert_eq!(world.query::<&ControlledHere>().iter(&world).count(), 2);
}

#[test]
fn unchanged_ownership_stays_clean_and_changes_are_applied() {
    let mut world = World::new();
    let mut mirror = Mirror::default();
    mirror.apply(&mut world, SECOND).unwrap();
    let id = mirror.entities.values().next().unwrap().id.unwrap();
    let mut changed = world.query_filtered::<Entity, Changed<ControlledHere>>();
    world.clear_trackers();
    mirror.apply(&mut world, SECOND).unwrap();
    assert_eq!(changed.iter(&world).count(), 0);

    let mut transferred = SECOND.to_vec();
    transferred[48 + 16] &= !1;
    mirror.apply(&mut world, &transferred).unwrap();
    assert_eq!(changed.single(&world).unwrap(), id);
    assert!(!world.get::<ControlledHere>(id).unwrap().0);
}
