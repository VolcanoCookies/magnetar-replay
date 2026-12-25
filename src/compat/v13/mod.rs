//! v13 uses +X forward and +Y left for craft-local data. The wire layout is unchanged.
mod upgrade;

pub use super::v12::{
    Asteroid, BotEvent, ContactKind, DebugDraw, DebugDrawKind, Diagnostic, Explosion,
    ExplosionKind, Forces, Frame, ImpactTarget, PlayArea, PlayerId, Projectile, Radar, RadarBeam,
    RadarContact, RadarReading, ReplayHeader, Ship, ShipId, ShipKind, SignalBand, TeamId, Thruster,
    Turret, Vec2,
};
pub(crate) use super::v12::{History, PackedFrame, PackedHeader};
pub(crate) use upgrade::upgrade_frame;

pub(crate) const VERSION: u32 = 13;
