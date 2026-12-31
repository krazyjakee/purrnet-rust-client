use std::ffi::CStr;

use super::{Host, MAX_PLAYERS, c_char, c_void};

// Budget a full Cheetah command queue per player in both phases.
const MAX_WAVES_PER_FRAME: usize = 4096 * MAX_PLAYERS * 2;

#[repr(C)]
#[derive(Default)]
struct WaveMap {
    hash: u64,
    event_type: u32,
    size: u32,
    player: u32,
    generation: u32,
    id: u32,
}

/// One player's wave. Only a verified wave confirms the result.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Action {
    /// Cheetah player number (one-based).
    pub player: u32,
    /// Number of times this player number has joined the current match.
    pub generation: u32,
    /// Sequence number supplied by the sender.
    pub id: u32,
    /// False for provisional feedback, true for the simulation's confirmation.
    pub verified: bool,
}

const _: () = {
    assert!(size_of::<WaveMap>() == 32 && std::mem::offset_of!(WaveMap, id) == 24);
    assert!(size_of::<Action>() == 16 && std::mem::offset_of!(Action, verified) == 12);
};

unsafe extern "C" {
    fn client_wave_cached(host: *mut c_void, cache: *mut *mut c_void, id: i32) -> *const c_char;
    fn client_free_wave(cache: *mut c_void);
    fn client_resolve_waves(json: *const u8, size: usize, map: *mut WaveMap) -> bool;
    fn client_read_waves(
        frame: *const u8,
        size: u32,
        map: *const WaveMap,
        out: *mut Action,
        capacity: usize,
    ) -> i32;
}

#[derive(Default)]
pub(super) struct WaveBuilder(*mut c_void);

impl Drop for WaveBuilder {
    fn drop(&mut self) {
        // SAFETY: null or the sole owner of the independently allocated C
        // schema and builder. Neither requires a live host for destruction.
        unsafe { client_free_wave(self.0) }
    }
}

impl Host {
    /// Queue a wave. Start at one and increase the ID for each new action.
    /// A queued command can still be ignored by the simulation, e.g. a retry.
    pub fn act(&mut self, id: u32) -> Result<(), String> {
        if id == 0 || id > i32::MAX as u32 {
            return Err("Wave requires a positive signed 32-bit ID".into());
        }
        // SAFETY: exclusive live host and its own initially null cache. C
        // returns NULL or a C string valid until the next command.
        let error = unsafe { client_wave_cached(self.raw.as_ptr(), &mut self.wave.0, id as i32) };
        if error.is_null() {
            return Ok(());
        }
        // SAFETY: no intervening call can invalidate the diagnostic.
        let reason = unsafe { CStr::from_ptr(error) }.to_string_lossy();
        Err(format!("Wave {id} rejected: {reason}"))
    }
}

// Wave accepts strictly increasing IDs within a join. Predictions may run
// ahead of confirmations, so keep the two ordered streams independent.
#[derive(Default, Clone, Copy)]
struct Sequence {
    predicted: (u32, u32),
    verified: (u32, u32),
}

impl Sequence {
    fn accept(&mut self, action: Action) -> bool {
        let next = (action.generation, action.id);
        if next <= self.verified {
            return false;
        }
        if action.verified {
            self.verified = next;
        } else if next > self.predicted {
            self.predicted = next;
        } else {
            return false;
        }
        true
    }
}

/// Resolve once per session. A new match starts a fresh sequence for each player.
pub struct Feedback {
    map: WaveMap,
    buffer: Vec<Action>,
    seen: [Sequence; MAX_PLAYERS],
}

impl Feedback {
    pub fn resolve(schema: &[u8]) -> Result<Self, String> {
        let mut map = WaveMap::default();
        // SAFETY: C borrows the JSON and writes only the matching repr(C) map.
        if !unsafe { client_resolve_waves(schema.as_ptr(), schema.len(), &mut map) } {
            return Err("expected Waved with PlayerID player, int generation and int id".into());
        }
        Ok(Self {
            map,
            buffer: Vec::new(),
            seen: [Sequence::default(); MAX_PLAYERS],
        })
    }

    /// Read the normal frame's events. Each wave can produce one prediction
    /// followed by one confirmation, or just a confirmation. Within each
    /// phase, stale generations and IDs are ignored.
    pub fn read(&mut self, frame: &[u8]) -> Result<Vec<Action>, String> {
        self.read_slice(frame).map(<[Action]>::to_vec)
    }

    /// Start a new match with the same linked schema and event storage.
    pub fn reset(&mut self) {
        self.seen.fill(Sequence::default());
    }

    /// Like [Self::read], borrowing the fresh events until the next update.
    pub fn read_slice(&mut self, frame: &[u8]) -> Result<&[Action], String> {
        let size = u32::try_from(frame.len()).map_err(|_| "view exceeds Cheetah size limit")?;
        let count = loop {
            // SAFETY: C validates this slice, writes at most buffer.len()
            // repr(C) actions and retains no pointers. A short buffer is retried
            // before updating the per-session history.
            let count = unsafe {
                client_read_waves(
                    frame.as_ptr(),
                    size,
                    &self.map,
                    self.buffer.as_mut_ptr(),
                    self.buffer.len(),
                )
            };
            if count == -2 {
                return Err("game build changed, resolve Waved from the new schema".into());
            }
            let count = usize::try_from(count).map_err(|_| "invalid view or Waved event")?;
            if count > MAX_WAVES_PER_FRAME {
                return Err("too many wave events in one frame".into());
            }
            if count <= self.buffer.len() {
                break count;
            }
            self.buffer.resize(count, Action::default());
        };
        // Validate the entire batch before advancing either sequence.
        if self.buffer[..count]
            .iter()
            .any(|a| !(1..=MAX_PLAYERS).contains(&(a.player as usize)))
        {
            return Err("Waved references an invalid player slot".into());
        }
        // Compact in place. The write index never overtakes the read index.
        let mut fresh = 0;
        for i in 0..count {
            let action = self.buffer[i];
            if self.seen[action.player as usize - 1].accept(action) {
                self.buffer[fresh] = action;
                fresh += 1;
            }
        }
        Ok(&self.buffer[..fresh])
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn events(count: u32) -> Vec<u8> {
        let mut frame = include_bytes!("../../tests/fixtures/player.bin").to_vec();
        frame[40..44].copy_from_slice(&1u32.to_le_bytes());
        frame.extend(
            [6, 0, count, 0, count * 56, 0]
                .into_iter()
                .flat_map(u32::to_le_bytes),
        );
        for id in 1..=count {
            // 40-byte verified event header, three fields and alignment padding.
            frame.extend(
                [56, 0, 2, 1, 0, 0, 0, 0, u32::MAX, 0, 1, 1, id, 0]
                    .into_iter()
                    .flat_map(u32::to_le_bytes),
            );
        }
        let len = frame.len() as u32;
        frame[16..20].copy_from_slice(&len.to_le_bytes());
        frame
    }

    #[test]
    fn bad_batches_leave_sequences_and_capacity_bounded() {
        let mut feedback = Feedback {
            map: WaveMap {
                hash: 42,
                event_type: 0,
                size: 12,
                player: 0,
                generation: 4,
                id: 8,
            },
            buffer: Vec::new(),
            seen: [Sequence::default(); MAX_PLAYERS],
        };
        assert!(
            feedback
                .read(&events(MAX_WAVES_PER_FRAME as u32 + 1))
                .is_err()
        );
        assert_eq!(feedback.buffer.capacity(), 0);
        let valid = events(2);
        for (offset, value) in [(40, 3), (8, 3), (8, 10), (44, 0), (48, u32::MAX)] {
            let mut bad = valid.clone();
            let at = bad.len() - 56 + offset;
            bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(feedback.read(&bad).is_err());
        }
        assert_eq!(feedback.read(&valid).unwrap().len(), 2);
        assert!(feedback.read(&valid).unwrap().is_empty());

        // Repeated rows come first. The new action must move to slot zero.
        let batch = events(3);
        let fresh = feedback.read_slice(&batch).unwrap();
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].id, 3);
        let storage = fresh.as_ptr();
        feedback.reset();
        let replay = feedback.read_slice(&batch).unwrap();
        assert_eq!(replay.len(), 3);
        assert_eq!(replay.as_ptr(), storage);
    }

    #[test]
    fn predictions_do_not_suppress_delayed_confirmations() {
        let mut slot = Sequence::default();
        let wave = |generation, id, verified| Action {
            player: 1,
            generation,
            id,
            verified,
        };
        assert!(slot.accept(wave(1, 1, false)));
        assert!(slot.accept(wave(1, 2, false)));
        assert!(slot.accept(wave(1, 1, true)));
        assert!(!slot.accept(wave(1, 1, true)));
        assert!(slot.accept(wave(2, 1, false)));
        assert!(slot.accept(wave(1, 2, true)));
        assert!(slot.accept(wave(2, 1, true)));
        assert!(!slot.accept(wave(1, 3, true)));
        assert!(slot.accept(wave(2, 2, true)));
        assert!(!slot.accept(wave(2, 2, false)));
    }

    pub fn check_commands(host: &mut Host) {
        let mut feedback = Feedback::resolve(host.schema().unwrap()).unwrap();
        let mut frame = host.frame(1. / 60., 800., 600., 0).unwrap().to_vec();
        assert!(feedback.read(&frame[..16]).is_err());
        frame[8] ^= 1;
        assert!(
            feedback
                .read(&frame)
                .unwrap_err()
                .contains("game build changed")
        );

        assert!(host.act(0).is_err());
        assert!(host.act(u32::MAX).is_err());
        for _ in 0..12 {
            let frame = host.frame(1. / 60., 800., 600., 0).unwrap();
            assert!(feedback.read(frame).unwrap().is_empty());
        }

        host.act(1).unwrap();
        let builder = host.wave.0;
        assert!(!builder.is_null());
        host.act(1).unwrap(); // retry the same action
        assert_eq!(host.wave.0, builder);
        let mut heard = Vec::new();
        for _ in 0..30 {
            let frame = host.frame(1. / 60., 800., 600., 0).unwrap();
            heard.extend(feedback.read(frame).unwrap());
            assert!(feedback.read(frame).unwrap().is_empty());
        }
        assert!(
            heard
                .iter()
                .all(|a| (a.player, a.generation, a.id) == (1, 1, 1))
        );
        assert_eq!(heard.iter().filter(|a| a.verified).count(), 1);
        assert_eq!(heard.iter().filter(|a| !a.verified).count(), 1);
    }
}
