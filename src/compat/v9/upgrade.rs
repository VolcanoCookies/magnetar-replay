//! v8 frames and headers are already the v9 playback model. Only the v9
//! wire representation rounds their values, so reading v8 preserves all bits.

use anyhow::{Result, ensure};

use super::*;

impl From<Vec2> for Point {
    fn from(v: Vec2) -> Self {
        Self {
            x: v.x as f32,
            y: v.y as f32,
        }
    }
}

impl From<Point> for Vec2 {
    fn from(p: Point) -> Self {
        Self {
            x: p.x.into(),
            y: p.y.into(),
        }
    }
}

impl TryFrom<&ReplayHeader> for PackedHeader {
    type Error = anyhow::Error;
    fn try_from(h: &ReplayHeader) -> Result<Self> {
        let mut packed = Self {
            rules_version: h.rules_version,
            tick_hz: h.tick_hz,
            asteroids: h
                .asteroids
                .iter()
                .map(|a| PackedAsteroid {
                    position: a.position.into(),
                    radius: a.radius as f32,
                    bounding_radius: a.bounding_radius as f32,
                    outline: a.outline.iter().copied().map(Point::from).collect(),
                })
                .collect(),
            play_area: h
                .play_area
                .map(|area| (area.center.into(), area.radius as f32)),
        };
        if let Some((center, radius)) = packed.play_area {
            ensure!(
                center.x.is_finite() && center.y.is_finite() && radius.is_finite() && radius > 0.0,
                "play area outside replay precision"
            );
        }
        for a in &mut packed.asteroids {
            // Rounding an outline vertex outward and the radius inward can
            // otherwise produce a header that fails the reader's hull check.
            for p in &a.outline {
                let distance = f64::from(p.x).hypot(f64::from(p.y));
                if distance > f64::from(a.bounding_radius) {
                    a.bounding_radius = distance as f32;
                    if f64::from(a.bounding_radius) < distance {
                        a.bounding_radius = a.bounding_radius.next_up();
                    }
                }
            }
            ensure!(
                a.position.x.is_finite()
                    && a.position.y.is_finite()
                    && a.bounding_radius.is_finite()
                    && a.radius > 0.0,
                "asteroid outside replay precision"
            );
        }
        Ok(packed)
    }
}

impl From<PackedHeader> for ReplayHeader {
    fn from(h: PackedHeader) -> Self {
        Self {
            rules_version: h.rules_version,
            tick_hz: h.tick_hz,
            asteroids: h
                .asteroids
                .into_iter()
                .map(|a| Asteroid {
                    position: a.position.into(),
                    radius: a.radius.into(),
                    bounding_radius: a.bounding_radius.into(),
                    outline: a.outline.into_iter().map(Vec2::from).collect(),
                })
                .collect(),
            play_area: h.play_area.map(|(center, radius)| PlayArea {
                center: center.into(),
                radius: radius.into(),
            }),
        }
    }
}

impl From<&Ship> for PackedShip {
    fn from(s: &Ship) -> Self {
        Self {
            id: s.id,
            player: s.player,
            team: s.team,
            kind: s.kind,
            position: s.position.into(),
            velocity: s.velocity.into(),
            heading: s.heading as f32,
            health: s.health,
            max_health: s.max_health,
            size: s.size.into(),
            thrusters: s
                .thrusters
                .iter()
                .map(|t| PackedThruster {
                    mount: t.mount.into(),
                    direction: t.direction.into(),
                    thrust_percent: t.thrust_percent,
                })
                .collect(),
            turrets: s
                .turrets
                .iter()
                .map(|t| PackedTurret {
                    mount: t.mount.into(),
                    angle: t.angle as f32,
                    barrel_length: t.barrel_length as f32,
                    ready: t.ready,
                    fired: t.fired,
                })
                .collect(),
            forces: s.forces.map(|f| PackedForces {
                thrust: f.thrust.into(),
                gravity: f.gravity.into(),
                torque: f.torque as f32,
            }),
        }
    }
}

impl From<PackedShip> for Ship {
    fn from(s: PackedShip) -> Self {
        Self {
            id: s.id,
            player: s.player,
            team: s.team,
            kind: s.kind,
            position: s.position.into(),
            velocity: s.velocity.into(),
            heading: s.heading.into(),
            health: s.health,
            max_health: s.max_health,
            size: s.size.into(),
            thrusters: s
                .thrusters
                .into_iter()
                .map(|t| Thruster {
                    mount: t.mount.into(),
                    direction: t.direction.into(),
                    thrust_percent: t.thrust_percent,
                })
                .collect(),
            turrets: s
                .turrets
                .into_iter()
                .map(|t| Turret {
                    mount: t.mount.into(),
                    angle: t.angle.into(),
                    barrel_length: t.barrel_length.into(),
                    ready: t.ready,
                    fired: t.fired,
                })
                .collect(),
            forces: s.forces.map(|f| Forces {
                thrust: f.thrust.into(),
                gravity: f.gravity.into(),
                torque: f.torque.into(),
            }),
        }
    }
}

impl From<&DebugDraw> for PackedDraw {
    fn from(d: &DebugDraw) -> Self {
        Self {
            ship: d.ship,
            x: d.x as f32,
            y: d.y as f32,
            duration: d.duration,
            color: d.color,
            kind: match &d.kind {
                DebugDrawKind::Circle => PackedDrawKind::Circle,
                DebugDrawKind::Line(p) => PackedDrawKind::Line((*p).into()),
                DebugDrawKind::Text(s) => PackedDrawKind::Text(s.clone()),
                DebugDrawKind::RelativeText(s) => PackedDrawKind::RelativeText(s.clone()),
            },
        }
    }
}

impl From<PackedDraw> for DebugDraw {
    fn from(d: PackedDraw) -> Self {
        Self {
            ship: d.ship,
            x: d.x.into(),
            y: d.y.into(),
            duration: d.duration,
            color: d.color,
            kind: match d.kind {
                PackedDrawKind::Circle => DebugDrawKind::Circle,
                PackedDrawKind::Line(p) => DebugDrawKind::Line(p.into()),
                PackedDrawKind::Text(s) => DebugDrawKind::Text(s),
                PackedDrawKind::RelativeText(s) => DebugDrawKind::RelativeText(s),
            },
        }
    }
}

impl PackedFrame {
    // Borrow the state shared by multiple frame schemas without cloning a tick.
    pub(crate) fn pack(
        tick: u64,
        ships: &[Ship],
        projectiles: &[Projectile],
        radars: &BTreeMap<ShipId, Radar>,
        diagnostics: &[Diagnostic],
        debug_draws: &[DebugDraw],
        destroyed: &[Ship],
    ) -> Self {
        Self {
            tick,
            ships: ships.iter().map(PackedShip::from).collect(),
            projectiles: projectiles
                .iter()
                .map(|p| PackedProjectile {
                    position: p.position.into(),
                    velocity: p.velocity.into(),
                    radius: p.radius as f32,
                })
                .collect(),
            radars: radars
                .iter()
                .map(|(&id, r)| (id, PackedRadar::from(r)))
                .collect(),
            diagnostics: diagnostics
                .iter()
                .map(|d| Diagnostic {
                    ship: d.ship,
                    event: match &d.event {
                        BotEvent::Fault(message) => BotEvent::Fault(message.clone()),
                    },
                })
                .collect(),
            debug_draws: debug_draws.iter().map(PackedDraw::from).collect(),
            destroyed: destroyed.iter().map(PackedShip::from).collect(),
            absolute: Vec::new(),
        }
    }
}

impl TryFrom<PackedFrame> for Frame {
    type Error = anyhow::Error;
    fn try_from(f: PackedFrame) -> Result<Self> {
        Ok(Self {
            tick: f.tick,
            ships: f.ships.into_iter().map(Ship::from).collect(),
            projectiles: f
                .projectiles
                .into_iter()
                .map(|p| Projectile {
                    position: p.position.into(),
                    velocity: p.velocity.into(),
                    radius: p.radius.into(),
                })
                .collect(),
            radars: f
                .radars
                .into_iter()
                .map(|(id, r)| Ok((id, Radar::try_from(r)?)))
                .collect::<Result<_>>()?,
            diagnostics: f.diagnostics,
            debug_draws: f.debug_draws.into_iter().map(DebugDraw::from).collect(),
            destroyed: f.destroyed.into_iter().map(Ship::from).collect(),
        })
    }
}

#[test]
fn v9_reuses_the_v8_playback_model() {
    use crate::compat::v8;
    use std::any::TypeId;
    macro_rules! assert_shared {
        ($($name:ident),* $(,)?) => {
            $(assert_eq!(TypeId::of::<v8::$name>(), TypeId::of::<super::$name>(), stringify!($name));)*
        };
    }
    assert_shared!(
        Asteroid,
        BotEvent,
        ContactKind,
        DebugDraw,
        DebugDrawKind,
        Diagnostic,
        Forces,
        Frame,
        PlayArea,
        PlayerId,
        Projectile,
        Radar,
        RadarBeam,
        RadarContact,
        RadarReading,
        ReplayHeader,
        Ship,
        ShipId,
        ShipKind,
        SignalBand,
        TeamId,
        Thruster,
        Turret,
        Vec2
    );
}
