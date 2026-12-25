//! v9 keeps the full-precision playback model separate from its packed records.
//! Field declaration order is the MessagePack array order.

mod delta;
mod radar;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
mod upgrade;

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

pub use super::v8::{
    Asteroid, BotEvent, ContactKind, DebugDraw, DebugDrawKind, Diagnostic, Forces, Frame, PlayArea,
    PlayerId, Projectile, Radar, RadarBeam, RadarContact, RadarReading, ReplayHeader, Ship, ShipId,
    ShipKind, SignalBand, TeamId, Thruster, Turret, Vec2,
};
pub(crate) use delta::History;

pub(crate) const VERSION: u32 = 9;

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Point {
    x: f32,
    y: f32,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct PackedHeader {
    rules_version: u32,
    tick_hz: NonZeroU32,
    asteroids: Vec<PackedAsteroid>,
    play_area: Option<(Point, f32)>,
}

#[derive(Deserialize, Serialize)]
struct PackedAsteroid {
    position: Point,
    radius: f32,
    bounding_radius: f32,
    outline: Vec<Point>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct PackedFrame {
    tick: u64,
    ships: Vec<PackedShip>,
    projectiles: Vec<PackedProjectile>,
    radars: BTreeMap<ShipId, PackedRadar>,
    diagnostics: Vec<Diagnostic>,
    debug_draws: Vec<PackedDraw>,
    destroyed: Vec<PackedShip>,
    // Indices of predicted scalars that must be stored as absolute values.
    absolute: Vec<u32>,
}

#[derive(Deserialize, Serialize)]
struct PackedShip {
    id: ShipId,
    player: PlayerId,
    team: TeamId,
    kind: ShipKind,
    position: Point,
    velocity: Point,
    heading: f32,
    health: u32,
    max_health: u32,
    size: Point,
    thrusters: Vec<PackedThruster>,
    turrets: Vec<PackedTurret>,
    forces: Option<PackedForces>,
}

#[derive(Deserialize, Serialize)]
struct PackedThruster {
    mount: Point,
    direction: Point,
    thrust_percent: f32,
}

#[derive(Deserialize, Serialize)]
struct PackedTurret {
    mount: Point,
    angle: f32,
    barrel_length: f32,
    ready: bool,
    fired: bool,
}

#[derive(Deserialize, Serialize)]
struct PackedForces {
    thrust: Point,
    gravity: Point,
    torque: f32,
}

#[derive(Deserialize, Serialize)]
struct PackedProjectile {
    position: Point,
    velocity: Point,
    radius: f32,
}

#[derive(Deserialize, Serialize)]
struct PackedRadar {
    position: Option<Point>,
    mode: u8,
    beam: Option<PackedBeam>,
    scan: Option<PackedScan>,
    messages: Vec<u64>,
}

#[derive(Deserialize, Serialize)]
struct PackedBeam {
    angle: f32,
    width: f32,
    range: f32,
}

#[derive(Deserialize, Serialize)]
struct PackedScan {
    interference: f32,
    contacts: Vec<(u8, f32)>,
}

#[derive(Deserialize, Serialize)]
struct PackedDraw {
    ship: ShipId,
    x: f32,
    y: f32,
    kind: PackedDrawKind,
    duration: u32,
    color: u32,
}

#[derive(Deserialize, Serialize)]
enum PackedDrawKind {
    Circle,
    Line(Point),
    Text(String),
    RelativeText(String),
}
