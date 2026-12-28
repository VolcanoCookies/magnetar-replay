//! v14 pairs the existing world codec with an ordered binary drawing block.
mod drawings;
mod upgrade;

use super::v13;
use serde::{Deserialize, Serialize};

pub(crate) use super::v13::PackedHeader;
pub use super::v13::{
    Asteroid, BotEvent, ContactKind, DebugDraw, DebugDrawKind, Diagnostic, Explosion,
    ExplosionKind, Forces, Frame, ImpactTarget, PlayArea, PlayerId, Projectile, Radar, RadarBeam,
    RadarContact, RadarReading, ReplayHeader, Ship, ShipId, ShipKind, SignalBand, TeamId, Thruster,
    Turret, Vec2,
};

pub(crate) const VERSION: u32 = 14;

#[derive(Default)]
pub(crate) struct History {
    world: v13::History,
    #[cfg(not(target_arch = "wasm32"))]
    bytes: Vec<u8>,
}

// The writer borrows the scratch block. The reader decodes directly from MessagePack.
#[derive(Serialize, Deserialize)]
pub(crate) struct PackedFrame<D = drawings::Decoded> {
    world: v13::PackedFrame,
    draws: D,
}
