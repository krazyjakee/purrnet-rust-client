//! Opt-in, statically linked Cheetah sample host. All calls are synchronous.
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    ffi::{c_char, c_int, c_void},
    ptr::NonNull,
    sync::atomic::{AtomicBool, Ordering},
};

mod action;
pub use action::{Action, Feedback};
#[cfg(feature = "desktop")]
pub mod desktop;
mod position;
pub use position::{Player, PositionMap};

// Walk allocates one Player and one wave sequence per slot (see bridge.c).
const MAX_PLAYERS: usize = 2;

unsafe extern "C" {
    fn purr_embed_abi() -> u32;
    fn walk_create(argc: c_int, argv: *mut *mut c_char) -> *mut c_void;
    fn walk_frame(
        host: *mut c_void,
        seconds: f32,
        width: f32,
        height: f32,
        keys: u8,
        size: *mut u32,
    ) -> *const u8;
    fn walk_status(
        host: *const c_void,
        reason: *mut u32,
        generation: *mut u32,
        open: *mut u32,
    ) -> u32;
    fn purr_embed_schema(host: *const c_void, size: *mut u32) -> *const u8;
    fn purr_embed_view_verified(host: *mut c_void, size: *mut u32) -> *const u8;
    fn purr_embed_destroy(host: *mut c_void);
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
struct Lease;
impl Drop for Lease {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Release);
    }
}

/// The sample uses only direct UDP or a single local match.
#[derive(Clone, Copy, Debug, Default)]
pub enum Mode {
    #[default]
    Local,
    /// Listen on loopback. Start with PURR_HIDDEN=1 and PURR_RELAY unset.
    Listen(u16),
    /// Connect to 127.0.0.1. Latency is per direction, loss is a percentage.
    Join {
        port: u16,
        latency_ms: u16,
        loss_percent: u8,
    },
}

/// Session state. The numeric reason is the ABI 70 disconnect reason.
/// Display it with `{}` for a diagnostic that excludes peer-supplied messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Connecting,
    InMatch,
    Disconnected(u32),
    Failed(u32),
}

impl std::fmt::Display for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Connecting => f.write_str("connecting"),
            Self::InMatch => f.write_str("in match"),
            Self::Disconnected(code) | Self::Failed(code) => {
                let reason = match code {
                    0 => "left",
                    1 => "timed out",
                    2 => "incompatible game build",
                    3 => "host left",
                    4 => "check network, address and port availability",
                    5 => "match ended",
                    6 => "kicked",
                    7 => "banned",
                    8 => "match full",
                    9 => "match closed",
                    10 => "denied",
                    _ => "unknown reason",
                };
                write!(f, "{self:?} ({reason})")
            }
        }
    }
}

/// The process-wide host. Raw pointers make this owner neither Send nor Sync.
///
/// A view cannot survive the next frame or shutdown.
/// ```compile_fail
/// let mut host = purrnet_native::Host::local().unwrap();
/// let view = host.frame(0.01, 640., 480., 0).unwrap();
/// host.frame(0.01, 640., 480., 0).unwrap();
/// println!("{}", view.len());
/// ```
/// ```compile_fail
/// let host = purrnet_native::Host::local().unwrap();
/// std::thread::spawn(move || drop(host));
/// ```
pub struct Host {
    raw: NonNull<c_void>,
    wave: action::WaveBuilder,
    _args: Vec<Vec<u8>>,
    _argv: Vec<*mut c_char>,
    _lease: Lease,
}

fn check_abi(actual: u32) -> Result<(), String> {
    if actual == 70 {
        Ok(())
    } else {
        Err(format!(
            "expected Cheetah ABI 70, found {actual}. Rebuild with v0.58.0"
        ))
    }
}

impl Host {
    pub fn local() -> Result<Self, String> {
        Self::start(Mode::Local)
    }

    /// Claim the process-wide host. A failed initialization releases the claim.
    /// A successful call can still be connecting. Check status after each frame.
    pub fn start(mode: Mode) -> Result<Self, String> {
        // Cheetah otherwise also offers rooms and listens on LAN interfaces.
        if matches!(mode, Mode::Listen(_))
            && (std::env::var_os("PURR_HIDDEN").as_deref() != Some("1".as_ref())
                || std::env::var_os("PURR_RELAY").is_some_and(|s| !s.is_empty()))
        {
            return Err("loopback hosting requires PURR_HIDDEN=1 and an unset PURR_RELAY".into());
        }
        let mut args: Vec<Vec<u8>> = vec!["walk".into()];
        match mode {
            Mode::Local => args.push("--start".into()),
            Mode::Listen(0) | Mode::Join { port: 0, .. } => {
                return Err("select a nonzero UDP port".into());
            }
            Mode::Listen(port) => args.extend(["--host".into(), port.to_string().into_bytes()]),
            Mode::Join {
                port,
                latency_ms,
                loss_percent,
            } => {
                if latency_ms > 10_000 {
                    return Err("latency must be 0..=10000 ms".into());
                }
                if loss_percent > 100 {
                    return Err("packet loss must be 0..=100 percent".into());
                }
                args.extend([
                    "--connect".into(),
                    format!("127.0.0.1:{port}").into_bytes(),
                    "--latency".into(),
                    latency_ms.to_string().into_bytes(),
                    "--loss".into(),
                    loss_percent.to_string().into_bytes(),
                ]);
            }
        }
        let mut argv = Vec::with_capacity(args.len() + 1);
        for arg in &mut args {
            arg.push(0);
            argv.push(arg.as_mut_ptr().cast());
        }
        argv.push(std::ptr::null_mut());
        ACTIVE
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .map_err(|_| "a Cheetah host is already active")?;
        let lease = Lease;
        // SAFETY: ABI query takes no arguments and precedes all layout-dependent calls.
        check_abi(unsafe { purr_embed_abi() })?;
        // SAFETY: bounded argc and NUL-terminated buffers plus sentinel. Moving the
        // vectors leaves their allocations stable. Drop destroys C before freeing them.
        let raw = NonNull::new(unsafe { walk_create(args.len() as c_int, argv.as_mut_ptr()) })
            .ok_or("Cheetah initialization failed. Check the linked game and embed support")?;
        let mut host = Self {
            raw,
            wave: action::WaveBuilder::default(),
            _args: args,
            _argv: argv,
            _lease: lease,
        };
        host.schema()?;
        // ABI 70 defers --host until the first frame's session gates.
        if matches!(mode, Mode::Listen(_)) {
            host.frame(0., 1., 1., 0)?;
        }
        let (state, _, open) = host.status_raw();
        if let Mode::Listen(port) = mode
            && !open
        {
            return Err(format!(
                "cannot host on UDP port {port}. Check whether it is in use ({state})"
            ));
        }
        if matches!(state, State::Failed(_) | State::Disconnected(_)) {
            return Err(format!("session could not start: {state}"));
        }
        Ok(host)
    }

    fn status_raw(&self) -> (State, u32, bool) {
        let (mut reason, mut generation, mut open) = (0, 0, 0);
        // SAFETY: live host and three distinct writable output words.
        let state =
            unsafe { walk_status(self.raw.as_ptr(), &mut reason, &mut generation, &mut open) };
        let status = match state {
            1 => State::Connecting,
            2 => State::InMatch,
            0 if matches!(reason, 0 | 1 | 3 | 5) => State::Disconnected(reason),
            _ => State::Failed(reason),
        };
        (status, generation, open != 0)
    }

    /// The second value changes when a new match replaces the previous one.
    pub fn status(&self) -> (State, u32) {
        let (s, g, _) = self.status_raw();
        (s, g)
    }

    // SAFETY: caller supplies a Cheetah-owned buffer valid for the receiver borrow.
    unsafe fn bytes(&self, p: *const u8, n: u32, error: &str) -> Result<&[u8], String> {
        if p.is_null() || n == 0 || n as usize > isize::MAX as usize {
            return Err(error.into());
        }
        // SAFETY: checked the pointer and slice size. C guarantees n readable bytes.
        Ok(unsafe { std::slice::from_raw_parts(p, n as usize) })
    }

    /// JSON for the statically linked game. Copy values before advancing.
    pub fn schema(&self) -> Result<&[u8], String> {
        let mut n = 0;
        // SAFETY: a static game cannot reload. Its schema lasts until destruction.
        unsafe {
            let p = purr_embed_schema(self.raw.as_ptr(), &mut n);
            self.bytes(p, n, "empty game schema. Rebuild with purrc --embed")
        }
    }

    /// Advance once. WASD occupy bits 0 through 3 in that order.
    pub fn frame(
        &mut self,
        seconds: f32,
        width: f32,
        height: f32,
        keys: u8,
    ) -> Result<&[u8], String> {
        if !(0.0..=1.0).contains(&seconds)
            || !width.is_finite()
            || !height.is_finite()
            || width <= 0.
            || height <= 0.
        {
            return Err(
                "expected 0..=1 elapsed seconds and positive finite viewport dimensions".into(),
            );
        }
        let mut n = 0;
        // SAFETY: exclusive live host, synchronous call. The next frame and
        // destruction require that the returned borrow has ended.
        unsafe {
            let p = walk_frame(self.raw.as_ptr(), seconds, width, height, keys, &mut n);
            self.bytes(
                p,
                n,
                "no view from Cheetah. Check the session and game embed support",
            )
        }
    }

    /// Read the confirmed world, which can be interpolated between ticks.
    /// Events belong to the normal frame. Compare settled positions only.
    pub fn verified(&mut self) -> Result<&[u8], String> {
        let mut n = 0;
        // SAFETY: the next verified read also needs exclusive access.
        unsafe {
            let p = purr_embed_view_verified(self.raw.as_ptr(), &mut n);
            self.bytes(p, n, "no verified view. Wait for an active match")
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // SAFETY: sole owner on the creating thread, with argv and lease still live.
        unsafe { purr_embed_destroy(self.raw.as_ptr()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifecycle() {
        assert!(check_abi(69).unwrap_err().contains("70"));
        for _ in 0..2 {
            let mut host = Host::local().unwrap();
            assert!(Host::local().is_err());
            assert!(
                std::thread::spawn(|| Host::local().is_err())
                    .join()
                    .unwrap()
            );
            // SAFETY: null and zero-length native results must be rejected
            // before any slice is constructed.
            unsafe {
                assert!(host.bytes(std::ptr::null(), 8, "null").is_err());
                assert!(host.bytes(b"".as_ptr(), 0, "empty").is_err());
            }
            assert!(host.frame(f32::NAN, 1., 1., 0).is_err());
            // The first presented frames precede the player join.
            for _ in 0..6 {
                host.frame(1. / 60., 800., 600., 8).unwrap();
            }
            position::tests::compare_live(&mut host);
            action::tests::check_commands(&mut host);
        }
    }
}
