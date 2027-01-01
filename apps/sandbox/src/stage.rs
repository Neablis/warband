//! What an `Action` can change, and the one place an ask becomes a change.
//! Panels return actions; `Stage::act` does them.

use std::path::{Path, PathBuf};

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use view::Blend;
use view::SimState;
use view::draw::canopy::CanopyFade;
use view::feel::{FeelSettings, Flashes, Impact};
use view::input::InputLatch;
use view::overlay::{CommandUi, Overlays};

use crate::editor::{self, Draft, Watch};
use crate::log::Why;
use crate::many::Many;
use crate::soundtrack::Soundtrack;
use crate::{DebugMode, ExamineShown, FallLine, Game, Logs, Scenarios, TUNING, Waiting, offered};

/// Everything the keys and the panel can ask for.
pub(crate) enum Action {
    Restart,
    NewSeed,
    Seed(u64),
    Scenario(ScenarioFile),
    /// Fight a battle generated from the selector's inputs. Not a
    /// file: the draft takes it in, so the editor (debug) can save
    /// it as one.
    Generated(ScenarioFile),
    Start,
    Pause,
    Step,
    Slower,
    Faster,
    Speed(f32),
    NextFighter,
    Watch,
    WakeAsAlly(bool),
    Overlays,
    AllBars,
    GroundArrows,
    /// Cycle the canopy fade quality: auto, full, off.
    CanopyFade,
    Examine,
    Tune(Box<Tuning>),
    Save,
    Reload,
    Reset,
    Feel(FeelSettings),
    /// Hear the music of a place, or of nowhere in particular.
    Place(Option<String>),
    /// Fight what is in the editor, saved or not.
    PlayDraft,
    SaveDraft(String),
    DiscardDraft,
    /// Fight this many seeds of the editor's draft, with the sliders.
    Run(u32),
    CancelRun,
    /// Start the last run's fight of `seed`, playing in it or only watching.
    Load {
        seed: u64,
        watch: bool,
    },
}

/// What an `Action` can change.
#[derive(SystemParam)]
pub(crate) struct Stage<'w> {
    pub(crate) game: ResMut<'w, Game>,
    pub(crate) sim: ResMut<'w, SimState>,
    pub(crate) fallen: ResMut<'w, FallLine>,
    pub(crate) flashes: ResMut<'w, Flashes>,
    pub(crate) impact: ResMut<'w, Impact>,
    pub(crate) feel: ResMut<'w, FeelSettings>,
    pub(crate) waiting: ResMut<'w, Waiting>,
    pub(crate) latch: ResMut<'w, InputLatch>,
    pub(crate) overlays: ResMut<'w, Overlays>,
    pub(crate) canopy: ResMut<'w, CanopyFade>,
    pub(crate) command: Option<ResMut<'w, CommandUi>>,
    pub(crate) examine: ResMut<'w, ExamineShown>,
    pub(crate) blend: ResMut<'w, Blend>,
    pub(crate) logs: ResMut<'w, Logs>,
    pub(crate) scenarios: ResMut<'w, Scenarios>,
    pub(crate) draft: ResMut<'w, Draft>,
    pub(crate) watch: ResMut<'w, Watch>,
    pub(crate) many: ResMut<'w, Many>,
    pub(crate) debug: Res<'w, DebugMode>,
    pub(crate) music: Soundtrack<'w>,
}

impl Stage<'_> {
    /// The picture toggles: declutter, canopy fade, examine.
    fn toggle(&mut self, action: &Action) {
        match action {
            Action::Overlays => self.overlays.debug = !self.overlays.debug,
            Action::AllBars => self.overlays.all_bars = !self.overlays.all_bars,
            Action::GroundArrows => self.overlays.ground_arrows = !self.overlays.ground_arrows,
            Action::CanopyFade => *self.canopy = self.canopy.next(),
            Action::Examine => self.examine.0 = !self.examine.0,
            _ => {}
        }
    }

    /// While Run many simulates, the battle does not start,
    /// restart or change scenario: it would run badly against
    /// the batch threads. Cancel the run to play.
    fn refused_while_many(&self, action: &Action) -> bool {
        self.many.running()
            && (matches!(
                action,
                Action::Restart
                    | Action::NewSeed
                    | Action::Seed(_)
                    | Action::Scenario(_)
                    | Action::Generated(_)
                    | Action::Start
                    | Action::PlayDraft
                    | Action::DiscardDraft
                    | Action::Load { .. }
            ) || (matches!(action, Action::Pause) && self.game.0.paused))
    }

    pub(crate) fn act(&mut self, action: Action) {
        if self.refused_while_many(&action) {
            return;
        }
        if matches!(
            action,
            Action::Overlays
                | Action::AllBars
                | Action::GroundArrows
                | Action::CanopyFade
                | Action::Examine
        ) {
            self.toggle(&action);
            return;
        }
        let session = &mut self.game.0;
        match action {
            Action::Restart => self.start_again(),
            Action::NewSeed => {
                session.seed = session.seed.wrapping_add(1);
                self.start_again();
            }
            Action::Seed(seed) => {
                session.seed = seed;
                self.start_again();
            }
            Action::Scenario(file) => {
                if self.draft.dirty() {
                    self.draft.error = Some(self.unsaved());
                    return;
                }
                // The offered copy is as old as the list: the file is looked at
                // now, and that copy is played only if it will not load.
                let path = self.scenarios.path(&file.name);
                self.watch.take_up(path.clone());
                let file = self.watch.poll().and_then(Result::ok).unwrap_or(file);
                *self.draft = Draft::of(file.clone(), path);
                self.game.0.choose(file);
                self.start_again();
            }
            Action::Generated(file) => self.generated(file),
            Action::PlayDraft => {
                let file = self.draft.pruned();
                match file.validate() {
                    Ok(()) => {
                        self.draft.error = None;
                        session.choose(file);
                        self.start_again();
                    }
                    Err(why) => self.draft.error = Some(why),
                }
            }
            Action::SaveDraft(name) => match self.draft.save(&self.scenarios.folder, &name) {
                Ok(path) => self.saved(path),
                Err(why) => self.draft.error = Some(why),
            },
            Action::DiscardDraft => {
                self.draft.discard();
                session.choose(self.draft.file.clone());
                self.start_again();
            }
            Action::Start => {
                self.waiting.0.start();
                session.paused = false;
                self.latch.swallow();
            }
            Action::Pause => {
                session.toggle_pause();
                // A click made while paused was not a blow for later.
                if !session.paused {
                    self.latch.swallow();
                }
                self.reblend();
            }
            Action::Step => session.step_once(),
            Action::Slower => session.slower(),
            Action::Faster => session.faster(),
            Action::Speed(speed) => session.speed = speed,
            Action::NextFighter => {
                let sim = &mut *self.sim;
                session.possess_next(&sim.world, &mut sim.driver);
                self.changed_hands();
            }
            Action::Watch => {
                session.watch(&mut self.sim.driver);
                self.changed_hands();
            }
            Action::WakeAsAlly(on) => session.wake_as_ally = on,
            Action::Overlays
            | Action::AllBars
            | Action::GroundArrows
            | Action::CanopyFade
            | Action::Examine => unreachable!("toggles return above"),
            Action::Tune(tuning) => {
                session.set_tuning(*tuning);
                self.retune();
            }
            Action::Save => session.save_tuning(Path::new(TUNING)),
            Action::Reload => {
                session.reload_file(Path::new(TUNING));
                self.retune();
            }
            Action::Reset => {
                session.set_tuning(Tuning::default());
                self.retune();
            }
            Action::Feel(feel) => *self.feel = feel,
            Action::Place(place) => self.music.place.0 = place,
            Action::Run(count) => {
                let file = self.draft.pruned();
                self.many.start(file, session.tuning.clone(), count);
                if self.many.running() {
                    // The batch gets the cores; the battle waits.
                    session.paused = true;
                    self.reblend();
                }
            }
            Action::CancelRun => {
                self.many.cancel();
                // "Cancel run and play": the pause was the run's lock,
                // not the person's, so it ends with the run.
                session.paused = false;
            }
            Action::Load { seed, watch } => self.load(seed, watch),
        }
    }

    /// A battle generated from the selector's inputs: validated,
    /// taken into the draft so the editor can save it, and played.
    /// Unsaved editor edits refuse, as picking a scenario does.
    fn generated(&mut self, file: ScenarioFile) {
        if self.draft.dirty() {
            self.draft.error = Some(self.unsaved());
            return;
        }
        match file.validate() {
            Ok(()) => {
                let path = self.scenarios.path(&file.name);
                self.watch.follow(path.clone());
                *self.draft = Draft::of(file.clone(), path);
                self.game.0.choose(file);
                self.start_again();
            }
            Err(why) => self.game.0.message = Some(why),
        }
    }

    /// The seeds of a run give its fights only with what it was run of, so a
    /// changed draft or slider refuses.
    fn load(&mut self, seed: u64, watch: bool) {
        if !self.many.is_of(&self.draft.pruned(), &self.game.0.tuning) {
            return;
        }
        self.game.0.choose(self.draft.pruned());
        self.game.0.seed = seed;
        // Playing a run's seed is playing: the pause Run many locked
        // the battle with must not hold this fight at tick 0. Cleared
        // before the restart, so a company scenario still starts
        // paused for planning.
        self.game.0.paused = false;
        self.start_again();
        if watch {
            self.game.0.watch(&mut self.sim.driver);
        }
    }

    /// Why no other scenario can be picked just now.
    pub(crate) fn unsaved(&self) -> String {
        let mut why = format!(
            "`{}` has unsaved edits: Save them or Discard changes to pick another.",
            self.draft.file.name
        );
        if self.draft.replaces_a_change() {
            why = format!("{why} {}", editor::CHANGED_UNDER);
        }
        why
    }

    /// The draft has been written to `path`: what was saved is what is played.
    fn saved(&mut self, path: PathBuf) {
        self.draft.error = None;
        self.scenarios.offered = offered(&self.scenarios.folder);
        self.watch.follow(path);
        let file = self.draft.file.clone();
        if file.player.is_none() {
            self.draft.error = Some(format!(
                "Saved. With nobody to control, `{0}` is not in the Scenario list: \
                 \"be here\" on a group lists it.",
                file.name
            ));
        }
        if !self.game.0.plays(&file) {
            self.game.0.choose(file);
            self.start_again();
        }
    }

    /// The file in play has changed on disk. The fight starts again from it,
    /// unless it says the same as what is being played or was last read.
    pub(crate) fn take_in(&mut self, file: ScenarioFile) {
        if self.many.running() {
            return;
        }
        if self.draft.is_on_disk(&file) {
            return;
        }
        self.scenarios.offered = offered(&self.scenarios.folder);
        if self.draft.dirty() {
            self.draft.disk_changed(file.clone());
        } else {
            self.draft.reload(file.clone());
        }
        if self.game.0.plays(&file) {
            return;
        }
        self.game.0.choose(file);
        self.start_again();
    }

    fn start_again(&mut self) {
        self.logs.0.end(&self.sim.world, Why::Restarted);
        self.game.0.rewind();
        let (world, driver) = self.game.0.restart();
        let session = &self.game.0;
        self.logs
            .0
            .begin(&session.scenario, session.seed, &world.tuning);
        *self.sim = SimState {
            world,
            driver,
            events: Vec::new(),
        };
        // Command scenarios start paused in the command seat, so
        // positioning is planning, not a race: place ghost orders,
        // then P to unpause and watch them execute.
        if session.scenario.name.starts_with("company-")
            || session.scenario.name == "terrain-generated"
        {
            self.game.0.paused = true;
            self.sim.driver.possessed = None;
        }
        // A new fight starts with a clean battlefield: no ghost
        // placements, drag, or selection carried over from the last.
        if let Some(ui) = &mut self.command {
            ui.clear_for_new_fight();
        }
        *self.flashes = Flashes::default();
        *self.impact = Impact::default();
        self.waiting.0.restart();
        self.changed_hands();
        self.reblend();
    }

    /// What was held, or said about the last fighter, is not the next one's.
    fn changed_hands(&mut self) {
        self.fallen.0 = None;
        self.latch.swallow();
    }

    /// The fight under way takes the numbers at once, all but maximum health:
    /// health is given at the start, so a new maximum would only redraw every
    /// bar as if its owner had been hurt or healed.
    fn retune(&mut self) {
        let tuning = &mut self.sim.world.tuning;
        let max_health = tuning.max_health;
        *tuning = Tuning {
            max_health,
            ..self.game.0.tuning.clone()
        };
    }

    fn reblend(&mut self) {
        let (since, per_tick) = self.game.0.blend();
        *self.blend = Blend { since, per_tick };
    }
}
