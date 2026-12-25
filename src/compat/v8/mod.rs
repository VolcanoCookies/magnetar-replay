//! Field declaration order is the wire order for packed replay records.

mod upgrade;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use super::v7::{
    Asteroid, BotEvent, ContactKind, Diagnostic, Forces, PlayArea, PlayerId, Projectile, Radar,
    RadarBeam, RadarContact, RadarReading, ReplayHeader, Ship, ShipId, ShipKind, SignalBand,
    TeamId, Thruster, Turret, Vec2,
};

pub(crate) const VERSION: u32 = 8;

#[derive(Debug, Deserialize, PartialEq, Serialize)]
pub struct Frame {
    pub tick: u64,
    pub ships: Vec<Ship>,
    pub projectiles: Vec<Projectile>,
    pub radars: BTreeMap<ShipId, Radar>,
    pub diagnostics: Vec<Diagnostic>,
    /// Draws emitted on this tick, in call order within each bot.
    pub debug_draws: Vec<DebugDraw>,
    /// Final snapshots of craft destroyed during this tick.
    pub destroyed: Vec<Ship>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum DebugDrawKind {
    Circle,
    Line(Vec2),
    Text(String),
    /// x and y are world-axis offsets from the emitting craft's center.
    RelativeText(String),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DebugDraw {
    /// Craft that emitted the drawing.
    pub ship: ShipId,
    pub x: f64,
    pub y: f64,
    pub kind: DebugDrawKind,
    pub duration: u32,
    /// Packed RGB in 0xRRGGBB order.
    pub color: u32,
}
