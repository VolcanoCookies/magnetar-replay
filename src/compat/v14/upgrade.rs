use super::*;
use anyhow::{Result, ensure};

impl History {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn encode(&mut self, frame: &Frame) -> Result<PackedFrame<drawings::Encoded<'_>>> {
        let draws = drawings::encode(&frame.debug_draws, &mut self.bytes)?;
        Ok(PackedFrame {
            world: self.world.encode(frame, &[]),
            draws,
        })
    }

    pub(crate) fn decode(&mut self, packed: PackedFrame) -> Result<Frame> {
        let mut frame = self.world.decode(packed.world)?;
        ensure!(
            frame.debug_draws.is_empty(),
            "unexpected drawings in v14 world state"
        );
        frame.debug_draws = packed.draws.0;
        Ok(frame)
    }
}

// v13 already decodes to the current playback model.
#[test]
fn v14_reuses_v13_header_and_playback_records() {
    use std::any::TypeId;
    macro_rules! assert_shared {
        ($($name:ident),* $(,)?) => {
            $(assert_eq!(TypeId::of::<v13::$name>(), TypeId::of::<super::$name>(), stringify!($name));)*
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
        PackedHeader,
    );
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn rejects_a_second_source_of_drawings() -> Result<()> {
    let replay = crate::Replay::read_stream(
        include_bytes!("../../../tests/fixtures/v13.msgpack.zst").as_slice(),
    )?;
    let frame = &replay.frames[1];
    let packed = PackedFrame {
        world: v13::History::default().encode(frame, &frame.debug_draws),
        draws: drawings::Decoded(Vec::new()),
    };
    assert!(History::default().decode(packed).is_err());
    Ok(())
}
