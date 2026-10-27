//! Reading a shapes file: little-endian i32s throughout (the format is described in scripts/map/export.ts).

/// "PSH1" read as a little-endian i32.
const MAGIC: i32 = 0x3148_5350;

/// A county or lake: polygons, each a list of rings (the outer ring first, then holes), each a list of arcs
/// (`!i` for arc `i` reversed).
pub type Shape = Vec<Vec<Vec<i32>>>;

#[derive(Debug, Default)]
pub struct Shapes {
    /// Each arc's points in map pixels. Neighbors share an arc, so their borders match exactly.
    pub arcs: Vec<Vec<[f32; 2]>>,
    /// County n at n - 1.
    pub counties: Vec<Shape>,
    pub lakes: Vec<Shape>,
}

impl Shapes {
    /// A ring's points, closed (the last point repeats the first).
    pub fn ring(&self, refs: &[i32], out: &mut Vec<[f32; 2]>) {
        out.clear();
        for &r in refs {
            let (arc, reversed) = if r >= 0 { (r as usize, false) } else { (!r as usize, true) };
            let points = &self.arcs[arc];
            // Consecutive arcs share their joining point.
            let skip = usize::from(!out.is_empty());
            if reversed {
                out.extend(points.iter().rev().skip(skip));
            } else {
                out.extend(points.iter().skip(skip));
            }
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl Reader<'_> {
    fn next(&mut self) -> Result<i32, String> {
        let (word, rest) = self.bytes.split_first_chunk::<4>().ok_or("the shapes file ends early")?;
        self.bytes = rest;
        Ok(i32::from_le_bytes(*word))
    }

    fn count(&mut self) -> Result<usize, String> {
        usize::try_from(self.next()?).map_err(|_| "a negative count in the shapes file".to_string())
    }
}

pub fn parse(bytes: &[u8]) -> Result<Shapes, String> {
    let mut r = Reader { bytes };
    if r.next()? != MAGIC {
        return Err("not a shapes file".into());
    }
    let per_pixel = r.next()? as f32;
    let (county_count, lake_count, arc_count) = (r.count()?, r.count()?, r.count()?);
    let mut shapes = Shapes { arcs: Vec::with_capacity(arc_count), ..Default::default() };
    for _ in 0..arc_count {
        let n = r.count()?;
        let (mut x, mut y) = (0i32, 0i32);
        let mut arc = Vec::with_capacity(n);
        for _ in 0..n {
            x += r.next()?;
            y += r.next()?;
            arc.push([x as f32 / per_pixel, y as f32 / per_pixel]);
        }
        shapes.arcs.push(arc);
    }
    for i in 0..county_count + lake_count {
        let mut shape = Vec::new();
        for _ in 0..r.count()? {
            let mut polygon = Vec::new();
            for _ in 0..r.count()? {
                let mut ring = Vec::new();
                for _ in 0..r.count()? {
                    let a = r.next()?;
                    if (if a >= 0 { a } else { !a }) as usize >= arc_count {
                        return Err(format!("shape {i} refers to arc {a} of {arc_count}"));
                    }
                    ring.push(a);
                }
                polygon.push(ring);
            }
            shape.push(polygon);
        }
        if i < county_count { shapes.counties.push(shape) } else { shapes.lakes.push(shape) }
    }
    if !r.bytes.is_empty() {
        return Err(format!("{} bytes left over in the shapes file", r.bytes.len()));
    }
    Ok(shapes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A shapes file as export.ts writes it, from arcs in whole pixels and shapes.
    pub(crate) fn file(arcs: &[&[[i32; 2]]], counties: &[Shape], lakes: &[Shape]) -> Vec<u8> {
        let per_pixel = 16;
        let mut words = vec![MAGIC, per_pixel, counties.len() as i32, lakes.len() as i32, arcs.len() as i32];
        for arc in arcs {
            words.push(arc.len() as i32);
            let mut last = [0, 0];
            for p in *arc {
                words.extend([(p[0] - last[0]) * per_pixel, (p[1] - last[1]) * per_pixel]);
                last = *p;
            }
        }
        for shape in counties.iter().chain(lakes) {
            words.push(shape.len() as i32);
            for polygon in shape {
                words.push(polygon.len() as i32);
                for ring in polygon {
                    words.push(ring.len() as i32);
                    words.extend(ring);
                }
            }
        }
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn reads_arcs_and_shapes_and_joins_rings() {
        // Two squares side by side sharing the arc x = 10.
        let bytes = file(
            &[&[[10, 0], [10, 10]], &[[10, 10], [0, 10], [0, 0], [10, 0]], &[[10, 0], [20, 0], [20, 10], [10, 10]]],
            &[vec![vec![vec![0, 1]]], vec![vec![vec![2, !0]]]],
            &[],
        );
        let shapes = parse(&bytes).unwrap();
        assert_eq!(shapes.arcs[0], vec![[10.0, 0.0], [10.0, 10.0]]);
        let mut ring = Vec::new();
        shapes.ring(&shapes.counties[1][0][0], &mut ring);
        assert_eq!(ring, vec![[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0], [10.0, 0.0]]);
    }

    #[test]
    fn rejects_bad_files() {
        assert!(parse(b"nope").is_err());
        let mut bytes = file(&[&[[0, 0], [1, 1]]], &[vec![vec![vec![0]]]], &[]);
        bytes.truncate(bytes.len() - 4);
        assert!(parse(&bytes).is_err());
        assert!(parse(&file(&[&[[0, 0], [1, 1]]], &[vec![vec![vec![5]]]], &[])).is_err());
    }
}
