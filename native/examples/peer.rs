//! A line-driven peer for tools/multiplayer.py. One request advances one frame.
use purrnet_native::{Feedback, Host, Mode, PositionMap, State};
use std::fmt::Write;
use std::io::{self, BufRead, Read};

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mode = match args.as_slice() {
        [role, port] if role == "host" => Mode::Listen(port.parse()?),
        [role, port, delay, loss] if role == "join" => Mode::Join {
            port: port.parse()?,
            latency_ms: delay.parse()?,
            loss_percent: loss.parse()?,
        },
        _ => return Err("expected host PORT or join PORT LATENCY_MS LOSS_PERCENT".into()),
    };
    let mut host = Host::start(mode)?;
    let positions = PositionMap::resolve(host.schema()?)?;
    let mut feedback = Feedback::resolve(host.schema()?)?;
    if host.status().0 == State::Connecting && host.act(99).is_ok() {
        return Err("accepted Wave before joining".into());
    }
    println!("ready");
    let mut input = io::stdin().lock();
    let mut line = String::new();
    let mut players = Vec::new();
    let mut reply = String::new();
    loop {
        line.clear();
        // A request contains one u8, one u32, a space and a line ending.
        let length = input.by_ref().take(17).read_line(&mut line)?;
        if length == 0 {
            break;
        }
        if length > 16 {
            return Err("peer request too long".into());
        }
        let (keys, wave) = line
            .trim_end()
            .split_once(' ')
            .ok_or("expected keys and wave ID")?;
        let wave = wave.parse()?;
        if wave != 0 {
            host.act(wave)?;
        }
        let events = host
            .frame(1. / 60., 800., 600., keys.parse()?)
            .and_then(|bytes| feedback.read_slice(bytes));
        match host.status().0 {
            State::Connecting => println!("connecting"),
            State::Failed(reason) => println!("failed {reason}"),
            State::Disconnected(reason) => println!("disconnected {reason}"),
            State::InMatch => {
                let events = events?;
                let bytes = host.verified()?;
                let tick = positions.read_into(bytes, &mut players)?.verified_tick;
                reply.clear();
                write!(reply, "frame {tick}")?;
                for event in events {
                    if event.id != 1 {
                        return Err(format!("unexpected wave {event:?}").into());
                    }
                    if event.verified {
                        write!(
                            reply,
                            " wave,{},{},{}",
                            event.player, event.generation, event.id
                        )?;
                    }
                }
                for player in &players {
                    let k = player.key;
                    let [x, y] = player.position;
                    write!(
                        reply,
                        " {}-{}-{},{},{x},{y}",
                        k.birth,
                        k.lineage,
                        k.local,
                        u8::from(player.owned)
                    )?;
                }
                println!("{reply}");
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        println!("error {error}");
        std::process::exit(1);
    }
}
