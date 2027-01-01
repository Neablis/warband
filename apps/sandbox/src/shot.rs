//! `--shot`: play a scenario to a step with nobody at the controls, take a
//! picture of the window, and leave. A run under way is waited for.

use std::path::PathBuf;
use std::time::Duration;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use view::SimState;

use crate::many::Many;

/// Frames drawn at the asked step before the picture, so that the panels have
/// laid themselves out and everything has reached the screen.
const SETTLE_FRAMES: u32 = 20;
/// The longest a picture is waited for.
const GIVE_UP: Duration = Duration::from_secs(600);

/// The most fight time made up in one frame on the way to the picture.
const CATCH_UP: Duration = Duration::from_millis(250);

/// The picture asked for.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Shot {
    pub path: PathBuf,
    /// The step of the fight it is taken at.
    pub step: u32,
}

/// Holds the fight at the asked step, takes the picture, and ends the program:
/// with an error when no picture was written.
pub fn take(
    shot: Res<Shot>,
    (sim, many): (Res<SimState>, Res<Many>),
    real: Res<Time<Real>>,
    mut clock: ResMut<Time<Virtual>>,
    mut commands: Commands,
    mut settled: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    if real.elapsed() > GIVE_UP {
        error!("no picture after {} s", GIVE_UP.as_secs());
        exit.write(AppExit::error());
    }
    // Nobody is playing, so a slow machine may take many steps a frame to get there.
    clock.set_max_delta(CATCH_UP);
    if sim.world.tick < shot.step || many.running() {
        return;
    }
    // Stops flashes and the like where they are.
    clock.pause();
    *settled = settled.saturating_add(1);
    if *settled != SETTLE_FRAMES {
        return;
    }
    let path = shot.path.clone();
    let mut save = save_to_disk(path.clone());
    commands.spawn(Screenshot::primary_window()).observe(
        move |captured: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            save(captured);
            // `save_to_disk` only logs a failure, so ask the disk.
            exit.write(if path.is_file() {
                AppExit::Success
            } else {
                AppExit::error()
            });
        },
    );
}

/// Makes room for the picture: an old one would pass for the new.
pub fn clear(shot: &Shot) -> Result<(), String> {
    let shown = shot.path.display();
    if shot.path.extension().is_none_or(|e| e != "png") {
        return Err(format!("{shown}: a picture is a .png"));
    }
    if let Some(folder) = shot.path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(|e| format!("{shown}: {e}"))?;
    }
    match std::fs::remove_file(&shot.path) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(format!("{shown}: {why}")),
        _ => Ok(()),
    }
}
