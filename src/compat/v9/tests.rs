use super::*;
use crate::{Replay, ReplayStreamWriter};
use anyhow::Result;

fn sample() -> crate::Frame {
    Replay::read_stream(include_bytes!("../../../tests/fixtures/v8.msgpack.zst").as_slice())
        .unwrap()
        .frames
        .pop()
        .unwrap()
}

#[test]
fn motion_rounds_independently_across_reordering_and_destruction() -> Result<()> {
    let mut frame = sample();
    let mut encoder = History::default();
    let mut decoder = History::default();
    for tick in 0..2048 {
        frame.tick = tick;
        frame.ships.reverse();
        let s = frame.ships.iter_mut().find(|s| s.id == 1).unwrap();
        s.position.x = (tick as f64 * 0.1).sin() * 1000.0;
        s.velocity.y = 1.0 / (tick + 1) as f64;
        s.heading = if tick % 2 == 0 { -0.0 } else { 1.0e-20 };
        frame.radars.get_mut(&1).unwrap().position = s.position;
        frame.projectiles[0].position.y = s.position.x;
        if tick == 2047 {
            frame.destroyed.push(frame.ships.remove(0));
        }

        // A frame without prediction is the reference at recording precision.
        let expected = Frame::try_from(PackedFrame::from(&frame))?;
        let packed = encoder.encode(&frame);
        let decoded = decoder.decode(packed)?;
        assert_eq!(
            rmp_serde::to_vec(&decoded)?,
            rmp_serde::to_vec(&expected)?,
            "tick {tick}"
        );
    }
    Ok(())
}

#[test]
fn radar_shares_only_matching_encoded_coordinates() -> Result<()> {
    let mut frame = sample();
    let mut encoder = History::default();
    let mut decoder = History::default();
    let mut radar = frame.radars.remove(&1).unwrap();
    decoder.decode(encoder.encode(&frame))?;
    frame.tick += 1;
    radar.messages = vec![u64::MAX, 0, 42];
    frame.radars.insert(1, radar);
    let first = encoder.encode(&frame);
    // Craft position is a zero delta while its first radar position is absolute.
    assert!(first.radars[&1].position.is_some());
    decoder.decode(first)?;
    frame.tick += 1;
    let second = encoder.encode(&frame);
    assert!(second.radars[&1].position.is_none());
    let restored = decoder.decode(second)?;
    assert_eq!(restored.radars, frame.radars);
    Ok(())
}

#[test]
fn malformed_deltas_and_radar_payloads_fail() {
    let frame = sample();
    let mut bad = PackedFrame::from(&frame);
    bad.absolute.push(0);
    assert!(History::default().decode(bad).is_err());
    let mut bad = PackedFrame::from(&frame);
    bad.ships.clear();
    bad.radars.get_mut(&1).unwrap().position = None;
    assert!(History::default().decode(bad).is_err());
    let mut bad = PackedFrame::from(&frame);
    bad.radars
        .get_mut(&1)
        .unwrap()
        .scan
        .as_mut()
        .unwrap()
        .contacts[0]
        .0 = 16;
    assert!(History::default().decode(bad).is_err());
    let mut bad = PackedFrame::from(&frame);
    bad.radars.get_mut(&1).unwrap().beam = None;
    assert!(History::default().decode(bad).is_err());
}

#[test]
fn header_encloses_rounded_vertices_and_rejects_radius_underflow() -> Result<()> {
    let mut header =
        Replay::read_stream(include_bytes!("../../../tests/fixtures/v8.msgpack.zst").as_slice())?
            .header;
    let a = &mut header.asteroids[0];
    a.radius = 1.0;
    a.bounding_radius = 2.0_f64.sqrt();
    a.outline = vec![
        Vec2 { x: 1.0, y: 1.0 },
        Vec2 { x: -1.0, y: 0.0 },
        Vec2 { x: 0.0, y: -1.0 },
    ];
    let mut bytes = Vec::new();
    let mut writer = ReplayStreamWriter::new(&mut bytes, &header)?;
    let mut frame = sample();
    frame.tick = 0;
    writer.append(&frame)?;
    writer.finish()?;
    let replay = Replay::read_stream(&bytes[..])?;
    assert!(replay.header.asteroids[0].bounding_radius >= 2.0_f64.sqrt());
    header.play_area.as_mut().unwrap().radius = f64::MIN_POSITIVE;
    assert!(ReplayStreamWriter::new(Vec::new(), &header).is_err());
    Ok(())
}
