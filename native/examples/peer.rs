//! A line-driven peer for tools/multiplayer.py. One request advances one frame.
use purrnet_native::{Feedback, Host, Mode, PositionMap, State};
use purrnet_rust_client::EntityTable;
use std::io::{self, BufRead};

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
    let mut confirmed = 0;
    if host.status().0 == State::Connecting && host.act(99).is_ok() {
        return Err("accepted Wave before joining".into());
    }
    println!("ready");
    for line in io::stdin().lock().lines() {
        let line = line?;
        let (keys, wave) = line.split_once(' ').ok_or("expected keys and wave ID")?;
        let wave = wave.parse()?;
        if wave != 0 {
            host.act(wave)?;
        }
        let view = host.frame(1. / 60., 800., 600., keys.parse()?);
        if let Ok(bytes) = view {
            for event in feedback.read(bytes)? {
                if event.id != 1 {
                    return Err(format!("unexpected wave {event:?}").into());
                }
                if event.verified {
                    confirmed += 1;
                }
            }
        }
        match host.status().0 {
            State::Connecting => println!("connecting"),
            State::Failed(reason) => println!("failed {reason}"),
            State::Disconnected(reason) => println!("disconnected {reason}"),
            State::InMatch => {
                let bytes = host.verified()?;
                let tick = EntityTable::parse(bytes)?.verified_tick;
                let mut reply = format!("frame {tick} {confirmed}");
                for player in positions.read(bytes)? {
                    let k = player.key;
                    let [x, y] = player.position;
                    reply.push_str(&format!(
                        " {}-{}-{},{},{x},{y}",
                        k.birth,
                        k.lineage,
                        k.local,
                        u8::from(player.owned)
                    ));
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
