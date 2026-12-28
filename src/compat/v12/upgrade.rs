use super::*;

impl From<v11::Frame> for Frame {
    fn from(state: v11::Frame) -> Self {
        Self {
            tick: state.tick,
            ships: state.ships,
            projectiles: state.projectiles,
            radars: state.radars,
            diagnostics: state.diagnostics,
            debug_draws: state.debug_draws,
            destroyed: state.destroyed,
            // Older snapshots cannot distinguish detonations from other removals.
            explosions: Vec::new(),
        }
    }
}

impl From<&Frame> for v11::PackedFrame {
    fn from(frame: &Frame) -> Self {
        pack_state(frame, &frame.debug_draws)
    }
}

// Allow a later codec to store drawings outside the delta-coded state.
fn pack_state(frame: &Frame, draws: &[DebugDraw]) -> v11::PackedFrame {
    v11::PackedFrame::pack(
        frame.tick,
        &frame.ships,
        &frame.projectiles,
        &frame.radars,
        &frame.diagnostics,
        draws,
        &frame.destroyed,
    )
}

impl History {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn encode(&mut self, frame: &Frame, draws: &[DebugDraw]) -> PackedFrame {
        PackedFrame {
            state: self.0.encode(pack_state(frame, draws)),
            explosions: frame
                .explosions
                .iter()
                .map(|event| PackedExplosion {
                    kind: event.kind,
                    target: event.target,
                    position: [event.position.x as f32, event.position.y as f32],
                    splash_radius: event.splash_radius.map(|r| r as f32),
                })
                .collect(),
        }
    }

    pub(crate) fn decode(&mut self, packed: PackedFrame) -> anyhow::Result<Frame> {
        let mut frame = Frame::from(self.0.decode(packed.state)?);
        frame.explosions = packed
            .explosions
            .into_iter()
            .map(|event| Explosion {
                kind: event.kind,
                target: event.target,
                position: Vec2 {
                    x: event.position[0].into(),
                    y: event.position[1].into(),
                },
                splash_radius: event.splash_radius.map(f64::from),
            })
            .collect();
        Ok(frame)
    }
}

#[test]
fn v12_reuses_v11_header_and_state_records() {
    use std::any::TypeId;
    macro_rules! assert_shared {
        ($($name:ident),* $(,)?) => {
            $(assert_eq!(TypeId::of::<v11::$name>(), TypeId::of::<super::$name>(), stringify!($name));)*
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
        PlayArea,
        PlayerId,
        Projectile,
        Radar,
        RadarBeam,
        RadarContact,
        RadarReading,
        ReplayHeader,
        PackedHeader,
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
