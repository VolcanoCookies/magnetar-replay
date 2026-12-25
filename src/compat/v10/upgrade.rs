use super::*;

impl From<v9::ReplayHeader> for ReplayHeader {
    fn from(h: v9::ReplayHeader) -> Self {
        Self {
            rules_version: h.rules_version,
            tick_hz: h.tick_hz,
            asteroids: h.asteroids,
            play_area: h.play_area,
            match_seed: None,
        }
    }
}

impl From<v9::PackedHeader> for ReplayHeader {
    fn from(h: v9::PackedHeader) -> Self {
        v9::ReplayHeader::from(h).into()
    }
}

impl From<PackedHeader> for ReplayHeader {
    fn from(h: PackedHeader) -> Self {
        Self {
            match_seed: h.match_seed,
            ..h.scene.into()
        }
    }
}

impl TryFrom<&ReplayHeader> for PackedHeader {
    type Error = anyhow::Error;
    fn try_from(h: &ReplayHeader) -> anyhow::Result<Self> {
        let scene = v9::ReplayHeader {
            rules_version: h.rules_version,
            tick_hz: h.tick_hz,
            asteroids: h.asteroids.clone(),
            play_area: h.play_area,
        };
        Ok(Self {
            scene: v9::PackedHeader::try_from(&scene)?,
            match_seed: h.match_seed,
        })
    }
}

#[test]
fn v10_reuses_v9_frames_and_scene_types() {
    use crate::compat::v9;
    use std::any::TypeId;
    macro_rules! assert_shared {
        ($($name:ident),* $(,)?) => {
            $(assert_eq!(TypeId::of::<v9::$name>(), TypeId::of::<super::$name>(), stringify!($name));)*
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
        PackedFrame,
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
