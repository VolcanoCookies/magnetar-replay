use anyhow::{Context, Result, bail, ensure};

use super::*;

const IDLE: u8 = 0;
const JAM: u8 = 1;
const SEND: u8 = 2;
const SCAN: u8 = 3;

const KINDS: [ContactKind; 4] = [
    ContactKind::Ship,
    ContactKind::Missile,
    ContactKind::Jammer,
    ContactKind::Asteroid,
];
const BANDS: [SignalBand; 4] = [
    SignalBand::Faint,
    SignalBand::Fair,
    SignalBand::Strong,
    SignalBand::Clear,
];

fn pack(contact: &RadarContact) -> (u8, f32) {
    let kind = KINDS.iter().position(|k| *k == contact.kind).unwrap();
    let quality = BANDS.iter().position(|b| *b == contact.quality).unwrap();
    ((kind * 4 + quality) as u8, contact.distance as f32)
}

fn unpack((tag, distance): (u8, f32)) -> Result<RadarContact> {
    ensure!(tag < 16, "invalid radar contact tag {tag}");
    Ok(RadarContact {
        kind: KINDS[usize::from(tag / 4)],
        quality: BANDS[usize::from(tag % 4)],
        distance: distance.into(),
    })
}

impl From<RadarBeam> for PackedBeam {
    fn from(b: RadarBeam) -> Self {
        Self {
            angle: b.angle as f32,
            width: b.width as f32,
            range: b.range as f32,
        }
    }
}

impl From<PackedBeam> for RadarBeam {
    fn from(b: PackedBeam) -> Self {
        Self {
            angle: b.angle.into(),
            width: b.width.into(),
            range: b.range.into(),
        }
    }
}

impl From<&Radar> for PackedRadar {
    fn from(r: &Radar) -> Self {
        let (mode, beam, scan) = match &r.reading {
            RadarReading::Idle => (IDLE, None, None),
            RadarReading::Jam(b) => (JAM, Some((*b).into()), None),
            RadarReading::Send(b) => (SEND, Some((*b).into()), None),
            RadarReading::Scan {
                beam,
                interference,
                contacts,
            } => (
                SCAN,
                Some((*beam).into()),
                Some(PackedScan {
                    interference: *interference as f32,
                    contacts: contacts.iter().map(pack).collect(),
                }),
            ),
        };
        Self {
            position: Some(r.position.into()),
            mode,
            beam,
            scan,
            messages: r.messages.clone(),
        }
    }
}

impl TryFrom<PackedRadar> for Radar {
    type Error = anyhow::Error;
    fn try_from(r: PackedRadar) -> Result<Self> {
        let reading = match (r.mode, r.beam, r.scan) {
            (IDLE, None, None) => RadarReading::Idle,
            (JAM, Some(b), None) => RadarReading::Jam(b.into()),
            (SEND, Some(b), None) => RadarReading::Send(b.into()),
            (SCAN, Some(b), Some(scan)) => RadarReading::Scan {
                beam: b.into(),
                interference: scan.interference.into(),
                contacts: scan
                    .contacts
                    .into_iter()
                    .map(unpack)
                    .collect::<Result<_>>()?,
            },
            _ => bail!("invalid replay radar mode or payload"),
        };
        Ok(Self {
            position: r
                .position
                .context("missing craft for shared radar position")?
                .into(),
            reading,
            messages: r.messages,
        })
    }
}
