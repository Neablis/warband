//! Placing every part of every fighter for one drawn frame.

use bevy::prelude::*;
use sim::fighter::{AttackKind, Fighter, Side, Stance};
use sim::troops::TroopKind;
use sim::tuning::Tuning;

use super::marks::{Mark, Marks, Seen};
use super::sprites::{Art, Part, Picture, Piece};
use super::{
    AIM_HEIGHT, ARROW_HEIGHT_OVER, BURST_STEPS, CHAMPION, DUST_STEPS, Fallen, Layers, RANK_DEPTH,
    SPARKS, SWOOSH_DOTS, Zoom, cheer_hop, facing, feet, fighter, layers_of, pose, shield_from_hand,
    show, snapped, to_pixels, turn_of,
};
use crate::SimState;
use crate::feel::{AWAY_STEPS, Flash, Flashes};
use crate::figure::{self, BowState, Look};

/// How far one who got away is seen to run before they are out of sight.
const AWAY_METRES: f32 = 4.0;

/// The furthest from their feet that anything of a fighter is drawn, in art pixels:
/// the longest swing, and half the picture of a weapon past it.
fn furthest(tuning: &Tuning) -> f32 {
    let reach = sim::combat::weapon::longest(tuning);
    reach * figure::PIXELS_PER_METRE + figure::WEAPON_SIZE as f32 / 2.0
}

pub(crate) fn fighters(
    (sim, time): (Res<SimState>, Res<Time<Fixed>>),
    (flashes, zoom, seen): (Res<Flashes>, Res<Zoom>, Res<Seen>),
    (mut layers, mut marks, fallen): (ResMut<Layers>, ResMut<Marks>, Res<Fallen>),
    (mut art, mut images): (ResMut<Art>, ResMut<Assets<Image>>),
    mut pieces: Query<(&Piece, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let alpha = time.overstep_fraction();
    let zoom = *zoom;
    layers.0 = layers_of(&sim.world, alpha, zoom);
    let frame = Frame {
        sim: &sim,
        flashes: &flashes,
        zoom,
        alpha,
        seen: *seen,
        furthest: furthest(&sim.world.tuning),
        layers: &layers,
        fallen: &fallen,
        // Asking looks for a survivor on each side, so once a frame and not
        // once for everyone.
        winner: sim.world.winner(),
    };
    // Worked out once for each fighter, and not at all for one out of view.
    let on_screen: Vec<Option<Spot>> = sim.world.fighters.iter().map(|f| frame.spot(f)).collect();
    for (piece, mut sprite, mut transform, mut visibility) in &mut pieces {
        let spot = usize::try_from(piece.who.0)
            .ok()
            .and_then(|place| on_screen.get(place)?.as_ref());
        let placed = spot.and_then(|spot| {
            let f = fighter(&sim.world, piece.who)?;
            frame.place(piece.part, f, spot, &mut sprite, &mut art, &mut images)
        });
        let Some(at) = placed else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        transform
            .reborrow()
            .map_unchanged(|t| &mut t.translation)
            .set_if_neq(at);
        visibility.set_if_neq(Visibility::Inherited);
    }
    for (f, spot) in sim.world.fighters.iter().zip(&on_screen) {
        if let Some(spot) = spot {
            frame.effects(f, spot, &mut marks.0);
        }
    }
}

/// One drawn frame, shared by everyone placed in it.
struct Frame<'a> {
    sim: &'a SimState,
    flashes: &'a Flashes,
    zoom: Zoom,
    alpha: f32,
    seen: Seen,
    furthest: f32,
    layers: &'a Layers,
    fallen: &'a Fallen,
    winner: Option<Side>,
}

/// One fighter in this frame, for placing its parts.
#[derive(Clone, Copy)]
struct Spot {
    look: Look,
    hold: figure::Hold,
    at: Vec2,
    hop: f32,
    hand: Vec2,
    depth: f32,
    behind: f32,
    angle: f32,
    up: f32,
    down: bool,
    /// For one who got away, the share of the way out of sight.
    leaving: Option<f32>,
    /// How much of them shows, from 0 to 1: less as one gets away or a body fades.
    left: f32,
}

impl Frame<'_> {
    /// Where `f` is in this frame, if there is anything of them to see. Away alive
    /// is no body on the ground: they run out of sight with empty hands, fading,
    /// and then there is nothing of them to draw.
    fn spot(&self, f: &Fighter) -> Option<Spot> {
        let leaving = if f.escaped {
            let age = self.flashes.age(Flash::Away(f.id))?;
            Some((f32::from(age) + self.alpha) / f32::from(AWAY_STEPS))
        } else {
            None
        };
        let left = (1.0 - leaving.unwrap_or(0.0)) * self.fallen.left(f.id);
        if left <= 0.0 {
            return None;
        }
        // One on the way out is carried on past where the fight left them.
        let run = to_pixels(f.facing * AWAY_METRES * leaving.unwrap_or(0.0));
        let at = snapped(feet(f, self.alpha) + run, self.zoom);
        if !self.seen.near(at, self.furthest) {
            return None;
        }
        // Victors hop; shadow and ring stay on the ground (`at`),
        // body and held gear ride the hop (`hand`).
        let hop = cheer_hop(self.winner, f, self.sim.world.tick);
        let (angle, up) = facing(f);
        Some(Spot {
            look: Look::new(f.side, f.level >= CHAMPION, f.troop),
            hold: figure::hold(&f.stance, f.troop, &self.sim.world.tuning),
            at,
            hop,
            hand: at + Vec2::new(0.0, AIM_HEIGHT + hop),
            depth: self.layers.of(f.id),
            // Held things go behind a body that faces away.
            behind: if f.facing.y > 0.5 { -1.0 } else { 1.0 },
            angle,
            up,
            down: f.stance == Stance::Down && !f.escaped,
            leaving,
            left,
        })
    }

    /// Gives one part of a fighter its picture, and says where it goes if it shows.
    fn place(
        &self,
        part: Part,
        f: &Fighter,
        spot: &Spot,
        sprite: &mut Mut<Sprite>,
        art: &mut Art,
        images: &mut Assets<Image>,
    ) -> Option<Vec3> {
        if matches!(part, Part::Shadow | Part::Body) {
            sprite
                .reborrow()
                .map_unchanged(|s| &mut s.color)
                .set_if_neq(Color::WHITE.with_alpha(spot.left));
        }
        match part {
            Part::Shadow => {
                show(sprite, art.get(Picture::Shadow(f.side), images));
                // A fallen fighter's mark spreads with the body.
                let size = if spot.down {
                    Vec2::new(22.0, 8.0)
                } else {
                    Vec2::new(figure::SHADOW_WIDTH as f32, figure::SHADOW_HEIGHT as f32)
                };
                if sprite.custom_size != Some(size) {
                    sprite.custom_size = Some(size);
                }
                Some(spot.at.extend(-500.0))
            }
            Part::Body => {
                let picture = self.body(f, spot.look);
                show(sprite, art.get(picture, images));
                sprite
                    .reborrow()
                    .map_unchanged(|s| &mut s.flip_x)
                    .set_if_neq(spot.up < 0.0);
                let middle = Vec2::new(0.0, figure::FEET_BELOW_CENTRE + spot.hop);
                Some((spot.at + middle).extend(spot.depth))
            }
            // Hands are empty on the way out, and when down.
            Part::Weapon | Part::Shield if spot.down || spot.leaving.is_some() => None,
            Part::Weapon => Some(self.weapon(f, spot, sprite, art, images)),
            // An archer carries none.
            Part::Shield if f.troop == TroopKind::Archer => None,
            Part::Shield => {
                // At a glance: a shield troop's shield is half again as big. It is
                // painted big; no scaling, so its pixels stay square like everyone
                // else's.
                let flash = self.flashes.shows(Flash::Shield(f.id));
                let flash = flash.then_some([255, 224, 96]);
                show(sprite, art.get(Picture::Shield(spot.look, flash), images));
                Some(
                    self.shield_at(f, spot)
                        .extend(spot.depth + 0.0001 * spot.behind),
                )
            }
        }
    }

    fn body(&self, f: &Fighter, look: Look) -> Picture {
        let (sim, flashes) = (self.sim, self.flashes);
        let moving = f.escaped || f.prev_pos.distance_squared(f.pos) > 1e-6;
        let pose = pose(
            if f.escaped { Stance::Ready } else { f.stance },
            f.pinned_left > 0,
            moving,
            sim.world.tick,
            sim.world.tuning.quick.windup,
        );
        let flash = if flashes.shows(Flash::Broke(f.id)) {
            Some([232, 72, 56])
        } else if flashes.shows(Flash::Hurt(f.id)) {
            Some([255, 255, 255])
        } else {
            None
        };
        Picture::Body(look, pose, flash)
    }

    fn weapon(
        &self,
        f: &Fighter,
        spot: &Spot,
        sprite: &mut Mut<Sprite>,
        art: &mut Art,
        images: &mut Assets<Image>,
    ) -> Vec3 {
        let (look, hold) = (spot.look, &spot.hold);
        let (turn, direction) = turn_of(spot.angle + spot.up * hold.weapon_angle);
        let (picture, out, behind) = if f.troop == TroopKind::Archer {
            // The bow is always in hand, so an archer reads as one
            // before they draw; the draw state says which shot.
            let state = match f.stance {
                Stance::Drawing { arcing: true, .. } => BowState::DrawingArcing,
                Stance::Drawing { .. } => BowState::DrawingFlat,
                _ => BowState::Resting,
            };
            let out = 0.55 * figure::PIXELS_PER_METRE;
            (Picture::Bow(look, turn, state), out, spot.behind)
        } else {
            // Placed so that the painted tip is exactly the reach away.
            let out = hold.weapon_reach * figure::PIXELS_PER_METRE - figure::WEAPON_TIP;
            // Raised over the shoulder, it must not cover the face.
            let raised = hold.weapon_angle.abs() > 1.2;
            let behind = if raised { -1.0 } else { spot.behind };
            (Picture::Weapon(look, turn, hold.tip_flash), out, behind)
        };
        show(sprite, art.get(picture, images));
        snapped(spot.hand + direction * out, self.zoom).extend(spot.depth + 0.0002 * behind)
    }

    fn shield_at(&self, f: &Fighter, spot: &Spot) -> Vec2 {
        let from_hand = shield_from_hand(f, spot.hold.shield_out);
        snapped(spot.hand + from_hand, self.zoom)
    }

    /// What is round a fighter for a moment: rings, puffs, bursts, sparks and
    /// swings, and the arrow over the person's own.
    fn effects(&self, f: &Fighter, spot: &Spot, marks: &mut Vec<Mark>) {
        if spot.leaving.is_some() {
            return;
        }
        // One who has just resisted a shove can fall with the puff still up.
        self.puff(f, spot, marks);
        if spot.down {
            return;
        }
        if self.sim.driver.possessed == Some(f.id) {
            // Over its owner's bars, and in their order with everyone else's.
            let z = crate::bars::bar_z(spot.depth, false) + RANK_DEPTH / 4.0;
            let at = spot.at + Vec2::new(0.0, ARROW_HEIGHT_OVER);
            marks.push(Mark::picture(Picture::Arrow, at, z));
        }
        // Steps since the shove that is pinning it landed.
        let pin = self.sim.world.tuning.pin_steps;
        let shoved = (f.pinned_left > 0).then(|| pin.saturating_sub(f.pinned_left));
        if let Some(age) = shoved {
            // On the ground, over the shadow and under every body.
            marks.push(Mark::picture(Picture::Ring, spot.at, -450.0));
            self.burst(f, age, marks);
        }
        if self.flashes.shows(Flash::Shield(f.id)) {
            self.sparks(f, spot, marks);
        } else if let Some(age) = shoved {
            self.dust(f, age, marks);
        }
        self.swing(f, spot, marks);
    }

    fn puff(&self, f: &Fighter, spot: &Spot, marks: &mut Vec<Mark>) {
        if let Some(age) = self.flashes.age(Flash::Puff(f.id)) {
            // It lifts off the ground, in front of the bodies and under the bars.
            let at = spot.at + Vec2::new(0.0, 3.0 + f32::from(age / 3));
            marks.push(Mark::picture(Picture::Puff, at, 40.0));
        }
    }

    fn burst(&self, f: &Fighter, age: u16, marks: &mut Vec<Mark>) {
        if age >= BURST_STEPS {
            return;
        }
        let frame = u8::try_from(age * u16::from(figure::BURST_FRAMES) / BURST_STEPS);
        // Left where the blow was, on the shover's side of the body.
        let back = f.knock.normalize_or_zero() * self.sim.world.tuning.body_radius;
        let from = self.flashes.shoved_at(f.id).unwrap_or(f.pos) - back;
        let at = snapped(to_pixels(from) + Vec2::new(0.0, AIM_HEIGHT), self.zoom);
        let picture = Picture::Burst(frame.unwrap_or(0));
        marks.push(Mark::picture(picture, at, 401.0));
    }

    /// Flying out from the shield for as long as it is lit.
    fn sparks(&self, f: &Fighter, spot: &Spot, marks: &mut Vec<Mark>) {
        let age = self.flashes.age(Flash::Shield(f.id));
        let out = 4.0 + f32::from(age.unwrap_or(0));
        let shield = spot.hand + shield_from_hand(f, spot.hold.shield_out);
        for n in 0..SPARKS {
            let way = Vec2::from_angle(f32::from(n) / f32::from(SPARKS) * std::f32::consts::TAU);
            let at = snapped(shield + way * out, self.zoom);
            let colour = Color::srgb_u8(255, 240, 150);
            marks.push(Mark::block(colour, Vec2::splat(2.0), at, 400.0));
        }
    }

    /// Clods strung out along the ground one who was shoved has been driven over.
    fn dust(&self, f: &Fighter, age: u16, marks: &mut Vec<Mark>) {
        if age >= DUST_STEPS || f.knock == Vec2::ZERO {
            return;
        }
        let size = if age < DUST_STEPS / 2 { 4.0 } else { 2.0 };
        let from = to_pixels(self.flashes.shoved_at(f.id).unwrap_or(f.pos));
        let path = to_pixels(f.pos) - from;
        for n in 0..SPARKS {
            let along = (f32::from(n) + 0.5) / f32::from(SPARKS);
            let side = if n % 2 == 0 { 3.0 } else { -3.0 };
            let aside = path.normalize_or_zero().perp() * side;
            let at = snapped(from + path * along + aside, self.zoom);
            let colour = Color::srgb_u8(214, 188, 130);
            marks.push(Mark::block(colour, Vec2::splat(size), at, -440.0));
        }
    }

    /// The dots along the path of a blow. A shove cuts no air.
    fn swing(&self, f: &Fighter, spot: &Spot, marks: &mut Vec<Mark>) {
        let Stance::Active { kind, .. } = f.stance else {
            return;
        };
        let tuning = &self.sim.world.tuning;
        // A heavy's sweep is gold and fat; a quick's is thin white.
        let (colour, size) = match kind {
            AttackKind::Heavy => (Color::srgb_u8(255, 190, 60), 4.0),
            AttackKind::Quick => (Color::srgba(1.0, 1.0, 1.0, 0.6), 2.0),
            AttackKind::Shove | AttackKind::Arrow => return,
        };
        let (_, arc) = sim::combat::weapon::shape(tuning, f.troop, kind);
        let reach = spot.hold.weapon_reach * figure::PIXELS_PER_METRE;
        for dot in 0..SWOOSH_DOTS {
            let part = f32::from(dot) / f32::from(SWOOSH_DOTS - 1);
            // A spear leaves a streak along its thrust, and a blade a sweep
            // across the arc it covers.
            let (turned, out) = if f.troop == TroopKind::Shield {
                (0.0, reach * (0.55 + 0.45 * part))
            } else {
                ((part - 0.5) * arc.to_radians(), reach)
            };
            let direction = Vec2::from_angle(spot.angle + turned);
            let at = snapped(spot.hand + direction * out, self.zoom);
            marks.push(Mark::block(colour, Vec2::splat(size), at, 400.0));
        }
    }
}
