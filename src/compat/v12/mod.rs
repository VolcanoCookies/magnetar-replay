//! v12 records weapon explosions alongside the delta-coded world state.
mod upgrade;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::v11;
pub(crate) use super::v11::PackedHeader;
pub use super::v11::{
    Asteroid, BotEvent, ContactKind, DebugDraw, DebugDrawKind, Diagnostic, Forces, PlayArea,
    PlayerId, Projectile, Radar, RadarBeam, RadarContact, RadarReading, ReplayHeader, Ship, ShipId,
    ShipKind, SignalBand, TeamId, Thruster, Turret, Vec2,
};

pub(crate) const VERSION: u32 = 12;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum ExplosionKind {
    Shell,
    Missile(ShipId),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum ImpactTarget {
    Asteroid,
    Ship(ShipId),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Explosion {
    pub kind: ExplosionKind,
    /// Absent for timed shell bursts and missile self-destruction.
    pub target: Option<ImpactTarget>,
    pub position: Vec2,
    pub splash_radius: Option<f64>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
pub struct Frame {
    pub tick: u64,
    pub ships: Vec<Ship>,
    pub projectiles: Vec<Projectile>,
    pub radars: BTreeMap<ShipId, Radar>,
    pub diagnostics: Vec<Diagnostic>,
    pub debug_draws: Vec<DebugDraw>,
    pub destroyed: Vec<Ship>,
    pub explosions: Vec<Explosion>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct PackedFrame {
    state: v11::PackedFrame,
    explosions: Vec<PackedExplosion>,
}

#[derive(Deserialize, Serialize)]
struct PackedExplosion {
    kind: ExplosionKind,
    target: Option<ImpactTarget>,
    position: [f32; 2],
    splash_radius: Option<f32>,
}

#[derive(Default)]
pub(crate) struct History(v11::History);
