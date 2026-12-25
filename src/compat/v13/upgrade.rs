use super::{Frame, Vec2};
use crate::compat::v12;

pub(crate) fn upgrade_frame(mut frame: v12::Frame) -> Frame {
    // v12 stored (right, forward). Headings and turret angles already start at the nose.
    let local = |Vec2 { x, y }| Vec2 { x: y, y: -x };
    for ship in frame.ships.iter_mut().chain(&mut frame.destroyed) {
        std::mem::swap(&mut ship.size.x, &mut ship.size.y);
        for thruster in &mut ship.thrusters {
            thruster.mount = local(thruster.mount);
            thruster.direction = local(thruster.direction);
        }
        for turret in &mut ship.turrets {
            turret.mount = local(turret.mount);
        }
    }
    frame
}

#[test]
fn v13_reuses_v12_records_and_codec() {
    use std::any::TypeId;
    macro_rules! assert_shared {
        ($($name:ident),* $(,)?) => {
            $(assert_eq!(TypeId::of::<v12::$name>(), TypeId::of::<super::$name>(), stringify!($name));)*
        };
    }
    assert_shared!(
        Asteroid,
        BotEvent,
        ContactKind,
        DebugDraw,
        DebugDrawKind,
        Diagnostic,
        Explosion,
        ExplosionKind,
        Forces,
        Frame,
        ImpactTarget,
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
        History,
        PackedFrame,
        PackedHeader,
    );
}
