//! Read the entity table of a PurrNet Cheetah v6 view packet.
//!
//! A view is one local frame from the embedded simulation. This crate does
//! not open a network connection. See the headless Bevy example in the repo.
//!
//! ```
//! use purrnet_rust_client::EntityTable;
//!
//! # let bytes = include_bytes!("../tests/fixtures/player-and-item.bin");
//! let frame = EntityTable::parse(bytes)?;
//! for entity in frame.entities() {
//!     println!("tick {}: {:?}", frame.tick, entity.key);
//! }
//! # Ok::<(), purrnet_rust_client::ReadError>(())
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::fmt;

// PurrNet/Cheetah v0.58.0, engine/include/purr/embed_game.h.
const HEADER: usize = 48;
const ROW: usize = 32;
const VERSION: u32 = 6;

/// Stable within one session. Keep local and match identities separate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntityKey {
    /// First half of the Cheetah handle.
    pub birth: u64,
    /// Second half of the Cheetah handle.
    pub lineage: u64,
    /// True for an entity in this machine's local world.
    pub local: bool,
}

/// One entity shown in the frame, independent of any game-specific components.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewEntity {
    /// Use this to find the same entity in a later frame.
    pub key: EntityKey,
    /// Whether the local player owns this entity.
    pub owned_by_me: bool,
    /// Index into this frame's entity table. A root has no parent.
    pub parent_row: Option<u32>,
}

/// A borrowed, allocation-free view of the frame's entity rows.
#[derive(Debug)]
pub struct EntityTable<'a> {
    /// Simulation tick shown in this frame.
    pub tick: u32,
    /// Most recent verified tick reported by Cheetah.
    pub verified_tick: u32,
    /// Whether the simulation reports an active match.
    pub in_match: bool,
    rows: &'a [[u8; ROW]],
}

impl<'a> EntityTable<'a> {
    /// Read a little-endian Cheetah view. The buffer may extend past the frame.
    ///
    /// Checks the header, declared length, entity table and parent row bounds.
    /// Later sections (including components and events) are ignored. Success
    /// does not establish that those sections are valid.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, ReadError> {
        let header = bytes
            .first_chunk::<HEADER>()
            .ok_or(ReadError::ShortHeader)?;
        if &header[..4] != b"TIDV" {
            return Err(ReadError::BadMagic);
        }
        let version = word(header, 4);
        if version != VERSION {
            return Err(ReadError::UnsupportedVersion(version));
        }
        let size = word(header, 16) as usize;
        let body = bytes.get(HEADER..size).ok_or(ReadError::InvalidSize)?;
        let count = word(header, 36);
        let (all_rows, _) = body.as_chunks::<ROW>();
        let rows = all_rows
            .get(..count as usize)
            .ok_or(ReadError::ShortTable)?;
        for (index, row) in rows.iter().enumerate() {
            let parent = word(row, 24);
            if parent != u32::MAX && parent >= count {
                return Err(ReadError::InvalidParent { row: index, parent });
            }
        }
        Ok(Self {
            tick: word(header, 24),
            verified_tick: word(header, 28),
            in_match: word(header, 20) & 1 != 0,
            rows,
        })
    }

    /// Iterate in packet order. Row numbers can change between frames.
    pub fn entities(&self) -> impl ExactSizeIterator<Item = ViewEntity> + '_ {
        self.rows.iter().map(decode_entity)
    }

    /// Decode one row by index in constant time. Returns None outside the table.
    pub fn entity(&self, index: usize) -> Option<ViewEntity> {
        self.rows.get(index).map(decode_entity)
    }
}

fn decode_entity(row: &[u8; ROW]) -> ViewEntity {
    let flags = word(row, 16);
    let parent = word(row, 24);
    ViewEntity {
        key: EntityKey {
            birth: u64::from_le_bytes(row[..8].try_into().unwrap()),
            lineage: u64::from_le_bytes(row[8..16].try_into().unwrap()),
            local: flags & 4 != 0,
        },
        owned_by_me: flags & 1 != 0,
        parent_row: (parent != u32::MAX).then_some(parent),
    }
}

// All callers use fixed offsets into a complete header or row.
fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

/// Why an entity table could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReadError {
    /// Fewer than 48 bytes were available.
    ShortHeader,
    /// Missing the Cheetah view signature.
    BadMagic,
    /// The packet requires a different reader.
    UnsupportedVersion(u32),
    /// The frame ends inside its header or beyond the supplied buffer.
    InvalidSize,
    /// The declared rows do not fit inside this frame.
    ShortTable,
    /// An entity refers to a parent outside this table.
    InvalidParent {
        /// Index of the child.
        row: usize,
        /// Out-of-bounds parent index.
        parent: u32,
    },
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShortHeader => write!(f, "expected a {HEADER}-byte view header"),
            Self::BadMagic => f.write_str("missing TIDV view signature"),
            Self::UnsupportedVersion(v) => write!(f, "expected view version {VERSION}, got {v}"),
            Self::InvalidSize => f.write_str("declared frame size is outside the buffer bounds"),
            Self::ShortTable => f.write_str("entity rows exceed the declared frame size"),
            Self::InvalidParent { row, parent } => {
                write!(f, "row {row} references missing parent row {parent}")
            }
        }
    }
}

impl std::error::Error for ReadError {}
