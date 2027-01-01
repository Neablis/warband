//! Placing every part of every fighter for one drawn frame.

use bevy::prelude::*;
use sim::fighter::{AttackKind, Fighter, Side, Stance};
use sim::troops::TroopKind;

use super::sprites::{Art, Part, Picture, Piece};
use super::{
    AIM_HEIGHT, ARROW_HEIGHT_OVER, BURST_STEPS, CHAMPION, DUST_STEPS, RANK_DEPTH, SPARKS,
    SWOOSH_DOTS, Zoom, cheer_hop, facing, feet, fighter, layers_of, pose, shield_from_hand, show,
    snapped, speck, to_pixels, turn_of,
};
use crate::SimState;
use crate::feel::{AWAY_STEPS, Flash, Flashes};
use crate::figure::{self, BowState, Look};

/// How far one who got away is seen to run before they are out of sight.
const AWAY_METRES: f32 = 4.0;

pub(crate) fn fighters(
    sim: Res<SimState>,
    time: Res<Time<Fixed>>,
    (flashes, zoom): (Res<Flashes>, Res<Zoom>),
    mut art: ResMut<Art>,
    mut images: ResMut<Assets<Image>>,
    mut pieces: Query<(&Piece, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let alpha = time.overstep_fraction();
    let zoom = *zoom;
    let depths = layers_of(&sim.world, alpha, zoom);
    let frame = PieceFrame {
        sim: &sim,
        flashes: &flashes,
        zoom,
        alpha,
        depths: &depths,
        // Asking looks for a survivor on each side, so once a frame and not
        // once for each part of everyone.
        winner: sim.world.winner(),
    };
    for (piece, mut sprite, mut transform, mut visibility) in &mut pieces {
        frame.place(
            piece,
            &mut sprite,
            &mut transform,
            &mut visibility,
            &mut art,
            &mut images,
        );
    }
}

/// One drawn frame, shared by every piece placed in it.
struct PieceFrame<'a> {
    sim: &'a SimState,
    flashes: &'a Flashes,
    zoom: Zoom,
    alpha: f32,
    depths: &'a [f32],
    winner: Option<Side>,
}

/// Where one fighter is in this frame, for placing its parts.
#[derive(Clone, Copy)]
struct Spot {
    at: Vec2,
    hand: Vec2,
    depth: f32,
    behind: f32,
    angle: f32,
    up: f32,
    down: bool,
}

/// How much of a fighter there is to see.
#[derive(Clone, Copy, PartialEq)]
enum Sight {
    Here,
    /// Got away, and this share of the way out of sight.
    Leaving(f32),
    Gone,
}

impl PieceFrame<'_> {
    /// Away alive is no body on the ground: they run out of sight with empty
    /// hands, and then there is nothing of them to draw.
    fn sight(&self, f: &Fighter, part: Part) -> Sight {
        if !f.escaped {
            return Sight::Here;
        }
        match self.flashes.age(Flash::Away(f.id)) {
            Some(age) if matches!(part, Part::Shadow | Part::Body) => {
                Sight::Leaving((f32::from(age) + self.alpha) / f32::from(AWAY_STEPS))
            }
            Some(_) | None => Sight::Gone,
        }
    }

    fn depth_of(&self, f: &Fighter) -> f32 {
        let depth = usize::try_from(f.id.0)
            .ok()
            .and_then(|i| self.depths.get(i));
        depth.copied().unwrap_or_default()
    }

    /// Where the feet are on screen. One on the way out is carried on past
    /// where the fight left them, and fades.
    fn standing_at(&self, f: &Fighter, sight: Sight, part: Part, sprite: &mut Mut<Sprite>) -> Vec2 {
        let gone = match sight {
            Sight::Here => 0.0,
            Sight::Leaving(share) => share,
            Sight::Gone => 1.0,
        };
        // Sparks and clods are coloured by their own kind.
        if matches!(part, Part::Shadow | Part::Body) {
            sprite
                .reborrow()
                .map_unchanged(|s| &mut s.color)
                .set_if_neq(Color::WHITE.with_alpha(1.0 - gone));
        }
        let run = to_pixels(f.facing * AWAY_METRES * gone);
        snapped(feet(f, self.alpha) + run, self.zoom)
    }

    /// Places one sprite part of one fighter for this frame.
    fn place(
        &self,
        piece: &Piece,
        sprite: &mut Mut<Sprite>,
        transform: &mut Mut<Transform>,
        visibility: &mut Mut<Visibility>,
        art: &mut Art,
        images: &mut Assets<Image>,
    ) {
        let (sim, flashes) = (self.sim, self.flashes);
        let tuning = &sim.world.tuning;
        let Some(f) = fighter(&sim.world, piece.who) else {
            visibility.set_if_neq(Visibility::Hidden);
            return;
        };
        let sight = self.sight(f, piece.part);
        let depth = self.depth_of(f);
        let down = f.stance == Stance::Down && !f.escaped;
        // Steps since the shove that is pinning it landed.
        let shoved =
            (!down && f.pinned_left > 0).then(|| tuning.pin_steps.saturating_sub(f.pinned_left));
        let dust = shoved.is_some_and(|age| age < DUST_STEPS) && f.knock != Vec2::ZERO;
        // Almost every spark, ring and puff is out of sight, so none of one is
        // worked out.
        let unseen = sight == Sight::Gone
            || match piece.part {
                Part::Spark(_) => down || !(flashes.shows(Flash::Shield(f.id)) || dust),
                Part::Burst => shoved.is_none_or(|age| age >= BURST_STEPS),
                Part::Ring => down || f.pinned_left == 0,
                Part::Puff => flashes.age(Flash::Puff(f.id)).is_none(),
                Part::Shadow
                | Part::Body
                | Part::Weapon
                | Part::Shield
                | Part::Swoosh(_)
                | Part::Arrow => false,
            };
        if unseen {
            visibility.set_if_neq(Visibility::Hidden);
            return;
        }
        let look = Look::new(f.side, f.level >= CHAMPION, f.troop);
        let at = self.standing_at(f, sight, piece.part, sprite);
        // Victors hop; shadow and ring stay on the ground (`at`),
        // body and held gear ride the hop (`hand`, body below).
        let hop = cheer_hop(self.winner, f, sim.world.tick);
        let hand = at + Vec2::new(0.0, AIM_HEIGHT + hop);
        let hold = figure::hold(&f.stance, f.troop, tuning);
        let (angle, up) = facing(f);
        // Held things go behind a body that faces away.
        let behind = if f.facing.y > 0.5 { -1.0 } else { 1.0 };
        let spot = Spot {
            at,
            hand,
            depth,
            behind,
            angle,
            up,
            down,
        };
        let mut shown = true;
        let (position, z) = match piece.part {
            Part::Shadow => {
                show(sprite, art.get(Picture::Shadow(f.side), images));
                // A fallen fighter's mark spreads with the body.
                let size = if down {
                    Vec2::new(22.0, 8.0)
                } else {
                    Vec2::new(figure::SHADOW_WIDTH as f32, figure::SHADOW_HEIGHT as f32)
                };
                if sprite.custom_size != Some(size) {
                    sprite.custom_size = Some(size);
                }
                (at, -500.0)
            }
            // On the ground, over the shadow and under every body.
            Part::Ring => {
                show(sprite, art.get(Picture::Ring, images));
                (at, -450.0)
            }
            Part::Puff => {
                let age = flashes.age(Flash::Puff(f.id));
                show(sprite, art.get(Picture::Puff, images));
                // It lifts off the ground, in front of the bodies and under the bars.
                let rise = f32::from(age.unwrap_or(0) / 3);
                (at + Vec2::new(0.0, 3.0 + rise), 40.0)
            }
            // Over its owner's bars, and in their order with everyone else's.
            Part::Arrow => {
                shown = !down && sim.driver.possessed == Some(f.id);
                show(sprite, art.get(Picture::Arrow, images));
                let z = crate::bars::bar_z(depth, false) + RANK_DEPTH / 4.0;
                (at + Vec2::new(0.0, ARROW_HEIGHT_OVER), z)
            }
            Part::Body => {
                let moving = f.escaped || f.prev_pos.distance_squared(f.pos) > 1e-6;
                let pose = pose(
                    if f.escaped { Stance::Ready } else { f.stance },
                    f.pinned_left > 0,
                    moving,
                    sim.world.tick,
                    tuning.quick.windup,
                );
                let flash = if flashes.shows(Flash::Broke(f.id)) {
                    Some([232, 72, 56])
                } else if flashes.shows(Flash::Hurt(f.id)) {
                    Some([255, 255, 255])
                } else {
                    None
                };
                show(sprite, art.get(Picture::Body(look, pose, flash), images));
                sprite
                    .reborrow()
                    .map_unchanged(|s| &mut s.flip_x)
                    .set_if_neq(up < 0.0);
                (at + Vec2::new(0.0, figure::FEET_BELOW_CENTRE + hop), depth)
            }
            Part::Weapon | Part::Shield => {
                let (position, z, is_shown) =
                    self.held(piece.part, f, look, spot, hold, sprite, art, images);
                shown = is_shown;
                (position, z)
            }
            Part::Burst | Part::Spark(_) | Part::Swoosh(_) => {
                let (position, z, is_shown) =
                    self.effect(piece.part, f, spot, hold, shoved, sprite, art, images);
                shown = is_shown;
                (position, z)
            }
        };
        transform
            .reborrow()
            .map_unchanged(|t| &mut t.translation)
            .set_if_neq(position.extend(z));
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }

    /// The weapon or shield in hand: where it goes, and whether it shows.
    #[allow(clippy::too_many_arguments)]
    fn held(
        &self,
        part: Part,
        f: &Fighter,
        look: Look,
        spot: Spot,
        hold: figure::Hold,
        sprite: &mut Mut<Sprite>,
        art: &mut Art,
        images: &mut Assets<Image>,
    ) -> (Vec2, f32, bool) {
        let (flashes, zoom) = (self.flashes, self.zoom);
        let Spot {
            hand,
            depth,
            behind,
            angle,
            up,
            down,
            ..
        } = spot;
        let mut shown = true;
        let (position, z) = match part {
            Part::Weapon => {
                shown = !down;
                let (turn, direction) = turn_of(angle + up * hold.weapon_angle);
                if f.troop == TroopKind::Archer {
                    // The bow is always in hand, so an archer reads as one
                    // before they draw; the draw state says which shot.
                    let state = match f.stance {
                        Stance::Drawing { arcing: true, .. } => BowState::DrawingArcing,
                        Stance::Drawing { .. } => BowState::DrawingFlat,
                        _ => BowState::Resting,
                    };
                    show(sprite, art.get(Picture::Bow(look, turn, state), images));
                    let out = 0.55 * figure::PIXELS_PER_METRE;
                    let at = snapped(hand + direction * out, zoom);
                    (at, depth + 0.0002 * behind)
                } else {
                    show(
                        sprite,
                        art.get(Picture::Weapon(look, turn, hold.tip_flash), images),
                    );
                    // Placed so that the painted tip is exactly the reach away.
                    let out = hold.weapon_reach * figure::PIXELS_PER_METRE - figure::WEAPON_TIP;
                    // Raised over the shoulder, it must not cover the face.
                    let back = if hold.weapon_angle.abs() > 1.2 {
                        -1.0
                    } else {
                        behind
                    };
                    (snapped(hand + direction * out, zoom), depth + 0.0002 * back)
                }
            }
            Part::Shield => {
                // At a glance: a shield troop's shield is half again as big,
                // and an archer carries none.
                shown = !down && f.troop != TroopKind::Archer;
                // The tower shield picture is painted big; no scaling, so
                // its pixels stay square like everyone else's.
                if sprite.custom_size.is_some() {
                    sprite.custom_size = None;
                }
                let flash = flashes.shows(Flash::Shield(f.id)).then_some([255, 224, 96]);
                show(sprite, art.get(Picture::Shield(look, flash), images));
                (
                    snapped(hand + shield_from_hand(f, hold.shield_out), zoom),
                    depth + 0.0001 * behind,
                )
            }
            _ => (spot.at, spot.depth),
        };
        (position, z, shown)
    }

    /// Bursts, sparks and swooshes: the effects around a fighter.
    #[allow(clippy::too_many_arguments)]
    fn effect(
        &self,
        part: Part,
        f: &Fighter,
        spot: Spot,
        hold: figure::Hold,
        shoved: Option<u16>,
        sprite: &mut Mut<Sprite>,
        art: &mut Art,
        images: &mut Assets<Image>,
    ) -> (Vec2, f32, bool) {
        let (flashes, zoom) = (self.flashes, self.zoom);
        let tuning = &self.sim.world.tuning;
        let Spot {
            at, hand, angle, ..
        } = spot;
        let mut shown = true;
        let (position, z) = match part {
            Part::Burst => {
                let age = shoved.unwrap_or(0);
                let frame = u8::try_from(age * u16::from(figure::BURST_FRAMES) / BURST_STEPS);
                show(sprite, art.get(Picture::Burst(frame.unwrap_or(0)), images));
                // Left where the blow was, on the shover's side of the body.
                let back = f.knock.normalize_or_zero() * tuning.body_radius;
                let from = flashes.shoved_at(f.id).unwrap_or(f.pos) - back;
                let at = to_pixels(from) + Vec2::new(0.0, AIM_HEIGHT);
                (snapped(at, zoom), 401.0)
            }
            Part::Spark(n) if flashes.shows(Flash::Shield(f.id)) => {
                // Flying out from the shield for as long as it is lit.
                speck(sprite, Color::srgb_u8(255, 240, 150), 2.0);
                let age = flashes.age(Flash::Shield(f.id));
                let out = 4.0 + f32::from(age.unwrap_or(0));
                let way =
                    Vec2::from_angle(f32::from(n) / f32::from(SPARKS) * std::f32::consts::TAU);
                let shield = hand + shield_from_hand(f, hold.shield_out);
                (snapped(shield + way * out, zoom), 400.0)
            }
            Part::Spark(n) => {
                // Clods strung out along the ground it has been driven over.
                let age = shoved.unwrap_or(0);
                let size = if age < DUST_STEPS / 2 { 4.0 } else { 2.0 };
                speck(sprite, Color::srgb_u8(214, 188, 130), size);
                let from = to_pixels(flashes.shoved_at(f.id).unwrap_or(f.pos));
                let path = to_pixels(f.pos) - from;
                let along = (f32::from(n) + 0.5) / f32::from(SPARKS);
                let side = if n % 2 == 0 { 3.0 } else { -3.0 };
                let aside = path.normalize_or_zero().perp() * side;
                (snapped(from + path * along + aside, zoom), -440.0)
            }
            Part::Swoosh(dot) => {
                // A shove cuts no air.
                shown = matches!(
                    f.stance,
                    Stance::Active {
                        kind: AttackKind::Quick | AttackKind::Heavy,
                        ..
                    }
                );
                let part = dot as f32 / f32::from(SWOOSH_DOTS - 1);
                let reach = hold.weapon_reach * figure::PIXELS_PER_METRE;
                // A spear leaves a streak along its thrust, and a blade a
                // sweep across the arc it covers.
                let (turned, out) = if f.troop == TroopKind::Shield {
                    (0.0, reach * (0.55 + 0.45 * part))
                } else {
                    let kind = match f.stance {
                        Stance::Active { kind, .. } => kind,
                        _ => AttackKind::Quick,
                    };
                    let (_, arc) = sim::combat::weapon::shape(tuning, f.troop, kind);
                    ((part - 0.5) * arc.to_radians(), reach)
                };
                let direction = Vec2::from_angle(angle + turned);
                // A heavy's sweep is gold and fat; a quick's is thin white.
                let heavy = matches!(
                    f.stance,
                    Stance::Active {
                        kind: AttackKind::Heavy,
                        ..
                    }
                );
                speck(
                    sprite,
                    if heavy {
                        Color::srgb_u8(255, 190, 60)
                    } else {
                        Color::srgba(1.0, 1.0, 1.0, 0.6)
                    },
                    if heavy { 4.0 } else { 2.0 },
                );
                (snapped(hand + direction * out, zoom), 400.0)
            }
            _ => (at, spot.depth),
        };
        (position, z, shown)
    }
}
