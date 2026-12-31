//! Bevy integration for the Walk sample. Add `WalkPlugin(mode)` after
//! `DefaultPlugins` and render the resulting Avatar and Transform components.
use std::collections::HashMap;

use bevy::{prelude::*, window::PrimaryWindow};

use crate::{Feedback, Host, Mode, Player, PositionMap, State as SessionState};

/// Starts a single session on the app thread and drives it once per Update.
pub struct WalkPlugin(pub Mode);

/// Last connection state, player count, event feedback or error for display.
#[derive(Resource, Default)]
pub struct WalkStatus(pub String);

/// The latest owned player data for a visible avatar.
#[derive(Component)]
pub struct Avatar(pub Player);

#[derive(Resource, Default, Clone, Copy)]
struct Controls {
    seconds: f32,
    width: f32,
    height: f32,
    keys: u8,
    wave: bool,
    retry: bool,
}

#[derive(Resource, Default)]
struct Pending {
    clear: bool,
    // None keeps the scene intact. Some(empty) removes all players.
    players: Option<Vec<Player>>,
}

struct Frame {
    players: Vec<Player>,
    notice: Option<String>,
}

trait Client: Sized + 'static {
    fn start(mode: Mode) -> Result<Self, String>;
    fn status(&self) -> (SessionState, u32);
    fn frame(&mut self, input: Controls) -> Result<Frame, String>;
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
        Ok(Self {
            map: PositionMap::resolve(host.schema()?)?,
            feedback: Feedback::resolve(host.schema()?)?,
            generation: host.status().1,
            wave_id: 0,
            host,
        })
    }

    fn status(&self) -> (SessionState, u32) {
        self.host.status()
    }

    fn frame(&mut self, input: Controls) -> Result<Frame, String> {
        let (state, generation) = self.status();
        if self.generation != generation {
            self.feedback = Feedback::resolve(self.host.schema()?)?;
            self.generation = generation;
            self.wave_id = 0;
        }
        let mut notice = None;
        if input.wave && state == SessionState::InMatch {
            self.wave_id += 1;
            if let Err(error) = self.host.act(self.wave_id) {
                notice = Some(format!("wave rejected ({error})"));
            }
        }
        let bytes = self
            .host
            .frame(input.seconds, input.width, input.height, input.keys)?;
        let players = self.map.read(bytes)?;
        for action in self.feedback.read(bytes)? {
            let phase = if action.verified {
                "verified"
            } else {
                "predicted"
            };
            let event = format!("{phase} wave #{} from player {}", action.id, action.player);
            println!("{event}");
            if let Some(text) = &mut notice {
                text.push_str(" | ");
                text.push_str(&event);
            } else {
                notice = Some(event);
            }
        }
        Ok(Frame { players, notice })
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
    .init_resource::<Controls>()
    .init_resource::<Pending>()
    .add_systems(Startup, start::<C>)
    .add_systems(Update, (collect, advance::<C>, apply).chain());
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
    mut input: ResMut<Controls>,
) {
    *input = Controls::default();
    let Ok(window) = windows.single() else {
        return;
    };
    input.seconds = time.delta_secs().min(1.0);
    input.width = window.width().max(1.0);
    input.height = window.height().max(1.0);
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
}

fn advance<C: Client>(
    mut session: NonSendMut<Session<C>>,
    input: Res<Controls>,
    mut pending: ResMut<Pending>,
    mut status: ResMut<WalkStatus>,
) {
    let session = &mut *session;
    let mut input = *input;
    if input.width == 0.0 {
        return;
    }
    if session.client.is_none() && input.retry {
        session.open(&mut status);
        input.keys = 0;
        input.wave = false;
    }
    let Some(client) = session.client.as_mut() else {
        return;
    };
    if client.status().0 != SessionState::InMatch {
        input.keys = 0;
        input.wave = false;
    }
    let result = client.frame(input);
    let (state, generation) = client.status();
    if state != SessionState::InMatch || session.generation != Some(generation) {
        pending.clear = true;
        session.notice = None;
        session.generation = Some(generation);
    }
    match state {
        SessionState::Failed(_) | SessionState::Disconnected(_) => {
            session.client = None;
            status.0 = format!("{state} | R to retry");
        }
        SessionState::Connecting => status.0 = state.to_string(),
        SessionState::InMatch => match result {
            Err(error) => status.0 = format!("view error ({error})"),
            Ok(frame) => {
                if frame.notice.is_some() {
                    session.notice = frame.notice;
                }
                status.0 = format!("{state} | players {}", frame.players.len());
                if let Some(text) = &session.notice {
                    status.0.push_str(" | ");
                    status.0.push_str(text);
                }
                pending.players = Some(frame.players);
            }
        },
    }
}

fn apply(
    mut commands: Commands,
    mut pending: ResMut<Pending>,
    mut avatars: Query<(Entity, &mut Avatar, &mut Transform)>,
) {
    let clear = std::mem::take(&mut pending.clear);
    if !clear && pending.players.is_none() {
        return;
    }
    let mut next: HashMap<_, _> = pending
        .players
        .take()
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.key, p))
        .collect();
    // Only query live avatars. An externally despawned entity is recreated
    // without consulting a stale ID, and row order never enters the lookup.
    for (entity, mut avatar, mut transform) in &mut avatars {
        if !clear && let Some(player) = next.remove(&avatar.0.key) {
            if avatar.0 != player {
                transform.translation = location(player);
                avatar.0 = player;
            }
        } else {
            commands.entity(entity).despawn();
        }
    }
    for player in next.into_values() {
        commands.spawn(appearance(player));
    }
}

fn location(player: Player) -> Vec3 {
    // Both coordinate systems have +X right, +Y up. One unit is 64 pixels.
    let [x, y] = player.position;
    Vec3::new(x * 64.0, y * 64.0, 0.0)
}

fn appearance(player: Player) -> impl Bundle {
    (
        Avatar(player),
        Transform::from_translation(location(player)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{rc::Rc, time::Duration};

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

        fn frame(&mut self, input: Controls) -> Result<Frame, String> {
            self.calls.push(input);
            Ok(Frame {
                players: self.result.clone()?,
                notice: input.wave.then(|| "predicted wave".into()),
            })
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
