//! Public names and runtime helpers for the current replay schema.

use crate::compat::current;

// Re-export enums and the tuple struct so callers can import their variants and constructor.
pub use current::{
    BotEvent, ContactKind, DebugDrawKind, ExplosionKind, ImpactTarget, RadarReading, ShipKind,
    SignalBand, TeamId,
};

pub type ShipId = current::ShipId;
pub type PlayerId = current::PlayerId;
pub type Vec2 = current::Vec2;
pub type ReplayHeader = current::ReplayHeader;
pub type PlayArea = current::PlayArea;
pub type Asteroid = current::Asteroid;
/// Craft-local +X points forward and +Y points left. Size is (length, width).
pub type Ship = current::Ship;
pub type Thruster = current::Thruster;
pub type Turret = current::Turret;
pub type Forces = current::Forces;
pub type Projectile = current::Projectile;
pub type Explosion = current::Explosion;
pub type RadarBeam = current::RadarBeam;
pub type RadarContact = current::RadarContact;
pub type Radar = current::Radar;
pub type Frame = current::Frame;
pub type DebugDraw = current::DebugDraw;
pub type Diagnostic = current::Diagnostic;

/// Terminal faults recorded by the runner. A failed missile launch also emits
/// a fault, but the launcher's bot keeps running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotStopReason {
    Trap,
    OutOfFuel,
}

impl BotStopReason {
    pub fn summary(self) -> &'static str {
        match self {
            Self::Trap => "bot execution failed",
            Self::OutOfFuel => "bot ran out of fuel",
        }
    }
}

impl BotEvent {
    pub fn stop_reason(&self) -> Option<BotStopReason> {
        let Self::Fault(message) = self;
        [BotStopReason::Trap, BotStopReason::OutOfFuel]
            .into_iter()
            .find(|reason| reason.summary() == message)
    }
}

impl Radar {
    pub fn contacts(&self) -> &[RadarContact] {
        match &self.reading {
            RadarReading::Scan { contacts, .. } => contacts,
            _ => &[],
        }
    }
}

impl Frame {
    /// Estimate owned heap data, excluding allocator and map node overhead.
    pub fn estimated_heap_bytes(&self) -> usize {
        let mut bytes = buffer_bytes(&self.ships)
            + buffer_bytes(&self.projectiles)
            + buffer_bytes(&self.diagnostics)
            + buffer_bytes(&self.debug_draws)
            + buffer_bytes(&self.destroyed)
            + buffer_bytes(&self.explosions)
            + self.radars.len() * size_of::<(ShipId, Radar)>();
        for ship in self.ships.iter().chain(&self.destroyed) {
            bytes += buffer_bytes(&ship.thrusters) + buffer_bytes(&ship.turrets);
        }
        for radar in self.radars.values() {
            bytes += buffer_bytes(&radar.messages);
            if let RadarReading::Scan { contacts, .. } = &radar.reading {
                bytes += buffer_bytes(contacts);
            }
        }
        for draw in &self.debug_draws {
            if let DebugDrawKind::Text(text) | DebugDrawKind::RelativeText(text) = &draw.kind {
                bytes += text.capacity();
            }
        }
        for diagnostic in &self.diagnostics {
            let BotEvent::Fault(message) = &diagnostic.event;
            bytes += message.capacity();
        }
        bytes
    }
}

fn buffer_bytes<T>(buffer: &Vec<T>) -> usize {
    buffer.capacity() * size_of::<T>()
}
