use crate::compat::{v7, v8};

impl From<v7::DebugDraw> for v8::DebugDraw {
    fn from(draw: v7::DebugDraw) -> Self {
        Self {
            ship: draw.ship,
            x: draw.x,
            y: draw.y,
            kind: draw
                .end
                .map_or(v8::DebugDrawKind::Circle, v8::DebugDrawKind::Line),
            duration: draw.duration,
            color: draw.color,
        }
    }
}

impl From<v7::Frame> for v8::Frame {
    fn from(frame: v7::Frame) -> Self {
        Self {
            tick: frame.tick,
            ships: frame.ships,
            projectiles: frame.projectiles,
            radars: frame.radars,
            diagnostics: frame.diagnostics,
            debug_draws: frame
                .debug_draws
                .into_iter()
                .map(v8::DebugDraw::from)
                .collect(),
            destroyed: frame.destroyed,
        }
    }
}

#[test]
fn v8_reuses_unchanged_v7_types() {
    use std::any::TypeId;

    macro_rules! assert_shared {
        ($($name:ident),* $(,)?) => {
            $(assert_eq!(TypeId::of::<v7::$name>(), TypeId::of::<v8::$name>(), stringify!($name));)*
        };
    }

    assert_shared!(
        Asteroid,
        BotEvent,
        ContactKind,
        Diagnostic,
        Forces,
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
        Vec2,
    );
}
