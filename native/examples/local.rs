use purrnet_native::{Host, PositionMap};
use purrnet_rust_client::EntityTable;

fn main() -> Result<(), String> {
    for session in 1..=2 {
        let mut host = Host::local()?;
        let map = PositionMap::resolve(host.schema()?)?;
        let mut done = false;
        for _ in 0..180 {
            let frame = host.frame(1. / 60., 800., 600., 8)?;
            let table = EntityTable::parse(frame).map_err(|e| e.to_string())?;
            if table.in_match && table.verified_tick >= 120 {
                let players = map.read(frame)?;
                let [player] = players.as_slice() else {
                    return Err("expected one player".into());
                };
                if !player.owned || player.position[0] <= 0. {
                    return Err("local player did not move right".into());
                }
                println!(
                    "session {session}: verified tick {}, player {:?}",
                    table.verified_tick, player
                );
                done = true;
                break;
            }
        }
        if !done {
            return Err("did not reach verified tick 120 in 180 frames".into());
        }
    }
    Ok(())
}
