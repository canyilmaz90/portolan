//! Where the portolan chart writes its ports' names: as the charts did, each name starts at its port's coast and runs
//! straight inland, square to the shore; the greatest ports are named first, and a name that would cross another is
//! left out. Placed once per size of letters, so smaller ports come in as the camera comes down.

/// The coast field the map export writes (coast.r8): a byte a pixel, `zero` + `steps` x the signed distance to the
/// shore in pixels, positive on land.
pub struct CoastField {
    width: usize,
    height: usize,
    bytes: Vec<u8>,
    zero: f32,
    steps: f32,
}

/// A port to name: where it is (map pixels), how long its name is (in letter heights) and how much it matters.
#[derive(Debug, Clone, Copy)]
pub struct Port {
    pub at: [f32; 2],
    pub length: f32,
    pub weight: f32,
}

/// A placed name: the port (its index in the list given), the middle of the name and the way it reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PortName {
    pub port: usize,
    pub origin: [f32; 2],
    pub axis: [f32; 2],
    /// The name's length in map pixels.
    pub length: f32,
}

/// How far from the shore (pixels, either way) a port may lie and still be named.
const NEAR_SHORE: f32 = 3.0;

impl CoastField {
    pub fn new(bytes: Vec<u8>, width: usize, height: usize, zero: f32, steps: f32) -> Result<Self, String> {
        if bytes.len() != width * height {
            return Err(format!("{} bytes of coast, expected {}", bytes.len(), width * height));
        }
        Ok(Self { width, height, bytes, zero, steps })
    }

    /// The signed distance to the shore at a point (pixel centers at +0.5), bilinear; x wraps.
    pub fn distance(&self, x: f32, y: f32) -> f32 {
        let (fx, fy) = (x - 0.5, (y - 0.5).clamp(0.0, (self.height - 1) as f32));
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let at = |x: f32, y: f32| {
            let column = (x as i64).rem_euclid(self.width as i64) as usize;
            let row = (y as usize).min(self.height - 1);
            (self.bytes[row * self.width + column] as f32 - self.zero) / self.steps
        };
        let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1.0, y0) * tx;
        let bottom = at(x0, y0 + 1.0) * (1.0 - tx) + at(x0 + 1.0, y0 + 1.0) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// Names for as many `ports` as fit with letters `letters` map pixels high, the weightiest first.
    pub fn place(&self, ports: &[Port], letters: f32) -> Vec<PortName> {
        let mut order: Vec<usize> = (0..ports.len()).collect();
        order.sort_by(|&a, &b| ports[b].weight.total_cmp(&ports[a].weight).then(a.cmp(&b)));
        // Each name as a row of discs a letter wide, kept in a grid of cells to find its neighbours.
        let cell = 4.0 * letters;
        let mut grid: std::collections::HashMap<(i64, i64), Vec<[f32; 2]>> = std::collections::HashMap::new();
        let key = |p: [f32; 2]| ((p[0] / cell).floor() as i64, (p[1] / cell).floor() as i64);
        let mut out = Vec::new();
        for i in order {
            let port = ports[i];
            let [x, y] = port.at;
            let d = self.distance(x, y);
            if d.abs() > NEAR_SHORE {
                continue;
            }
            // Inland: up the field's slope.
            let e = 0.75;
            let g =
                [self.distance(x + e, y) - self.distance(x - e, y), self.distance(x, y + e) - self.distance(x, y - e)];
            let norm = (g[0] * g[0] + g[1] * g[1]).sqrt();
            if norm < 1e-3 {
                continue;
            }
            let inland = [g[0] / norm, g[1] / norm];
            let shore = [x - inland[0] * d, y - inland[1] * d];
            let length = port.length * letters;
            let start = [shore[0] + inland[0] * 0.4 * letters, shore[1] + inland[1] * 0.4 * letters];
            let end = [start[0] + inland[0] * length, start[1] + inland[1] * length];
            // The name stays on its land.
            if self.distance(end[0], end[1]) < 0.0
                || self.distance(0.5 * (start[0] + end[0]), 0.5 * (start[1] + end[1])) < 0.0
            {
                continue;
            }
            let discs: Vec<[f32; 2]> = (0..=(length / letters).ceil() as usize)
                .map(|k| {
                    let t = (k as f32 * letters).min(length);
                    [start[0] + inland[0] * t, start[1] + inland[1] * t]
                })
                .collect();
            let clash = discs.iter().any(|p| {
                let (cx, cy) = key(*p);
                (-1..=1).any(|dx| {
                    (-1..=1).any(|dy| {
                        grid.get(&(cx + dx, cy + dy)).is_some_and(|others| {
                            others
                                .iter()
                                .any(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) < (1.3 * letters).powi(2))
                        })
                    })
                })
            });
            if clash {
                continue;
            }
            for p in &discs {
                grid.entry(key(*p)).or_default().push(*p);
            }
            // Read left to right: a name whose inland way points west is written from its inland end to the coast.
            let axis = if inland[0] < 0.0 { [-inland[0], -inland[1]] } else { inland };
            out.push(PortName {
                port: i,
                origin: [0.5 * (start[0] + end[0]), 0.5 * (start[1] + end[1])],
                axis,
                length,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map 200 x 100 with a strip of land from y = 50 to 70 and sea either side.
    fn coast() -> CoastField {
        let (w, h) = (200, 100);
        let bytes = (0..w * h)
            .map(|i| {
                let y = (i / w) as f32 + 0.5;
                (128.0 + 8.0 * (y - 50.0).min(70.0 - y)).clamp(0.0, 255.0) as u8
            })
            .collect();
        CoastField::new(bytes, w, h, 128.0, 8.0).unwrap()
    }

    #[test]
    fn names_start_at_their_coast_and_run_inland() {
        let field = coast();
        let ports = [
            Port { at: [100.0, 50.5], length: 5.0, weight: 3.0 },
            // Too close to the first to fit beside it at the first size.
            Port { at: [101.0, 50.0], length: 5.0, weight: 2.0 },
            // Inland, not a port the coast can name.
            Port { at: [30.0, 80.0], length: 5.0, weight: 9.0 },
        ];
        let names = field.place(&ports, 2.0);
        assert_eq!(names.len(), 1);
        let name = names[0];
        assert_eq!(name.port, 0);
        // Square to the shore, reading along the way inland (south here), its middle on land past the shore.
        assert!(name.axis[0].abs() < 1e-3 && (name.axis[1] - 1.0).abs() < 1e-3, "{name:?}");
        assert!((name.origin[0] - 100.0).abs() < 0.1);
        assert!(name.origin[1] > 50.0 + 0.5 * name.length, "{name:?}");
        assert!(field.distance(name.origin[0], name.origin[1]) > 0.0);
        // With smaller letters, both fit.
        assert_eq!(field.place(&ports, 0.4).len(), 2);
    }

    #[test]
    fn a_name_too_long_for_its_land_is_left_out() {
        let field = coast();
        assert!(field.place(&[Port { at: [100.0, 50.0], length: 40.0, weight: 1.0 }], 2.0).is_empty());
    }
}
