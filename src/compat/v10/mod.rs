//! v10 stores the match seed alongside the v9 packed header and frame stream.
mod upgrade;

use super::v9;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

pub use super::v9::{
    Asteroid, BotEvent, ContactKind, DebugDraw, DebugDrawKind, Diagnostic, Forces, Frame, PlayArea,
    PlayerId, Projectile, Radar, RadarBeam, RadarContact, RadarReading, Ship, ShipId, ShipKind,
    SignalBand, TeamId, Thruster, Turret, Vec2,
};
pub(crate) use super::v9::{History, PackedFrame};

pub(crate) const VERSION: u32 = 10;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ReplayHeader {
    pub rules_version: u32,
    pub tick_hz: NonZeroU32,
    pub asteroids: Vec<Asteroid>,
    pub play_area: Option<PlayArea>,
    /// Absent for recordings made before deterministic bot randomness.
    pub match_seed: Option<u128>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct PackedHeader {
    scene: v9::PackedHeader,
    match_seed: Option<u128>,
}
