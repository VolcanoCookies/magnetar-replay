use super::*;

/// External metadata available when a recording crosses into v11.
pub trait Hooks {
    fn bot_names(&self) -> anyhow::Result<BTreeMap<PlayerId, String>>;
}

impl ReplayHeader {
    pub(crate) fn upgrade(h: v10::ReplayHeader, hooks: Option<&dyn Hooks>) -> anyhow::Result<Self> {
        let names = match hooks {
            Some(hooks) => hooks.bot_names()?,
            None => BTreeMap::new(),
        };
        Ok(Self::from_game(h, names))
    }

    fn from_game(h: v10::ReplayHeader, bot_names: BTreeMap<PlayerId, String>) -> Self {
        Self {
            rules_version: h.rules_version,
            tick_hz: h.tick_hz,
            asteroids: h.asteroids,
            play_area: h.play_area,
            match_seed: h.match_seed,
            bot_names,
        }
    }
}

impl From<PackedHeader> for ReplayHeader {
    fn from(h: PackedHeader) -> Self {
        Self::from_game(h.game.into(), h.bot_names)
    }
}

impl TryFrom<&ReplayHeader> for PackedHeader {
    type Error = anyhow::Error;
    fn try_from(h: &ReplayHeader) -> anyhow::Result<Self> {
        let game = v10::ReplayHeader {
            rules_version: h.rules_version,
            tick_hz: h.tick_hz,
            asteroids: h.asteroids.clone(),
            play_area: h.play_area,
            match_seed: h.match_seed,
        };
        Ok(Self {
            game: v10::PackedHeader::try_from(&game)?,
            bot_names: h.bot_names.clone(),
        })
    }
}

#[test]
fn v11_reuses_v10_frames_and_scene_types() {
    use std::any::TypeId;
    macro_rules! assert_shared {
        ($($name:ident),* $(,)?) => {
            $(assert_eq!(TypeId::of::<v10::$name>(), TypeId::of::<super::$name>(), stringify!($name));)*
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
        History,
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
