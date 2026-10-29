//! Rivers: reading the rivers file (its format is described in scripts/map/export.ts) and building each river into a
//! strip two vertices wide, as the borders are, whose width the river shader sets from its stroke weight.

use std::collections::BTreeMap;

use crate::build::{Mesh, strip};

/// "RIV1" read as a little-endian i32.
const MAGIC: i32 = 0x3156_4952;

#[derive(Debug, Clone, PartialEq)]
pub struct River {
    /// Natural Earth's stroke weight, about 0.15 to 2, growing downstream.
    pub weight: f32,
    /// Points in map pixels.
    pub points: Vec<[f32; 2]>,
}

pub fn parse_rivers(bytes: &[u8]) -> Result<Vec<River>, String> {
    let mut words = bytes.as_chunks::<4>().0.iter().map(|w| i32::from_le_bytes(*w));
    let mut next = || words.next().ok_or_else(|| "the rivers file ends early".to_string());
    if next()? != MAGIC {
        return Err("not a rivers file".into());
    }
    let per_pixel = next()? as f32;
    let count = usize::try_from(next()?).map_err(|_| "a negative count in the rivers file")?;
    let mut rivers = Vec::with_capacity(count);
    for _ in 0..count {
        let weight = next()? as f32 / 1000.0;
        let n = usize::try_from(next()?).map_err(|_| "a negative count in the rivers file")?;
        let (mut x, mut y) = (0i32, 0i32);
        let mut points = Vec::with_capacity(n);
        for _ in 0..n {
            x += next()?;
            y += next()?;
            points.push([x as f32 / per_pixel, y as f32 / per_pixel]);
        }
        rivers.push(River { weight, points });
    }
    Ok(rivers)
}

/// Each tile's rivers as strips (custom per vertex: the push direction, the stroke weight, 0), keyed by the tile of
/// each river's first point, as `build` keys lines.
pub fn build_rivers(rivers: &[River], map_width: f32, tile_size: f32) -> Vec<(usize, Mesh)> {
    let columns = (map_width / tile_size).ceil() as usize;
    let mut tiles: BTreeMap<usize, Mesh> = BTreeMap::new();
    for river in rivers {
        let Some(first) = river.points.first() else { continue };
        let column = ((first[0] / tile_size).floor().max(0.0) as usize).min(columns - 1);
        let row = (first[1] / tile_size).floor().max(0.0) as usize;
        strip(tiles.entry(row * columns + column).or_default(), &river.points, false, river.weight, 0.0);
    }
    tiles.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(rivers: &[(i32, &[[i32; 2]])]) -> Vec<u8> {
        let mut words = vec![MAGIC, 4, rivers.len() as i32];
        for (weight, points) in rivers {
            words.extend([*weight, points.len() as i32]);
            let mut last = [0, 0];
            for p in *points {
                words.extend([p[0] - last[0], p[1] - last[1]]);
                last = *p;
            }
        }
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn rivers_become_strips_with_their_weight() {
        let bytes = file(&[(500, &[[40, 40], [80, 40], [80, 120]]), (1500, &[[4000, 8], [4100, 8]])]);
        let rivers = parse_rivers(&bytes).unwrap();
        assert_eq!(rivers[0], River { weight: 0.5, points: vec![[10.0, 10.0], [20.0, 10.0], [20.0, 30.0]] });
        assert_eq!(rivers[1].points, vec![[1000.0, 2.0], [1025.0, 2.0]]);

        let tiles = build_rivers(&rivers, 2048.0, 512.0);
        assert_eq!(tiles.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1]);
        let mesh = &tiles[0].1;
        // A pair of vertices per point, two triangles per stretch between points.
        assert_eq!(mesh.positions.len(), 6);
        assert_eq!(mesh.indices.len(), 12);
        // Each pair is pushed apart across the river, and carries its weight.
        for pair in mesh.custom.chunks(8) {
            assert_eq!((pair[0], pair[1]), (-pair[4], -pair[5]));
            assert_eq!((pair[2], pair[6]), (0.5, 0.5));
        }
        // On the straight first stretch (east), the push is north-south.
        assert_eq!((mesh.custom[0], mesh.custom[1].abs()), (0.0, 1.0));
        assert!(parse_rivers(&bytes[..bytes.len() - 4]).is_err());
    }
}
