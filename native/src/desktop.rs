//! Bevy integration for the Walk sample. Add `WalkPlugin(mode)` after
//! `DefaultPlugins` and render the resulting Avatar and Transform components.
use std::fmt::Write;

use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    Action, Feedback, Host, MAX_PLAYERS, Mode, Player, PositionMap, State as SessionState,
};

/// Starts a single session on the app thread and drives it once per Update.
pub struct WalkPlugin(pub Mode);

/// Last connection state, player count, event feedback or error for display.
#[derive(Resource, Default)]
pub struct WalkStatus(pub String);

/// The latest owned player data for a visible avatar.
#[derive(Component)]
pub struct Avatar(pub Player);

#[derive(Default, Clone, Copy)]
struct Controls {
    seconds: f32,
    width: f32,
    height: f32,
    keys: u8,
    wave: bool,
    retry: bool,
}

#[derive(Default)]
struct Pending {
    clear: bool,
    // None keeps the scene intact. Some(empty) removes all players.
    players: Option<[Option<Player>; MAX_PLAYERS]>,
}

trait Client: Sized + 'static {
    fn start(mode: Mode) -> Result<Self, String>;
    fn status(&self) -> (SessionState, u32);
    fn frame(
        &mut self,
        input: Controls,
        generation: u32,
        players: &mut Vec<Player>,
    ) -> Result<Option<String>, String>;
}

struct Live {
    host: Host,
    map: PositionMap,
    feedback: Feedback,
    generation: u32,
    wave_id: u32,
}

impl Client for Live {
    fn start(mode: Mode) -> Result<Self, String> {
        let host = Host::start(mode)?;
        let schema = host.schema()?;
        Ok(Self {
            map: PositionMap::resolve(schema)?,
            feedback: Feedback::resolve(schema)?,
            generation: host.status().1,
            wave_id: 0,
            host,
        })
    }

    fn status(&self) -> (SessionState, u32) {
        self.host.status()
    }

    fn frame(
        &mut self,
        input: Controls,
        generation: u32,
        players: &mut Vec<Player>,
    ) -> Result<Option<String>, String> {
        if self.generation != generation {
            self.feedback.reset();
            self.generation = generation;
            self.wave_id = 0;
        }
        let mut notice = None;
        if input.wave {
            self.wave_id = self.wave_id.saturating_add(1);
            if let Err(error) = self.host.act(self.wave_id) {
                notice = Some(format!("wave rejected ({error})"));
            }
        }
        let bytes = self
            .host
            .frame(input.seconds, input.width, input.height, input.keys)?;
        self.map.read_into(bytes, players)?;
        if players.iter().any(|&p| !location(p).is_finite()) {
            return Err("Player position exceeds display range".into());
        }
        append_waves(&mut notice, self.feedback.read_slice(bytes)?);
        Ok(notice)
    }
}

fn append_waves(notice: &mut Option<String>, actions: &[Action]) {
    // Limit log output and title length even if a frame carries a burst of waves.
    const DISPLAY_LIMIT: usize = 2 * MAX_PLAYERS;
    for action in actions.iter().take(DISPLAY_LIMIT) {
        let phase = if action.verified {
            "verified"
        } else {
            "predicted"
        };
        let event = format!("{phase} wave #{} from player {}", action.id, action.player);
        println!("{event}");
        if let Some(text) = notice {
            text.push_str(" | ");
            text.push_str(&event);
        } else {
            *notice = Some(event);
        }
    }
    if actions.len() > DISPLAY_LIMIT
        && let Some(text) = notice
    {
        write!(
            text,
            " | {} more wave events",
            actions.len() - DISPLAY_LIMIT
        )
        .unwrap();
    }
}

// Bevy keeps this value on the thread that inserted it. Dropping the app,
// disconnecting or failing startup drops the native owner on that thread.
struct Session<C> {
    mode: Mode,
    client: Option<C>,
    generation: Option<u32>,
    notice: Option<String>,
}

impl Plugin for WalkPlugin {
    fn build(&self, app: &mut App) {
        install::<Live>(app, self.0);
    }
}

fn install<C: Client>(app: &mut App, mode: Mode) {
    app.insert_non_send(Session::<C> {
        mode,
        client: None,
        generation: None,
        notice: None,
    })
    .init_resource::<WalkStatus>()
    .add_systems(Startup, start::<C>)
    .add_systems(Update, collect.pipe(advance::<C>).pipe(apply));
}

fn start<C: Client>(mut session: NonSendMut<Session<C>>, mut status: ResMut<WalkStatus>) {
    session.open(&mut status);
}

impl<C: Client> Session<C> {
    fn open(&mut self, status: &mut WalkStatus) {
        self.notice = None;
        self.generation = None;
        match C::start(self.mode) {
            Ok(client) => {
                status.0 = client.status().0.to_string();
                self.client = Some(client);
            }
            Err(error) => status.0 = format!("failed ({error}) | R to retry"),
        }
    }
}

fn collect(
    time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    keyboard: Res<ButtonInput<KeyCode>>,
) -> Option<Controls> {
    let window = windows.single().ok()?;
    let mut input = Controls {
        seconds: time.delta_secs().min(1.0),
        width: window.width().max(1.0),
        height: window.height().max(1.0),
        ..default()
    };
    if window.focused {
        for (i, key) in [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD]
            .into_iter()
            .enumerate()
        {
            input.keys |= u8::from(keyboard.pressed(key)) << i;
        }
        input.wave = keyboard.just_pressed(KeyCode::Space);
        input.retry = keyboard.just_pressed(KeyCode::KeyR);
    }
    Some(input)
}

fn advance<C: Client>(
    In(input): In<Option<Controls>>,
    mut session: NonSendMut<Session<C>>,
    mut status: ResMut<WalkStatus>,
    mut players: Local<Vec<Player>>,
    mut message: Local<String>,
) -> Pending {
    let session = &mut *session;
    let mut pending = Pending::default();
    let Some(mut input) = input else {
        return pending;
    };
    let retry = session.client.is_none() && input.retry;
    if retry {
        session.open(&mut status);
    }
    let Some(client) = session.client.as_mut() else {
        return pending;
    };
    let (state, generation) = client.status();
    if retry || state != SessionState::InMatch {
        input.keys = 0;
        input.wave = false;
    }
    let result = client.frame(input, generation, &mut players);
    let (state, generation) = client.status();
    if state != SessionState::InMatch || session.generation != Some(generation) {
        pending.clear = true;
        session.notice = None;
        session.generation = Some(generation);
    }
    message.clear();
    match state {
        SessionState::Failed(_) | SessionState::Disconnected(_) => {
            session.client = None;
            write!(message, "{state} | R to retry").unwrap();
        }
        SessionState::Connecting => write!(message, "{state}").unwrap(),
        SessionState::InMatch => match result {
            Err(error) => write!(message, "view error ({error})").unwrap(),
            Ok(notice) => {
                if notice.is_some() {
                    session.notice = notice;
                }
                write!(message, "{state} | players {}", players.len()).unwrap();
                if let Some(text) = &session.notice {
                    message.push_str(" | ");
                    message.push_str(text);
                }
                // Walk validates at most two distinct players. Pass the slots
                // by value and keep the decoder's allocation for the next update.
                pending.players = Some(std::array::from_fn(|i| players.get(i).copied()));
            }
        },
    }
    if status.0 != *message {
        std::mem::swap(&mut status.0, &mut message);
    }
    pending
}

fn apply(
    In(Pending { clear, players }): In<Pending>,
    mut commands: Commands,
    mut avatars: Query<(Entity, &mut Avatar, Option<&mut Transform>)>,
) {
    if !clear && players.is_none() {
        return;
    }
    let mut next = players.unwrap_or_default();
    // Match by key even if rows swap or an external system despawns an avatar.
    for (entity, mut avatar, transform) in &mut avatars {
        if !clear
            && let Some(player) = next
                .iter_mut()
                .find_map(|slot| slot.take_if(|player| player.key == avatar.0.key))
        {
            if let Some(mut transform) = transform {
                if avatar.0.position != player.position {
                    transform.translation = location(player);
                }
            } else {
                commands
                    .entity(entity)
                    .insert(Transform::from_translation(location(player)));
            }
            if avatar.0 != player {
                avatar.0 = player;
            }
        } else {
            commands.entity(entity).despawn();
        }
    }
    for player in next.into_iter().flatten() {
        commands.spawn((
            Avatar(player),
            Transform::from_translation(location(player)),
        ));
    }
}

fn location(player: Player) -> Vec3 {
    // Both coordinate systems have +X right, +Y up. One unit is 64 pixels.
    let [x, y] = player.position;
    Vec3::new(x * 64.0, y * 64.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, rc::Rc, time::Duration};

    #[test]
    fn wave_bursts_have_a_bounded_title() {
        let mut notice = None;
        let action = Action {
            player: 1,
            generation: 1,
            id: 1,
            verified: true,
        };
        append_waves(&mut notice, &[action; 100]);
        let title = notice.unwrap();
        assert_eq!(title.matches("verified wave").count(), 4);
        assert!(title.ends_with("96 more wave events"));
    }

    fn player(birth: u64) -> Player {
        Player {
            key: purrnet_rust_client::EntityKey {
                birth,
                lineage: 0,
                local: false,
            },
            owned: birth == 1,
            position: [1.0, -2.0],
        }
    }

    struct Fake {
        owner: Rc<()>,
        calls: Vec<Controls>,
        state: SessionState,
        generation: u32,
        result: Result<Vec<Player>, String>,
    }

    impl Client for Fake {
        fn start(_: Mode) -> Result<Self, String> {
            Ok(Self {
                owner: Rc::new(()),
                calls: vec![],
                state: SessionState::InMatch,
                generation: 1,
                result: Ok(vec![player(1), player(2)]),
            })
        }

        fn status(&self) -> (SessionState, u32) {
            (self.state, self.generation)
        }

        fn frame(
            &mut self,
            input: Controls,
            generation: u32,
            players: &mut Vec<Player>,
        ) -> Result<Option<String>, String> {
            assert_eq!(generation, self.generation);
            self.calls.push(input);
            players.clone_from(self.result.as_ref().map_err(Clone::clone)?);
            Ok(input.wave.then(|| "predicted wave".into()))
        }
    }

    fn demo() -> App {
        let mut app = App::new();
        install::<Fake>(&mut app, Mode::Local);
        let mut time = Time::<Real>::default();
        time.advance_by(Duration::from_millis(25));
        let mut keyboard = ButtonInput::default();
        keyboard.press(KeyCode::KeyD);
        keyboard.press(KeyCode::KeyW);
        keyboard.press(KeyCode::Space);
        app.insert_resource(time).insert_resource(keyboard);
        app.world_mut().spawn((
            Window {
                resolution: (640, 480).into(),
                focused: true,
                ..default()
            },
            PrimaryWindow,
        ));
        app.update();
        app
    }

    fn client(app: &mut App) -> &mut Fake {
        app.world_mut()
            .non_send_mut::<Session<Fake>>()
            .into_inner()
            .client
            .as_mut()
            .unwrap()
    }

    fn ids(app: &mut App) -> HashMap<u64, Entity> {
        let world = app.world_mut();
        let mut ids = HashMap::new();
        for (entity, avatar) in world.query::<(Entity, &Avatar)>().iter(world) {
            assert!(ids.insert(avatar.0.key.birth, entity).is_none());
        }
        ids
    }

    #[test]
    fn unchanged_frame_keeps_status_and_components_clean() {
        let mut app = demo();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        let before = ids(&mut app);
        let ticks = |app: &App| {
            let entity = app.world().entity(before[&1]);
            (
                app.world().resource_ref::<WalkStatus>().last_changed(),
                entity.get_ref::<Avatar>().unwrap().last_changed(),
                entity.get_ref::<Transform>().unwrap().last_changed(),
            )
        };
        let original = ticks(&app);
        app.update();
        assert_eq!(ids(&mut app), before);
        assert_eq!(ticks(&app), original);
    }

    #[test]
    fn input_frame_scene_and_cleanup() {
        let mut app = demo();
        let owner = Rc::downgrade(&client(&mut app).owner);
        let calls = &client(&mut app).calls;
        assert_eq!(calls.len(), 1);
        let input = calls[0];
        assert_eq!(input.keys, 0b1001);
        assert!(input.wave);
        assert_eq!(
            (input.seconds, input.width, input.height),
            (0.025, 640., 480.)
        );
        let before = ids(&mut app);
        let transform = app.world().get::<Transform>(before[&1]).unwrap();
        assert_eq!(transform.translation, Vec3::new(64., -128., 0.));

        client(&mut app).result = Err("game build changed".into());
        app.update();
        assert_eq!(client(&mut app).calls.len(), 2);
        assert_eq!(ids(&mut app), before);
        assert!(
            app.world()
                .resource::<WalkStatus>()
                .0
                .contains("game build changed")
        );
        drop(app);
        assert!(owner.upgrade().is_none());
    }

    #[test]
    fn row_order_despawn_missing_components_and_world_replacement() {
        let mut app = demo();
        let before = ids(&mut app);
        let mut moved = player(1);
        moved.position = [-3.0, 0.0];
        client(&mut app).result = Ok(vec![player(2), moved]);
        app.update();
        assert_eq!(ids(&mut app), before);
        assert_eq!(app.world().get::<Avatar>(before[&1]).unwrap().0, moved);
        assert_eq!(
            app.world()
                .get::<Transform>(before[&1])
                .unwrap()
                .translation,
            Vec3::new(-192., 0., 0.)
        );
        app.world_mut().despawn(before[&1]);
        client(&mut app).result = Ok(vec![moved]);
        app.update();
        let after = ids(&mut app);
        assert_eq!(after.len(), 1);
        assert_ne!(after[&1], before[&1]);
        client(&mut app).generation += 1;
        app.update();
        assert_ne!(ids(&mut app)[&1], after[&1]);
        client(&mut app).result = Ok(vec![]);
        app.update();
        assert!(ids(&mut app).is_empty());
    }

    #[test]
    fn missing_transform_is_restored_without_duplicating_or_leaking_avatars() {
        let mut app = demo();
        let before = ids(&mut app);
        let player = before[&1];
        app.world_mut().entity_mut(player).remove::<Transform>();
        app.update();
        assert_eq!(ids(&mut app), before);
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            Vec3::new(64., -128., 0.)
        );

        app.world_mut().entity_mut(player).remove::<Transform>();
        client(&mut app).state = SessionState::Disconnected(3);
        app.update();
        assert!(ids(&mut app).is_empty());
    }

    #[test]
    fn disconnect_and_retry_release_the_old_owner_input_and_feedback() {
        let mut app = demo();
        let old = Rc::downgrade(&client(&mut app).owner);
        client(&mut app).state = SessionState::Disconnected(3);
        app.update();
        assert!(ids(&mut app).is_empty());
        assert!(old.upgrade().is_none());
        assert!(
            app.world()
                .resource::<WalkStatus>()
                .0
                .contains("R to retry")
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        let input = client(&mut app).calls[0];
        assert_eq!(input.keys, 0);
        assert!(!input.wave);
        assert!(!app.world().resource::<WalkStatus>().0.contains("wave"));
        assert_eq!(ids(&mut app).len(), 2);
    }
}
