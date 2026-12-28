#![cfg(not(target_arch = "wasm32"))]

use std::{cell::Cell, collections::BTreeMap};

use anyhow::Result;
use magnetar_replay as replay;
use replay::{
    DebugDraw, DebugDrawKind, PlayerId, Replay, ReplayStreamWriter, STREAM_VERSION, UpgradeHooks,
    V11Hooks, Vec2, upgrade_stream_with, visit_stream_frames,
};

// Generated with the v1.0.0 ReplayStreamWriter, independently of the current codec.
const V7: &[u8] = include_bytes!("fixtures/v7.msgpack.zst");
// Generated with the v8 writer at 5d265c7, including populated ship hardware and radar data.
const V8: &[u8] = include_bytes!("fixtures/v8.msgpack.zst");
// Frozen v9 writer output with an absolute fallback and a shared radar delta.
const V9: &[u8] = include_bytes!("fixtures/v9.msgpack.zst");
// Two ticks of the combat preset with a seed wider than 64 bits.
const V10: &[u8] = include_bytes!("fixtures/v10.msgpack.zst");
// The v11 writer recording the same combat with two 40-character bot names.
const V11: &[u8] = include_bytes!("fixtures/v11.msgpack.zst");
// A brick launches both weapons. The missile self-destructs and the shell expires.
const V12: &[u8] = include_bytes!("fixtures/v12.msgpack.zst");
// The v13 CLI recording both combat bots drawing lines to their configured thrusters.
const V13: &[u8] = include_bytes!("fixtures/v13.msgpack.zst");
// Two combat ships each emit all four drawing kinds in the v14 CLI.
const V14: &[u8] = include_bytes!("fixtures/v14.msgpack.zst");

#[test]
fn combat_mounts_use_forward_and_left_across_stream_versions() -> Result<()> {
    for source in [V10, V11, V12, V13, V14] {
        let replay = Replay::read_stream(source)?;
        let ship = &replay.frames[0].ships[0];
        assert_eq!(ship.size, Vec2 { x: 2.0, y: 1.0 });
        assert_eq!(ship.heading, 0.0);
        let mounts = [(-1.0, 0.0), (0.0, -0.5), (0.0, 0.5), (1.0, 0.0)];
        assert_eq!(ship.thrusters.len(), mounts.len());
        for (engine, (x, y)) in ship.thrusters.iter().zip(mounts) {
            assert_eq!(engine.mount, Vec2 { x, y });
            let length = x.hypot(y);
            assert!((engine.direction.x + x / length).abs() < 1e-12);
            assert!((engine.direction.y + y / length).abs() < 1e-12);
        }
        assert_eq!(ship.turrets[0].mount, Vec2 { x: 0.25, y: 0.0 });
        assert_eq!(ship.turrets[1].mount, Vec2 { x: 0.75, y: 0.0 });
    }
    Ok(())
}

#[test]
fn v14_preserves_mixed_drawing_order_and_lifetimes() -> Result<()> {
    let replay = Replay::read_stream(V14)?;
    assert_eq!(replay.frames.len(), 3);
    assert!(replay.frames[0].debug_draws.is_empty());
    let draws = &replay.frames[1].debug_draws;
    assert_eq!(draws.len(), 8);
    assert_eq!(draws, &replay.frames[2].debug_draws);
    for (ship, group) in (1..=2).zip(draws.chunks_exact(4)) {
        assert!(group.iter().all(|draw| draw.ship == ship));
        let [circle, text, line, relative] = group else {
            unreachable!()
        };
        assert_eq!(circle.kind, DebugDrawKind::Circle);
        assert_eq!(
            (circle.x, circle.y, circle.duration, circle.color),
            (-1.5, 2.0, 0, 0xaabbcc)
        );
        assert_eq!(text.kind, DebugDrawKind::Text("\u{394}v".into()));
        assert_eq!(text.duration, 1);
        assert_eq!(line.kind, DebugDrawKind::Line(Vec2 { x: 3.25, y: -4.0 }));
        assert_eq!(
            (line.x, line.y, line.duration, line.color),
            (1.0, 2.0, 2, 0x123456)
        );
        assert_eq!(relative.kind, DebugDrawKind::RelativeText(String::new()));
        assert_eq!(
            (relative.x, relative.y, relative.duration),
            (3.0, 4.0, u32::MAX)
        );
    }
    check_current_writer(replay, V14, 14)
}

#[test]
fn v13_debug_lines_end_at_the_mounts_on_both_combat_ships() -> Result<()> {
    let replay = Replay::read_stream(V13)?;
    let frame = &replay.frames[1];
    assert!(frame.diagnostics.is_empty());
    assert_eq!(frame.ships.len(), 2);
    for (ship, sign) in frame.ships.iter().zip([1.0, -1.0]) {
        let lines: Vec<_> = frame
            .debug_draws
            .iter()
            .filter(|d| d.ship == ship.id)
            .collect();
        assert_eq!(lines.len(), 4);
        for (line, engine) in lines.iter().zip(&ship.thrusters) {
            assert_eq!((line.x, line.y), (ship.position.x, ship.position.y));
            let DebugDrawKind::Line(end) = line.kind else {
                panic!("expected a line to the thruster");
            };
            assert!((end.x - line.x - sign * engine.mount.x).abs() < 1e-6);
            assert!((end.y - line.y - sign * engine.mount.y).abs() < 1e-6);
        }
    }
    check_current_writer(replay, V13, 13)
}

#[test]
fn v12_records_detonations_on_their_exact_ticks() -> Result<()> {
    let replay = Replay::read_stream(V12)?;
    let frames = &replay.frames;
    assert_eq!(frames.iter().map(|f| f.explosions.len()).sum::<usize>(), 2);
    let missile = &frames[2].explosions[0];
    assert_eq!(
        missile.kind,
        replay::ExplosionKind::Missile(frames[2].destroyed[0].id)
    );
    assert_eq!(missile.target, None);
    assert_eq!(missile.position, frames[2].destroyed[0].position);
    assert_eq!(missile.splash_radius, Some(1.0));
    let destroyed = &frames[2].destroyed[0];
    assert_eq!(destroyed.size.x, f64::from(0.45_f32));
    assert_eq!(destroyed.size.y, f64::from(0.18_f32));
    assert_eq!(destroyed.thrusters[0].mount.x, f64::from(-0.225_f32));
    assert_eq!(destroyed.thrusters[0].direction, Vec2 { x: 1.0, y: 0.0 });
    let shell = &frames[5].explosions[0];
    assert_eq!(shell.kind, replay::ExplosionKind::Shell);
    assert_eq!(shell.target, None);
    assert!((shell.position.x - 3.13).abs() < 1e-5);
    assert_eq!(shell.splash_radius, Some(0.75));
    check_current_writer(replay, V12, 12)
}

#[test]
fn only_recordings_crossing_v11_request_bot_names() -> Result<()> {
    struct Names(Cell<usize>);
    impl V11Hooks for Names {
        fn bot_names(&self) -> Result<BTreeMap<PlayerId, String>> {
            self.0.set(self.0.get() + 1);
            Ok([(1, "Scout".into())].into())
        }
    }

    let names = Names(Cell::new(0));
    let hooks = UpgradeHooks { v11: Some(&names) };
    for source in [V7, V8, V9, V10] {
        let upgraded = upgrade_stream_with(source, &hooks)?.unwrap();
        assert_eq!(names.0.replace(0), 1);
        let replay = Replay::read_stream(upgraded.as_slice())?;
        assert_eq!(replay.header.bot_names, [(1, "Scout".into())].into());
    }

    let unnamed = replay::upgrade_stream(V10)?.unwrap();
    for source in [V11, unnamed.as_slice()] {
        upgrade_stream_with(source, &hooks)?;
        assert_eq!(names.0.get(), 0);
    }
    Ok(())
}

#[test]
fn metadata_errors_stop_the_upgrade() {
    struct MissingMatch;
    impl V11Hooks for MissingMatch {
        fn bot_names(&self) -> Result<BTreeMap<PlayerId, String>> {
            anyhow::bail!("missing match")
        }
    }

    let hooks = UpgradeHooks {
        v11: Some(&MissingMatch),
    };
    let error = upgrade_stream_with(V10, &hooks).unwrap_err();
    assert_eq!(error.to_string(), "missing match");
}

#[test]
fn v11_preserves_player_names_alongside_the_game() -> Result<()> {
    let replay = Replay::read_stream(V11)?;
    let mut expected = Replay::read_stream(V10)?;
    expected.header.bot_names = [
        (1, "Northern Lights Interceptor Squadron 001".to_owned()),
        (2, "Northern Lights Interceptor Squadron 002".to_owned()),
    ]
    .into();
    assert_eq!(replay, expected);
    check_current_writer(replay, V11, 11)
}

#[test]
fn v10_preserves_the_full_match_seed() -> Result<()> {
    let replay = Replay::read_stream(V10)?;
    assert_eq!(
        replay.header.match_seed,
        Some(123456789012345678901234567890)
    );
    assert_eq!(replay.frames.len(), 3);
    check_current_writer(replay, V10, 10)
}

#[test]
fn v7_frames_upgrade_in_order_and_round_trip_through_the_current_writer() -> Result<()> {
    let Replay { header, frames } = Replay::read_stream(V7)?;
    assert_eq!(header.rules_version, 12);
    assert_eq!(header.tick_hz.get(), 100);
    assert_eq!(header.play_area.unwrap().radius, 400.0);
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].tick, 0);
    assert!(frames[0].debug_draws.is_empty());
    assert_eq!(frames[0].ships.len(), 2);
    assert_eq!(frames[1].ships, frames[0].ships);
    assert_eq!(frames[1].tick, 1);
    assert_eq!(
        frames[1].debug_draws,
        [
            DebugDraw {
                ship: 2,
                x: 4.0,
                y: -2.5,
                kind: DebugDrawKind::Line(Vec2 { x: -1.0, y: 3.25 }),
                duration: 0,
                color: 0x123456,
            },
            DebugDraw {
                ship: 1,
                x: -4.0,
                y: 0.25,
                kind: DebugDrawKind::Circle,
                duration: 2,
                color: 0xFF8040,
            },
        ]
    );

    check_current_writer(Replay { header, frames }, V7, 7)
}

#[test]
fn v8_preserves_nested_records_and_world_drawings() -> Result<()> {
    let replay = Replay::read_stream(V8)?;
    let frame = &replay.frames[1];
    let ship = &frame.ships[0];
    assert_eq!(
        replay.header.asteroids[0].position,
        Vec2 { x: 20.0, y: 30.0 }
    );
    assert_eq!(ship.thrusters[0].thrust_percent, 67.5);
    assert_eq!(ship.turrets[0].barrel_length, 0.75);
    assert!(ship.turrets[0].fired);
    assert_eq!(ship.forces.unwrap().gravity, Vec2 { x: -0.75, y: 0.0 });
    assert_eq!(frame.projectiles[0].velocity, Vec2 { x: 6.0, y: 8.0 });
    assert_eq!(frame.radars[&ship.id].contacts()[0].distance, 8.0);
    assert_eq!(frame.radars[&ship.id].messages, [42]);
    assert_eq!(frame.diagnostics[0].ship, 2);

    let previous = Replay::read_stream(V7)?;
    assert_eq!(frame.debug_draws[..2], previous.frames[1].debug_draws);
    assert_eq!(
        frame.debug_draws[2],
        DebugDraw {
            ship: 1,
            x: -3.0,
            y: 1.0,
            kind: DebugDrawKind::Text("Δv = 42\nLocked".into()),
            duration: 1,
            color: 0x71D6C8,
        }
    );
    // The v8 reader delivers the original binary64 radius. Only writing it
    // through the current codec changes its precision.
    assert_eq!(frame.projectiles[0].radius, 0.1_f64);
    check_current_writer(replay, V8, 8)
}

#[test]
fn v9_restores_motion_and_radar_before_visiting_each_frame() -> Result<()> {
    let replay = Replay::read_stream(V9)?;
    assert_eq!(replay.frames.len(), 3);
    assert_eq!(replay.frames[0].ships[0].position.x, 1e10);
    let first = &replay.frames[1];
    assert_eq!(first.ships[0].position.x, f64::from(0.1_f32));
    assert!(first.ships[0].heading.is_sign_negative());
    assert_eq!(first.radars[&1].position, first.ships[0].position);
    let second = &replay.frames[2];
    assert_eq!(second.ships[0].position.x, f64::from(0.2_f32));
    assert_eq!(second.radars[&1].position, second.ships[0].position);
    assert_eq!(second.radars[&1].messages, [42]);
    assert_eq!(second.projectiles[0].position.y, 4.25);
    assert_eq!(
        second.debug_draws[2].kind,
        DebugDrawKind::RelativeText("v9".into())
    );
    check_current_writer(replay, V9, 9)
}

fn check_current_writer(mut replay: Replay, fixture: &[u8], fixture_version: u32) -> Result<()> {
    if fixture_version < 12 {
        assert!(replay.frames.iter().all(|f| f.explosions.is_empty()));
    }
    if fixture_version < 11 {
        assert!(replay.header.bot_names.is_empty());
    }
    if fixture_version < 10 {
        assert_eq!(replay.header.match_seed, None);
    }
    let original = zstd::decode_all(fixture)?;
    assert_eq!(rmp_serde::from_slice::<u32>(&original)?, fixture_version);

    let mut bytes = Vec::new();
    let mut writer = ReplayStreamWriter::new(&mut bytes, &replay.header)?;
    for frame in &replay.frames {
        writer.append(frame)?;
    }
    writer.finish()?;
    let upgraded = replay::upgrade_stream(fixture)?;
    if fixture_version == STREAM_VERSION {
        assert!(upgraded.is_none());
    } else {
        assert_eq!(upgraded.as_deref(), Some(bytes.as_slice()));
    }
    let packed = zstd::decode_all(&bytes[..])?;
    let version: u32 = rmp_serde::from_slice(&packed)?;
    assert_eq!(version, STREAM_VERSION);
    if fixture_version == STREAM_VERSION {
        assert_eq!(packed, original);
    }
    if fixture_version == 8 {
        replay.frames[1].projectiles[0].radius = f64::from(0.1_f32);
    }
    assert_eq!(Replay::read_stream(&bytes[..])?, replay);
    Ok(())
}

#[test]
fn archived_streams_provide_match_snapshots() -> Result<()> {
    for recording in [V7, V8, V9] {
        let mut snapshots = Vec::new();
        let header = visit_stream_frames(recording, |frame| {
            let health: Vec<_> = frame
                .ships
                .iter()
                .map(|ship| (ship.team.0, ship.health))
                .collect();
            snapshots.push((frame.tick, health));
        })?;
        assert_eq!(header.tick_hz.get(), 100);
        assert_eq!(snapshots.len(), if recording == V9 { 3 } else { 2 });
        for (index, (tick, health)) in snapshots.iter().enumerate() {
            assert_eq!(*tick, index as u64);
            assert_eq!(health, &[(1, 100), (2, 100)]);
        }
    }
    Ok(())
}

#[test]
fn archived_recordings_require_an_intact_stream() {
    for recording in [V7, V8, V9, V10, V11, V12, V13, V14] {
        assert!(replay::upgrade_stream(&recording[..recording.len() - 1]).is_err());
        assert!(replay::upgrade_stream([recording, recording].concat().as_slice()).is_err());
        assert!(Replay::read_stream(&recording[..recording.len() - 1]).is_err());
        assert!(Replay::read_stream([recording, recording].concat().as_slice()).is_err());
    }
}

#[test]
fn unsupported_versions_are_rejected_before_visiting_frames() -> Result<()> {
    for version in [6, STREAM_VERSION + 1] {
        let bytes = zstd::encode_all(rmp_serde::to_vec(&version)?.as_slice(), 2)?;
        assert!(replay::upgrade_stream(&bytes[..]).is_err());
        let error = visit_stream_frames(&bytes[..], |_| panic!("unexpected frame")).unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("unsupported replay stream version {version}")
        );
    }
    Ok(())
}
