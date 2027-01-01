//! How a step's events look and feel: who flashes, how long the fight seems to
//! stop, how the view shakes and what is heard. Nothing here changes the fight.

use std::collections::HashMap;

use bevy::prelude::*;
use sim::combat::Event;
use sim::fighter::{AttackKind, FighterId};
use sim::troops::TroopKind;

use crate::SimState;
use crate::sound::{Heard, Sound, Wanted};

/// Metres within which a heavy being drawn back is heard.
const EARSHOT: f32 = 6.0;

/// Steps one who got away takes to run out of sight.
pub(crate) const AWAY_STEPS: u8 = 60;

/// Something shown for a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flash {
    /// The one hurt, white.
    Hurt(FighterId),
    /// The one whose guard broke, red.
    Broke(FighterId),
    /// The shield that blocked, yellow.
    Shield(FighterId),
    /// The stamina bar of one too tired to act.
    Stamina(FighterId),
    /// The grey puff at one who could not be pinned again yet.
    Puff(FighterId),
    /// One who got away, still to be seen running out of sight.
    Away(FighterId),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reaction {
    pub flash: Option<Flash>,
    /// Sixtieths of a second for which the fight stands still on screen.
    pub pause_frames: u8,
    /// Metres the view jolts.
    pub shake: f32,
    pub sound: Option<Sound>,
}

/// How an event is shown. `player` is who the person controls: only what they
/// do, or have done to them, stops the picture or shakes it.
pub fn reaction(event: &Event, player: Option<FighterId>) -> Reaction {
    let mine = |who: FighterId, by: FighterId| player == Some(who) || player == Some(by);
    let felt = |involved: bool, pause_frames: u8, shake: f32| {
        if involved {
            (pause_frames, shake)
        } else {
            (0, 0.0)
        }
    };
    let (flash, (pause_frames, shake), sound) = match *event {
        Event::WindUpStarted { kind, .. } => {
            let creak = (kind == AttackKind::Heavy).then_some(Sound::Creak);
            (None, (0, 0.0), creak)
        }
        Event::Hurt { who, by, kind, .. } => (
            Some(Flash::Hurt(who)),
            felt(mine(who, by), 3, 0.15),
            Some(match kind {
                AttackKind::Arrow => Sound::Pierce,
                AttackKind::Quick | AttackKind::Heavy | AttackKind::Shove => Sound::Thud,
            }),
        ),
        Event::Blocked { who, by, kind, .. } => (
            Some(Flash::Shield(who)),
            felt(mine(who, by), 2, 0.05),
            Some(match kind {
                AttackKind::Arrow => Sound::Stick,
                AttackKind::Quick | AttackKind::Heavy | AttackKind::Shove => Sound::Clang,
            }),
        ),
        Event::GuardBroke { who, by } => (
            Some(Flash::Broke(who)),
            felt(mine(who, by), 6, 0.35),
            Some(Sound::Crack),
        ),
        Event::Fell { who, by, .. } => (None, felt(mine(who, by), 5, 0.2), Some(Sound::Fall)),
        Event::Dodged { .. } => (None, (0, 0.0), Some(Sound::Whoosh)),
        Event::TooTired { who } => (
            (player == Some(who)).then_some(Flash::Stamina(who)),
            (0, 0.0),
            None,
        ),
        // The ring at its feet shows a pin for as long as it lasts.
        Event::Pinned { .. } => (None, (0, 0.0), Some(Sound::Thump)),
        Event::ShoveResisted { who, .. } => (Some(Flash::Puff(who)), (0, 0.0), None),
        // No sound: a beaten army gets away by the dozen.
        Event::Escaped { who } => (Some(Flash::Away(who)), (0, 0.0), None),
        Event::Shot { .. } => (None, (0, 0.0), Some(Sound::Loose)),
        Event::Routed { .. } | Event::Rallied { .. } => (None, (0, 0.0), Some(Sound::Whoosh)),
        Event::Swung { .. } | Event::Staggered { .. } | Event::Feinted { .. } => {
            (None, (0, 0.0), None)
        }
    };
    Reaction {
        flash,
        pause_frames,
        shake,
        sound,
    }
}

/// Who an event happened to or was done by, and who did it to them.
fn parties(event: &Event) -> (FighterId, Option<FighterId>) {
    match *event {
        Event::Hurt { who, by, .. }
        | Event::Fell { who, by, .. }
        | Event::Blocked { who, by, .. }
        | Event::GuardBroke { who, by }
        | Event::Dodged { who, by }
        | Event::Pinned { who, by }
        | Event::ShoveResisted { who, by } => (who, Some(by)),
        Event::WindUpStarted { who, .. }
        | Event::Swung { who, .. }
        | Event::Staggered { who }
        | Event::TooTired { who }
        | Event::Feinted { who }
        | Event::Shot { who, .. }
        | Event::Routed { who, .. }
        | Event::Escaped { who }
        | Event::Rallied { who } => (who, None),
    }
}

/// Steps each flash lasts.
fn length(flash: Flash) -> u8 {
    match flash {
        Flash::Hurt(_) => 7,
        Flash::Shield(_) => 12,
        Flash::Broke(_) => 12,
        Flash::Stamina(_) => 20,
        Flash::Puff(_) => 18,
        Flash::Away(_) => AWAY_STEPS,
    }
}

/// The flashes still showing, with the steps each has left, and where each fighter
/// stood when last shoved.
#[derive(Resource, Default)]
pub struct Flashes(Vec<(Flash, u8)>, HashMap<FighterId, Vec2>);

impl Flashes {
    pub fn shows(&self, flash: Flash) -> bool {
        self.age(flash).is_some()
    }

    /// Lights `flash` afresh.
    pub(crate) fn start(&mut self, flash: Flash) {
        self.0.retain(|(f, _)| *f != flash);
        self.0.push((flash, length(flash)));
    }

    /// Where `who` stood, in metres, when a shove last pinned them.
    pub(crate) fn shoved_at(&self, who: FighterId) -> Option<Vec2> {
        self.1.get(&who).copied()
    }

    /// Steps since a flash that is still showing began.
    pub(crate) fn age(&self, flash: Flash) -> Option<u8> {
        self.0
            .iter()
            .find(|(f, _)| *f == flash)
            .map(|(_, left)| length(flash).saturating_sub(*left))
    }
}

/// What the person has switched on.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct FeelSettings {
    pub shake: bool,
    pub pause: bool,
    /// The fight's own sounds, from 0, silent, to 1.
    pub volume: f32,
    /// The soundtrack, from 0, silent, to 1.
    pub music: f32,
    /// The river, the trees and the wind, from 0, silent, to 1.
    pub ambience: f32,
}

impl Default for FeelSettings {
    fn default() -> Self {
        FeelSettings {
            shake: true,
            pause: true,
            volume: 0.6,
            // Under the blows, which the person has to hear.
            music: 0.35,
            ambience: 0.5,
        }
    }
}

/// What passes between this and the program that steps the fight.
#[derive(Resource, Default)]
pub struct Impact {
    /// Set by the program: who was controlled during the latest step. Whoever
    /// fell in it is no longer controlled, and it must still be felt.
    pub player: Option<FighterId>,
    /// The sixtieths of a second the program should hold the fight for. It
    /// takes them.
    pub pause_frames: u8,
}

/// The jolt the view still has in it.
#[derive(Resource, Default)]
pub struct Shake {
    metres: f32,
    beat: u8,
}

impl Shake {
    pub(crate) fn jolt(&mut self, metres: f32) {
        self.metres = self.metres.max(metres);
    }

    /// How far the view is from where it would be.
    pub(crate) fn offset(&self) -> Vec2 {
        const WAYS: [Vec2; 4] = [
            Vec2::new(1.0, 0.4),
            Vec2::new(-0.9, -0.5),
            Vec2::new(0.4, -1.0),
            Vec2::new(-0.6, 0.9),
        ];
        let way = WAYS.get(usize::from(self.beat % 4)).copied();
        way.unwrap_or_default() * self.metres
    }

    fn settle(&mut self) {
        self.beat = self.beat.wrapping_add(1);
        self.metres *= 0.8;
        if self.metres < 0.01 {
            self.metres = 0.0;
        }
    }
}

/// Every tick, so the view comes to rest while the fight is held still.
pub(crate) fn settle(mut shake: ResMut<Shake>) {
    shake.settle();
}

/// Ages the flashes by a step and starts this step's.
pub(crate) fn react(
    sim: Res<SimState>,
    settings: Res<FeelSettings>,
    mut flashes: ResMut<Flashes>,
    mut impact: ResMut<Impact>,
    mut shake: ResMut<Shake>,
    mut wanted: ResMut<Wanted>,
) {
    flashes.0.retain_mut(|(_, left)| {
        *left = left.saturating_sub(1);
        *left > 0
    });
    let player = impact.player;
    let one = |id: FighterId| crate::draw::fighter(&sim.world, id);
    let place = |id: FighterId| one(id).map(|f| f.pos);
    for event in &sim.events {
        let shown = reaction(event, player);
        if let Some(flash) = shown.flash {
            flashes.start(flash);
        }
        // Kept now, since those behind decide how far the knock will take them.
        if let Event::Pinned { who, .. } = *event
            && let Some(at) = place(who)
        {
            flashes.1.insert(who, at);
        }
        if settings.pause {
            impact.pause_frames = impact.pause_frames.max(shown.pause_frames);
        }
        if settings.shake {
            shake.jolt(shown.shake);
        }
        // A creak from across the field is not a warning.
        let far = match *event {
            Event::WindUpStarted { who, .. } => player
                .and_then(place)
                .zip(place(who))
                .is_some_and(|(me, them)| me.distance(them) > EARSHOT),
            _ => false,
        };
        if let Some(sound) = shown.sound.filter(|_| !far) {
            let (who, by) = parties(event);
            // Only some carry a shield. The rest stop a blade with their own.
            let shielded = one(who).is_none_or(|f| f.troop == TroopKind::Shield);
            let sound = match sound {
                Sound::Clang if !shielded => Sound::Parry,
                _ => sound,
            };
            wanted.0.push(Heard {
                sound,
                at: place(who),
                mine: player.is_some() && (player == Some(who) || player == by),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use sim::combat::Caught;
    use sim::driver::Driver;
    use sim::scenario::by_name;
    use sim::tuning::Tuning;
    use sim::world::World as Fight;

    use super::*;
    use crate::ViewPlugin;
    use crate::sound::{Playing, Sounds};

    /// The plugin over a duel whose first fighter is the player's, with sounds
    /// that can be started but hold nothing.
    fn shown() -> Result<App, &'static str> {
        let scenario = by_name("duel").ok_or("no duel")?;
        let fight = Fight::new(&scenario, Tuning::default(), 7);
        let driver = Driver::new(&fight, 7);
        let mut app = App::new();
        app.add_plugins(ViewPlugin)
            .insert_resource(SimState {
                world: fight,
                driver,
                events: Vec::new(),
            })
            .insert_resource(Sounds::silent());
        app.world_mut().resource_mut::<Impact>().player = Some(FighterId(0));
        Ok(app)
    }

    /// One fixed tick on which the fight has moved on with these events.
    fn tick(app: &mut App, events: Vec<Event>) {
        let mut sim = app.world_mut().resource_mut::<SimState>();
        sim.world.tick += 1;
        sim.events = events;
        app.world_mut().run_schedule(FixedUpdate);
    }

    fn heard(app: &mut App) -> Vec<Sound> {
        let mut playing = app.world_mut().query::<&Playing>();
        playing.iter(app.world()).map(Playing::sound).collect()
    }

    fn hurt_player() -> Event {
        Event::Hurt {
            who: FighterId(0),
            by: FighterId(1),
            kind: AttackKind::Quick,
            amount: 10.0,
            caught: Caught::Open,
        }
    }

    #[test]
    fn a_hit_on_the_player_reaches_the_screen_and_speakers() -> Result<(), &'static str> {
        let mut app = shown()?;
        tick(&mut app, vec![hurt_player()]);
        let world = app.world();
        assert!(
            world.resource::<Flashes>().shows(Flash::Hurt(FighterId(0))),
            "nobody flashed"
        );
        assert_eq!(world.resource::<Impact>().pause_frames, 3, "no hit pause");
        assert_ne!(
            world.resource::<Shake>().offset(),
            Vec2::ZERO,
            "the view did not shake"
        );
        assert_eq!(heard(&mut app), [Sound::Thud], "no sound");
        Ok(())
    }

    #[test]
    fn pause_and_shake_can_be_switched_off() -> Result<(), &'static str> {
        let mut app = shown()?;
        app.insert_resource(FeelSettings {
            pause: false,
            shake: false,
            ..FeelSettings::default()
        });
        tick(&mut app, vec![hurt_player()]);
        let world = app.world();
        assert_eq!(world.resource::<Impact>().pause_frames, 0, "paused anyway");
        assert_eq!(
            world.resource::<Shake>().offset(),
            Vec2::ZERO,
            "shook anyway"
        );
        assert_eq!(heard(&mut app), [Sound::Thud], "the sound went too");
        Ok(())
    }

    #[test]
    fn a_heavy_drawn_back_is_heard_only_from_near() -> Result<(), &'static str> {
        let creak = Event::WindUpStarted {
            who: FighterId(1),
            kind: AttackKind::Heavy,
        };
        let cases: [(f32, &[Sound]); 2] = [(EARSHOT + 1.0, &[]), (EARSHOT - 1.0, &[Sound::Creak])];
        for (metres, expected) in cases {
            let mut app = shown()?;
            let mut sim = app.world_mut().resource_mut::<SimState>();
            let me = sim.world.fighters.first().ok_or("no player")?.pos;
            let them = sim.world.fighters.get_mut(1).ok_or("no enemy")?;
            them.pos = me + Vec2::new(metres, 0.0);
            tick(&mut app, vec![creak]);
            assert_eq!(heard(&mut app), expected, "at {metres} m");
        }
        Ok(())
    }

    /// Every event with a fighter in it, done to `who` by `by`.
    fn every(who: FighterId, by: FighterId) -> [Event; 13] {
        let kind = AttackKind::Heavy;
        let caught = Caught::Open;
        let amount = 10.0;
        [
            Event::WindUpStarted { who, kind },
            Event::Swung { who, kind },
            Event::Hurt {
                who,
                by,
                kind,
                amount,
                caught,
            },
            Event::Staggered { who },
            Event::Fell {
                who,
                by,
                kind,
                caught,
            },
            Event::TooTired { who },
            Event::Blocked {
                who,
                by,
                kind,
                guard_lost: amount,
                stamina_lost: 0.0,
            },
            Event::GuardBroke { who, by },
            Event::Dodged { who, by },
            Event::Feinted { who },
            Event::Pinned { who, by },
            Event::ShoveResisted { who, by },
            Event::WindUpStarted {
                who,
                kind: AttackKind::Quick,
            },
        ]
    }

    #[test]
    fn guard_break_is_the_strongest_reaction() {
        let (me, them) = (FighterId(0), FighterId(1));
        for (who, by) in [(me, them), (them, me)] {
            let broke = reaction(&Event::GuardBroke { who, by }, Some(me));
            for event in every(who, by) {
                if matches!(event, Event::GuardBroke { .. }) {
                    continue;
                }
                let other = reaction(&event, Some(me));
                assert!(
                    broke.pause_frames > other.pause_frames,
                    "{event:?} holds as long as a guard break"
                );
                assert!(
                    broke.shake > other.shake,
                    "{event:?} shakes as much as a guard break"
                );
            }
        }
    }

    #[test]
    fn events_not_involving_the_player_never_pause_or_shake() {
        for player in [Some(FighterId(2)), None] {
            for event in every(FighterId(0), FighterId(1)) {
                let shown = reaction(&event, player);
                assert_eq!(shown.pause_frames, 0, "{event:?} paused for {player:?}");
                assert_eq!(shown.shake, 0.0, "{event:?} shook for {player:?}");
            }
        }
    }

    #[test]
    fn resisted_shove_has_a_puff_and_no_thump() -> Result<(), &'static str> {
        let (who, by) = (FighterId(1), FighterId(0));
        let mut app = shown()?;
        tick(&mut app, vec![Event::ShoveResisted { who, by }]);
        assert!(
            app.world().resource::<Flashes>().shows(Flash::Puff(who)),
            "no puff"
        );
        assert_eq!(heard(&mut app), [], "a resisted shove was heard");
        let mut app = shown()?;
        tick(&mut app, vec![Event::Pinned { who, by }]);
        assert!(
            !app.world().resource::<Flashes>().shows(Flash::Puff(who)),
            "a pin puffed"
        );
        assert_eq!(heard(&mut app), [Sound::Thump], "no thump for a pin");
        Ok(())
    }

    #[test]
    fn a_block_shows_and_sounds() {
        let (who, by) = (FighterId(0), FighterId(1));
        let blocked = Event::Blocked {
            who,
            by,
            kind: AttackKind::Quick,
            guard_lost: 10.0,
            stamina_lost: 0.0,
        };
        let shown = reaction(&blocked, Some(who));
        assert_eq!(shown.flash, Some(Flash::Shield(who)));
        assert_eq!(shown.sound, Some(Sound::Clang));
        assert_eq!(shown.pause_frames, 2);
        assert_eq!(shown.shake, 0.05);
    }

    #[test]
    fn a_blow_sounds_of_what_met_it() -> Result<(), &'static str> {
        let (who, by) = (FighterId(1), FighterId(0));
        let blocked = |kind| Event::Blocked {
            who,
            by,
            kind,
            guard_lost: 10.0,
            stamina_lost: 0.0,
        };
        let pierced = Event::Hurt {
            who,
            by,
            kind: AttackKind::Arrow,
            amount: 10.0,
            caught: Caught::Open,
        };
        let shot = Event::Shot { who, arcing: false };
        let (blade, arrow) = (AttackKind::Quick, AttackKind::Arrow);
        for (troop, event, sound) in [
            (TroopKind::Shield, blocked(blade), Sound::Clang),
            (TroopKind::Warrior, blocked(blade), Sound::Parry),
            (TroopKind::Warrior, blocked(arrow), Sound::Stick),
            (TroopKind::Warrior, pierced, Sound::Pierce),
            (TroopKind::Archer, shot, Sound::Loose),
        ] {
            let mut app = shown()?;
            let mut sim = app.world_mut().resource_mut::<SimState>();
            sim.world.fighters.get_mut(1).ok_or("no enemy")?.troop = troop;
            tick(&mut app, vec![event]);
            assert_eq!(heard(&mut app), [sound], "{troop:?}: {event:?}");
        }
        Ok(())
    }

    #[test]
    fn a_fight_out_of_earshot_is_heard_only_as_a_roar() -> Result<(), &'static str> {
        let (who, by) = (FighterId(1), FighterId(0));
        let away = Event::Dodged { who, by };
        for (player, sounds) in [(None, 0), (Some(by), 1)] {
            let mut app = shown()?;
            app.world_mut().resource_mut::<Impact>().player = player;
            let mut ears = app.world_mut().resource_mut::<crate::audio::Ears>();
            ears.reach = 10.0;
            ears.at = Vec2::new(1000.0, 0.0);
            let far = ears.at - Vec2::new(15.0, 0.0);
            let mut sim = app.world_mut().resource_mut::<SimState>();
            sim.world.fighters.get_mut(1).ok_or("no enemy")?.pos = far;
            tick(&mut app, vec![away]);
            assert_eq!(heard(&mut app).len(), sounds, "for {player:?}");
            let roar = app.world().resource::<crate::sound::Roar>().0;
            assert_eq!(roar > 0.0, sounds == 0, "a roar of {roar} for {player:?}");
        }
        Ok(())
    }
}
