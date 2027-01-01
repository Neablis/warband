//! Facing autonomy (M6 command UX), split from `company.rs`.

use super::*;

impl World {
    /// Rotate a placed line's anchor toward the weighted enemy
    /// centroid, clamped to the ordered arc, rate-limited, sped by
    /// the best aura correction reaching a member (veteran/banner).
    pub(super) fn auto_face(&mut self, at: usize) {
        let tuning = self.tuning.orders.clone();
        if tuning.auto_face_rate_deg_per_sec <= 0.0 {
            return;
        }
        let side = self.squads[at].side;
        let anchor = self.squads[at].anchor;
        let (mut enemy, mut weight) = (Vec2::ZERO, 0.0f32);
        for f in &self.fighters {
            if f.side != side && f.stance != Stance::Down && !f.routed {
                let d = f.pos.distance(anchor.pos);
                if d <= tuning.auto_face_range_metres {
                    let w = 1.0 / (1.0 + d * 0.05);
                    enemy += f.pos * w;
                    weight += w;
                }
            }
        }
        if weight == 0.0 {
            return;
        }
        let want = (enemy / weight - anchor.pos).normalize_or_zero();
        if want == Vec2::ZERO {
            return;
        }
        let ordered = self.squad_extra[at].ordered_facing.normalize_or_zero();
        let ordered = if ordered == Vec2::ZERO {
            anchor.facing.normalize_or_zero()
        } else {
            ordered
        };
        if ordered == Vec2::ZERO {
            return;
        }
        // Clamp wanted direction to arc either side of ordered.
        let arc = tuning.auto_face_arc_deg.to_radians();
        let signed = crate::maths::atan2(ordered.perp_dot(want), ordered.dot(want));
        let clamped = signed.clamp(-arc, arc);
        let a = crate::maths::atan2(ordered.y, ordered.x) + clamped;
        let target = Vec2::new(crate::maths::cos(a), crate::maths::sin(a));
        let current = anchor.facing.normalize_or_zero();
        if current == Vec2::ZERO {
            return;
        }
        let diff = crate::maths::atan2(current.perp_dot(target), current.dot(target));
        if diff.abs() < 0.001 {
            return;
        }
        let correction = self.squads[at]
            .members
            .iter()
            .filter(|id| {
                self.fighters
                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                    .is_some_and(|f| f.stance != Stance::Down && !f.routed)
            })
            .map(|id| self.aura_field(*id).channels.correction)
            .fold(1.0f32, f32::max)
            .clamp(0.5, 3.0);
        let step = tuning.auto_face_rate_deg_per_sec.to_radians() / 60.0 * correction;
        let turn = diff.clamp(-step, step);
        let a = crate::maths::atan2(current.y, current.x) + turn;
        let facing = Vec2::new(crate::maths::cos(a), crate::maths::sin(a));
        self.squads[at].anchor.facing = facing;
        let anchor = self.squads[at].anchor;
        self.dress_homes(at, anchor);
    }

    /// Moving anchors follow the squad; a drawn line (MoveTo) keeps
    /// its place and auto-faces threat; HoldRank anchors (the ford).
    pub(super) fn follow_anchors(&mut self) {
        for at in 0..self.squads.len() {
            if self.standing_at(at) == 0 {
                // A dead squad's anchor does not auto-face or follow.
                continue;
            }
            if matches!(self.squad_extra[at].executing, SquadOrder::MoveTo(_)) {
                self.auto_face(at);
                continue;
            }
            if !matches!(
                self.squad_extra[at].executing,
                SquadOrder::Advance | SquadOrder::FallBack | SquadOrder::Charge
            ) {
                continue;
            }
            let side = self.squads[at].side;
            let (mut centre, mut count) = (Vec2::ZERO, 0.0f32);
            // The anchor follows the squad that is still executing
            // the order; routed members running home do not drag it.
            for id in &self.squads[at].members {
                if let Some(f) = self
                    .fighters
                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                    && f.stance != Stance::Down
                    && !f.routed
                {
                    centre += f.pos;
                    count += 1.0;
                }
            }
            if count == 0.0 {
                continue;
            }
            centre /= count;
            let (mut enemy, mut enemies) = (Vec2::ZERO, 0.0f32);
            for f in &self.fighters {
                if f.side != side && f.stance != Stance::Down && !f.routed {
                    enemy += f.pos;
                    enemies += 1.0;
                }
            }
            self.squads[at].anchor.pos = centre;
            if enemies > 0.0 {
                let facing = (enemy / enemies - centre).normalize_or_zero();
                if facing != Vec2::ZERO {
                    self.squads[at].anchor.facing = facing;
                }
            }
        }
    }
}
