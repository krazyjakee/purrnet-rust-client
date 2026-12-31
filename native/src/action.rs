use std::{collections::HashMap, ffi::CStr};

use super::{Host, c_char, c_void};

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
    fn client_wave(host: *mut c_void, id: i32) -> *const c_char;
    fn client_resolve_waves(json: *const u8, size: usize, map: *mut WaveMap) -> bool;
    fn client_read_waves(
        frame: *const u8,
        size: u32,
        map: *const WaveMap,
        out: *mut Action,
        capacity: usize,
    ) -> i32;
}

impl Host {
    /// Queue a wave. Start at one and increase the ID for each new action.
    /// A queued command can still be ignored by the simulation, e.g. a retry.
    pub fn act(&mut self, id: u32) -> Result<(), String> {
        if id == 0 || id > i32::MAX as u32 {
            return Err("Wave requires a positive signed 32-bit ID".into());
        }
        // SAFETY: exclusive live host. The helper frees its schema and builder
        // and returns NULL or a C string valid until the next command.
        let error = unsafe { client_wave(self.raw.as_ptr(), id as i32) };
        if error.is_null() {
            return Ok(());
        }
        // SAFETY: no intervening call can invalidate the diagnostic.
        let reason = unsafe { CStr::from_ptr(error) }.to_string_lossy();
        Err(format!("Wave {id} rejected: {reason}"))
    }
}

/// Resolve once per session. A new match starts a fresh sequence for each player.
pub struct Feedback {
    map: WaveMap,
    buffer: Vec<Action>,
    seen: HashMap<(u32, u32, u32), bool>,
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
            seen: HashMap::new(),
        })
    }

    /// Read the normal frame's events. Each wave can produce one prediction
    /// followed by one confirmation, or just a confirmation.
    pub fn read(&mut self, frame: &[u8]) -> Result<Vec<Action>, String> {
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
            if count <= self.buffer.len() {
                break count;
            }
            self.buffer.resize(count, Action::default());
        };
        let mut fresh = Vec::new();
        for &action in &self.buffer[..count] {
            let key = (action.player, action.generation, action.id);
            match self.seen.get(&key) {
                Some(true) => continue,
                Some(false) if !action.verified => continue,
                _ => {}
            }
            self.seen.insert(key, action.verified);
            fresh.push(action);
        }
        Ok(fresh)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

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
        host.act(1).unwrap(); // retry the same action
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
