use std::io::{BufReader, Read};
#[cfg(not(target_arch = "wasm32"))]
use std::io::{BufWriter, IntoInnerError, Write};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, de::DeserializeOwned};

use crate::compat::{current, v7, v8, v9, v10, v11, v12, v13};
use crate::{Frame, Replay, ReplayHeader};

/// Format emitted by the writer and advertised by the browser viewer.
pub const STREAM_VERSION: u32 = current::VERSION;
#[cfg(not(target_arch = "wasm32"))]
const COMPRESSION_LEVEL: i32 = 2;

/// Optional metadata providers for one recording, keyed by destination version.
#[derive(Default)]
pub struct UpgradeHooks<'a> {
    pub v11: Option<&'a dyn v11::Hooks>,
}

impl Replay {
    pub fn read_stream(source: impl Read) -> Result<Self> {
        let mut frames = Vec::new();
        let header = visit_stream_frames(source, |frame| frames.push(frame))?;
        Ok(Self { header, frames })
    }
}

/// Visit each frame in order. A later read failure can still invalidate the stream.
pub fn visit_stream_frames(
    source: impl Read,
    mut visit: impl FnMut(Frame),
) -> Result<ReplayHeader> {
    let (header, ()) = read_stream(
        source,
        &UpgradeHooks::default(),
        |_, _| Ok(()),
        |_, frame| {
            visit(frame);
            Ok(())
        },
    )?;
    Ok(header)
}

/// Stream older recordings through the current writer. Current recordings are
/// validated but left untouched. Never return partial output on a late read error.
#[cfg(not(target_arch = "wasm32"))]
pub fn upgrade_stream(source: impl Read) -> Result<Option<Vec<u8>>> {
    upgrade_stream_with(source, &UpgradeHooks::default())
}

/// Like [`upgrade_stream`], with metadata requested by the migrations traversed.
#[cfg(not(target_arch = "wasm32"))]
pub fn upgrade_stream_with(source: impl Read, hooks: &UpgradeHooks<'_>) -> Result<Option<Vec<u8>>> {
    let (_, writer) = read_stream(
        source,
        hooks,
        |version, header| {
            if version == STREAM_VERSION {
                return Ok(None);
            }
            ReplayStreamWriter::new(Vec::new(), header).map(Some)
        },
        |writer, frame| {
            if let Some(writer) = writer {
                writer.append(&frame)?;
            }
            Ok(())
        },
    )?;
    writer.map(ReplayStreamWriter::finish_into).transpose()
}

fn read_stream<S>(
    source: impl Read,
    hooks: &UpgradeHooks<'_>,
    start: impl FnOnce(u32, &ReplayHeader) -> Result<S>,
    visit: impl FnMut(&mut S, Frame) -> Result<()>,
) -> Result<(ReplayHeader, S)> {
    let source = BufReader::new(source);
    #[cfg(not(target_arch = "wasm32"))]
    let decoder = zstd::stream::read::Decoder::with_buffer(source)?.single_frame();
    #[cfg(target_arch = "wasm32")]
    let decoder = ruzstd::decoding::StreamingDecoder::new(source)?;
    let mut reader = rmp_serde::Deserializer::new(BufReader::new(decoder));

    let version = u32::deserialize(&mut reader).context("read replay stream version")?;
    let start = |header: &ReplayHeader| start(version, header);
    let upgrade_v10 = |game| v11::ReplayHeader::upgrade(game, hooks.v11);
    let upgrade_v11 = |frame: v11::Frame| v13::upgrade_frame(frame.into());
    let result = match version {
        STREAM_VERSION => {
            let mut history = current::History::default();
            read_body::<current::PackedHeader, current::PackedFrame, _>(
                &mut reader,
                |header| Ok(header.into()),
                start,
                visit,
                |frame| history.decode(frame),
            )?
        }
        v13::VERSION => {
            let mut history = v13::History::default();
            read_body::<v13::PackedHeader, v13::PackedFrame, _>(
                &mut reader,
                |header| Ok(header.into()),
                start,
                visit,
                |frame| history.decode(frame),
            )?
        }
        v12::VERSION => {
            let mut history = v12::History::default();
            read_body::<v12::PackedHeader, v12::PackedFrame, _>(
                &mut reader,
                |header| Ok(header.into()),
                start,
                visit,
                |frame| history.decode(frame).map(v13::upgrade_frame),
            )?
        }
        v11::VERSION => {
            let mut history = v11::History::default();
            read_body::<v11::PackedHeader, v11::PackedFrame, _>(
                &mut reader,
                |header| Ok(header.into()),
                start,
                visit,
                |frame| history.decode(frame).map(upgrade_v11),
            )?
        }
        v10::VERSION => {
            let mut history = v10::History::default();
            read_body::<v10::PackedHeader, v10::PackedFrame, _>(
                &mut reader,
                |header| upgrade_v10(header.into()),
                start,
                visit,
                |frame| history.decode(frame).map(upgrade_v11),
            )?
        }
        v9::VERSION => {
            let mut history = v9::History::default();
            read_body::<v9::PackedHeader, v9::PackedFrame, _>(
                &mut reader,
                |header| upgrade_v10(header.into()),
                start,
                visit,
                |frame| history.decode(frame).map(upgrade_v11),
            )?
        }
        v8::VERSION => read_body::<v8::ReplayHeader, v8::Frame, _>(
            &mut reader,
            |header| upgrade_v10(header.into()),
            start,
            visit,
            |frame| Ok(upgrade_v11(frame)),
        )?,
        v7::VERSION => read_body::<v7::ReplayHeader, v7::Frame, _>(
            &mut reader,
            |header| upgrade_v10(header.into()),
            start,
            visit,
            |frame| Ok(upgrade_v11(frame.into())),
        )?,
        _ => anyhow::bail!("unsupported replay stream version {version}"),
    };

    // Finish the Zstandard frame so its checksum and source EOF can be checked.
    let mut decoder = reader.into_inner();
    ensure!(
        decoder.read(&mut [0])? == 0,
        "unexpected data after replay end marker"
    );
    #[cfg(not(target_arch = "wasm32"))]
    let mut source = decoder.into_inner().finish();
    #[cfg(target_arch = "wasm32")]
    let source = {
        let decoder = decoder.get_mut();
        if let Some(checksum) = decoder.decoder.get_checksum_from_data() {
            ensure!(
                decoder.decoder.get_calculated_checksum() == Some(checksum),
                "replay checksum mismatch"
            );
        }
        decoder.get_mut()
    };
    ensure!(
        source.read(&mut [0])? == 0,
        "unexpected data after replay stream"
    );
    Ok(result)
}

fn read_body<H, F, S>(
    reader: &mut rmp_serde::Deserializer<rmp_serde::decode::ReadReader<impl Read>>,
    decode_header: impl FnOnce(H) -> Result<ReplayHeader>,
    start: impl FnOnce(&ReplayHeader) -> Result<S>,
    mut visit: impl FnMut(&mut S, Frame) -> Result<()>,
    mut decode: impl FnMut(F) -> Result<Frame>,
) -> Result<(ReplayHeader, S)>
where
    H: DeserializeOwned,
    F: DeserializeOwned,
{
    let packed = H::deserialize(&mut *reader).context("read replay header")?;
    let header = decode_header(packed)?;
    validate_header(&header)?;
    let mut state = start(&header)?;
    let mut last_tick = None;
    while let Some(frame) =
        Option::<F>::deserialize(&mut *reader).context("read replay frame or end marker")?
    {
        let frame = decode(frame)?;
        check_tick(last_tick, frame.tick)?;
        last_tick = Some(frame.tick);
        visit(&mut state, frame)?;
    }
    ensure!(last_tick.is_some(), "replay has no frames");
    Ok((header, state))
}

fn check_tick(previous: Option<u64>, tick: u64) -> Result<()> {
    let expected = previous.map_or(Some(0), |tick| tick.checked_add(1));
    ensure!(
        expected == Some(tick),
        "replay frames must start at tick 0 and be contiguous (got tick {tick} after {previous:?})"
    );
    Ok(())
}

fn validate_header(header: &ReplayHeader) -> Result<()> {
    if let Some(area) = header.play_area {
        ensure!(
            area.center.x.is_finite()
                && area.center.y.is_finite()
                && area.radius.is_finite()
                && area.radius > 0.0,
            "invalid replay play area"
        );
    }
    for (index, asteroid) in header.asteroids.iter().enumerate() {
        ensure!(
            asteroid.position.x.is_finite()
                && asteroid.position.y.is_finite()
                && asteroid.radius > 0.0
                && asteroid.bounding_radius.is_finite()
                && asteroid.bounding_radius >= asteroid.radius
                && asteroid.outline.len() >= 3
                && asteroid
                    .outline
                    .iter()
                    .all(|point| { point.x.hypot(point.y) <= asteroid.bounding_radius }),
            "invalid replay asteroid at index {index}"
        );
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub struct ReplayStreamWriter<W: Write> {
    output: BufWriter<zstd::stream::write::Encoder<'static, W>>,
    last_tick: Option<u64>,
    history: current::History,
}

#[cfg(not(target_arch = "wasm32"))]
impl<W: Write> ReplayStreamWriter<W> {
    pub fn new(output: W, header: &ReplayHeader) -> Result<Self> {
        validate_header(header)?;
        let packed = current::PackedHeader::try_from(header)?;
        let mut encoder = zstd::stream::write::Encoder::new(output, COMPRESSION_LEVEL)?;
        encoder.include_checksum(true)?;
        let mut output = BufWriter::new(encoder);
        rmp_serde::encode::write(&mut output, &STREAM_VERSION)?;
        rmp_serde::encode::write(&mut output, &packed)?;
        Ok(Self {
            output,
            last_tick: None,
            history: current::History::default(),
        })
    }

    pub fn append(&mut self, frame: &Frame) -> Result<()> {
        check_tick(self.last_tick, frame.tick)?;
        rmp_serde::encode::write(&mut self.output, &self.history.encode(frame)?)?;
        self.last_tick = Some(frame.tick);
        Ok(())
    }

    /// Make buffered frames available to a stream reader without ending the replay.
    pub fn flush(&mut self) -> Result<()> {
        self.output.flush()?;
        Ok(())
    }

    pub fn finish(self) -> Result<()> {
        self.finish_into().map(drop)
    }

    fn finish_into(mut self) -> Result<W> {
        ensure!(self.last_tick.is_some(), "replay has no frames");
        rmp_serde::encode::write(&mut self.output, &Option::<Frame>::None)?;
        let encoder = self
            .output
            .into_inner()
            .map_err(IntoInnerError::into_error)?;
        let mut output = encoder.finish()?;
        output.flush()?;
        Ok(output)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn header() -> ReplayHeader {
        ReplayHeader {
            rules_version: 12,
            match_seed: Some(u128::MAX),
            bot_names: Default::default(),
            tick_hz: 20.try_into().unwrap(),
            asteroids: Vec::new(),
            play_area: None,
        }
    }

    fn empty_frame(tick: u64) -> Frame {
        Frame {
            tick,
            ships: Vec::new(),
            projectiles: Vec::new(),
            radars: Default::default(),
            diagnostics: Vec::new(),
            debug_draws: Vec::new(),
            destroyed: Vec::new(),
            explosions: Vec::new(),
        }
    }

    #[test]
    fn flushing_exposes_frames_before_finish() -> Result<()> {
        let mut writer = ReplayStreamWriter::new(Vec::new(), &header())?;
        for tick in 0..=2 {
            writer.append(&empty_frame(tick))?;
            writer.flush()?;
            let bytes = writer.output.get_ref().get_ref();
            let mut ticks = Vec::new();
            // A snapshot of the live stream ends before its end marker.
            assert!(visit_stream_frames(&bytes[..], |frame| ticks.push(frame.tick)).is_err());
            assert_eq!(ticks, (0..=tick).collect::<Vec<_>>());
        }
        let bytes = writer.finish_into()?;
        assert_eq!(Replay::read_stream(&bytes[..])?.frames.len(), 3);
        Ok(())
    }

    #[test]
    fn compressed_replay_requires_a_complete_stream() -> Result<()> {
        let header = header();
        let frame = empty_frame(0);
        let mut bytes = Vec::new();
        let mut writer = ReplayStreamWriter::new(&mut bytes, &header)?;
        writer.append(&frame)?;
        writer.finish()?;

        let decoded = Replay::read_stream(&bytes[..])?;
        assert_eq!(decoded.header, header);
        assert_eq!(decoded.frames, [frame]);
        assert!(Replay::read_stream(&bytes[..bytes.len() - 1]).is_err());

        let mut message_pack = zstd::stream::decode_all(&bytes[..])?;
        assert_eq!(
            message_pack,
            [
                14, 0x92, 0x92, // Version, header pair and game pair
                0x94, 12, 20, 0x90, 0xc0, // Header with no asteroids or play area
                0xc4, 16, // Seed as a 16-byte binary value
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff, 0xff, 0x80, // Empty bot names
                0x92, // World and drawing block
                0x92, 0x98, 0, 0x90, 0x90, 0x80, 0x90, 0x90, 0x90, 0x90, // Empty tick zero
                0x90, // No explosions
                0xc4, 0,    // Empty binary drawing block
                0xc0, // End marker
            ],
        );
        assert_eq!(message_pack.pop(), Some(0xc0));
        let without_end_marker = zstd::stream::encode_all(&message_pack[..], COMPRESSION_LEVEL)?;
        assert!(Replay::read_stream(&without_end_marker[..]).is_err());

        message_pack.extend([0xc0, 0xc0]);
        let extra_record = zstd::stream::encode_all(&message_pack[..], COMPRESSION_LEVEL)?;
        assert!(Replay::read_stream(&extra_record[..]).is_err());
        bytes.extend(zstd::stream::encode_all(&[][..], COMPRESSION_LEVEL)?);
        assert!(Replay::read_stream(&bytes[..]).is_err());
        Ok(())
    }

    #[test]
    fn streaming_reader_rejects_missing_and_out_of_order_frames() -> Result<()> {
        for ticks in [&[][..], &[1], &[0, 2], &[0, 0]] {
            let mut raw = Vec::new();
            rmp_serde::encode::write(&mut raw, &STREAM_VERSION)?;
            rmp_serde::encode::write(&mut raw, &current::PackedHeader::try_from(&header())?)?;
            for &tick in ticks {
                rmp_serde::encode::write(
                    &mut raw,
                    &current::History::default().encode(&empty_frame(tick))?,
                )?;
            }
            rmp_serde::encode::write(&mut raw, &Option::<Frame>::None)?;
            let bytes = zstd::stream::encode_all(&raw[..], COMPRESSION_LEVEL)?;
            let mut visited = Vec::new();
            let error =
                visit_stream_frames(&bytes[..], |frame| visited.push(frame.tick)).unwrap_err();
            assert!(error.to_string().starts_with("replay"));
            assert_eq!(
                visited.as_slice(),
                if ticks.first() == Some(&0) {
                    &[0][..]
                } else {
                    &[]
                }
            );
        }
        Ok(())
    }
}
