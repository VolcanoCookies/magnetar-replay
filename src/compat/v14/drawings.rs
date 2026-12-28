use super::{DebugDraw, DebugDrawKind, Vec2};
use serde::de::{self, Deserialize, Deserializer, Visitor};

const CIRCLE: u8 = 0;
const LINE: u8 = 1;
const TEXT: u8 = 2;
const RELATIVE_TEXT: u8 = 3;
// Kind, craft ID, position, duration and color. The kind determines the tail.
#[cfg(not(target_arch = "wasm32"))]
const HEADER: usize = 1 + 8 + 2 * 4 + 4 + 4;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct Encoded<'a>(&'a [u8]);

#[cfg(not(target_arch = "wasm32"))]
impl serde::Serialize for Encoded<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.0)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn encode<'a>(
    draws: &[DebugDraw],
    bytes: &'a mut Vec<u8>,
) -> anyhow::Result<Encoded<'a>> {
    bytes.clear();
    bytes.reserve(draws.len() * HEADER);
    for draw in draws {
        let mut header = [0; HEADER];
        header[0] = match draw.kind {
            DebugDrawKind::Circle => CIRCLE,
            DebugDrawKind::Line(_) => LINE,
            DebugDrawKind::Text(_) => TEXT,
            DebugDrawKind::RelativeText(_) => RELATIVE_TEXT,
        };
        header[1..9].copy_from_slice(&draw.ship.to_le_bytes());
        header[9..13].copy_from_slice(&(draw.x as f32).to_le_bytes());
        header[13..17].copy_from_slice(&(draw.y as f32).to_le_bytes());
        header[17..21].copy_from_slice(&draw.duration.to_le_bytes());
        header[21..25].copy_from_slice(&draw.color.to_le_bytes());
        bytes.extend_from_slice(&header);
        match &draw.kind {
            DebugDrawKind::Circle => {}
            DebugDrawKind::Line(end) => {
                bytes.extend_from_slice(&(end.x as f32).to_le_bytes());
                bytes.extend_from_slice(&(end.y as f32).to_le_bytes());
            }
            DebugDrawKind::Text(text) | DebugDrawKind::RelativeText(text) => {
                bytes.extend_from_slice(&u32::try_from(text.len())?.to_le_bytes());
                bytes.extend_from_slice(text.as_bytes());
            }
        }
    }
    anyhow::ensure!(
        u32::try_from(bytes.len()).is_ok(),
        "drawing block exceeds MessagePack binary size"
    );
    Ok(Encoded(bytes))
}

pub(crate) struct Decoded(pub(super) Vec<DebugDraw>);

impl<'de> Deserialize<'de> for Decoded {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Block;
        impl Visitor<'_> for Block {
            type Value = Decoded;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a binary drawing block")
            }

            fn visit_bytes<E: de::Error>(self, bytes: &[u8]) -> Result<Decoded, E> {
                decode(bytes).map(Decoded).map_err(E::custom)
            }
        }
        deserializer.deserialize_bytes(Block)
    }
}

fn decode(mut bytes: &[u8]) -> Result<Vec<DebugDraw>, &'static str> {
    fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], &'static str> {
        let (head, rest) = bytes.split_first_chunk().ok_or("truncated drawing")?;
        *bytes = rest;
        Ok(*head)
    }
    fn coordinate(bytes: &mut &[u8]) -> Result<f64, &'static str> {
        Ok(f32::from_le_bytes(take(bytes)?) as f64)
    }

    let mut draws = Vec::new();
    while !bytes.is_empty() {
        let [tag] = take(&mut bytes)?;
        let ship = u64::from_le_bytes(take(&mut bytes)?);
        let x = coordinate(&mut bytes)?;
        let y = coordinate(&mut bytes)?;
        let duration = u32::from_le_bytes(take(&mut bytes)?);
        let color = u32::from_le_bytes(take(&mut bytes)?);
        let kind = match tag {
            CIRCLE => DebugDrawKind::Circle,
            LINE => DebugDrawKind::Line(Vec2 {
                x: coordinate(&mut bytes)?,
                y: coordinate(&mut bytes)?,
            }),
            TEXT | RELATIVE_TEXT => {
                let len = u32::from_le_bytes(take(&mut bytes)?) as usize;
                let label = bytes.split_off(..len).ok_or("truncated drawing text")?;
                let text = std::str::from_utf8(label)
                    .map_err(|_| "invalid drawing text")?
                    .to_owned();
                if tag == TEXT {
                    DebugDrawKind::Text(text)
                } else {
                    DebugDrawKind::RelativeText(text)
                }
            }
            _ => return Err("unknown drawing kind"),
        };
        draws.push(DebugDraw {
            ship,
            x,
            y,
            duration,
            color,
            kind,
        });
    }
    Ok(draws)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_tags_lengths_text_and_incomplete_records() {
        let mut bytes = vec![0; HEADER];
        bytes[0] = 4;
        assert!(decode(&bytes).is_err());
        bytes[0] = TEXT;
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&bytes).is_err());
        bytes.truncate(HEADER);
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.push(0xff);
        assert!(decode(&bytes).is_err());
        for kind in [
            DebugDrawKind::Circle,
            DebugDrawKind::Line(Vec2 { x: 1.0, y: 1.0 }),
            DebugDrawKind::Text("sample".into()),
            DebugDrawKind::RelativeText("sample".into()),
        ] {
            let draw = DebugDraw {
                ship: u64::MAX,
                x: 1.25,
                y: -4.0,
                duration: u32::MAX,
                color: u32::MAX,
                kind,
            };
            let encoded = encode(std::slice::from_ref(&draw), &mut bytes).unwrap().0;
            assert_eq!(decode(encoded).unwrap(), [draw]);
            for end in 1..encoded.len() {
                assert!(decode(&encoded[..end]).is_err());
            }
        }
        encode(&[], &mut bytes).unwrap();
        assert!(bytes.is_empty());
    }
}
