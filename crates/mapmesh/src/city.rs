//! A great port city as it stands on its shore, after the bird's-eye views of the age (the view of Genoa in 1481
//! that hangs in its sea museum, Braun and Hogenberg's city books): not houses set out on the ground but a town's
//! own fabric, drawn as one mesh.
//!
//! - **The lie of the town.** The shore by the seat is traced and smoothed into a base line; the town is laid out
//!   along it and inland from it, so its streets run with the shore and up from it, and it bends where its bay
//!   bends. Its outline is deepest behind its harbor and thins toward both ends.
//! - **The fabric.** Rows of blocks between streets that follow the shore, each block of houses wall to wall around
//!   a courtyard (or back to back where it is shallow), cut by lanes, and by a few wider streets that run from the
//!   waterfront up to the gates. Every house is its own: its frontage, its height (the tall ones by the harbor and
//!   in the middle), its plaster and its roof. Nobles' towers stand among them.
//! - **What a city has.** A cathedral with its bell tower and striped front on a paved square; a palace with a tower
//!   on the harbor square; parish churches; a castle on the highest ground at the town's back; the arsenal's sheds
//!   on the waterfront.
//! - **The harbor.** A stone quay along the true shore, piers out from it, a mole curving around the roadstead with
//!   a light at its end, a great lighthouse on the far point, and the ships: carracks at anchor, galleys at the
//!   piers, boats along the quay.
//! - **Walls.** From the water, around the town's back, to the water again: a curtain with battlements, towers, and
//!   a gate with two towers where each street leaves; a road goes on from each gate, with a few houses along it.
//! - **The country.** Plots of wheat, fallow, pasture and vines beyond the walls, thinning out, with trees.
//!
//! Nothing is built on water, on another county's land or on ground too steep. All of it comes from the site and
//! its seed, so a city is the same every time.

use std::f32::consts::{PI, TAU};

use crate::heights::HeightField;

/// What a face is made of, in a vertex's color's alpha: the shader draws windows on plaster, courses on stone, tiles
/// on a roof, and cuts merlons out of a battlement's top (where v runs past 1).
pub const PLASTER: f32 = 0.0;
pub const STONE: f32 = 0.2;
pub const ROOF: f32 = 0.4;
pub const BATTLEMENT: f32 = 0.6;
pub const PLAIN: f32 = 0.8;
pub const STRIPED: f32 = 1.0;
/// What the ground is, likewise: streets, paving, a plot (its furrows along u), grass, a road.
pub const COBBLE: f32 = 0.0;
pub const PAVED: f32 = 0.2;
pub const PLOT: f32 = 0.4;
pub const GRASS: f32 = 0.6;
pub const ROAD: f32 = 0.8;

/// Map pixels a window bay and a storey: what the plaster's u and v count.
const BAY: f32 = 0.034;
const STOREY: f32 = 0.036;
/// How far from the water (map pixels) the nearest house stands: the quay and the waterfront street lie between.
const WATERFRONT: f32 = 0.13;
/// Metres per map pixel of slope nothing is built on.
const GRADE_MOST: f32 = 1500.0;

/// A city to build: its seat (map pixels), its county's number, its people and its seed.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub at: [f32; 2],
    pub county: u16,
    pub pop: u32,
    pub seed: u32,
}

/// The map a city stands on: the county image (two bytes a pixel, little-endian; 0 is water), the coast field (a
/// byte a pixel: `zero` + `steps` x the signed distance to the shore, positive on land) and the heights.
pub struct Ground<'a> {
    pub width: usize,
    pub height: usize,
    pub ids: &'a [u8],
    pub coast: &'a [u8],
    pub zero: f32,
    pub steps: f32,
    pub heights: &'a HeightField,
    /// The city is drawn `scale` times the size it is laid out at, about `anchor` (its seat): the layout's lengths
    /// (a house's front, a street's width) are in its own measure, and the map is read through it.
    pub anchor: [f32; 2],
    pub scale: f32,
}

impl Ground<'_> {
    /// A point of the layout on the map.
    fn real(&self, p: [f32; 2]) -> [f32; 2] {
        [self.anchor[0] + (p[0] - self.anchor[0]) * self.scale, self.anchor[1] + (p[1] - self.anchor[1]) * self.scale]
    }

    fn county(&self, p: [f32; 2]) -> u16 {
        let p = self.real(p);
        let column = (p[0].floor() as i64).rem_euclid(self.width as i64) as usize;
        let row = (p[1].floor().max(0.0) as usize).min(self.height - 1);
        let i = (row * self.width + column) * 2;
        u16::from_le_bytes([self.ids[i], self.ids[i + 1]])
    }

    /// The signed distance to the shore (map pixels, positive on land), bilinear; x wraps.
    fn shore(&self, p: [f32; 2]) -> f32 {
        let p = self.real(p);
        let (fx, fy) = (p[0] - 0.5, (p[1] - 0.5).clamp(0.0, (self.height - 1) as f32));
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let at = |x: f32, y: f32| {
            let column = (x as i64).rem_euclid(self.width as i64) as usize;
            let row = (y as usize).min(self.height - 1);
            (self.coast[row * self.width + column] as f32 - self.zero) / self.steps
        };
        let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1.0, y0) * tx;
        let bottom = at(x0, y0 + 1.0) * (1.0 - tx) + at(x0 + 1.0, y0 + 1.0) * tx;
        (top * (1.0 - ty) + bottom * ty) / self.scale
    }

    /// The way the shore field rises (toward the land), by the map pixel.
    fn inland(&self, p: [f32; 2]) -> [f32; 2] {
        let e = 0.3;
        [
            (self.shore([p[0] + e, p[1]]) - self.shore([p[0] - e, p[1]])) / (2.0 * e),
            (self.shore([p[0], p[1] + e]) - self.shore([p[0], p[1] - e])) / (2.0 * e),
        ]
    }

    fn metres(&self, p: [f32; 2]) -> f32 {
        let p = self.real(p);
        self.heights.surface_at(p[0], p[1])
    }

    /// The ground's slope in metres a map pixel.
    fn grade(&self, p: [f32; 2]) -> f32 {
        let p = self.real(p);
        let h = |dx: f32, dy: f32| self.heights.surface_at(p[0] + dx, p[1] + dy);
        let (gx, gy) = (h(0.5, 0.0) - h(-0.5, 0.0), h(0.0, 0.5) - h(0.0, -0.5));
        (gx * gx + gy * gy).sqrt()
    }

    /// Whether something may be built here: on the site's own land (a water pixel of the coarse county image that
    /// the coast field calls land counts as it), `from_shore` off the water, not too steep.
    fn buildable(&self, site: &Site, p: [f32; 2], from_shore: f32) -> bool {
        let county = self.county(p);
        (county == site.county || county == 0) && self.shore(p) > from_shore && self.grade(p) < GRADE_MOST
    }
}

/// Triangles to draw: for each vertex its place (x, its height above the ground its piece stands on, z), its
/// normal, its color with what it is made of in the alpha, its place in that material's pattern, and where its
/// piece stands (x, z: the ground's height is read there, so a piece stands level).
#[derive(Clone, Debug, Default)]
pub struct Geometry {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub feet: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// A city: what stands (buildings, walls, ships, trees) and the ground it has made (streets, squares, plots).
#[derive(Clone, Debug, Default)]
pub struct City {
    pub standing: Geometry,
    pub ground: Geometry,
}

type P2 = [f32; 2];
type P3 = [f32; 3];
type Rgb = [f32; 3];

fn add(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: P2, k: f32) -> P2 {
    [a[0] * k, a[1] * k]
}
fn dot(a: P2, b: P2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn length(a: P2) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: P2) -> P2 {
    let l = length(a).max(1e-9);
    [a[0] / l, a[1] / l]
}
fn lerp(a: P2, b: P2, t: f32) -> P2 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn turn(a: P2) -> P2 {
    [-a[1], a[0]]
}
fn middle(points: &[P2]) -> P2 {
    let sum = points.iter().fold([0.0, 0.0], |s, p| add(s, *p));
    mul(sum, 1.0 / points.len() as f32)
}
fn up(p: P2, y: f32) -> P3 {
    [p[0], y, p[1]]
}

/// A color given as it looks (sRGB), as the shader takes it (linear light).
fn rgb(r: f32, g: f32, b: f32) -> Rgb {
    [r.powf(2.2), g.powf(2.2), b.powf(2.2)]
}
fn shade(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

fn hash(i: i32, j: i32, seed: u32) -> f32 {
    let n = mix((i as u32).wrapping_mul(0x9e37_79b1) ^ mix((j as u32).wrapping_mul(0x85eb_ca6b) ^ seed));
    (n >> 8) as f32 / 16_777_216.0
}

/// 0 to 1, changing smoothly along x.
fn smooth(x: f32, seed: u32) -> f32 {
    let x0 = x.floor();
    let t = x - x0;
    let t = t * t * (3.0 - 2.0 * t);
    hash(x0 as i32, 0, seed) * (1.0 - t) + hash(x0 as i32 + 1, 0, seed) * t
}

struct Rng(u32);

impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        (mix(self.0) >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[((self.unit() * of.len() as f32) as usize).min(of.len() - 1)]
    }
    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
}

impl Geometry {
    /// A flat face through `corners` (in order around it), facing the way `facing` points, each corner in its color
    /// (the last color for the corners past the list) and at its place in the material's pattern.
    fn face(&mut self, corners: &[P3], uvs: &[P2], foot: P2, facing: P3, colors: &[Rgb], material: f32) {
        let (a, b, c) = (corners[0], corners[1], corners[2]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        n = [n[0] / l, n[1] / l, n[2] / l];
        if n[0] * facing[0] + n[1] * facing[1] + n[2] * facing[2] < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        let first = self.positions.len() as u32;
        for (k, corner) in corners.iter().enumerate() {
            self.positions.push(*corner);
            self.normals.push(n);
            let color = colors[k.min(colors.len() - 1)];
            self.colors.push([color[0], color[1], color[2], material]);
            self.uvs.push(uvs[k.min(uvs.len() - 1)]);
            self.feet.push(foot);
        }
        for k in 1..corners.len() as u32 - 1 {
            self.indices.extend([first, first + k, first + k + 1]);
        }
    }

    /// The walls of a prism on `outline` (a convex shape on the map) from `low` to `high` above its foot, their
    /// pattern counted in `bay` along and `storey` up (from `v0` at the foot), darker toward the ground by `dusk`.
    #[allow(clippy::too_many_arguments)]
    fn walls(
        &mut self,
        foot: P2,
        outline: &[P2],
        low: f32,
        high: f32,
        color: Rgb,
        material: f32,
        (bay, storey, v0): (f32, f32, f32),
        dusk: f32,
    ) {
        let center = middle(outline);
        let mut along = 0.0;
        for k in 0..outline.len() {
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            let out = sub(lerp(a, b, 0.5), center);
            let run = length(sub(b, a)) / bay;
            let (v_low, v_high) = (v0, v0 + (high - low) / storey);
            self.face(
                &[up(a, low), up(b, low), up(b, high), up(a, high)],
                &[[along, v_low], [along + run, v_low], [along + run, v_high], [along, v_high]],
                foot,
                [out[0], 0.0, out[1]],
                &[shade(color, dusk), shade(color, dusk), color, color],
                material,
            );
            along += run.ceil();
        }
    }

    /// A flat top on `outline` at `y`.
    fn top(&mut self, foot: P2, outline: &[P2], y: f32, color: Rgb, material: f32) {
        let corners: Vec<P3> = outline.iter().map(|p| up(*p, y)).collect();
        let uvs: Vec<P2> = outline.iter().map(|p| mul(*p, 1.0 / BAY)).collect();
        self.face(&corners, &uvs, foot, [0.0, 1.0, 0.0], &[color], material);
    }

    /// A roof to a point over `outline`'s middle, `rise` above `y`.
    fn spire(&mut self, foot: P2, outline: &[P2], y: f32, rise: f32, color: Rgb, material: f32) {
        let center = middle(outline);
        for k in 0..outline.len() {
            let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
            let out = sub(lerp(a, b, 0.5), center);
            let run = length(sub(b, a)) / BAY;
            self.face(
                &[up(a, y), up(b, y), up(center, y + rise)],
                &[[0.0, 0.0], [run, 0.0], [run / 2.0, 3.0]],
                foot,
                [out[0], 1.0, out[1]],
                &[shade(color, 0.85), shade(color, 0.85), color],
                material,
            );
        }
    }

    /// A pitched roof on a four-cornered `outline` at `y`, its ridge `rise` higher and running the way of the
    /// outline's first side; `hipped` slopes its ends too, otherwise they are gables in `gable`'s color.
    #[allow(clippy::too_many_arguments)]
    fn roof(&mut self, foot: P2, outline: &[P2; 4], y: f32, rise: f32, color: Rgb, gable: Rgb, hipped: bool) {
        let [p0, p1, p2, p3] = *outline;
        let (mut m0, mut m1) = (lerp(p0, p3, 0.5), lerp(p1, p2, 0.5));
        if hipped {
            let inset = (0.5 * length(sub(p3, p0)) / length(sub(m1, m0)).max(1e-6)).min(0.45);
            (m0, m1) = (lerp(m0, m1, inset), lerp(m1, m0, inset));
        }
        let (ridge, depth) = (length(sub(m1, m0)) / BAY, length(sub(p3, p0)) / BAY);
        let eaves = shade(color, 0.82);
        for (a, b, near, far) in [(p0, p1, m0, m1), (p2, p3, m1, m0)] {
            let out = sub(lerp(a, b, 0.5), lerp(m0, m1, 0.5));
            self.face(
                &[up(a, y), up(b, y), up(far, y + rise), up(near, y + rise)],
                &[[0.0, 0.0], [ridge, 0.0], [ridge, depth / 2.0], [0.0, depth / 2.0]],
                foot,
                [out[0], 1.0, out[1]],
                &[eaves, eaves, color, color],
                ROOF,
            );
        }
        for (a, b, peak) in [(p1, p2, m1), (p3, p0, m0)] {
            let out = sub(lerp(a, b, 0.5), lerp(m0, m1, 0.5));
            let (end_color, material, facing) =
                if hipped { (color, ROOF, [out[0], 1.0, out[1]]) } else { (gable, STONE, [out[0], 0.0, out[1]]) };
            self.face(
                &[up(a, y), up(b, y), up(peak, y + rise)],
                &[[0.0, 0.0], [depth, 0.0], [depth / 2.0, depth / 2.0]],
                foot,
                facing,
                &[shade(end_color, 0.9), shade(end_color, 0.9), end_color],
                material,
            );
        }
    }

    /// A house on a four-cornered `outline` whose first side fronts its street: plastered walls `height` high under
    /// a pitched roof.
    fn house(&mut self, outline: &[P2; 4], height: f32, plaster: Rgb, tiles: Rgb, hipped: bool) {
        let foot = middle(outline);
        self.walls(foot, outline, 0.0, height, plaster, PLASTER, (BAY, STOREY, 0.0), 0.62);
        let rise = (0.3 * length(sub(outline[3], outline[0]))).min(0.08);
        self.roof(foot, outline, height, rise, tiles, shade(plaster, 0.95), hipped);
    }

    /// A tower on `outline`: stone to `height`, then a battlement around a flat top, or a spire.
    fn tower(&mut self, outline: &[P2], height: f32, stone: Rgb, spire: Option<(f32, Rgb)>) {
        let foot = middle(outline);
        match spire {
            Some((rise, tiles)) => {
                self.walls(foot, outline, 0.0, height, stone, STONE, (BAY, STOREY, 0.0), 0.6);
                self.spire(foot, outline, height, rise, tiles, ROOF);
            }
            None => {
                // Battlements: the walls run a merlon's height past the top, and the shader cuts the gaps.
                let merlon = 0.028;
                self.walls(foot, outline, 0.0, height + merlon, stone, BATTLEMENT, (merlon, height, 0.0), 0.6);
                self.top(foot, outline, height, shade(stone, 0.8), STONE);
            }
        }
    }

    /// A tree at `at`: a cypress (tall and dark) or a round crown.
    fn tree(&mut self, at: P2, size: f32, cypress: bool, tone: f32) {
        let green = if cypress { rgb(0.16, 0.25, 0.13) } else { rgb(0.27, 0.36, 0.16) };
        let green = shade(green, 0.8 + 0.4 * tone);
        let (radius, height, low) =
            if cypress { (0.022 * size, 0.17 * size, 0.01) } else { (0.05 * size, 0.1 * size, 0.03 * size) };
        let ring: Vec<P2> = (0..6)
            .map(|k| add(at, mul([(k as f32 * TAU / 6.0).cos(), (k as f32 * TAU / 6.0).sin()], radius)))
            .collect();
        self.spire(at, &ring, low, height - low, green, PLAIN);
        if !cypress {
            let trunk: Vec<P2> = ring.iter().map(|p| lerp(at, *p, 0.18)).collect();
            self.walls(at, &trunk, 0.0, low, rgb(0.3, 0.22, 0.15), PLAIN, (BAY, STOREY, 0.0), 0.8);
            // The crown's underside, darker.
            for k in 0..6 {
                self.face(
                    &[up(ring[k], low), up(ring[(k + 1) % 6], low), up(at, low * 0.6)],
                    &[[0.0, 0.0]],
                    at,
                    [0.0, -1.0, 0.0],
                    &[shade(green, 0.5)],
                    PLAIN,
                );
            }
        }
    }
}

/// A shape with `sides` sides around `at`, `radius` to its corners, its first corner at `angle`.
fn ngon(at: P2, radius: f32, sides: usize, angle: f32) -> Vec<P2> {
    (0..sides)
        .map(|k| {
            add(
                at,
                mul(
                    [(angle + k as f32 * TAU / sides as f32).cos(), (angle + k as f32 * TAU / sides as f32).sin()],
                    radius,
                ),
            )
        })
        .collect()
}

/// The town's own coordinates: along the smoothed shore (s, 0 at the seat's waterfront) and inland from it (t).
struct Frame {
    base: Vec<P2>,
    inland: Vec<P2>,
    /// The true shore, traced at the same steps: where the quay runs.
    shore: Vec<P2>,
    step: f32,
    zero: usize,
}

impl Frame {
    /// Along the shore by `site`, `reach` map pixels each way; `None` if the seat is not by the water.
    fn new(ground: &Ground, at: P2, reach: f32) -> Option<Self> {
        // Down to the water from the seat.
        let mut p = at;
        for _ in 0..60 {
            let d = ground.shore(p);
            if d.abs() < 0.01 {
                break;
            }
            let g = ground.inland(p);
            let steep = dot(g, g).max(0.05);
            p = sub(p, mul(g, (d / steep).clamp(-0.5, 0.5)));
        }
        if ground.shore(p).abs() > 0.05 || length(sub(p, at)) > 4.0 {
            return None;
        }
        // Along it both ways, kept on the shore line.
        let step = 0.05;
        let count = (reach / step) as usize;
        let walk = |way: f32| -> Vec<P2> {
            let mut out = Vec::with_capacity(count);
            let mut q = p;
            for _ in 0..count {
                let g = unit(ground.inland(q));
                q = add(q, mul(turn(g), way * step));
                for _ in 0..3 {
                    let g = ground.inland(q);
                    q = sub(q, mul(g, ground.shore(q) / dot(g, g).max(0.05)));
                }
                out.push(q);
            }
            out
        };
        let mut shore: Vec<P2> = walk(-1.0);
        shore.reverse();
        let zero = shore.len();
        shore.push(p);
        shore.extend(walk(1.0));
        // The base line: the shore without its small turns.
        let mut base = shore.clone();
        let window = (1.0 / step) as usize;
        for _ in 0..3 {
            let before = base.clone();
            for i in 0..base.len() {
                let (from, to) = (i.saturating_sub(window), (i + window).min(base.len() - 1));
                base[i] = middle(&before[from..=to]);
            }
        }
        let inland: Vec<P2> = (0..base.len())
            .map(|i| {
                let along = sub(base[(i + 1).min(base.len() - 1)], base[i.saturating_sub(1)]);
                let n = unit(turn(along));
                if dot(n, ground.inland(shore[i])) < 0.0 { mul(n, -1.0) } else { n }
            })
            .collect();
        Some(Self { base, inland, shore, step, zero })
    }

    fn index(&self, s: f32) -> (usize, f32) {
        let f = (s / self.step + self.zero as f32).clamp(0.0, (self.base.len() - 1) as f32 - 1e-3);
        (f as usize, f.fract())
    }

    /// The map point `s` along the shore and `t` inland.
    fn at(&self, s: f32, t: f32) -> P2 {
        let (i, f) = self.index(s);
        add(lerp(self.base[i], self.base[i + 1], f), mul(lerp(self.inland[i], self.inland[i + 1], f), t))
    }

    /// The way inland at `s`.
    fn inland(&self, s: f32) -> P2 {
        let (i, f) = self.index(s);
        unit(lerp(self.inland[i], self.inland[i + 1], f))
    }

    /// The true shore at `s`.
    fn shore(&self, s: f32) -> P2 {
        let (i, f) = self.index(s);
        lerp(self.shore[i], self.shore[i + 1], f)
    }
}

/// A block of the town between its streets: from s0 to s1 along the shore and t0 to t1 inland.
#[derive(Clone, Copy, Debug)]
struct Block {
    s0: f32,
    s1: f32,
    t0: f32,
    t1: f32,
}

impl Block {
    fn center(&self) -> P2 {
        [(self.s0 + self.s1) / 2.0, (self.t0 + self.t1) / 2.0]
    }
}

const PLASTERS: [(f32, f32, f32); 9] = [
    (0.87, 0.81, 0.67),
    (0.83, 0.68, 0.42),
    (0.85, 0.62, 0.5),
    (0.89, 0.79, 0.54),
    (0.8, 0.56, 0.5),
    (0.9, 0.87, 0.82),
    (0.76, 0.66, 0.52),
    (0.86, 0.74, 0.62),
    (0.7, 0.67, 0.62),
];
const TILES: [(f32, f32, f32); 6] = [
    (0.66, 0.31, 0.2),
    (0.72, 0.38, 0.25),
    (0.58, 0.28, 0.19),
    (0.74, 0.44, 0.3),
    (0.62, 0.34, 0.24),
    (0.52, 0.27, 0.2),
];

/// Builds the port city at `site`; `None` if its seat is not by the water.
pub fn city(ground: &Ground, site: &Site) -> Option<City> {
    let mut rng = Rng(mix(site.seed ^ 0x9e37_79b9));
    let size = (site.pop as f32 / 1000.0).sqrt();
    let half = (0.36 * size).clamp(1.3, 3.4);
    let deep = (0.25 * size).clamp(1.0, 2.3);
    let frame = Frame::new(ground, site.at, half + 2.2)?;
    let stone = rgb(0.66, 0.63, 0.57);
    let pale_stone = rgb(0.78, 0.75, 0.69);
    let mut standing = Geometry::default();
    let mut soil = Geometry::default();

    // The town's depth behind each stretch of its shore: deepest behind the harbor, uneven, nothing at its ends.
    let depth = |s: f32| -> f32 {
        let across = (s / half).abs();
        if across >= 1.0 {
            return 0.0;
        }
        deep * (1.0 - across.powf(2.4)).sqrt() * (0.82 + 0.36 * smooth(s * 1.1 + 40.0, site.seed))
    };
    // How much in the middle of things a place is: 1 at the harbor's middle, 0 at the town's edge.
    let heart = |s: f32, t: f32| (1.0 - (s / half).abs().max(t.max(0.0) / deep)).clamp(0.0, 1.0);
    let land = |s: f32, t: f32, from_shore: f32| ground.buildable(site, frame.at(s, t), from_shore);

    // The streets that run from the waterfront to the gates.
    let radials = [
        (-0.56 + 0.1 * (rng.unit() - 0.5)) * half,
        (0.02 + 0.1 * (rng.unit() - 0.5)) * half,
        (0.54 + 0.1 * (rng.unit() - 0.5)) * half,
    ];
    let street = 0.08;

    // The blocks, row by row from the water.
    let mut blocks: Vec<Block> = Vec::new();
    let mut t = -0.5;
    let mut row = 0;
    while t < deep * 1.2 {
        let row_depth = rng.range(0.3, 0.44);
        let mut s = -half + rng.range(0.0, 0.3);
        while s < half {
            let width = rng.range(0.42, 0.85);
            let mut pieces = vec![(s, s + width)];
            for r in radials {
                pieces = pieces
                    .into_iter()
                    .flat_map(|(a, b)| {
                        if b <= r - street / 2.0 || a >= r + street / 2.0 {
                            vec![(a, b)]
                        } else {
                            vec![(a, r - street / 2.0), (r + street / 2.0, b)]
                        }
                    })
                    .collect();
            }
            for (a, b) in pieces {
                let block = Block { s0: a, s1: b, t0: t, t1: t + row_depth };
                let c = block.center();
                if b - a > 0.24 && depth(c[0]) > c[1] - 0.08 {
                    blocks.push(block);
                }
            }
            s += width + rng.range(0.03, 0.05);
        }
        t += row_depth + if row % 2 == 1 { 0.07 } else { 0.045 };
        row += 1;
    }
    if blocks.is_empty() {
        return None;
    }

    // The arsenal's stretch of waterfront, toward one end.
    let arsenal = (0.6 * half, 0.6 * half + 0.75);
    blocks.retain(|b| !(b.t0 < 0.25 && b.s1 > arsenal.0 - 0.05 && b.s0 < arsenal.1 + 0.05));
    // The blocks set aside: the cathedral's in the middle of the town, the palace's on the harbor, the castle's on
    // the highest ground at the town's back.
    let nearest = |blocks: &[Block], to: P2, least: f32| -> Option<usize> {
        (0..blocks.len())
            .filter(|&k| blocks[k].s1 - blocks[k].s0 >= least)
            .min_by(|&a, &b| length(sub(blocks[a].center(), to)).total_cmp(&length(sub(blocks[b].center(), to))))
    };
    let cathedral = nearest(&blocks, [0.14 * half, 0.45 * deep], 0.62);
    let palace = nearest(&blocks, [-0.12 * half, 0.25], 0.5).filter(|k| Some(*k) != cathedral);
    let castle = (0..blocks.len())
        .filter(|&k| {
            blocks[k].t0 > 0.5 * deep && Some(k) != cathedral && Some(k) != palace && blocks[k].s1 - blocks[k].s0 > 0.45
        })
        .max_by(|&a, &b| {
            let h = |k: usize| ground.metres(frame.at(blocks[k].center()[0], blocks[k].center()[1]));
            h(a).total_cmp(&h(b))
        });

    // The town's ground: its streets' cobbles under everything, from the water to its walls.
    let wall_line = |s: f32| depth(s.clamp(-half + 0.05, half - 0.05)).max(0.35) + 0.22;
    {
        let cobble = rgb(0.6, 0.55, 0.47);
        let cell = 0.2;
        let mut s = -half - 0.2;
        while s < half + 0.2 {
            let (a, b) = (s, (s + cell).min(half + 0.2));
            let (top_a, top_b) = (wall_line(a), wall_line(b));
            let rows = 6;
            for k in 0..rows {
                let (f0, f1) = (k as f32 / rows as f32, (k + 1) as f32 / rows as f32);
                let low = -0.7;
                let corners = [
                    frame.at(a, low + (top_a - low) * f0),
                    frame.at(b, low + (top_b - low) * f0),
                    frame.at(b, low + (top_b - low) * f1),
                    frame.at(a, low + (top_a - low) * f1),
                ];
                soil.face(
                    &corners.map(|p| up(p, 0.0)),
                    &corners.map(|p| mul(p, 1.0 / BAY)),
                    corners[0],
                    [0.0, 1.0, 0.0],
                    &[cobble],
                    COBBLE,
                );
            }
            s += cell;
        }
    }
    let paved = |soil: &mut Geometry, corners: [P2; 4], color: Rgb, material: f32| {
        soil.face(
            &corners.map(|p| up(p, 0.0)),
            &corners.map(|p| mul(p, 1.0 / BAY)),
            corners[0],
            [0.0, 1.0, 0.0],
            &[color],
            material,
        );
    };

    // A house in the town's own coordinates: its front from (s0, t_front) to (s1, t_front), its back at t_back.
    let mut houses = 0;
    let mut house = |standing: &mut Geometry, rng: &mut Rng, (s0, s1): (f32, f32), (front, back): (f32, f32)| {
        let outline = [frame.at(s0, front), frame.at(s1, front), frame.at(s1, back), frame.at(s0, back)];
        if !outline.iter().all(|p| ground.buildable(site, *p, WATERFRONT)) {
            return;
        }
        let c = heart((s0 + s1) / 2.0, (front + back) / 2.0);
        let storeys = (1.6 + 4.2 * c * rng.range(0.35, 1.0) + rng.range(0.0, 1.2)).round();
        let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.05));
        let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.85, 1.1));
        // A noble's tower among the houses of the old town.
        if c > 0.45 && rng.chance(0.045) {
            let side = length(sub(outline[1], outline[0])).min(length(sub(outline[3], outline[0]))).min(0.13);
            let along = unit(sub(outline[1], outline[0]));
            let across = unit(sub(outline[3], outline[0]));
            let square = [
                outline[0],
                add(outline[0], mul(along, side)),
                add(add(outline[0], mul(along, side)), mul(across, side)),
                add(outline[0], mul(across, side)),
            ];
            standing.tower(&square, rng.range(0.36, 0.52), shade(stone, rng.range(0.85, 1.05)), None);
            houses += 1;
            return;
        }
        standing.house(&outline, STOREY * storeys + rng.range(0.0, 0.015), plaster, tiles, rng.chance(0.12));
        houses += 1;
    };
    // A row of houses wall to wall, fronting the street at `front`.
    let mut terrace = |standing: &mut Geometry, rng: &mut Rng, (s0, s1): (f32, f32), (front, back): (f32, f32)| {
        let mut s = s0;
        while s < s1 - 0.05 {
            let mut width = rng.range(0.07, 0.15);
            if s1 - (s + width) < 0.06 {
                width = s1 - s;
            }
            let wobble = rng.range(-0.012, 0.012);
            house(standing, rng, (s, s + width), (front, back + wobble));
            s += width;
        }
    };

    let mut churches = 2 + (size / 3.0) as usize;
    let mut gardens: Vec<P2> = Vec::new();
    for (k, block) in blocks.iter().enumerate() {
        let Block { s0, s1, t0, t1 } = *block;
        let (width, across) = (s1 - s0, t1 - t0);
        if Some(k) == cathedral {
            // The cathedral on its square: a tall nave between lower aisles, its striped front to the square, an apse
            // behind, a lantern over the crossing, and its bell tower.
            if !(land(s0, t0, WATERFRONT) && land(s1, t1, WATERFRONT)) {
                continue;
            }
            paved(
                &mut soil,
                [frame.at(s0, t0), frame.at(s1, t0), frame.at(s1, t1), frame.at(s0, t1)],
                rgb(0.74, 0.7, 0.62),
                PAVED,
            );
            let long = (width * 0.62).min(0.62);
            let (a, b) = (s1 - 0.06 - long, s1 - 0.06);
            let mid = (t0 + t1) / 2.0;
            let marble = rgb(0.88, 0.86, 0.8);
            let nave =
                [frame.at(a, mid - 0.07), frame.at(b, mid - 0.07), frame.at(b, mid + 0.07), frame.at(a, mid + 0.07)];
            let foot = middle(&nave);
            for side in [-1.0, 1.0] {
                let aisle = [
                    frame.at(a, mid + side * 0.07),
                    frame.at(b - 0.05, mid + side * 0.07),
                    frame.at(b - 0.05, mid + side * 0.14),
                    frame.at(a, mid + side * 0.14),
                ];
                standing.walls(foot, &aisle, 0.0, 0.13, marble, STRIPED, (BAY, STOREY, 0.0), 0.7);
                let tiles = rgb(0.6, 0.3, 0.2);
                standing.face(
                    &[up(aisle[3], 0.13), up(aisle[2], 0.13), up(aisle[1], 0.19), up(aisle[0], 0.19)],
                    &[[0.0, 0.0], [10.0, 0.0], [10.0, 2.0], [0.0, 2.0]],
                    foot,
                    [0.0, 1.0, 0.0],
                    &[shade(tiles, 0.82), shade(tiles, 0.82), tiles, tiles],
                    ROOF,
                );
            }
            standing.walls(foot, &nave, 0.0, 0.26, marble, STRIPED, (BAY, STOREY, 0.0), 0.7);
            standing.roof(foot, &nave, 0.26, 0.06, rgb(0.6, 0.3, 0.2), marble, false);
            let apse_at = frame.at(b, mid);
            let apse = ngon(apse_at, 0.075, 8, rng.unit());
            standing.walls(apse_at, &apse, 0.0, 0.2, marble, STRIPED, (BAY, STOREY, 0.0), 0.7);
            standing.spire(apse_at, &apse, 0.2, 0.05, rgb(0.6, 0.3, 0.2), ROOF);
            let crossing = frame.at(b - 0.14, mid);
            let lantern = ngon(crossing, 0.06, 8, 0.4);
            standing.walls(crossing, &lantern, 0.26, 0.38, marble, STONE, (BAY, STOREY, 0.0), 1.0);
            standing.spire(crossing, &lantern, 0.38, 0.08, rgb(0.5, 0.52, 0.5), ROOF);
            let bell = ngon(frame.at(a + 0.05, mid + 0.2), 0.062, 4, 0.6);
            standing.walls(middle(&bell), &bell, 0.0, 0.5, marble, STRIPED, (BAY, STOREY, 0.0), 0.7);
            standing.spire(middle(&bell), &bell, 0.5, 0.14, rgb(0.6, 0.3, 0.2), ROOF);
            // Houses along the square's far side.
            terrace(&mut standing, &mut rng, (s0, a - 0.2), (t1, t1 - 0.15));
            continue;
        }
        if Some(k) == palace {
            // The palace on the harbor square: a great house with a battlemented tower.
            if !(land(s0, t0, WATERFRONT) && land(s1, t1, WATERFRONT)) {
                continue;
            }
            paved(
                &mut soil,
                [frame.at(s0, t0 - 0.2), frame.at(s1, t0 - 0.2), frame.at(s1, t1), frame.at(s0, t1)],
                rgb(0.72, 0.68, 0.6),
                PAVED,
            );
            let body = [
                frame.at(s0 + 0.04, t1 - 0.04),
                frame.at(s1 - 0.04, t1 - 0.04),
                frame.at(s1 - 0.04, t1 - 0.26),
                frame.at(s0 + 0.04, t1 - 0.26),
            ];
            let plaster = rgb(0.86, 0.74, 0.58);
            let foot = middle(&body);
            standing.walls(foot, &body, 0.0, 0.2, plaster, PLASTER, (BAY, STOREY * 1.3, 0.0), 0.65);
            standing.roof(foot, &body, 0.2, 0.05, rgb(0.64, 0.32, 0.21), plaster, true);
            let keep =
                ngon(frame.at(s0 + 0.1, t1 - 0.3), 0.07, 4, PI / 4.0 + frame.inland(s0)[1].atan2(frame.inland(s0)[0]));
            standing.tower(&keep, 0.44, shade(stone, 1.05), None);
            continue;
        }
        if Some(k) == castle {
            // The castle: a curtain with a tower at each corner, and the keep inside.
            let (a, b) = (s0 + 0.03, (s0 + 0.62).min(s1 - 0.03));
            let (low, high) = (t0 + 0.03, t1 - 0.03);
            let ward = [frame.at(a, low), frame.at(b, low), frame.at(b, high), frame.at(a, high)];
            if ward.iter().all(|p| ground.buildable(site, *p, WATERFRONT)) {
                paved(&mut soil, ward, rgb(0.62, 0.58, 0.5), PAVED);
                let foot = middle(&ward);
                for i in 0..4 {
                    let (p, q) = (ward[i], ward[(i + 1) % 4]);
                    let thick = mul(unit(turn(sub(q, p))), 0.02);
                    let stretch = [sub(p, thick), sub(q, thick), add(q, thick), add(p, thick)];
                    standing.walls(foot, &stretch, 0.0, 0.2, stone, BATTLEMENT, (0.028, 0.17, 0.0), 0.6);
                    standing.tower(&ngon(p, 0.06, 8, 0.0), 0.27, stone, None);
                }
                let keep = ngon(lerp(foot, ward[2], 0.3), 0.1, 4, 0.5);
                standing.tower(&keep, 0.42, shade(stone, 0.95), None);
                continue;
            }
        }
        // A parish church at a block's end, on its own little square.
        let mut start = s0;
        if churches > 0
            && width > 0.95
            && rng.chance(0.45)
            && land(s0, t0, WATERFRONT)
            && land(s0 + 0.44, t1, WATERFRONT)
        {
            churches -= 1;
            paved(
                &mut soil,
                [frame.at(s0, t0), frame.at(s0 + 0.44, t0), frame.at(s0 + 0.44, t1), frame.at(s0, t1)],
                rgb(0.7, 0.66, 0.58),
                PAVED,
            );
            let plaster = shade(rgb_of(rng.pick(&PLASTERS)), 1.0);
            let nave = [
                frame.at(s0 + 0.12, t0 + 0.05),
                frame.at(s0 + 0.12, t1 - 0.03),
                frame.at(s0 + 0.28, t1 - 0.03),
                frame.at(s0 + 0.28, t0 + 0.05),
            ];
            let foot = middle(&nave);
            standing.walls(foot, &nave, 0.0, 0.17, plaster, STONE, (BAY, STOREY, 0.0), 0.65);
            standing.roof(foot, &nave, 0.17, 0.05, rgb_of(rng.pick(&TILES)), plaster, false);
            let bell = ngon(frame.at(s0 + 0.35, t1 - 0.09), 0.045, 4, rng.unit());
            standing.tower(&bell, 0.34, shade(plaster, 0.95), Some((0.1, rgb(0.6, 0.3, 0.2))));
            start = s0 + 0.48;
        }
        if across >= 0.36 && s1 - start >= 0.4 {
            // Houses around a courtyard.
            let deep_of = 0.125;
            terrace(&mut standing, &mut rng, (start, s1), (t0, t0 + deep_of));
            terrace(&mut standing, &mut rng, (start, s1), (t1, t1 - deep_of));
            for (edge, inner) in [(start, start + deep_of), (s1, s1 - deep_of)] {
                let outline = [
                    frame.at(edge, t0 + deep_of),
                    frame.at(edge, t1 - deep_of),
                    frame.at(inner, t1 - deep_of),
                    frame.at(inner, t0 + deep_of),
                ];
                if outline.iter().all(|p| ground.buildable(site, *p, WATERFRONT)) {
                    let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.05));
                    standing.house(
                        &outline,
                        STOREY * (2.0 + (2.5 * heart(edge, t0)).round()),
                        plaster,
                        rgb_of(rng.pick(&TILES)),
                        false,
                    );
                }
            }
            let yard = [
                frame.at(start + deep_of, t0 + deep_of),
                frame.at(s1 - deep_of, t0 + deep_of),
                frame.at(s1 - deep_of, t1 - deep_of),
                frame.at(start + deep_of, t1 - deep_of),
            ];
            if yard.iter().all(|p| ground.buildable(site, *p, WATERFRONT)) {
                paved(&mut soil, yard, shade(rgb(0.38, 0.44, 0.24), rng.range(0.85, 1.1)), GRASS);
                if rng.chance(0.6) {
                    gardens.push(lerp(yard[0], yard[2], rng.range(0.3, 0.7)));
                }
            }
        } else {
            // Two rows back to back.
            let mid = (t0 + t1) / 2.0;
            terrace(&mut standing, &mut rng, (start, s1), (t0, mid));
            terrace(&mut standing, &mut rng, (start, s1), (t1, mid));
        }
    }
    for at in gardens {
        standing.tree(at, rng.range(0.7, 1.0), rng.chance(0.4), rng.unit());
    }

    // The arsenal: long sheds side by side, open to the water, behind their own quay.
    {
        let mut s = arsenal.0;
        while s + 0.12 < arsenal.1 {
            let shed =
                [frame.at(s, 0.5), frame.at(s, 0.5 - 0.42), frame.at(s + 0.11, 0.5 - 0.42), frame.at(s + 0.11, 0.5)];
            if shed.iter().all(|p| ground.buildable(site, *p, 0.05)) {
                let foot = middle(&shed);
                standing.walls(foot, &shed, 0.0, 0.07, rgb(0.7, 0.62, 0.5), STONE, (BAY, STOREY, 0.0), 0.6);
                standing.roof(foot, &shed, 0.07, 0.035, rgb(0.6, 0.31, 0.21), rgb(0.25, 0.2, 0.16), false);
            }
            s += 0.125;
        }
    }

    // The walls: from the water at one end, around the town's back, to the water at the other.
    let mut wall: Vec<(P2, f32)> = Vec::new();
    {
        let reach = half + 0.2;
        let mut t = -0.6;
        while t < wall_line(-reach) {
            wall.push((frame.at(-reach, t), -reach));
            t += 0.12;
        }
        let mut s = -reach;
        while s < reach {
            wall.push((frame.at(s, wall_line(s)), s));
            s += 0.12;
        }
        let mut t = wall_line(reach);
        while t > -0.6 {
            wall.push((frame.at(reach, t), reach));
            t -= 0.12;
        }
    }
    let on_land = |p: P2| ground.shore(p) > 0.04;
    let gate_at: Vec<usize> = radials
        .iter()
        .filter_map(|r| {
            (0..wall.len())
                .filter(|&i| wall[i].1 > -half && wall[i].1 < half)
                .min_by(|&a, &b| (wall[a].1 - r).abs().total_cmp(&(wall[b].1 - r).abs()))
        })
        .collect();
    let mut gates: Vec<(P2, P2)> = Vec::new();
    for i in 0..wall.len() - 1 {
        let (p, q) = (wall[i].0, wall[i + 1].0);
        if !(on_land(p) && on_land(q)) {
            continue;
        }
        let along = unit(sub(q, p));
        let out = turn(along);
        if gate_at.contains(&i) {
            // A gate: two towers and the arch between them.
            let mid = lerp(p, q, 0.5);
            for end in [p, q] {
                standing.tower(
                    &ngon(lerp(end, mid, 0.25), 0.055, 4, PI / 4.0 + along[1].atan2(along[0])),
                    0.3,
                    stone,
                    None,
                );
            }
            let arch = [
                add(lerp(p, mid, 0.5), mul(out, 0.035)),
                add(lerp(q, mid, 0.5), mul(out, 0.035)),
                sub(lerp(q, mid, 0.5), mul(out, 0.035)),
                sub(lerp(p, mid, 0.5), mul(out, 0.035)),
            ];
            standing.walls(mid, &arch, 0.1, 0.22, stone, BATTLEMENT, (0.028, 0.1, 0.0), 0.8);
            standing.top(mid, &arch, 0.2, shade(stone, 0.8), STONE);
            // Which way is out of town: away from the seat's waterfront.
            let outward = if dot(out, sub(mid, frame.at(0.0, 0.3))) > 0.0 { out } else { mul(out, -1.0) };
            gates.push((mid, outward));
            continue;
        }
        let thick = mul(out, 0.022);
        let stretch = [sub(p, thick), sub(q, thick), add(q, thick), add(p, thick)];
        standing.walls(lerp(p, q, 0.5), &stretch, 0.0, 0.2, stone, BATTLEMENT, (0.028, 0.17, 0.0), 0.6);
        standing.top(lerp(p, q, 0.5), &stretch, 0.17, shade(stone, 0.75), STONE);
        if i % 4 == 0 && !gate_at.iter().any(|g| g.abs_diff(i) < 2) {
            standing.tower(&ngon(p, 0.062, 4, PI / 4.0 + along[1].atan2(along[0])), 0.27, stone, None);
        }
    }

    // The harbor. Its quay along the true shore, in short stretches, each level on the water.
    let quay_half = 0.78 * half;
    {
        let step = 0.1;
        let mut s = -quay_half;
        while s < quay_half {
            let (p, q) = (frame.shore(s), frame.shore(s + step));
            let (np, nq) = (unit(ground.inland(p)), unit(ground.inland(q)));
            let stretch =
                [sub(p, mul(np, 0.035)), sub(q, mul(nq, 0.035)), add(q, mul(nq, 0.07)), add(p, mul(np, 0.07))];
            let foot = lerp(p, q, 0.5);
            standing.walls(foot, &stretch, -0.03, 0.014, pale_stone, STONE, (BAY, STOREY, 0.0), 0.7);
            standing.top(foot, &stretch, 0.014, pale_stone, STONE);
            s += step;
        }
    }
    // A pier (or a mole): a stone bank along `path`, `width` wide, standing `high` over the water.
    let bank = |standing: &mut Geometry, path: &[P2], width: f32, high: f32, color: Rgb| {
        for pair in path.windows(2) {
            let (p, q) = (pair[0], pair[1]);
            let side = mul(unit(turn(sub(q, p))), width / 2.0);
            let stretch = [sub(p, side), sub(q, side), add(q, side), add(p, side)];
            let foot = lerp(p, q, 0.5);
            standing.walls(foot, &stretch, -0.03, high, color, STONE, (BAY, STOREY, 0.0), 0.7);
            standing.top(foot, &stretch, high, color, STONE);
        }
    };
    let in_water = |p: P2| ground.shore(p) < -0.06;
    let mut berths: Vec<(P2, P2)> = Vec::new();
    let piers = 3 + (half * 1.2) as usize;
    for k in 0..piers {
        let s = -quay_half * 0.55 + (k as f32 + 0.5) / piers as f32 * quay_half * 1.25;
        let from = frame.shore(s);
        let out = mul(unit(ground.inland(from)), -1.0);
        let reach = rng.range(0.42, 0.62);
        let end = add(from, mul(out, reach));
        if !in_water(end) || !in_water(lerp(from, end, 0.5)) {
            continue;
        }
        bank(&mut standing, &[from, end], 0.06, 0.012, rgb(0.5, 0.4, 0.3));
        berths.push((lerp(from, end, 0.62), out));
    }
    // The mole: out from the town's end and around the roadstead, with the harbor light at its head.
    {
        let from = frame.shore(-quay_half * 0.98);
        let mut way = mul(unit(ground.inland(from)), -1.0);
        let around = unit(sub(frame.shore(0.0), from));
        let mut path = vec![from];
        let mut p = from;
        for k in 0..28 {
            // Out to sea first, then bending along the shore.
            let bend = (k as f32 / 28.0 - 0.25).clamp(0.0, 1.0);
            way = unit(lerp(way, around, 0.06 + 0.1 * bend));
            p = add(p, mul(way, 0.07));
            if k > 2 && !in_water(p) {
                break;
            }
            path.push(p);
        }
        if path.len() > 6 {
            bank(&mut standing, &path, 0.085, 0.03, pale_stone);
            let head = path[path.len() - 1];
            standing.tower(&ngon(head, 0.07, 8, 0.0), 0.2, pale_stone, None);
            standing.tower(&ngon(head, 0.045, 8, 0.0), 0.36, pale_stone, Some((0.06, rgb(0.6, 0.3, 0.2))));
        }
    }
    // The great light on the point at the town's other end.
    {
        let at = add(frame.shore(quay_half + 0.25), mul(unit(ground.inland(frame.shore(quay_half + 0.25))), 0.12));
        if on_land(at) {
            standing.tower(&ngon(at, 0.085, 4, 0.3), 0.36, pale_stone, None);
            standing.tower(&ngon(at, 0.058, 4, 0.3), 0.66, pale_stone, None);
            standing.tower(&ngon(at, 0.03, 8, 0.0), 0.74, pale_stone, Some((0.05, rgb(0.5, 0.3, 0.2))));
        }
    }
    // The ships: galleys at the piers, carracks at anchor in the roadstead, boats along the quay.
    for (at, out) in &berths {
        let beside = add(*at, mul(turn(*out), 0.075));
        if in_water(beside) {
            ship(&mut standing, beside, *out, 0.34, false, &mut rng);
        }
    }
    let anchored = 4 + (half * 1.5) as usize;
    let mut riding: Vec<P2> = Vec::new();
    for _ in 0..anchored * 6 {
        if riding.len() >= anchored {
            break;
        }
        let s = rng.range(-quay_half * 0.7, quay_half * 0.9);
        let at = add(frame.shore(s), mul(unit(ground.inland(frame.shore(s))), -rng.range(0.75, 1.5)));
        if ground.shore(at) < -0.5 && riding.iter().all(|r| length(sub(*r, at)) > 0.45) {
            riding.push(at);
            let way = unit(add(turn(frame.inland(s)), [rng.range(-0.4, 0.4), rng.range(-0.4, 0.4)]));
            ship(&mut standing, at, way, rng.range(0.3, 0.4), true, &mut rng);
        }
    }
    for _ in 0..anchored * 2 {
        let s = rng.range(-quay_half * 0.8, quay_half * 0.8);
        let at = add(frame.shore(s), mul(unit(ground.inland(frame.shore(s))), -rng.range(0.1, 0.3)));
        if in_water(at) {
            let way = unit([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)]);
            ship(&mut standing, at, way, rng.range(0.09, 0.13), false, &mut rng);
        }
    }

    // The country: plots beyond the walls, thinning out; a road from each gate, houses and trees along it.
    {
        let cell = 0.36;
        let belt = 1.7;
        let mut s = -half - belt;
        while s < half + belt {
            let mut t = 0.1;
            while t < deep + belt {
                let (a, b) = (s + rng.range(0.0, 0.05), s + cell - 0.035);
                let (low, high) = (t, t + cell * rng.range(0.6, 0.95));
                let c = [(a + b) / 2.0, (low + high) / 2.0];
                // How far outside the walls.
                let outside = if c[0].abs() < half + 0.2 {
                    c[1] - wall_line(c[0])
                } else {
                    (c[0].abs() - half - 0.2).max(c[1] - 0.35 - deep * 0.4)
                };
                t = high + 0.035;
                if outside < 0.12 || rng.chance((outside / belt).powf(1.7)) {
                    continue;
                }
                let corners = [frame.at(a, low), frame.at(b, low), frame.at(b, high), frame.at(a, high)];
                if !corners.iter().all(|p| ground.buildable(site, *p, 0.12) && ground.grade(*p) < 800.0) {
                    continue;
                }
                let crop = rng.pick(&[
                    (0.78, 0.69, 0.36),
                    (0.45, 0.53, 0.25),
                    (0.55, 0.44, 0.3),
                    (0.36, 0.45, 0.22),
                    (0.7, 0.62, 0.36),
                ]);
                let color = shade(rgb_of(crop), rng.range(0.85, 1.1));
                // Furrows along the plot's longer side.
                let across_s = rng.chance(0.5);
                let uv = |u: f32, v: f32| if across_s { [u / 0.028, v / 0.028] } else { [v / 0.028, u / 0.028] };
                soil.face(
                    &corners.map(|p| up(p, 0.0)),
                    &[uv(a, low), uv(b, low), uv(b, high), uv(a, high)],
                    corners[0],
                    [0.0, 1.0, 0.0],
                    &[color],
                    PLOT,
                );
                if rng.chance(0.35) {
                    standing.tree(
                        lerp(corners[0], corners[1], rng.unit()),
                        rng.range(0.6, 1.0),
                        rng.chance(0.5),
                        rng.unit(),
                    );
                }
            }
            s += cell;
        }
    }
    for (from, out) in gates {
        let mut path = vec![sub(from, mul(out, 0.1))];
        let mut p = from;
        let mut way = out;
        for k in 0..22 {
            way = unit(add(way, [rng.range(-0.12, 0.12), rng.range(-0.12, 0.12)]));
            p = add(p, mul(way, 0.09));
            if !ground.buildable(site, p, 0.1) {
                break;
            }
            path.push(p);
            let side = turn(way);
            if (2..9).contains(&k) {
                for hand in [-1.0, 1.0] {
                    if rng.chance(0.6) {
                        let at = add(p, mul(side, hand * 0.1));
                        let (u, v) = (mul(way, 0.06), mul(side, 0.045));
                        let outline = [
                            sub(sub(at, u), mul(v, hand)),
                            sub(add(at, u), mul(v, hand)),
                            add(add(at, u), mul(v, hand)),
                            add(sub(at, u), mul(v, hand)),
                        ];
                        if outline.iter().all(|q| ground.buildable(site, *q, 0.12)) {
                            let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.0));
                            standing.house(&outline, STOREY * 2.0, plaster, rgb_of(rng.pick(&TILES)), false);
                        }
                    }
                }
            } else if k >= 9 && rng.chance(0.5) {
                standing.tree(add(p, mul(side, rng.pick(&[-0.07, 0.07]))), rng.range(0.7, 1.0), true, rng.unit());
            }
        }
        let dust = rgb(0.66, 0.58, 0.44);
        for pair in path.windows(2) {
            let side = mul(unit(turn(sub(pair[1], pair[0]))), 0.03);
            let corners = [sub(pair[0], side), sub(pair[1], side), add(pair[1], side), add(pair[0], side)];
            soil.face(
                &corners.map(|p| up(p, 0.0)),
                &corners.map(|p| mul(p, 1.0 / BAY)),
                corners[0],
                [0.0, 1.0, 0.0],
                &[dust],
                ROAD,
            );
        }
    }
    let _ = houses;
    // Onto the map, at the size it is drawn.
    for geometry in [&mut standing, &mut soil] {
        for p in &mut geometry.positions {
            let at = ground.real([p[0], p[2]]);
            *p = [at[0], p[1] * ground.scale, at[1]];
        }
        for foot in &mut geometry.feet {
            *foot = ground.real(*foot);
        }
    }
    Some(City { standing, ground: soil })
}

fn rgb_of(c: (f32, f32, f32)) -> Rgb {
    rgb(c.0, c.1, c.2)
}

/// A ship at `at`, heading `way`, `long` from stem to stern: a carrack (round, with castles, square sails on her
/// masts) or a galley (long and low under one lateen sail); the small ones are boats with a single sail.
fn ship(out: &mut Geometry, at: P2, way: P2, long: f32, carrack: bool, rng: &mut Rng) {
    let side = turn(way);
    let beam = if carrack { long * 0.3 } else { long * 0.16 };
    let place = |a: f32, b: f32| add(at, add(mul(way, a * long), mul(side, b * beam)));
    let wood = shade(rgb(0.36, 0.26, 0.18), rng.range(0.85, 1.15));
    let free = if carrack { long * 0.16 } else { long * 0.07 };
    // The hull: pointed at the bow, rounded at the stern.
    let hull = [
        place(0.5, 0.0),
        place(0.28, 0.5),
        place(-0.3, 0.5),
        place(-0.5, 0.25),
        place(-0.5, -0.25),
        place(-0.3, -0.5),
        place(0.28, -0.5),
    ];
    out.walls(at, &hull, -0.01, free, wood, PLAIN, (BAY, STOREY, 0.0), 0.6);
    out.top(at, &hull, free * 0.8, shade(rgb(0.6, 0.5, 0.36), 0.9), PLAIN);
    let sail = rgb(0.9, 0.86, 0.74);
    let mast = |out: &mut Geometry, a: f32, tall: f32| {
        let pole = ngon(place(a, 0.0), long * 0.012, 4, 0.0);
        out.walls(at, &pole, free * 0.8, tall, rgb(0.3, 0.22, 0.15), PLAIN, (BAY, STOREY, 0.0), 1.0);
    };
    if carrack {
        // Castles fore and aft.
        for (from, to, high) in [(0.26, 0.46, 1.5), (-0.5, -0.24, 1.9)] {
            let deck = [place(to, 0.3), place(from, 0.42), place(from, -0.42), place(to, -0.3)];
            out.walls(at, &deck, free * 0.8, free * high, wood, PLAIN, (BAY, STOREY, 0.0), 0.9);
            out.top(at, &deck, free * high, shade(rgb(0.6, 0.5, 0.36), 0.9), PLAIN);
        }
        // A square sail on the main and the fore mast, bellied before the wind.
        for (a, tall, wide) in [(0.02, long * 0.95, 1.5), (0.3, long * 0.7, 1.0)] {
            mast(out, a, tall);
            let (low, high) = (free * 2.2, tall * 0.92);
            let yard = |b: f32, y: f32, belly: f32| up(place(a + 0.03 + belly, b * wide), y);
            out.face(
                &[yard(-0.9, low, 0.0), yard(0.0, low, 0.07), yard(0.0, high, 0.03), yard(-0.9, high, 0.0)],
                &[[0.0, 0.0]],
                at,
                [way[0], 0.2, way[1]],
                &[shade(sail, 0.9), sail, sail, shade(sail, 0.85)],
                PLAIN,
            );
            out.face(
                &[yard(0.0, low, 0.07), yard(0.9, low, 0.0), yard(0.9, high, 0.0), yard(0.0, high, 0.03)],
                &[[0.0, 0.0]],
                at,
                [way[0], 0.2, way[1]],
                &[sail, shade(sail, 0.8), shade(sail, 0.8), sail],
                PLAIN,
            );
        }
        mast(out, -0.36, long * 0.5);
    } else {
        // One mast and a lateen sail along the hull.
        mast(out, 0.08, long * 0.7);
        let (low, high) = (free * 1.6, long * 0.7);
        out.face(
            &[up(place(0.42, 0.1), low), up(place(-0.3, 0.25), low * 1.4), up(place(-0.1, 0.1), high)],
            &[[0.0, 0.0]],
            at,
            [side[0], 0.3, side[1]],
            &[shade(sail, 0.9), sail, shade(sail, 0.95)],
            PLAIN,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 64;
    const H: usize = 64;

    /// A flat map of county 1 with the sea south of row `shore`.
    fn coast(shore: f32) -> (Vec<u8>, Vec<u8>, HeightField) {
        let mut ids = Vec::new();
        let mut field = Vec::new();
        for y in 0..H {
            for _ in 0..W {
                let d = shore - (y as f32 + 0.5);
                let county: u16 = if d > 0.0 { 1 } else { 0 };
                ids.extend(county.to_le_bytes());
                field.push((128.0 + 8.0 * d).clamp(0.0, 255.0) as u8);
            }
        }
        (ids, field, HeightField { width: W, height: H, cell: 1.0, metres: vec![40; W * H] })
    }

    fn ground<'a>(parts: &'a (Vec<u8>, Vec<u8>, HeightField)) -> Ground<'a> {
        Ground {
            width: W,
            height: H,
            ids: &parts.0,
            coast: &parts.1,
            zero: 128.0,
            steps: 8.0,
            heights: &parts.2,
            anchor: [32.0, 39.6],
            scale: 1.0,
        }
    }

    #[test]
    fn a_port_is_built_along_its_shore_with_its_houses_on_the_land_and_its_ships_on_the_water() {
        let parts = coast(40.0);
        let site = Site { at: [32.0, 39.6], county: 1, pop: 60_000, seed: 11 };
        let built = city(&ground(&parts), &site).expect("a city by the sea");
        let g = &built.standing;
        assert!(g.indices.len() > 10_000, "{} indices", g.indices.len());
        assert_eq!(g.positions.len(), g.feet.len());
        // Plaster stands on the land, behind the waterfront; sails are on the water.
        let plaster = (0..g.feet.len()).filter(|&k| g.colors[k][3] == PLASTER);
        assert!(plaster.clone().count() > 2000);
        for k in plaster {
            assert!(g.feet[k][1] < 40.0 - WATERFRONT + 0.05, "a house at {:?} is in the water", g.feet[k]);
        }
        assert!((0..g.feet.len()).any(|k| g.feet[k][1] > 40.5), "no ship rides in the roadstead");
        assert!(!built.ground.indices.is_empty());
        // The same city again.
        let again = city(&ground(&parts), &site).unwrap();
        assert_eq!(again.standing.positions, built.standing.positions);
    }

    #[test]
    fn a_seat_far_from_the_water_gets_no_port() {
        let parts = coast(60.0);
        let site = Site { at: [32.0, 30.0], county: 1, pop: 60_000, seed: 11 };
        assert!(city(&ground(&parts), &site).is_none());
    }
}
