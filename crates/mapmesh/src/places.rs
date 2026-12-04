//! Reader for `godot/data/map/places.bin` (after zstd), written by `scripts/places/build.ts`
//! (format in `scripts/places/format.ts`): each Italian county's small towns and villages of 1490.

/// Magic header bytes for the places binary format.
const MAGIC: &[u8; 4] = b"PLC1";
const VERSION: u32 = 2;

/// Place kinds (`scripts/places/format.ts`).
pub const PLACE_TOWN: u8 = 1;
pub const PLACE_VILLAGE: u8 = 2;

/// Sentinel for `Place::walls` when no 1490 wall evidence has been found (or not surveyed, e.g. villages).
pub const WALLS_UNKNOWN: u8 = 255;

/// Historical evidence bits (`scripts/places/format.ts`).
pub const EVIDENCE_BURINGH: u8 = 1;
pub const EVIDENCE_SEE: u8 = 2;
pub const EVIDENCE_HAND: u8 = 4;
pub const EVIDENCE_COMMUNE: u8 = 8;
pub const EVIDENCE_PLACED: u8 = 16;
pub const EVIDENCE_MOVED: u8 = 32;

/// A county header in `places.bin`: its county number, seat people in 1490, and slice of places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceCounty {
    pub number: u16,
    pub seat_pop: u32,
    pub first: u32,
    pub count: u32,
}

/// A town or village of 1490 in `places.bin`.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// Position in map pixels (Miller projection, matching `county_ids.rg8`).
    pub x: f32,
    pub y: f32,
    /// Population in 1490.
    pub pop: u32,
    /// County number (1-based, matching the county image).
    pub county: u16,
    /// `PLACE_TOWN` (1) or `PLACE_VILLAGE` (2).
    pub kind: u8,
    /// Bitmask of `EVIDENCE_*`.
    pub evidence: u8,
    /// Historical walls standing in 1490: 0 open, 1 simple circuit, 2 towers and gates, 3 rocca/citadel, or `WALLS_UNKNOWN` (255).
    pub walls: u8,
    /// Town name in its form of 1490 (empty for villages).
    pub name: String,
}

/// Decoded contents of `places.bin`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    pub counties: Vec<PlaceCounty>,
    pub places: Vec<Place>,
}

fn u16_le(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_le(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn f32_le(bytes: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Parses an uncompressed `places.bin` buffer.
pub fn parse_places(bytes: &[u8]) -> Result<Places, String> {
    if bytes.len() < 20 {
        return Err("places file too short".into());
    }
    if &bytes[0..4] != MAGIC {
        return Err("not a places file".into());
    }
    let version = u32_le(bytes, 4);
    if version != VERSION {
        return Err(format!("places file version {version}, expected {VERSION}"));
    }
    let county_count = u32_le(bytes, 8) as usize;
    let place_count = u32_le(bytes, 12) as usize;
    let names_len = u32_le(bytes, 16) as usize;
    let places_at =
        20usize.checked_add(county_count.checked_mul(16).ok_or("county count overflow")?).ok_or("overflow")?;
    let names_at =
        places_at.checked_add(place_count.checked_mul(24).ok_or("place count overflow")?).ok_or("overflow")?;
    let total = names_at.checked_add(names_len).ok_or("overflow")?;
    if bytes.len() < total {
        return Err(format!("places file truncated: {} < {total}", bytes.len()));
    }

    let mut counties = Vec::with_capacity(county_count);
    for k in 0..county_count {
        let at = 20 + 16 * k;
        counties.push(PlaceCounty {
            number: u16_le(bytes, at),
            seat_pop: u32_le(bytes, at + 4),
            first: u32_le(bytes, at + 8),
            count: u32_le(bytes, at + 12),
        });
    }

    let mut places = Vec::with_capacity(place_count);
    for i in 0..place_count {
        let at = places_at + 24 * i;
        let name_off = u32_le(bytes, at + 16) as usize;
        let name_len = u16_le(bytes, at + 20) as usize;
        let start = names_at.checked_add(name_off).ok_or("name offset overflow")?;
        let end = start.checked_add(name_len).ok_or("name end overflow")?;
        if end > total {
            return Err("place name out of bounds".into());
        }
        let name = std::str::from_utf8(&bytes[start..end]).map_err(|e| format!("invalid UTF-8 name: {e}"))?.to_string();
        places.push(Place {
            x: f32_le(bytes, at),
            y: f32_le(bytes, at + 4),
            pop: u32_le(bytes, at + 8),
            county: u16_le(bytes, at + 12),
            kind: bytes[at + 14],
            evidence: bytes[at + 15],
            walls: bytes[at + 22],
            name,
        });
    }

    Ok(Places { counties, places })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_test(counties: &[PlaceCounty], places: &[Place]) -> Vec<u8> {
        let mut names = Vec::new();
        let mut buf = Vec::new();
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&VERSION.to_le_bytes());
        buf.extend_from_slice(&(counties.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(places.len() as u32).to_le_bytes());
        let names_len_at = buf.len();
        buf.extend_from_slice(&0u32.to_le_bytes());
        for c in counties {
            buf.extend_from_slice(&c.number.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&c.seat_pop.to_le_bytes());
            buf.extend_from_slice(&c.first.to_le_bytes());
            buf.extend_from_slice(&c.count.to_le_bytes());
        }
        for p in places {
            let off = names.len() as u32;
            let raw = p.name.as_bytes();
            names.extend_from_slice(raw);
            buf.extend_from_slice(&p.x.to_le_bytes());
            buf.extend_from_slice(&p.y.to_le_bytes());
            buf.extend_from_slice(&p.pop.to_le_bytes());
            buf.extend_from_slice(&p.county.to_le_bytes());
            buf.push(p.kind);
            buf.push(p.evidence);
            buf.extend_from_slice(&off.to_le_bytes());
            buf.extend_from_slice(&(raw.len() as u16).to_le_bytes());
            buf.push(p.walls);
            buf.push(0);
        }
        buf[names_len_at..names_len_at + 4].copy_from_slice(&(names.len() as u32).to_le_bytes());
        buf.extend_from_slice(&names);
        buf
    }

    #[test]
    fn parses_valid_places_roundtrip() {
        let counties = vec![PlaceCounty { number: 3707, seat_pop: 20_000, first: 0, count: 2 }];
        let places = vec![
            Place {
                x: 4349.21,
                y: 1554.87,
                pop: 3500,
                county: 3707,
                kind: PLACE_TOWN,
                evidence: EVIDENCE_HAND | EVIDENCE_COMMUNE,
                walls: 2,
                name: "Colle di Val d'Elsa".into(),
            },
            Place {
                x: 4350.0,
                y: 1555.0,
                pop: 300,
                county: 3707,
                kind: PLACE_VILLAGE,
                evidence: 0,
                walls: WALLS_UNKNOWN,
                name: String::new(),
            },
        ];
        let encoded = encode_test(&counties, &places);
        let decoded = parse_places(&encoded).expect("valid places");
        assert_eq!(decoded.counties, counties);
        assert_eq!(decoded.places, places);
    }

    #[test]
    fn rejects_bad_magic_and_truncated_input() {
        assert!(parse_places(b"NOPE").is_err());
        assert!(parse_places(b"PLC1\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00").is_err());
    }

    #[test]
    fn parses_real_places_bin_zst() {
        use std::io::Read;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/data/map/places.bin.zst");
        let file = std::fs::File::open(&path).expect("places.bin.zst exists");
        let mut raw = Vec::new();
        ruzstd::decoding::StreamingDecoder::new(file).expect("valid zstd").read_to_end(&mut raw).expect("decompress");
        let decoded = parse_places(&raw).expect("parse real places.bin");
        let towns: Vec<&Place> = decoded.places.iter().filter(|p| p.kind == PLACE_TOWN).collect();
        assert_eq!(decoded.counties.len(), 167);
        assert_eq!(towns.len(), 459);
        assert!(towns.iter().all(|t| !t.name.is_empty() && t.pop >= 1000));
        assert!(towns.iter().all(|t| t.walls <= 3 || t.walls == WALLS_UNKNOWN));
        assert!(towns.iter().filter(|t| t.walls <= 3).count() > 200);
        assert!(towns.iter().any(|t| t.name == "Montepulciano"));
        assert!(towns.iter().any(|t| t.name == "San Gimignano"));
    }
}
