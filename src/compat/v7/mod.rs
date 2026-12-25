//! Field declaration order is the wire order for packed replay records.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

pub(crate) const VERSION: u32 = 7;

pub type ShipId = u64;
pub type PlayerId = u32;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct TeamId(pub u32);

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ReplayHeader {
    pub rules_version: u32,
    pub tick_hz: NonZeroU32,
    pub asteroids: Vec<Asteroid>,
    pub play_area: Option<PlayArea>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct PlayArea {
    pub center: Vec2,
    pub radius: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Asteroid {
    pub position: Vec2,
    pub radius: f64,
    pub bounding_radius: f64,
    /// Vertices relative to the center, in counterclockwise order.
    pub outline: Vec<Vec2>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum ShipKind {
    Ship,
    Missile,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Ship {
    pub id: ShipId,
    pub player: PlayerId,
    pub team: TeamId,
    pub kind: ShipKind,
    pub position: Vec2,
    pub velocity: Vec2,
    pub heading: f64,
    pub health: u32,
    pub max_health: u32,
    /// Hull width and length, along local X and Y respectively.
    pub size: Vec2,
    pub thrusters: Vec<Thruster>,
    pub turrets: Vec<Turret>,
    pub forces: Option<Forces>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Thruster {
    pub mount: Vec2,
    pub direction: Vec2,
    pub thrust_percent: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Turret {
    pub mount: Vec2,
    pub angle: f64,
    pub barrel_length: f64,
    pub ready: bool,
    pub fired: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Forces {
    pub thrust: Vec2,
    pub gravity: Vec2,
    pub torque: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Projectile {
    pub position: Vec2,
    pub velocity: Vec2,
    pub radius: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct RadarBeam {
    pub angle: f64,
    pub width: f64,
    pub range: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum ContactKind {
    Ship,
    Missile,
    Jammer,
    Asteroid,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum SignalBand {
    Faint,
    Fair,
    Strong,
    Clear,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct RadarContact {
    pub kind: ContactKind,
    pub distance: f64,
    pub quality: SignalBand,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum RadarReading {
    Scan {
        beam: RadarBeam,
        interference: f64,
        contacts: Vec<RadarContact>,
    },
    Jam(RadarBeam),
    Send(RadarBeam),
    Idle,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Radar {
    pub position: Vec2,
    pub reading: RadarReading,
    pub messages: Vec<u64>,
}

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

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct DebugDraw {
    /// Craft that emitted the drawing.
    pub ship: ShipId,
    pub x: f64,
    pub y: f64,
    /// Line endpoint. Without an endpoint, (x, y) is the center of a circle.
    pub end: Option<Vec2>,
    pub duration: u32,
    /// Packed RGB in 0xRRGGBB order.
    pub color: u32,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
pub struct Diagnostic {
    pub ship: ShipId,
    pub event: BotEvent,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
pub enum BotEvent {
    Fault(String),
}
