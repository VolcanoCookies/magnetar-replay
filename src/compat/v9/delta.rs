use anyhow::{Result, ensure};

use super::*;

/// One tick of absolute binary32 predictors. No hardware, contacts or drawings.
#[derive(Default)]
pub(crate) struct History {
    ships: BTreeMap<ShipId, (Point, Point, f32)>,
    projectiles: Vec<(Point, Point)>,
    radars: BTreeMap<ShipId, Point>,
}

impl History {
    fn capture(frame: &PackedFrame) -> Self {
        Self {
            ships: frame
                .ships
                .iter()
                .map(|s| (s.id, (s.position, s.velocity, s.heading)))
                .collect(),
            projectiles: frame
                .projectiles
                .iter()
                .map(|p| (p.position, p.velocity))
                .collect(),
            radars: frame
                .radars
                .iter()
                .filter_map(|(&id, r)| Some((id, r.position?)))
                .collect(),
        }
    }

    // Both directions use this traversal. Only scalars with a predictor count
    // towards the indices in absolute. Projectile slots need no persistent ID.
    fn visit(&self, frame: &mut PackedFrame, mut scalar: impl FnMut(&mut f32, f32)) {
        for s in frame.ships.iter_mut().chain(&mut frame.destroyed) {
            if let Some(&(position, velocity, heading)) = self.ships.get(&s.id) {
                scalar(&mut s.position.x, position.x);
                scalar(&mut s.position.y, position.y);
                scalar(&mut s.velocity.x, velocity.x);
                scalar(&mut s.velocity.y, velocity.y);
                scalar(&mut s.heading, heading);
            }
        }
        for (p, (position, velocity)) in frame.projectiles.iter_mut().zip(&self.projectiles) {
            scalar(&mut p.position.x, position.x);
            scalar(&mut p.position.y, position.y);
            scalar(&mut p.velocity.x, velocity.x);
            scalar(&mut p.velocity.y, velocity.y);
        }
        for (id, r) in &mut frame.radars {
            if let (Some(p), Some(old)) = (&mut r.position, self.radars.get(id)) {
                scalar(&mut p.x, old.x);
                scalar(&mut p.y, old.y);
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn encode(&mut self, frame: impl Into<PackedFrame>) -> PackedFrame {
        let mut packed = frame.into();
        let next = Self::capture(&packed);
        let mut absolute = Vec::new();
        let mut index = 0;
        self.visit(&mut packed, |value, old| {
            let diff = *value - old;
            // Subtraction can lose low bits. Never feed an approximation into
            // the next prediction, even when only the sign of zero differs.
            if (old + diff).to_bits() == value.to_bits() {
                *value = diff;
            } else {
                absolute.push(index);
            }
            index += 1;
        });
        packed.absolute = absolute;

        // Compare encoded coordinates: a radar can start on a different tick
        // from its craft, so the two predictors need not be the same.
        for s in &packed.ships {
            if let Some(r) = packed.radars.get_mut(&s.id)
                && let Some(p) = r.position
                && p.x.to_bits() == s.position.x.to_bits()
                && p.y.to_bits() == s.position.y.to_bits()
            {
                r.position = None;
            }
        }
        *self = next;
        packed
    }

    pub(crate) fn decode(&mut self, mut packed: PackedFrame) -> Result<Frame> {
        for s in &packed.ships {
            if let Some(r) = packed.radars.get_mut(&s.id) {
                r.position.get_or_insert(s.position);
            }
        }
        let mut absolute = std::mem::take(&mut packed.absolute).into_iter().peekable();
        let mut index = 0;
        self.visit(&mut packed, |value, old| {
            if absolute.peek() == Some(&index) {
                absolute.next();
            } else {
                *value += old;
            }
            index += 1;
        });
        ensure!(
            absolute.next().is_none(),
            "invalid replay delta exception index"
        );
        *self = Self::capture(&packed);
        packed.try_into()
    }
}
