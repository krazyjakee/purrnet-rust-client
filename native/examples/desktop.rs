//! Run locally, or launch two copies with "host PORT" and "join PORT".
use bevy::{
    prelude::*,
    window::{PrimaryWindow, RawHandleWrapper, ThreadLockedRawWindowHandleWrapper as Handle},
    winit::{UpdateMode, WinitSettings},
};
use purrnet_native::{
    Mode,
    desktop::{Avatar, WalkPlugin, WalkStatus},
};
use softbuffer::{Context, Surface};
use std::{num::NonZeroU32, time::Duration};

fn mode(args: &[String]) -> Result<Mode, &'static str> {
    let usage = "usage: desktop [host PORT | join PORT] (UDP port 1..65535)";
    match args {
        [] => Ok(Mode::Local),
        [role, port] => {
            let port = port.parse::<u16>().ok().filter(|&p| p != 0).ok_or(usage)?;
            match role.as_str() {
                "host" => Ok(Mode::Listen(port)),
                "join" => Ok(Mode::Join {
                    port,
                    latency_ms: 0,
                    loss_percent: 0,
                }),
                _ => Err(usage),
            }
        }
        _ => Err(usage),
    }
}

fn main() -> AppExit {
    let mode = match mode(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("{error}");
            return AppExit::error();
        }
    };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Walk".into(),
                resolution: (800, 540).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(WalkPlugin(mode))
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::reactive(Duration::from_secs_f64(1.0 / 60.0)),
            ..WinitSettings::game()
        })
        .insert_non_send(Canvas::default())
        .add_systems(PostUpdate, (title, draw))
        .run()
}

fn title(status: Res<WalkStatus>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    if !status.is_changed() && !window.is_added() {
        return;
    }
    let title = format!("Walk  |  {}  |  WASD to move  |  Space to wave", status.0);
    if title != window.title {
        println!("{title}");
        window.title = title;
    }
}

// A small software surface keeps the sample independent of graphics drivers.
// Bevy owns the window and input. Only this example chooses how avatars look.
#[derive(Default)]
struct Canvas {
    surface: Option<Surface<Handle, Handle>>,
    viewport: Option<(NonZeroU32, NonZeroU32, f32)>,
    points: Vec<(bool, IVec2)>,
}

fn draw(
    window: Query<(&Window, Ref<RawHandleWrapper>), With<PrimaryWindow>>,
    players: Query<(&Avatar, &Transform)>,
    mut canvas: NonSendMut<Canvas>,
    mut points: Local<Vec<(bool, IVec2)>>,
) -> Result {
    let Ok((window, raw)) = window.single() else {
        *canvas = Canvas::default();
        return Ok(());
    };
    if raw.is_changed() {
        *canvas = Canvas::default();
    }
    let (Some(w), Some(h)) = (
        NonZeroU32::new(window.physical_width()),
        NonZeroU32::new(window.physical_height()),
    ) else {
        canvas.viewport = None;
        return Ok(());
    };
    let scale = window.scale_factor();
    let viewport = (w, h, scale);
    let center = Vec2::new(w.get() as f32, h.get() as f32) * 0.5;
    points.clear();
    for (avatar, transform) in &players {
        let point = transform.translation.truncate() * Vec2::new(scale, -scale);
        points.push((avatar.0.owned, (center + point).round().as_ivec2()));
    }
    // Core Graphics retains the last image. Acquiring a fresh softbuffer
    // allocates a full framebuffer even when all pixels are identical.
    if canvas.viewport == Some(viewport) && canvas.points == *points {
        return Ok(());
    }
    if canvas.surface.is_none() {
        // SAFETY: this non-send system runs on the main thread. Both handles
        // retain the primary window, and the surface stays on the same thread.
        let (display, window) = unsafe { (raw.get_handle(), raw.get_handle()) };
        let context = Context::new(display).map_err(|e| e.to_string())?;
        canvas.surface = Some(Surface::new(&context, window).map_err(|e| e.to_string())?);
    }
    let resize = canvas.viewport != Some(viewport);
    let surface = canvas.surface.as_mut().unwrap();
    if resize {
        surface.resize(w, h).map_err(|e| e.to_string())?;
    }
    let mut pixels = surface.buffer_mut().map_err(|e| e.to_string())?;
    let (width, height) = (w.get() as usize, h.get() as usize);
    pixels.fill(0x101927);
    let step = (64.0 * scale).round().max(1.0) as usize;
    for y in (height / 2 % step..height).step_by(step) {
        for x in (width / 2 % step..width).step_by(step) {
            pixels[y * width + x] = 0x486076;
        }
    }
    // Draw the local player last. Bevy's positive Y points up the screen.
    for local in [false, true] {
        for &(owned, IVec2 { x, y }) in points.iter() {
            if owned != local {
                continue;
            }
            let color = if local { 0x36dfc1 } else { 0xffb543 };
            let radius = (15. * scale).round() as i32;
            for dy in -radius..=radius {
                let row = y.saturating_add(dy) as usize;
                if row >= height {
                    continue;
                }
                let dx = (((radius * radius - dy * dy) as f32).sqrt()) as i32;
                let start = x.saturating_sub(dx).clamp(0, width as i32) as usize;
                let end = x.saturating_add(dx + 1).clamp(0, width as i32) as usize;
                pixels[row * width + start..row * width + end].fill(color);
            }
        }
    }
    pixels.present().map_err(|e| e.to_string())?;
    canvas.viewport = Some(viewport);
    std::mem::swap(&mut canvas.points, &mut points);
    Ok(())
}
