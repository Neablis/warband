//! What the sandbox does with a fight besides stepping it. No Bevy types.

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use sim::commander::{AiCommander, DecisionLog};
use sim::company::{AdoptionEvent, SquadId};
use sim::driver::Driver;
use sim::fighter::Side;
use sim::fighter::{Fighter, FighterId, Stance};
use sim::scenario::Scenario;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::World;

/// The speeds on offer, slowest first.
pub const SPEEDS: [f32; 4] = [0.1, 0.25, 0.5, 1.0];
/// Steps the view stays on a fallen body before the person wakes in another.
const WAKE_STEPS: u16 = 60;

/// Which seat the person is in (M6 part 6): commanding the company, or
/// possessing one soldier. Seat changes never touch squad orders: what
/// was ordered stands while a soldier is possessed and when they come
/// back, and what the AI adopted meanwhile is reported on return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Command,
    Possessed(FighterId),
}

pub struct Session {
    /// The fight as it was last started.
    pub scenario: Scenario,
    /// What each start is expanded from. Without one, `scenario` stays as it is.
    file: Option<ScenarioFile>,
    /// Only ever numbers that pass `Tuning::validate`.
    pub tuning: Tuning,
    pub seed: u64,
    /// Simulation steps to each sixtieth of a second: one of `SPEEDS`.
    pub speed: f32,
    pub paused: bool,
    /// A person who falls goes on as the nearest standing ally.
    pub wake_as_ally: bool,
    /// The person's fallen body, and the steps left before they wake.
    waking: Option<(FighterId, u16)>,
    /// The body the person last fell in, until they take or leave a seat.
    fell: Option<FighterId>,
    /// What last went wrong with the numbers.
    pub message: Option<String>,
    /// The part of a step built up towards the next one.
    carried: f32,
    /// One step has been asked for while paused.
    asked: bool,
    /// Sixtieths of a second a hard blow still holds the fight for.
    held_for: u8,
    /// The fight was held and has not stepped since.
    held: bool,
    /// The seat the person is in.
    seat: Seat,
    /// Adoptions already seen when the current possession began.
    adoptions_at_possess: usize,
    /// AI army commanders: chain battles (M7) and terrain battles
    /// (M8). Red always in those; blue only in chain-1/2, for
    /// squads the person is not standing in.
    red_commander: AiCommander,
    blue_commander: AiCommander,
    pub decision_log: DecisionLog,
    /// A squad-card click asking for that squad to be selected, as
    /// the squad's number, or `u32::MAX` for none. The panels read
    /// the session through a shared reference and may not mutate
    /// the fight or the command UI, so a click lands here and the
    /// stage applies it to `CommandUi::selected` (the one selection
    /// the order keys read) on the same frame. Atomic, not `Cell`:
    /// the session lives in a Bevy resource, which must be `Sync`.
    select_request: AtomicU32,
}

impl Session {
    pub fn new(scenario: Scenario, tuning: Tuning, seed: u64) -> Session {
        Session {
            scenario,
            file: None,
            tuning,
            seed,
            speed: 1.0,
            paused: false,
            wake_as_ally: true,
            waking: None,
            fell: None,
            message: None,
            carried: 0.0,
            asked: false,
            held_for: 0,
            held: false,
            seat: Seat::Command,
            adoptions_at_possess: 0,
            red_commander: AiCommander::new(Side::Red),
            blue_commander: AiCommander::new(Side::Blue),
            decision_log: Vec::new(),
            select_request: AtomicU32::new(u32::MAX),
        }
    }

    /// A squad card was clicked: ask for `squad` to become the
    /// selected squad. Takes `&self` because the panels only ever
    /// hold the session shared; the ask is applied by whoever owns
    /// the command UI, through `take_select_squad_request`.
    pub fn request_select_squad(&self, squad: SquadId) {
        self.select_request
            .store(u32::from(squad.0), Ordering::Relaxed);
    }

    /// The squad a card click asked for, still waiting to be
    /// applied. The cards read this so the clicked card highlights
    /// at once, before the stage applies it.
    pub fn pending_select_squad(&self) -> Option<SquadId> {
        match self.select_request.load(Ordering::Relaxed) {
            u32::MAX => None,
            number => u16::try_from(number).ok().map(SquadId),
        }
    }

    /// Takes the waiting card click, if any, for the stage to put
    /// into `CommandUi::selected` (only while that squad still has
    /// someone standing; a squad wiped out between click and apply
    /// is dropped, never selected). Taking clears it: one click
    /// selects once, and later E/click selection is not undone by
    /// a stale request re-applying every frame.
    pub fn take_select_squad_request(&self) -> Option<SquadId> {
        let pending = self.pending_select_squad();
        if pending.is_some() {
            self.select_request.store(u32::MAX, Ordering::Relaxed);
        }
        pending
    }

    pub fn from_file(file: ScenarioFile, tuning: Tuning, seed: u64) -> Session {
        let mut session = Session::new(file.expand(seed), tuning, seed);
        session.file = Some(file);
        session
    }

    /// The next start is of `file`.
    pub fn choose(&mut self, file: ScenarioFile) {
        self.scenario.name.clone_from(&file.name);
        self.file = Some(file);
    }

    /// Whether the next start is of exactly `file`.
    pub fn plays(&self, file: &ScenarioFile) -> bool {
        self.file.as_ref() == Some(file)
    }

    /// The fight from its start, with the person in control of the scenario's player.
    pub fn restart(&mut self) -> (World, Driver) {
        self.waking = None;
        self.fell = None;
        // A card clicked in the last fight names a squad of that
        // fight; it must not select a same-numbered squad in this one.
        self.select_request.store(u32::MAX, Ordering::Relaxed);
        if let Some(file) = &self.file {
            self.scenario = file.expand(self.seed);
        }
        let world = World::new(&self.scenario, self.tuning.clone(), self.seed);
        let mut driver = Driver::new(&world, self.seed);
        driver.possessed = self.player();
        self.seat = driver.possessed.map_or(Seat::Command, Seat::Possessed);
        self.adoptions_at_possess = 0;
        self.red_commander = AiCommander::new(Side::Red);
        self.blue_commander = AiCommander::new(Side::Blue);
        self.decision_log.clear();
        (world, driver)
    }

    /// Battles fought from the command seat open paused there, so
    /// formations and orders can be set before anyone moves. This
    /// is by the battle's shape, not only the old `company-` names:
    /// terrain locales and the army chain are command battles too.
    /// Chain-1/2 keep their soldier/squad-member seats; Q still
    /// reaches planning before the first press starts those.
    pub fn opens_for_planning(&self) -> bool {
        let name = &self.scenario.name;
        name.starts_with("company-") || name.starts_with("terrain-") || name.starts_with("chain-3")
    }

    /// Puts a fresh fight into its pre-battle planning state when
    /// it is a command battle. Returns whether it did.
    pub fn begin_planning(&mut self, driver: &mut Driver) -> bool {
        if !self.opens_for_planning() {
            return false;
        }
        self.paused = true;
        driver.possessed = None;
        self.seat = Seat::Command;
        true
    }

    /// The fighter a person starts in control of.
    pub fn player(&self) -> Option<FighterId> {
        let index = self.scenario.player?;
        u32::try_from(index).ok().map(FighterId)
    }

    /// In chain and terrain battles the AI commander(s) decide
    /// before the step. Red always — on terrain it crosses at the
    /// bridge, seeks cover and avoids mud (M8 part 5), so the
    /// person plays against a commander who reads the ground.
    /// Blue only in chain-1/2 and never for the possessed
    /// fighter's own squad, so the person receives orders as an
    /// individual, leads one squad from inside, or (chain-3 and
    /// terrain) commands the whole army with no blue AI
    /// overruling them. `unattended` is a picture's fight: nobody is
    /// commanding blue either, so both commanders decide and the
    /// stand-in's squad takes orders like any other.
    pub fn commanders_decide(
        &mut self,
        world: &mut World,
        possessed: Option<FighterId>,
        unattended: bool,
    ) {
        let chain = self.scenario.name.starts_with("chain-");
        let terrain = self.scenario.name.starts_with("terrain-");
        if (!chain && !terrain) || world.tick == 0 {
            return;
        }
        let mut red = self.red_commander.decide(world);
        self.decision_log.append(&mut red.log);
        self.red_commander.apply(world, &red);
        if !unattended && (terrain || self.scenario.name.starts_with("chain-3")) {
            return;
        }
        let own = (!unattended)
            .then(|| possessed.and_then(|who| world.squad_of(who)))
            .flatten();
        let mut blue = self.blue_commander.decide(world);
        blue.orders.retain(|o| Some(o.squad) != own);
        blue.log.retain(|e| Some(e.squad) != own);
        self.decision_log.append(&mut blue.log);
        self.blue_commander.apply(world, &blue);
    }

    /// After a step: whoever has fallen is no longer anyone's to control, and in
    /// time the person wakes as an ally. True when they have just done so.
    pub fn after_step(&mut self, world: &World, driver: &mut Driver) -> bool {
        if let Some(id) = driver.possessed {
            let standing = world
                .fighters
                .iter()
                .any(|f| f.id == id && f.stance != Stance::Down);
            self.waking = (!standing).then_some((id, WAKE_STEPS));
            self.fell = (!standing).then_some(id);
            driver.possessed = standing.then_some(id);
            if !standing {
                self.seat = Seat::Command;
            }
            return false;
        }
        let Some((body, left)) = self.waking else {
            return false;
        };
        if left > 1 {
            self.waking = Some((body, left - 1));
            return false;
        }
        self.waking = None;
        if self.wake_as_ally {
            driver.possessed = nearest_ally(world, body);
        }
        if let Some(who) = driver.possessed {
            self.seat = Seat::Possessed(who);
            self.adoptions_at_possess = world.adoption_events().len();
        }
        driver.possessed.is_some()
    }

    /// Hands control to the next fighter standing, of either side.
    pub fn possess_next(&mut self, world: &World, driver: &mut Driver) {
        let count = world.fighters.len();
        // With nobody in control, the search begins at the first.
        let from = driver
            .possessed
            .and_then(|id| world.fighters.iter().position(|f| f.id == id))
            .map_or(0, |at| at + 1);
        driver.possessed = world
            .fighters
            .iter()
            .cycle()
            .skip(from)
            .take(count)
            .find(|f| f.stance != Stance::Down)
            .map(|f| f.id);
        if let Some(who) = driver.possessed {
            self.possess(world, driver, who);
        }
    }

    /// Takes control from everyone, a person waiting to wake included.
    pub fn watch(&mut self, driver: &mut Driver) {
        self.waking = None;
        self.fell = None;
        driver.possessed = None;
        self.seat = Seat::Command;
    }

    /// Forgets the fallen body once the person has another. Q changes seats in the
    /// view, and does so while paused, when no step is there to notice.
    pub fn settle_seat(&mut self, driver: &Driver) {
        if driver.possessed.is_some() {
            self.fell = None;
        }
    }

    /// The side the person is on: their fighter's, even once it has fallen, or
    /// Blue in the command seat.
    pub fn side(&self, world: &World, driver: &Driver) -> Side {
        driver
            .possessed
            .or(self.fell)
            .and_then(|id| world.fighters.iter().find(|f| f.id == id))
            .map_or(Side::Blue, |f| f.side)
    }

    /// The seat the person is in. Read by the controls tab wiring in a
    /// later part; kept with the seat state it reports.
    #[allow(dead_code)]
    pub fn seat(&self) -> Seat {
        self.seat
    }

    /// Possesses one named soldier, of either side. Squad orders and
    /// commitment ticks are left exactly as they stand.
    pub fn possess(&mut self, world: &World, driver: &mut Driver, who: FighterId) {
        self.waking = None;
        self.fell = None;
        driver.possessed = Some(who);
        self.seat = Seat::Possessed(who);
        self.adoptions_at_possess = world.adoption_events().len();
    }

    /// Back to the command seat. Returns what was adopted while the
    /// soldier was possessed, oldest first; orders stand unchanged.
    /// The Q key lives in the view for the prototype; this is the
    /// session-side seat change the stage will call.
    #[allow(dead_code)]
    pub fn return_to_command(&mut self, world: &World, driver: &mut Driver) -> Vec<AdoptionEvent> {
        self.waking = None;
        self.fell = None;
        driver.possessed = None;
        self.seat = Seat::Command;
        world
            .adoption_events()
            .get(self.adoptions_at_possess..)
            .unwrap_or_default()
            .to_vec()
    }

    /// Puts `tuning` in place if it is possible, and says why not otherwise.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        match tuning.validate() {
            Ok(()) => {
                self.tuning = tuning;
                self.message = None;
            }
            Err(why) => self.message = Some(why),
        }
    }

    /// Takes the numbers from a tuning file's text. A bad one changes nothing.
    pub fn reload_tuning(&mut self, text: &str) {
        match Tuning::from_ron(text) {
            Ok(tuning) => self.set_tuning(tuning),
            Err(why) => self.message = Some(why),
        }
    }

    pub fn reload_file(&mut self, path: &Path) {
        match std::fs::read_to_string(path) {
            Ok(text) => self.reload_tuning(&text),
            Err(why) => self.message = Some(format!("{}: {why}", path.display())),
        }
    }

    /// Writes the numbers, unless the file would not load again. A new copy is
    /// renamed over the old one, so a write cut short leaves the old one whole.
    pub fn save_tuning(&mut self, path: &Path) {
        let saved = self.tuning.validate().and_then(|()| {
            let new = path.with_extension("ron.tmp");
            std::fs::write(&new, self.tuning.to_ron() + "\n")
                .and_then(|()| std::fs::rename(&new, path))
                .map_err(|why| format!("{}: {why}", path.display()))
        });
        self.message = saved.err();
    }

    /// How many steps the fight takes this sixtieth of a second.
    pub fn steps_this_tick(&mut self) -> u32 {
        if self.paused {
            return u32::from(std::mem::take(&mut self.asked));
        }
        if self.held_for > 0 {
            self.held_for -= 1;
            self.held = true;
            return 0;
        }
        self.carried += self.speed;
        // Ten tenths do not add up to exactly one.
        if self.carried < 1.0 - 1e-4 {
            return 0;
        }
        self.carried = (self.carried - 1.0).max(0.0);
        self.held = false;
        1
    }

    /// Holds the fight still for `frames` sixtieths of a second. It only puts
    /// the next steps off, so the fight comes out the same.
    pub fn hold_still(&mut self, frames: u8) {
        self.held_for = self.held_for.max(frames);
    }

    /// Where the picture is between the last two steps: how much of a step had
    /// built up at this tick, and how much more each tick adds.
    pub fn blend(&self) -> (f32, f32) {
        // Held, the picture stays on the blow until the fight moves again.
        if self.paused || self.held {
            (1.0, 0.0)
        } else {
            (self.carried, self.speed)
        }
    }

    /// Pauses or resumes.
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.asked = false;
        self.let_go();
    }

    /// Asks for one step. Only a paused fight takes it.
    pub fn step_once(&mut self) {
        self.asked = self.paused;
    }

    pub fn slower(&mut self) {
        let below = SPEEDS.iter().rev().find(|&&s| s < self.speed);
        self.speed = below.copied().unwrap_or(self.speed);
    }

    pub fn faster(&mut self) {
        let above = SPEEDS.iter().find(|&&s| s > self.speed);
        self.speed = above.copied().unwrap_or(self.speed);
    }

    /// Forgets what had built up, for a fight that starts over.
    pub fn rewind(&mut self) {
        self.carried = 0.0;
        self.asked = false;
        self.let_go();
    }

    fn let_go(&mut self) {
        self.held_for = 0;
        self.held = false;
    }
}

/// The standing fighter of `body`'s side nearest to it; of equals, the lowest id.
fn nearest_ally(world: &World, body: FighterId) -> Option<FighterId> {
    let body = world.fighters.iter().find(|f| f.id == body)?;
    let from = |f: &&Fighter| f.pos.distance_squared(body.pos);
    world
        .fighters
        .iter()
        .filter(|f| f.side == body.side && f.stance != Stance::Down)
        // `fighters` is in order of id, and `min_by` keeps the first of equals.
        .min_by(|a, b| from(a).total_cmp(&from(b)))
        .map(|f| f.id)
}

/// Whether the fight runs. It waits for the person's first press, and stops
/// while the window is not in front.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gate {
    started: bool,
    focused: bool,
}

impl Gate {
    /// Once per drawn frame. True when this frame's press has just started the fight.
    pub fn frame(&mut self, focused: bool, pressed: bool) -> bool {
        // The click that brings the window back only does that.
        let starts = !self.started && focused && self.focused && pressed;
        self.started |= starts;
        self.focused = focused;
        starts
    }

    pub fn start(&mut self) {
        self.started = true;
        self.focused = true;
    }
    pub fn waiting(self) -> bool {
        !self.started
    }

    pub fn paused(self) -> bool {
        self.started && !self.focused
    }

    pub fn runs(self) -> bool {
        self.started && self.focused
    }

    /// Back to waiting for a press.
    pub fn restart(&mut self) {
        self.started = false;
    }
}

#[cfg(test)]
mod tests {
    use sim::command::Command;
    use sim::fighter::Side;
    use sim::scenario::{Spawn, by_name};

    use super::*;

    fn session() -> Result<Session, &'static str> {
        Ok(Session::new(
            by_name("duel").ok_or("no duel")?,
            Tuning::default(),
            7,
        ))
    }

    /// Ten seconds with nothing pressed, so the opponent does as it likes.
    fn play(session: &mut Session) -> u64 {
        let (mut world, mut driver) = session.restart();
        for _ in 0..600 {
            driver.step(&mut world, Command::default(), &mut Vec::new());
            session.after_step(&world, &mut driver);
        }
        world.state_hash()
    }

    #[test]
    fn the_click_that_returns_does_not_start() {
        let mut gate = Gate::default();
        gate.frame(true, false);
        gate.frame(false, false);
        assert!(!gate.frame(true, true), "the returning click started it");
        assert!(gate.waiting());
        assert!(gate.frame(true, true), "the next press did not start it");
    }

    /// Blue #0 the person's at the origin, Blue #1 five metres off, Blue #2 two
    /// metres off, Red #3 one metre off, and Blue #4 as near as #2.
    fn company() -> Result<Session, &'static str> {
        let mut session = session()?;
        let spawns = &mut session.scenario.spawns;
        let blue = spawns.first().ok_or("no spawns")?.clone();
        let red = spawns.get(1).ok_or("no enemy")?.clone();
        let at = |spawn: &Spawn, x: f32, y: f32| {
            let mut spawn = spawn.clone();
            (spawn.pos.x, spawn.pos.y) = (x, y);
            spawn
        };
        *spawns = vec![
            at(&blue, 0.0, 0.0),
            at(&blue, 5.0, 0.0),
            at(&blue, 0.0, 2.0),
            at(&red, 1.0, 0.0),
            at(&blue, -2.0, 0.0),
        ];
        Ok(session)
    }

    fn fell(world: &mut World, who: usize) -> Result<(), &'static str> {
        world.fighters.get_mut(who).ok_or("too few")?.stance = Stance::Down;
        Ok(())
    }

    /// `steps` calls of `after_step`, and whether any of them woke the person.
    fn wait(session: &mut Session, world: &World, driver: &mut Driver, steps: u32) -> bool {
        (0..steps).fold(false, |woke, _| session.after_step(world, driver) || woke)
    }

    #[test]
    fn a_fall_leaves_the_person_on_their_own_side() -> Result<(), &'static str> {
        let mut session = company()?;
        session.wake_as_ally = false;
        let (mut world, mut driver) = session.restart();
        let red = world.fighters.iter().position(|f| f.side == Side::Red);
        let red = red.ok_or("no red")?;
        let id = world.fighters.get(red).ok_or("no red")?.id;
        session.possess(&world, &mut driver, id);
        assert_eq!(session.side(&world, &driver), Side::Red);
        fell(&mut world, red)?;
        // Long after the wait to wake is over.
        wait(&mut session, &world, &mut driver, 200);
        assert_eq!(driver.possessed, None);
        assert_eq!(session.side(&world, &driver), Side::Red, "changed sides");
        // Leaving by choice is going back to Blue's command seat.
        session.watch(&mut driver);
        assert_eq!(session.side(&world, &driver), Side::Blue);
        // And the next fight knows nothing of it.
        session.possess(&world, &mut driver, id);
        session.after_step(&world, &mut driver);
        let (world, mut driver) = session.restart();
        driver.possessed = None;
        assert_eq!(session.side(&world, &driver), Side::Blue);
        Ok(())
    }

    #[test]
    fn falling_wakes_the_nearest_ally() -> Result<(), &'static str> {
        let mut session = company()?;
        let (mut world, mut driver) = session.restart();
        fell(&mut world, 0)?;
        // The step of the fall, and 59 more.
        assert!(!wait(&mut session, &world, &mut driver, 60), "too soon");
        assert_eq!(
            driver.possessed, None,
            "someone is controlled while waiting"
        );
        assert!(session.after_step(&world, &mut driver), "nobody woke");
        // #2, not the Red nearer still, nor #4 as near with a higher id.
        assert_eq!(driver.possessed, Some(FighterId(2)));
        assert!(!session.after_step(&world, &mut driver), "woke twice");
        Ok(())
    }

    #[test]
    fn an_ally_who_falls_while_waiting_is_skipped() -> Result<(), &'static str> {
        let mut session = company()?;
        let (mut world, mut driver) = session.restart();
        fell(&mut world, 0)?;
        wait(&mut session, &world, &mut driver, 30);
        fell(&mut world, 2)?;
        wait(&mut session, &world, &mut driver, 31);
        assert_eq!(driver.possessed, Some(FighterId(4)));
        Ok(())
    }

    #[test]
    fn falling_alone_still_watches() -> Result<(), &'static str> {
        let mut session = session()?;
        let (mut world, mut driver) = session.restart();
        fell(&mut world, 0)?;
        assert!(!wait(&mut session, &world, &mut driver, 200), "woke");
        assert_eq!(driver.possessed, None, "an enemy was taken over");
        Ok(())
    }

    #[test]
    fn switch_off_watches_instead() -> Result<(), &'static str> {
        let mut session = company()?;
        session.wake_as_ally = false;
        let (mut world, mut driver) = session.restart();
        fell(&mut world, 0)?;
        assert!(!wait(&mut session, &world, &mut driver, 200), "woke");
        assert_eq!(driver.possessed, None);
        Ok(())
    }

    #[test]
    fn restart_returns_to_the_first_body() -> Result<(), &'static str> {
        let mut session = company()?;
        let (mut world, mut driver) = session.restart();
        fell(&mut world, 0)?;
        wait(&mut session, &world, &mut driver, 61);
        assert_eq!(driver.possessed, Some(FighterId(2)));
        let (_, driver) = session.restart();
        assert_eq!(driver.possessed, Some(FighterId(0)), "not the first body");
        // Restarted while still waiting, and then only watching.
        let (mut world, mut driver) = session.restart();
        fell(&mut world, 0)?;
        wait(&mut session, &world, &mut driver, 30);
        let (world, mut driver) = session.restart();
        driver.possessed = None;
        assert!(
            !wait(&mut session, &world, &mut driver, 200),
            "the last fight's fall woke someone in this one"
        );
        Ok(())
    }

    #[test]
    fn choosing_to_watch_ends_the_wait() -> Result<(), &'static str> {
        let mut session = company()?;
        let (mut world, mut driver) = session.restart();
        fell(&mut world, 0)?;
        wait(&mut session, &world, &mut driver, 30);
        session.watch(&mut driver);
        assert!(
            !wait(&mut session, &world, &mut driver, 200),
            "V was undone"
        );
        Ok(())
    }

    #[test]
    fn tab_while_waiting_keeps_the_one_chosen() -> Result<(), &'static str> {
        let mut session = company()?;
        let (mut world, mut driver) = session.restart();
        fell(&mut world, 0)?;
        wait(&mut session, &world, &mut driver, 30);
        session.possess_next(&world, &mut driver);
        let chosen = driver.possessed;
        assert!(!wait(&mut session, &world, &mut driver, 200), "woke");
        assert_eq!(driver.possessed, chosen);
        Ok(())
    }

    #[test]
    fn each_start_expands_the_chosen_file_for_its_seed() -> Result<(), String> {
        let file = ScenarioFile::from_ron(
            "(version: 1, groups: [(id: \"a\", side: Blue, count: 1, at: (0.0, 0.0), \
             skill: (0.0, 1.0)), \
             (id: \"b\", side: Red, count: 1, at: (9.0, 0.0))])",
        )?;
        let mut session = session()?;
        session.choose(file);
        let mut skill = |seed| {
            session.seed = seed;
            let (world, _) = session.restart();
            assert_eq!(world.fighters.len(), 2, "not the chosen file's fight");
            world.fighters.first().map(|f| f.ai_skill.to_bits())
        };
        let (one, two) = (skill(1), skill(2));
        assert_ne!(one, two, "both seeds gave the same draw");
        assert_eq!(skill(1), one);
        Ok(())
    }

    #[test]
    fn the_sandbox_starts_the_fight_a_headless_run_would() -> Result<(), String> {
        let file = ScenarioFile::from_ron(
            "(version: 1, groups: [\
             (id: \"a\", side: Blue, count: 4, at: (-4.0, 0.0), skill: (0.0, 1.0), \
              shape: Scatter(spacing: 1.5)),\
             (id: \"b\", side: Red, count: 4, at: (4.0, 0.0), skill: (0.0, 1.0), \
              shape: Scatter(spacing: 1.5))], \
             player: Some((group: \"a\", slot: 1)))",
        )?;
        let commands = |step: u32| Command {
            mv: bevy::math::Vec2::X.to_array().into(),
            attack_pressed: step % 40 == 0,
            ..Command::default()
        };
        let mut session = session()?;
        session.choose(file.clone());
        for seed in [1, 2] {
            session.seed = seed;
            let (mut world, mut driver) = session.restart();
            let scenario = file.expand(seed);
            assert_eq!(session.scenario, scenario, "seed {seed}");
            let mut headless = World::new(&scenario, Tuning::default(), seed);
            let mut other = Driver::new(&headless, seed);
            other.possessed = Some(FighterId(1));
            for step in 0..300 {
                driver.step(&mut world, commands(step), &mut Vec::new());
                other.step(&mut headless, commands(step), &mut Vec::new());
            }
            assert_eq!(world.state_hash(), headless.state_hash(), "seed {seed}");
        }
        Ok(())
    }

    #[test]
    fn restart_repeats_exactly() -> Result<(), &'static str> {
        let mut session = session()?;
        assert_eq!(
            play(&mut session),
            play(&mut session),
            "a restart played differently"
        );
        Ok(())
    }

    #[test]
    fn fallen_player_becomes_a_watcher() -> Result<(), &'static str> {
        let mut session = session()?;
        let (mut world, mut driver) = session.restart();
        session.after_step(&world, &mut driver);
        assert_eq!(driver.possessed, Some(FighterId(0)));
        world.fighters.first_mut().ok_or("no fighters")?.stance = Stance::Down;
        session.after_step(&world, &mut driver);
        assert_eq!(driver.possessed, None, "the fallen are still controlled");
        Ok(())
    }

    #[test]
    fn restart_gives_control_back() -> Result<(), &'static str> {
        let mut session = session()?;
        let (mut world, mut driver) = session.restart();
        world.fighters.first_mut().ok_or("no fighters")?.stance = Stance::Down;
        session.after_step(&world, &mut driver);
        let (_, driver) = session.restart();
        assert_eq!(
            driver.possessed,
            Some(FighterId(0)),
            "restart left no control"
        );
        Ok(())
    }

    #[test]
    fn possess_next_skips_the_fallen_and_crosses_sides() -> Result<(), &'static str> {
        let mut session = session()?;
        let spawns = &mut session.scenario.spawns;
        // Blue, Red, then another Blue and another Red.
        let more: Vec<Spawn> = spawns.clone();
        spawns.extend(more);
        let (mut world, mut driver) = session.restart();
        world.fighters.get_mut(1).ok_or("too few")?.stance = Stance::Down;
        let mut seen = Vec::new();
        for _ in 0..3 {
            session.possess_next(&world, &mut driver);
            seen.push(driver.possessed.map(|id| id.0));
        }
        assert_eq!(seen, [Some(2), Some(3), Some(0)], "wrong order of control");
        let side = |i: usize| world.fighters.get(i).map(|f| f.side);
        assert_eq!((side(2), side(3)), (Some(Side::Blue), Some(Side::Red)));
        Ok(())
    }

    #[test]
    fn bad_tuning_keeps_old_values_and_explains() -> Result<(), &'static str> {
        let mut session = session()?;
        let impossible = Tuning {
            walk_speed: -1.0,
            ..Tuning::default()
        };
        for text in ["(max_health: ".to_owned(), impossible.to_ron()] {
            session.message = None;
            session.reload_tuning(&text);
            assert_eq!(
                session.tuning,
                Tuning::default(),
                "bad text changed the numbers"
            );
            assert!(session.message.is_some(), "no explanation for {text}");
        }
        Ok(())
    }

    #[test]
    fn a_file_that_would_not_load_is_not_written() -> Result<(), &'static str> {
        let mut session = session()?;
        let path = std::env::temp_dir().join(format!("warband-save-{}.ron", std::process::id()));
        session.tuning.walk_speed = 2.0;
        session.save_tuning(&path);
        assert_eq!(session.message, None);
        session.tuning.walk_speed = -1.0;
        session.save_tuning(&path);
        let written = std::fs::read_to_string(&path).map_err(|_| "nothing written")?;
        std::fs::remove_file(&path).map_err(|_| "no file")?;
        assert!(session.message.is_some(), "no explanation");
        let loaded = Tuning::from_ron(&written).map_err(|_| "the file will not load")?;
        assert!(
            (loaded.walk_speed - 2.0).abs() < 1e-6,
            "the good file was replaced"
        );
        Ok(())
    }

    #[test]
    fn a_failed_save_leaves_the_old_file() -> Result<(), &'static str> {
        let mut session = session()?;
        let path = std::env::temp_dir().join(format!("warband-keep-{}.ron", std::process::id()));
        session.save_tuning(&path);
        let before = std::fs::read_to_string(&path).map_err(|_| "nothing written")?;
        assert!(before.ends_with('\n'), "the file has no final newline");
        // Something in the way of the new copy makes the write fail.
        let in_the_way = path.with_extension("ron.tmp");
        std::fs::create_dir(&in_the_way).map_err(|_| "no directory")?;
        session.tuning.walk_speed = 2.0;
        session.save_tuning(&path);
        let after = std::fs::read_to_string(&path).map_err(|_| "no file")?;
        std::fs::remove_dir(&in_the_way).map_err(|_| "no directory")?;
        std::fs::remove_file(&path).map_err(|_| "no file")?;
        assert_eq!(after, before, "the old file was written over");
        assert!(session.message.is_some(), "no explanation");
        Ok(())
    }

    #[test]
    fn quarter_speed_steps_once_in_four() -> Result<(), &'static str> {
        let mut session = session()?;
        session.speed = 0.25;
        let steps: Vec<u32> = (0..12).map(|_| session.steps_this_tick()).collect();
        assert_eq!(steps, [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
        session.speed = 0.1;
        let total: u32 = (0..600).map(|_| session.steps_this_tick()).sum();
        assert_eq!(total, 60, "a tenth speed drifts");
        Ok(())
    }

    #[test]
    fn a_card_click_asks_once_and_a_restart_forgets_it() -> Result<(), &'static str> {
        let mut session = session()?;
        assert_eq!(session.take_select_squad_request(), None);
        // The panels hold the session shared, so the ask is `&self`.
        session.request_select_squad(SquadId(3));
        assert_eq!(session.pending_select_squad(), Some(SquadId(3)));
        assert_eq!(session.take_select_squad_request(), Some(SquadId(3)));
        assert_eq!(
            session.take_select_squad_request(),
            None,
            "one click selected twice"
        );
        session.request_select_squad(SquadId(3));
        session.restart();
        assert_eq!(
            session.take_select_squad_request(),
            None,
            "a click from the last fight selected in this one"
        );
        Ok(())
    }

    #[test]
    fn a_paused_fight_steps_only_when_asked() -> Result<(), &'static str> {
        let mut session = session()?;
        session.step_once();
        assert_eq!(session.steps_this_tick(), 1);
        session.toggle_pause();
        assert_eq!(session.steps_this_tick(), 0, "it stepped while paused");
        session.step_once();
        assert_eq!(session.steps_this_tick(), 1, "the asked step was lost");
        assert_eq!(session.steps_this_tick(), 0, "one ask gave two steps");
        Ok(())
    }
}
