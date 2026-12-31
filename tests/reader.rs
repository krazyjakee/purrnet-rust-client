use purrnet_rust_client::{EntityKey, EntityTable, ReadError};

const FRAME: &[u8] = include_bytes!("fixtures/player-and-item.bin");

fn changed(offset: usize, value: u32) -> Vec<u8> {
    let mut bytes = FRAME.to_vec();
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    bytes
}

#[test]
fn reads_the_cheetah_writer_output() {
    let frame = EntityTable::parse(FRAME).unwrap();
    assert_eq!((frame.tick, frame.verified_tick), (100, 98));
    assert!(frame.in_match);
    let mut rows = frame.entities();
    assert_eq!(rows.len(), 2);
    let player = rows.next().unwrap();
    assert_eq!(
        player.key,
        EntityKey {
            birth: 0x0000_0002_0000_0001,
            lineage: 0x0000_0004_0000_0003,
            local: false,
        }
    );
    assert!(player.owned_by_me);
    assert_eq!(player.parent_row, None);
    let item = rows.next().unwrap();
    assert!(!item.owned_by_me);
    assert_eq!(item.parent_row, Some(0));
}

#[test]
fn remote_ownership_does_not_grant_local_control() {
    // OWNED is set, OWNED_BY_ME is clear. The entity stays in the match world.
    let bytes = changed(48 + 16, 2);
    let frame = EntityTable::parse(&bytes).unwrap();
    let player = frame.entities().next().unwrap();
    assert!(!player.owned_by_me);
    assert!(!player.key.local);
}

#[test]
fn only_the_match_bit_marks_an_active_frame() {
    let bytes = changed(20, 2);
    assert!(!EntityTable::parse(&bytes).unwrap().in_match);
}

#[test]
fn rejects_every_truncated_prefix() {
    for end in 0..FRAME.len() {
        assert!(EntityTable::parse(&FRAME[..end]).is_err(), "length {end}");
    }
}

#[test]
fn distinguishes_unknown_formats() {
    assert_eq!(
        EntityTable::parse(&changed(0, 0)).unwrap_err(),
        ReadError::BadMagic
    );
    assert_eq!(
        EntityTable::parse(&changed(4, 7)).unwrap_err(),
        ReadError::UnsupportedVersion(7)
    );
}

#[test]
fn respects_declared_bounds_even_when_more_bytes_follow() {
    for size in [0, 47, u32::MAX] {
        assert_eq!(
            EntityTable::parse(&changed(16, size)).unwrap_err(),
            ReadError::InvalidSize
        );
    }
    for bytes in [changed(16, 111), changed(36, u32::MAX)] {
        assert_eq!(
            EntityTable::parse(&bytes).unwrap_err(),
            ReadError::ShortTable
        );
    }
    let empty = changed(36, 0);
    assert_eq!(EntityTable::parse(&empty).unwrap().entities().len(), 0);
}

#[test]
fn rejects_a_parent_past_the_last_row() {
    assert_eq!(
        EntityTable::parse(&changed(80 + 24, 2)).unwrap_err(),
        ReadError::InvalidParent { row: 1, parent: 2 }
    );
}

#[test]
fn local_and_match_handles_do_not_collide() {
    let mut bytes = changed(80 + 16, 4);
    bytes.copy_within(48..64, 80);
    bytes[104..108].copy_from_slice(&u32::MAX.to_le_bytes());
    let frame = EntityTable::parse(&bytes).unwrap();
    let mut rows = frame.entities();
    let player = rows.next().unwrap().key;
    let local = rows.next().unwrap().key;
    assert_eq!(
        local,
        EntityKey {
            local: true,
            ..player
        }
    );
    assert_ne!(player, local);
}

#[test]
fn indexed_rows_match_iteration_and_respect_declared_count() {
    let table = EntityTable::parse(FRAME).unwrap();
    for (index, row) in table.entities().enumerate() {
        assert_eq!(table.entity(index), Some(row));
    }
    assert_eq!(table.entity(2), None);
    assert_eq!(table.entity(usize::MAX), None);
    assert_eq!(EntityTable::parse(&changed(36, 1)).unwrap().entity(1), None);
}
