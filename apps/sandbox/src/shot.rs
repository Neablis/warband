//! `--shot`: play a scenario to a step with the AI standing in for the
//! possessed fighter, take a
//! picture of the window, and leave. With `--shot-count` and
//! `--shot-every` it takes a numbered sequence instead — the frames of a
//! GIF — in one run. A run under way is waited for.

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
    /// The step of the fight the first picture is taken at.
    pub step: u32,
    /// Steps between pictures in a sequence.
    pub every: u32,
    /// Pictures to take: one, or a sequence for a GIF.
    pub count: u32,
    /// Pictures already taken.
    pub taken: u32,
    /// A picture has been asked for and not yet captured.
    pub waiting: bool,
}

impl Shot {
    /// The step the next picture is due at, if any remain.
    pub fn due(&self) -> Option<u32> {
        (self.taken < self.count).then(|| self.step + self.taken * self.every.max(1))
    }

    /// Where picture `taken` goes: the path itself for one picture, or
    /// the path with `-NNN` before the extension for a sequence.
    pub fn frame_path(&self, taken: u32) -> PathBuf {
        if self.count <= 1 {
            return self.path.clone();
        }
        let stem = self.path.file_stem().unwrap_or_default().to_string_lossy();
        self.path.with_file_name(format!("{stem}-{taken:03}.png"))
    }
}

/// Holds the fight at the asked step, takes the picture, and ends the program:
/// with an error when no picture was written.
pub fn take(
    mut shot: ResMut<Shot>,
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
    if many.running() || shot.waiting {
        return;
    }
    let Some(due) = shot.due() else {
        return;
    };
    if sim.world.tick < due {
        clock.unpause();
        return;
    }
    // Stops flashes and the like where they are.
    clock.pause();
    *settled = settled.saturating_add(1);
    // A sequence settles briefly; the panels laid out for the first frame.
    let settle = if shot.count > 1 { 3 } else { SETTLE_FRAMES };
    if *settled != settle {
        return;
    }
    *settled = 0;
    shot.waiting = true;
    let path = shot.frame_path(shot.taken);
    let mut save = save_to_disk(path.clone());
    commands.spawn(Screenshot::primary_window()).observe(
        move |captured: On<ScreenshotCaptured>,
              mut shot: ResMut<Shot>,
              mut exit: MessageWriter<AppExit>| {
            save(captured);
            shot.waiting = false;
            shot.taken += 1;
            // `save_to_disk` only logs a failure, so ask the disk.
            if !path.is_file() {
                exit.write(AppExit::error());
            } else if shot.taken >= shot.count {
                exit.write(AppExit::Success);
            }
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
    for taken in 0..shot.count.max(1) {
        match std::fs::remove_file(shot.frame_path(taken)) {
            Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("{shown}: {why}"));
            }
            _ => {}
        }
    }
    Ok(())
}
