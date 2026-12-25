//! v11 adds a player-to-bot-name map to the recording header.
mod upgrade;

pub use upgrade::Hooks;

use super::v10;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::num::NonZeroU32;

pub use super::v10::{
    Asteroid, BotEvent, ContactKind, DebugDraw, DebugDrawKind, Diagnostic, Forces, Frame, PlayArea,
    PlayerId, Projectile, Radar, RadarBeam, RadarContact, RadarReading, Ship, ShipId, ShipKind,
    SignalBand, TeamId, Thruster, Turret, Vec2,
};
pub(crate) use super::v10::{History, PackedFrame};

pub(crate) const VERSION: u32 = 11;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ReplayHeader {
    pub rules_version: u32,
    pub tick_hz: NonZeroU32,
    pub asteroids: Vec<Asteroid>,
    pub play_area: Option<PlayArea>,
    pub match_seed: Option<u128>,
    /// Only players with a recorded name have an entry.
    pub bot_names: BTreeMap<PlayerId, String>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct PackedHeader {
    game: v10::PackedHeader,
    bot_names: BTreeMap<PlayerId, String>,
}
