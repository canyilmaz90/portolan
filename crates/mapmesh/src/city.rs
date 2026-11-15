//! A great port city as it stands on its shore, after the bird's-eye views of the age (the view of Genoa in 1481
//! that hangs in its sea museum, Braun and Hogenberg's city books): not houses set out on the ground but a town's
//! own fabric and the country it lives on, drawn as one mesh.
//!
//! - **The lie of the town.** The shore by the seat is traced and smoothed into a base line; the town is laid out
//!   along it and inland from it, so its streets run with the shore and up from it, and it bends where its bay
//!   bends. Its outline is its own: deeper here, shallower there, blunt at one end and thin at the other, with a
//!   quarter that bulges out.
//! - **The fabric.** Rows of blocks between streets that follow the shore, each block of houses wall to wall around
//!   a courtyard (or back to back where it is shallow), cut by lanes, and by a few wider streets that run from the
//!   waterfront up to the gates. Every house is its own: its frontage, its height (the tall ones by the harbor and
//!   in the middle), its plaster and its roof. The row on the harbor stands over an arcade. Nobles' towers and
//!   palaces stand among them.
//! - **What a city has**, each in its own precinct that the blocks make way for: the cathedral (a cross under a
//!   dome, striped marble, its bell tower and baptistery on its square), the palace around its court with its tall
//!   tower, the citadel on the highest ground at the town's back (greater in a greater city), the market square with
//!   its loggia, stalls and fountain, friaries around their cloisters, a domed church, parish churches, monuments
//!   on the squares, the arsenal's sheds on the waterfront.
//! - **The harbor.** A stone quay along the true shore, piers out from it, a mole curving around the roadstead with
//!   a light at its end, a great lighthouse on the far point, and the ships: carracks at anchor, galleys at the
//!   piers, boats along the quay.
//! - **Walls.** From the water, around the town's back, to the water again: straight stretches of a thick curtain
//!   from tower to tower, turning at each, with a walk behind its battlements; great towers whose crowns stand out
//!   over their shafts; a gatehouse between two towers where each street leaves. Gardens and orchards lie between
//!   the houses and the walls.
//! - **The country.** The land around is cleared and farmed: fields of every shape, each against its neighbors
//!   with a hedge between (wheat, young crops, fallow, meadow, vines and orchards), thinning into the wild; roads
//!   from the gates, with houses along them, to the villages a way off, each with its church among its own fields;
//!   windmills on the rises.
//!
//! Nothing is built on water, on another county's land or on ground too steep. All of it comes from the site and
//! its seed, so a city is the same every time.

use std::f32::consts::{PI, TAU};

use crate::heights::HeightField;

/// What a face is made of, in a vertex's color's alpha (tenths): the shader gives each its surface (a photograph
/// of plaster, masonry, tiles, planks or brick, tinted by the face's color) and draws windows by bay and storey on
/// plaster (over an arcade at the street on ARCADE), tall windows on striped marble and brick, and cuts merlons
/// out of a battlement's top (where v runs past 1).
pub const PLASTER: f32 = 0.0;
pub const STONE: f32 = 0.1;
pub const ROOF: f32 = 0.2;
pub const BATTLEMENT: f32 = 0.3;
pub const PLAIN: f32 = 0.4;
pub const STRIPED: f32 = 0.5;
pub const ARCADE: f32 = 0.6;
pub const WOOD: f32 = 0.7;
pub const BRICK: f32 = 0.8;
pub const LEAD: f32 = 0.9;
pub const LEAF: f32 = 1.0;
/// What the ground is, likewise: streets' cobbles, a square's paving, a field (its furrows along u), grass, a
/// road, the town's own earth (trodden where its mark is 0, green where it is 1).
pub const COBBLE: f32 = 0.0;
pub const PAVED: f32 = 0.1;
pub const PLOT: f32 = 0.2;
pub const GRASS: f32 = 0.3;
pub const ROAD: f32 = 0.4;
pub const EARTH: f32 = 0.5;
/// A field's kind, in its mark: sown in furrows, meadow, or rows of vines.
pub const SOWN: f32 = 0.0;
pub const MEADOW: f32 = 1.0;
pub const VINES: f32 = 2.0;

/// Map pixels a window bay and a storey: what the plaster's u and v count.
const BAY: f32 = 0.034;
const STOREY: f32 = 0.036;
/// How far from the water (map pixels) the nearest house stands: the quay and the waterfront street lie between.
const WATERFRONT: f32 = 0.13;
/// Metres per map pixel of slope nothing is built on.
const GRADE_MOST: f32 = 1500.0;
/// Map pixels a furrow of a field, and a merlon of a great wall (as high as it is wide, with as wide a gap).
const FURROW: f32 = 0.028;
const MERLON: f32 = 0.042;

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
/// normal, its color with what it is made of in the alpha, its place in that material's pattern, and four more
/// numbers (`feet`). For what stands: where its piece stands (x, z: the ground's height is read there, so a piece
/// stands level), and two spare. For the ground: how far the point is from its field's edge (1 where there is
/// none), a spare, how much of it shows (1 all, 0 none: the edges of the farmed land fade out), and its mark (a
/// field's kind, how green the town's earth is, whether paving is brick).
#[derive(Clone, Debug, Default)]
pub struct Geometry {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub feet: Vec<[f32; 4]>,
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
            self.feet.push([foot[0], foot[1], 0.0, 0.0]);
        }
        for k in 1..corners.len() as u32 - 1 {
            self.indices.extend([first, first + k, first + k + 1]);
        }
    }

    /// A piece of ground through `corners`, each with how much of it shows (1 all, 0 none) and its mark (the last
    /// pair for the corners past the list).
    fn lay(&mut self, corners: &[P2], marks: &[[f32; 2]], color: Rgb, material: f32) {
        let first = self.positions.len() as u32;
        for (k, p) in corners.iter().enumerate() {
            let mark = marks[k.min(marks.len() - 1)];
            self.positions.push(up(*p, 0.0));
            self.normals.push([0.0, 1.0, 0.0]);
            self.colors.push([color[0], color[1], color[2], material]);
            self.uvs.push(mul(*p, 1.0 / BAY));
            self.feet.push([1.0, 0.0, mark[0], mark[1]]);
        }
        for k in 1..corners.len() as u32 - 1 {
            self.indices.extend([first, first + k, first + k + 1]);
        }
    }

    /// A field on `corners` around `center`: each point knows how far it is from the field's edge (where its hedge
    /// grows) and how much of it shows; its furrows run at `angle`.
    fn field(&mut self, center: P2, corners: &[P2], shows: impl Fn(P2) -> f32, angle: f32, color: Rgb, kind: f32) {
        let (sin, cos) = angle.sin_cos();
        let uv = |p: P2| [(p[0] * cos + p[1] * sin) / FURROW, (p[1] * cos - p[0] * sin) / FURROW];
        let shown = shows(center);
        for k in 0..corners.len() {
            let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
            if length(sub(b, a)) < 1e-5 {
                continue;
            }
            let inside = dot(sub(center, a), turn(unit(sub(b, a)))).abs();
            let first = self.positions.len() as u32;
            for (p, edge, show) in [(center, inside, shown), (a, 0.0, shows(a)), (b, 0.0, shows(b))] {
                self.positions.push(up(p, 0.0));
                self.normals.push([0.0, 1.0, 0.0]);
                self.colors.push([color[0], color[1], color[2], PLOT]);
                self.uvs.push(uv(p));
                self.feet.push([edge, 0.0, show, kind]);
            }
            self.indices.extend([first, first + 1, first + 2]);
        }
    }

    /// `other`'s triangles after this one's: drawn over them.
    fn append(&mut self, other: Geometry) {
        let first = self.positions.len() as u32;
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.colors.extend(other.colors);
        self.uvs.extend(other.uvs);
        self.feet.extend(other.feet);
        self.indices.extend(other.indices.iter().map(|i| i + first));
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

    /// A block of one stuff on `outline` from `low` to `high`, with its top.
    fn prism(&mut self, foot: P2, outline: &[P2], low: f32, high: f32, color: Rgb, material: f32) {
        self.walls(foot, outline, low, high, color, material, (BAY, STOREY, 0.0), 0.72);
        self.top(foot, outline, high, shade(color, 0.9), material);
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

    /// A dome over a shape of `sides` sides around `at`, `radius` wide at `y` and `rise` high.
    #[allow(clippy::too_many_arguments)]
    fn dome(
        &mut self,
        foot: P2,
        at: P2,
        radius: f32,
        sides: usize,
        angle: f32,
        y: f32,
        rise: f32,
        color: Rgb,
        material: f32,
    ) {
        let rings = [0.0f32, 0.45, 0.85, 1.2];
        for pair in rings.windows(2) {
            let (low, high) =
                (ngon(at, radius * pair[0].cos(), sides, angle), ngon(at, radius * pair[1].cos(), sides, angle));
            let (y_low, y_high) = (y + rise * pair[0].sin(), y + rise * pair[1].sin());
            for k in 0..sides {
                let next = (k + 1) % sides;
                let out = sub(lerp(low[k], low[next], 0.5), at);
                let run = length(sub(low[next], low[k])) / BAY;
                self.face(
                    &[up(low[k], y_low), up(low[next], y_low), up(high[next], y_high), up(high[k], y_high)],
                    &[[0.0, pair[0] * 3.0], [run, pair[0] * 3.0], [run, pair[1] * 3.0], [0.0, pair[1] * 3.0]],
                    foot,
                    [out[0], radius * (0.3 + pair[0]), out[1]],
                    &[shade(color, 0.86 + 0.1 * pair[0])],
                    material,
                );
            }
        }
        let last = rings[rings.len() - 1];
        self.spire(
            foot,
            &ngon(at, radius * last.cos(), sides, angle),
            y + rise * last.sin(),
            rise * (1.0 - last.sin()),
            color,
            material,
        );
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

    /// A building on a four-cornered `outline` whose first side fronts its street: walls of `material` `height`
    /// high, a storey every `storey`, under a pitched roof.
    #[allow(clippy::too_many_arguments)]
    fn hall(
        &mut self,
        outline: &[P2; 4],
        height: f32,
        color: Rgb,
        material: f32,
        storey: f32,
        tiles: Rgb,
        hipped: bool,
    ) {
        let foot = middle(outline);
        self.walls(foot, outline, 0.0, height, color, material, (BAY, storey, 0.0), 0.62);
        let rise = (0.3 * length(sub(outline[3], outline[0]))).min(0.085);
        self.roof(foot, outline, height, rise, tiles, shade(color, 0.95), hipped);
    }

    /// A small tower on `outline`: stone to `height`, then a battlement around a flat top, or a spire.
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

    /// A great tower around `at`: a shaft of `sides` sides, and over it a crown that stands out past it under its
    /// battlements, `tall` to its walk; under a roof if it has one.
    #[allow(clippy::too_many_arguments)]
    fn great_tower(&mut self, at: P2, radius: f32, sides: usize, angle: f32, tall: f32, stone: Rgb, roof: Option<Rgb>) {
        let neck = tall * 0.8;
        self.walls(
            at,
            &ngon(at, radius * 1.12, sides, angle),
            0.0,
            tall * 0.14,
            shade(stone, 0.92),
            STONE,
            (BAY, STOREY, 0.0),
            0.7,
        );
        self.walls(at, &ngon(at, radius, sides, angle), 0.0, neck, stone, STONE, (BAY, STOREY, 0.0), 0.62);
        let crown = ngon(at, radius * 1.2, sides, angle);
        self.walls(at, &crown, neck, tall + MERLON, stone, BATTLEMENT, (MERLON, tall - neck, 0.0), 0.78);
        self.top(at, &crown, tall, shade(stone, 0.78), STONE);
        if let Some(tiles) = roof {
            self.spire(at, &ngon(at, radius * 1.02, sides, angle), tall, radius * 1.5, tiles, ROOF);
        }
    }

    /// A stretch of a town's wall from `p` to `q`: a thick curtain on a plinth, its walk `tall` up behind
    /// battlements, in pieces that each stand level.
    fn curtain(&mut self, p: P2, q: P2, tall: f32, thick: f32, stone: Rgb) {
        let pieces = (length(sub(q, p)) / 0.22).ceil().max(1.0) as usize;
        let out = mul(unit(turn(sub(q, p))), thick / 2.0);
        for k in 0..pieces {
            let (a, b) = (lerp(p, q, k as f32 / pieces as f32), lerp(p, q, (k + 1) as f32 / pieces as f32));
            let foot = lerp(a, b, 0.5);
            let wide = mul(out, 1.4);
            let plinth = [sub(a, wide), sub(b, wide), add(b, wide), add(a, wide)];
            self.prism(foot, &plinth, 0.0, tall * 0.2, shade(stone, 0.9), STONE);
            let body = [sub(a, out), sub(b, out), add(b, out), add(a, out)];
            self.walls(foot, &body, 0.0, tall + MERLON, stone, BATTLEMENT, (MERLON, tall, 0.0), 0.62);
            self.top(foot, &body, tall, shade(stone, 0.72), STONE);
        }
    }

    /// A tree at `at`: a cypress (0: tall and dark), a round crown (1) or a stone pine (2: a flat crown on a bare
    /// trunk).
    fn tree(&mut self, at: P2, size: f32, kind: u32, tone: f32) {
        let green = match kind {
            0 => rgb(0.17, 0.26, 0.14),
            2 => rgb(0.22, 0.33, 0.16),
            _ => rgb(0.29, 0.38, 0.17),
        };
        let green = shade(green, 0.8 + 0.4 * tone);
        let bark = rgb(0.32, 0.24, 0.16);
        if kind == 0 {
            let ring = ngon(at, 0.021 * size, 6, tone * 3.0);
            self.spire(at, &ring, 0.008, 0.17 * size, green, LEAF);
            return;
        }
        let (radius, low, rise) = if kind == 2 {
            (0.058 * size, 0.085 * size, 0.032 * size)
        } else {
            (0.05 * size, 0.045 * size, 0.062 * size)
        };
        self.walls(at, &ngon(at, 0.008 * size, 5, 0.0), 0.0, low, bark, PLAIN, (BAY, STOREY, 0.0), 0.8);
        let ring = ngon(at, radius, 7, tone * 5.0);
        for k in 0..ring.len() {
            self.face(
                &[up(ring[k], low), up(ring[(k + 1) % ring.len()], low), up(at, low * 0.55)],
                &[[0.0, 0.0]],
                at,
                [0.0, -1.0, 0.0],
                &[shade(green, 0.5)],
                LEAF,
            );
        }
        self.dome(at, at, radius, 7, tone * 5.0, low, rise, green, LEAF);
    }
}

/// 0 to 1, changing smoothly across the plane.
fn smooth2(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let h = |i: f32, j: f32| hash(i as i32, j as i32, seed);
    (h(x0, y0) * (1.0 - tx) + h(x0 + 1.0, y0) * tx) * (1.0 - ty)
        + (h(x0, y0 + 1.0) * (1.0 - tx) + h(x0 + 1.0, y0 + 1.0) * tx) * ty
}

fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The part of a convex `shape` that is not past the line through `on` the way `away` points.
fn clip(shape: &[P2], on: P2, away: P2) -> Vec<P2> {
    let side = |p: P2| dot(sub(p, on), away);
    let mut out = Vec::with_capacity(shape.len() + 1);
    for k in 0..shape.len() {
        let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
        let (da, db) = (side(a), side(b));
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0) != (db < 0.0) && (da - db).abs() > 1e-9 && da != 0.0 {
            out.push(lerp(a, b, da / (da - db)));
        }
    }
    out
}

/// Whether `p` is inside the closed `shape`.
fn within(shape: &[P2], p: P2) -> bool {
    let mut inside = false;
    for k in 0..shape.len() {
        let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            inside = !inside;
        }
    }
    inside
}

/// How far `p` is from the line through `points`.
fn away(points: &[P2], p: P2) -> f32 {
    points
        .windows(2)
        .map(|pair| {
            let along = sub(pair[1], pair[0]);
            let t = (dot(sub(p, pair[0]), along) / dot(along, along).max(1e-9)).clamp(0.0, 1.0);
            length(sub(p, add(pair[0], mul(along, t))))
        })
        .fold(f32::MAX, f32::min)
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
const TILES: [(f32, f32, f32); 8] = [
    (0.63, 0.36, 0.26),
    (0.68, 0.42, 0.3),
    (0.56, 0.33, 0.25),
    (0.71, 0.48, 0.35),
    (0.6, 0.38, 0.29),
    (0.5, 0.31, 0.25),
    (0.67, 0.5, 0.39),
    (0.58, 0.41, 0.33),
];

/// What a precinct holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Citadel,
    Palace,
    Cathedral,
    Market,
    Basilica,
    Friary,
}

/// A turn of the town's wall: a tower stands here, and a gate between it and the next if `gate`.
struct Node {
    at: P2,
    gate: bool,
    corner: bool,
}

/// What the town's great buildings are built with: its own coordinates, its stone, marble and tiles.
struct Town<'a> {
    frame: &'a Frame,
    stone: Rgb,
    marble: Rgb,
    tiles: Rgb,
}

impl Town<'_> {
    fn at(&self, s: f32, t: f32) -> P2 {
        self.frame.at(s, t)
    }

    /// Four corners in the town's coordinates, the first side along the shore.
    fn quad(&self, s0: f32, s1: f32, t0: f32, t1: f32) -> [P2; 4] {
        [self.at(s0, t0), self.at(s1, t0), self.at(s1, t1), self.at(s0, t1)]
    }

    /// The same, the first side running inland.
    fn deep(&self, s0: f32, s1: f32, t0: f32, t1: f32) -> [P2; 4] {
        [self.at(s0, t0), self.at(s0, t1), self.at(s1, t1), self.at(s1, t0)]
    }

    /// The angle that squares a four-sided tower with the streets at `s`.
    fn square(&self, s: f32) -> f32 {
        let inland = self.frame.inland(s);
        PI / 4.0 + inland[1].atan2(inland[0])
    }

    /// The cathedral: a cross of striped marble under a dome, its screen front to its square, an apse behind, its
    /// bell tower beside it and its baptistery before it.
    fn cathedral(&self, out: &mut Geometry, soil: &mut Geometry, b: Block, rng: &mut Rng) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.04, s1 + 0.04, t0 - 0.04, t1 + 0.04), &[[1.0, 0.0]], rgb(0.8, 0.7, 0.54), PAVED);
        let (marble, tiles) = (self.marble, self.tiles);
        let grand = (BAY, STOREY, 0.0);
        let (x0, x1) = (s0 + 0.3, s1 - 0.09);
        let mid = (t0 + t1) / 2.0 - 0.02;
        let nave = self.quad(x0, x1, mid - 0.065, mid + 0.065);
        let foot = middle(&nave);
        for side in [-1.0f32, 1.0] {
            let aisle = self.quad(x0, x1 - 0.1, mid + side * 0.065, mid + side * 0.125);
            out.walls(foot, &aisle, 0.0, 0.14, marble, STRIPED, grand, 0.7);
            out.face(
                &[up(aisle[3], 0.14), up(aisle[2], 0.14), up(aisle[1], 0.19), up(aisle[0], 0.19)],
                &[[0.0, 0.0], [12.0, 0.0], [12.0, 2.0], [0.0, 2.0]],
                foot,
                [0.0, 1.0, 0.0],
                &[shade(tiles, 0.82), shade(tiles, 0.82), tiles, tiles],
                ROOF,
            );
        }
        out.walls(foot, &nave, 0.0, 0.27, marble, STRIPED, grand, 0.7);
        out.roof(foot, &nave, 0.27, 0.06, tiles, marble, false);
        let xc = x1 - 0.17;
        let transept = self.deep(xc - 0.06, xc + 0.06, mid - 0.19, mid + 0.19);
        out.walls(foot, &transept, 0.0, 0.27, marble, STRIPED, grand, 0.7);
        out.roof(foot, &transept, 0.27, 0.06, tiles, marble, false);
        // The dome over the crossing, on its drum, with its lantern.
        let crossing = self.at(xc, mid);
        out.walls(foot, &ngon(crossing, 0.09, 8, 0.4), 0.27, 0.37, marble, STONE, grand, 1.0);
        out.dome(foot, crossing, 0.094, 8, 0.4, 0.37, 0.1, tiles, ROOF);
        let lantern = ngon(crossing, 0.02, 8, 0.4);
        out.walls(foot, &lantern, 0.46, 0.5, marble, STONE, grand, 1.0);
        out.spire(foot, &lantern, 0.5, 0.045, rgb(0.4, 0.52, 0.45), LEAD);
        let apse = ngon(self.at(x1, mid), 0.07, 8, rng.unit());
        out.walls(foot, &apse, 0.0, 0.2, marble, STRIPED, grand, 0.7);
        out.spire(foot, &apse, 0.2, 0.05, tiles, ROOF);
        // The front: a screen broader than the nave, its middle higher.
        let front = self.deep(x0 - 0.016, x0, mid - 0.13, mid + 0.13);
        out.walls(foot, &front, 0.0, 0.2, marble, STRIPED, grand, 0.7);
        out.top(foot, &front, 0.2, marble, STONE);
        out.prism(foot, &self.deep(x0 - 0.016, x0, mid - 0.07, mid + 0.07), 0.2, 0.32, marble, STRIPED);
        // The bell tower.
        let (bs, bt) = (x0 + 0.07, mid + 0.215);
        let bell = self.at(bs, bt);
        let angle = self.square(bs);
        out.walls(bell, &ngon(bell, 0.06, 4, angle), 0.0, 0.56, marble, STRIPED, grand, 0.7);
        out.prism(bell, &ngon(bell, 0.068, 4, angle), 0.56, 0.62, marble, STONE);
        out.spire(bell, &ngon(bell, 0.056, 4, angle), 0.62, 0.17, tiles, ROOF);
        // The baptistery, eight-sided under its own dome.
        let font = self.at(s0 + 0.13, mid);
        out.walls(font, &ngon(font, 0.085, 8, 0.2), 0.0, 0.15, marble, STRIPED, grand, 0.7);
        out.dome(font, font, 0.089, 8, 0.2, 0.15, 0.075, tiles, ROOF);
        out.spire(font, &ngon(font, 0.014, 6, 0.0), 0.222, 0.04, marble, STONE);
        monument(out, self.at(s0 + 0.1, t1 - 0.07), 2);
    }

    /// The palace: four wings around a court, an arcade on its square, and its tall tower with a turret on its
    /// crown; a column on the square before it.
    fn palace(&self, out: &mut Geometry, soil: &mut Geometry, b: Block) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.04, s1 + 0.04, t0 - 0.1, t1 + 0.04), &[[1.0, 1.0]], rgb(0.74, 0.52, 0.4), PAVED);
        let plaster = rgb(0.85, 0.71, 0.5);
        let tiles = shade(self.tiles, 0.95);
        let (sa, sb, ta, tb) = (s0 + 0.02, s1 - 0.02, t0 + 0.12, t1 - 0.02);
        let wing = 0.09;
        let storey = STOREY * 1.35;
        let tall = storey * 4.0;
        out.hall(&self.quad(sa, sb, ta, ta + wing), tall, plaster, ARCADE, storey, tiles, true);
        out.hall(&self.quad(sa, sb, tb - wing, tb), tall, plaster, PLASTER, storey, tiles, true);
        out.hall(&self.deep(sa, sa + wing, ta + wing, tb - wing), tall * 0.9, plaster, PLASTER, storey, tiles, false);
        out.hall(&self.deep(sb - wing, sb, ta + wing, tb - wing), tall * 0.9, plaster, PLASTER, storey, tiles, false);
        let at = self.at(sa + 0.09, ta + 0.045);
        let angle = self.square(sa);
        out.great_tower(at, 0.06, 4, angle, 0.56, shade(self.stone, 1.04), None);
        let turret = ngon(at, 0.032, 4, angle);
        out.walls(at, &turret, 0.56, 0.67 + 0.028, self.stone, BATTLEMENT, (0.028, 0.11, 0.0), 0.9);
        out.top(at, &turret, 0.67, shade(self.stone, 0.8), STONE);
        monument(out, self.at((s0 + s1) / 2.0 + 0.12, t0 + 0.02), 0);
    }

    /// The citadel: its own curtain from round tower to round tower around a ward, a gate toward the town, its
    /// great keep and its hall; greater, with more towers and a second hall, in a great city.
    fn citadel(&self, out: &mut Geometry, soil: &mut Geometry, b: Block, great: bool) {
        let Block { s0, s1, t0, t1 } = b;
        let stone = shade(self.stone, 0.92);
        soil.lay(&self.quad(s0 - 0.06, s1 + 0.06, t0 - 0.06, t1 + 0.08), &[[1.0, 0.1]], rgb(0.62, 0.52, 0.38), EARTH);
        let (sm, tm) = ((s0 + s1) / 2.0, (t0 + t1) / 2.0);
        let mut ring = vec![self.at(s0, t0), self.at(sm - 0.09, t0), self.at(sm + 0.09, t0), self.at(s1, t0)];
        if great {
            ring.push(self.at(s1, tm));
        }
        ring.extend([self.at(s1, t1), self.at(sm, t1 + 0.07), self.at(s0, t1)]);
        if great {
            ring.push(self.at(s0, tm));
        }
        for k in 0..ring.len() {
            let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
            let at_gate = k == 1 || k == 2;
            if k == 1 {
                gatehouse(out, p, q, 0.34, stone, None);
            } else {
                out.curtain(p, q, 0.26, 0.075, stone);
            }
            out.great_tower(
                p,
                if at_gate { 0.062 } else { 0.088 },
                10,
                0.0,
                if at_gate { 0.4 } else { 0.43 },
                stone,
                None,
            );
        }
        let keep = self.at(sm + 0.15, tm + 0.05);
        let angle = self.square(sm);
        out.great_tower(keep, 0.115, 4, angle, 0.6, shade(stone, 1.06), None);
        let turret = ngon(keep, 0.05, 4, angle);
        out.walls(keep, &turret, 0.6, 0.7 + 0.028, stone, BATTLEMENT, (0.028, 0.1, 0.0), 0.9);
        out.top(keep, &turret, 0.7, shade(stone, 0.8), STONE);
        let plain = shade(self.stone, 1.05);
        out.hall(&self.quad(s0 + 0.1, sm - 0.03, t1 - 0.2, t1 - 0.09), 0.11, plain, STONE, STOREY, self.tiles, false);
        if great {
            out.hall(
                &self.deep(s0 + 0.1, s0 + 0.2, t0 + 0.12, tm - 0.02),
                0.1,
                plain,
                STONE,
                STOREY,
                self.tiles,
                false,
            );
        }
    }

    /// The market: a brick-paved square with its loggia, its stalls under their awnings and its fountain.
    fn market(&self, out: &mut Geometry, soil: &mut Geometry, b: Block, rng: &mut Rng) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.04, s1 + 0.04, t0 - 0.04, t1 + 0.04), &[[1.0, 1.0]], rgb(0.72, 0.5, 0.38), PAVED);
        let storey = STOREY * 1.7;
        let loggia = self.quad(s0 + 0.05, s0 + 0.34, t1 - 0.17, t1 - 0.04);
        out.hall(&loggia, storey * 2.0, rgb(0.86, 0.75, 0.56), ARCADE, storey, self.tiles, true);
        for row in 0..2 {
            for k in 0..4 {
                let (s, t) = (s0 + 0.07 + k as f32 * 0.085 + rng.range(-0.01, 0.01), t0 + 0.05 + row as f32 * 0.075);
                let cloth = rgb_of(rng.pick(&[
                    (0.72, 0.22, 0.17),
                    (0.88, 0.82, 0.66),
                    (0.22, 0.36, 0.55),
                    (0.8, 0.6, 0.22),
                    (0.32, 0.46, 0.3),
                ]));
                let stall = self.quad(s, s + 0.055, t, t + 0.04);
                let foot = middle(&stall);
                let goods = self.quad(s + 0.008, s + 0.047, t + 0.008, t + 0.032);
                out.prism(foot, &goods, 0.0, 0.014, rgb(0.46, 0.34, 0.22), WOOD);
                out.face(
                    &[up(stall[0], 0.03), up(stall[1], 0.03), up(stall[2], 0.047), up(stall[3], 0.047)],
                    &[[0.0, 0.0]],
                    foot,
                    [0.0, 1.0, 0.0],
                    &[shade(cloth, 0.82), shade(cloth, 0.82), cloth, cloth],
                    PLAIN,
                );
            }
        }
        monument(out, self.at(s1 - 0.1, t0 + 0.13), 1);
    }

    /// A domed church of brick: a cross of four arms around an eight-sided middle under a green dome, and a
    /// slender bell tower.
    fn basilica(&self, out: &mut Geometry, soil: &mut Geometry, b: Block) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.04, s1 + 0.04, t0 - 0.04, t1 + 0.04), &[[1.0, 0.0]], rgb(0.78, 0.68, 0.52), PAVED);
        let brick = rgb(0.74, 0.5, 0.38);
        let (sm, tm) = (s0 + 0.2, (t0 + t1) / 2.0 + 0.02);
        let at = self.at(sm, tm);
        out.hall(&self.quad(sm - 0.17, sm + 0.17, tm - 0.05, tm + 0.05), 0.15, brick, BRICK, STOREY, self.tiles, false);
        out.hall(&self.deep(sm - 0.05, sm + 0.05, tm - 0.17, tm + 0.17), 0.15, brick, BRICK, STOREY, self.tiles, false);
        let angle = self.square(sm) + PI / 8.0;
        out.walls(at, &ngon(at, 0.105, 8, angle), 0.0, 0.23, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        let copper = rgb(0.4, 0.55, 0.46);
        out.dome(at, at, 0.109, 8, angle, 0.23, 0.11, copper, LEAD);
        let lantern = ngon(at, 0.02, 8, angle);
        out.walls(at, &lantern, 0.33, 0.37, self.marble, STONE, (BAY, STOREY, 0.0), 1.0);
        out.spire(at, &lantern, 0.37, 0.05, copper, LEAD);
        let bell = self.at(s1 - 0.05, t0 + 0.07);
        let square = self.square(s1);
        out.walls(bell, &ngon(bell, 0.042, 4, square), 0.0, 0.48, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        out.prism(bell, &ngon(bell, 0.049, 4, square), 0.48, 0.53, self.marble, STONE);
        out.spire(bell, &ngon(bell, 0.04, 4, square), 0.53, 0.18, self.tiles, ROOF);
        monument(out, self.at(s1 - 0.08, t1 - 0.08), 2);
    }

    /// A friary: its brick church along the street, its cloister's arcades around a garth, the friars' range, and
    /// its garden.
    fn friary(&self, out: &mut Geometry, soil: &mut Geometry, b: Block, rng: &mut Rng) {
        let Block { s0, s1, t0, t1 } = b;
        soil.lay(&self.quad(s0 - 0.03, s1 + 0.03, t0 - 0.03, t1 + 0.03), &[[1.0, 0.7]], rgb(0.5, 0.47, 0.3), EARTH);
        let brick = rgb(0.75, 0.53, 0.4);
        let plaster = rgb_of(rng.pick(&PLASTERS));
        let tiles = shade(self.tiles, rng.range(0.9, 1.08));
        let church = self.quad(s0 + 0.02, s1 - 0.07, t0 + 0.02, t0 + 0.13);
        let foot = middle(&church);
        out.hall(&church, 0.19, brick, BRICK, STOREY, tiles, false);
        let apse = ngon(self.at(s1 - 0.07, t0 + 0.075), 0.05, 6, 0.0);
        out.walls(foot, &apse, 0.0, 0.15, brick, BRICK, (BAY, STOREY, 0.0), 0.7);
        out.spire(foot, &apse, 0.15, 0.04, tiles, ROOF);
        let bell = self.at(s0 + 0.05, t0 + 0.17);
        out.tower(&ngon(bell, 0.04, 4, self.square(s0)), 0.34, brick, Some((0.1, tiles)));
        let (ca, cb, cc, cd) = (s0 + 0.1, s0 + 0.34, t0 + 0.15, t1 - 0.03);
        let (walk, low) = (0.045, 0.075);
        out.hall(&self.quad(ca, cb, cc, cc + walk), low, plaster, ARCADE, low, tiles, false);
        out.hall(&self.quad(ca, cb, cd - walk, cd), low, plaster, ARCADE, low, tiles, false);
        out.hall(&self.deep(ca, ca + walk, cc + walk, cd - walk), low, plaster, ARCADE, low, tiles, false);
        out.hall(&self.deep(cb - walk, cb, cc + walk, cd - walk), low, plaster, ARCADE, low, tiles, false);
        soil.lay(&self.quad(ca + walk, cb - walk, cc + walk, cd - walk), &[[1.0, 0.0]], rgb(0.4, 0.47, 0.25), GRASS);
        out.tree(self.at((ca + cb) / 2.0, (cc + cd) / 2.0), 0.7, 0, rng.unit());
        out.hall(&self.deep(cb + 0.02, cb + 0.11, cc, cd), STOREY * 3.0, plaster, PLASTER, STOREY, tiles, false);
        for t in [cc + 0.07, cd - 0.04] {
            out.tree(self.at(s0 + 0.045, t + 0.06), rng.range(0.7, 0.95), 1, rng.unit());
        }
    }
}

/// A monument on a square: a column with its statue (0), a fountain (1), a bronze on a plinth (2).
fn monument(out: &mut Geometry, at: P2, kind: u32) {
    let stone = rgb(0.86, 0.8, 0.67);
    let bronze = rgb(0.3, 0.42, 0.35);
    match kind {
        0 => {
            out.prism(at, &ngon(at, 0.032, 4, PI / 4.0), 0.0, 0.03, stone, STONE);
            out.walls(at, &ngon(at, 0.011, 8, 0.0), 0.03, 0.2, stone, STONE, (BAY, STOREY, 0.0), 0.9);
            out.prism(at, &ngon(at, 0.019, 4, PI / 4.0), 0.2, 0.212, stone, STONE);
            out.spire(at, &ngon(at, 0.012, 5, 0.0), 0.212, 0.05, bronze, PLAIN);
        }
        1 => {
            let basin = ngon(at, 0.05, 8, 0.0);
            out.walls(at, &basin, 0.0, 0.02, stone, STONE, (BAY, STOREY, 0.0), 0.8);
            out.top(at, &basin, 0.015, rgb(0.25, 0.47, 0.52), PLAIN);
            out.walls(at, &ngon(at, 0.009, 6, 0.0), 0.015, 0.07, stone, STONE, (BAY, STOREY, 0.0), 0.9);
            out.prism(at, &ngon(at, 0.022, 8, 0.0), 0.07, 0.078, stone, STONE);
            out.spire(at, &ngon(at, 0.008, 5, 0.0), 0.078, 0.03, bronze, PLAIN);
        }
        _ => {
            out.prism(at, &ngon(at, 0.034, 4, 0.3), 0.0, 0.05, stone, STONE);
            out.walls(at, &ngon(at, 0.018, 5, 0.0), 0.05, 0.085, bronze, PLAIN, (BAY, STOREY, 0.0), 0.8);
            out.spire(at, &ngon(at, 0.018, 5, 0.0), 0.085, 0.035, bronze, PLAIN);
        }
    }
}

/// A gate between the towers at `p` and `q`: its house over a dark, pointed archway, under battlements (and a
/// roof, if it has one).
fn gatehouse(out: &mut Geometry, p: P2, q: P2, tall: f32, stone: Rgb, tiles: Option<Rgb>) {
    let along = unit(sub(q, p));
    let side = turn(along);
    let mid = lerp(p, q, 0.5);
    let (a, b) = (lerp(p, q, 0.1), lerp(p, q, 0.9));
    let thick = mul(side, 0.075);
    let house = [sub(a, thick), sub(b, thick), add(b, thick), add(a, thick)];
    out.walls(mid, &house, 0.0, tall + MERLON, stone, BATTLEMENT, (MERLON, tall, 0.0), 0.65);
    out.top(mid, &house, tall, shade(stone, 0.75), STONE);
    if let Some(tiles) = tiles {
        let inner = mul(side, 0.05);
        let (c, d) = (lerp(p, q, 0.2), lerp(p, q, 0.8));
        out.roof(mid, &[sub(c, inner), sub(d, inner), add(d, inner), add(c, inner)], tall, 0.07, tiles, stone, true);
    }
    let wide = mul(along, length(sub(q, p)) * 0.19);
    let dark = rgb(0.1, 0.08, 0.07);
    for hand in [-1.0f32, 1.0] {
        let face = add(mid, mul(side, hand * 0.078));
        out.face(
            &[
                up(sub(face, wide), 0.0),
                up(add(face, wide), 0.0),
                up(add(face, wide), tall * 0.4),
                up(face, tall * 0.56),
                up(sub(face, wide), tall * 0.4),
            ],
            &[[0.0, 0.0]],
            mid,
            [side[0] * hand, 0.0, side[1] * hand],
            &[dark],
            PLAIN,
        );
    }
}

/// A windmill: a white tower under a cap, its four sails toward `way`.
fn windmill(out: &mut Geometry, at: P2, way: P2) {
    let white = rgb(0.87, 0.81, 0.68);
    out.walls(at, &ngon(at, 0.046, 8, 0.0), 0.0, 0.07, white, STONE, (BAY, STOREY, 0.0), 0.7);
    out.walls(at, &ngon(at, 0.039, 8, 0.0), 0.07, 0.135, white, STONE, (BAY, STOREY, 0.0), 0.9);
    out.spire(at, &ngon(at, 0.046, 8, 0.0), 0.135, 0.05, rgb(0.45, 0.31, 0.22), ROOF);
    let side = turn(way);
    let hub = add(at, mul(way, 0.052));
    let sail = rgb(0.88, 0.84, 0.72);
    for k in 0..4 {
        let (sin, cos) = (k as f32 * PI / 2.0 + 0.4).sin_cos();
        let blade = |r: f32, w: f32| -> P3 {
            let (x, y) = (r * cos - w * sin, r * sin + w * cos);
            [hub[0] + side[0] * x, 0.13 + y, hub[1] + side[1] * x]
        };
        out.face(
            &[blade(0.012, -0.003), blade(0.112, -0.003), blade(0.112, 0.024), blade(0.012, 0.024)],
            &[[0.0, 0.0]],
            at,
            [way[0], 0.0, way[1]],
            &[sail],
            PLAIN,
        );
    }
}

/// A village around `at`, its street along `way`: houses on both sides (thatch among the tiles), its church at the
/// street's end, on its own trodden ground.
fn village(out: &mut Geometry, soil: &mut Geometry, ground: &Ground, site: &Site, at: P2, way: P2, rng: &mut Rng) {
    let side = turn(way);
    let ring = ngon(at, 0.62, 10, 0.0);
    for k in 0..ring.len() {
        let corners = [at, ring[k], ring[(k + 1) % ring.len()]];
        soil.lay(&corners, &[[0.85, 0.4], [0.0, 0.7], [0.0, 0.7]], rgb(0.6, 0.52, 0.37), EARTH);
    }
    let (from, to) = (sub(at, mul(way, 0.42)), add(at, mul(way, 0.42)));
    let half = mul(side, 0.024);
    soil.lay(
        &[sub(from, half), sub(to, half), add(to, half), add(from, half)],
        &[[1.0, 0.0]],
        rgb(0.7, 0.6, 0.44),
        ROAD,
    );
    let rect = |c: P2, long: f32, across: f32| -> [P2; 4] {
        let (u, v) = (mul(way, long), mul(side, across));
        [sub(sub(c, u), v), sub(add(c, u), v), add(add(c, u), v), add(sub(c, u), v)]
    };
    let fits = |outline: &[P2; 4]| outline.iter().all(|q| ground.buildable(site, *q, 0.12));
    for k in -3..=3 {
        for hand in [-1.0f32, 1.0] {
            if rng.chance(0.2) {
                continue;
            }
            let along = k as f32 * 0.115 + rng.range(-0.02, 0.02);
            let c = add(at, add(mul(way, along), mul(side, hand * rng.range(0.075, 0.1))));
            let outline = rect(c, rng.range(0.04, 0.055), hand * rng.range(0.03, 0.04));
            if !fits(&outline) {
                continue;
            }
            let thatch = rng.chance(0.4);
            let roof = if thatch { rgb(0.62, 0.54, 0.36) } else { rgb_of(rng.pick(&TILES)) };
            let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.8, 1.0));
            let storeys = rng.pick(&[1.0, 1.0, 2.0]);
            out.hall(&outline, STOREY * storeys, plaster, PLASTER, STOREY, shade(roof, rng.range(0.85, 1.05)), thatch);
        }
    }
    let c = add(at, add(mul(way, 0.52), mul(side, 0.03)));
    let nave = rect(c, 0.075, 0.04);
    if fits(&nave) {
        let wall = rgb(0.85, 0.78, 0.63);
        let tiles = rgb_of(TILES[0]);
        out.hall(&nave, 0.11, wall, STONE, STOREY, tiles, false);
        let bell = add(c, add(mul(way, -0.1), mul(side, 0.05)));
        out.tower(&ngon(bell, 0.032, 4, PI / 4.0 + way[1].atan2(way[0])), 0.22, wall, Some((0.08, tiles)));
    }
    for _ in 0..5 {
        let p = add(at, [rng.range(-0.45, 0.45), rng.range(-0.45, 0.45)]);
        if away(&[from, to], p) > 0.16 && ground.buildable(site, p, 0.1) {
            out.tree(p, rng.range(0.7, 1.0), rng.pick(&[0, 1, 1, 2]), rng.unit());
        }
    }
}

/// Builds the port city at `site`; `None` if its seat is not by the water.
pub fn city(ground: &Ground, site: &Site) -> Option<City> {
    let mut rng = Rng(mix(site.seed ^ 0x9e37_79b9));
    let size = (site.pop as f32 / 1000.0).sqrt();
    let half = (0.36 * size).clamp(1.3, 3.4);
    let deep = (0.25 * size).clamp(1.0, 2.3);
    let great = site.pop >= 200_000;
    // How far the farmed country reaches beyond the walls.
    let belt = 2.0;
    let mut frame = Frame::new(ground, site.at, 2.0 * half + 2.6)?;
    // The town keeps to its own county: it lies along as much of the shore as is its county's, moved along it
    // from the seat if it must, and is no longer than that.
    let own = |p: P2| {
        let county = ground.county(p);
        county == site.county || county == 0
    };
    let along = |hand: f32| -> f32 {
        let mut s = 0.0;
        while s < 2.0 * half + 1.0 && own(frame.at(hand * (s + 0.1), 0.3)) && own(frame.at(hand * (s + 0.1), 0.9)) {
            s += 0.1;
        }
        hand * s
    };
    let (west, east) = (along(-1.0), along(1.0));
    let longest = (east - west - 1.0) / 2.0;
    if longest < 0.9 {
        return None;
    }
    // Where along that shore: where its county leaves it the most room inland, not far from the seat. A town that
    // its county keeps from going as deep as it would is longer instead.
    let reaches: Vec<f32> = (0..=((east - west) / 0.1) as usize)
        .map(|k| {
            let s = west + 0.1 * k as f32;
            let mut t = 0.3;
            while t < 6.0 && own(frame.at(s, t + 0.1)) {
                t += 0.1;
            }
            t
        })
        .collect();
    let reach_at = |s: f32| reaches[(((s - west) / 0.1).round().max(0.0) as usize).min(reaches.len() - 1)];
    // For a town `half` long each way: where it lies best, and how much of the depth it wants it gets there.
    let fit = |half: f32| -> (f32, f32) {
        let share = |c: f32| -> f32 {
            let (mut got, mut wanted) = (0.0, 0.0);
            let mut s = -half;
            while s <= half {
                let want = deep * 0.95 * (1.0 - (s / half).powi(2)).max(0.0).sqrt();
                got += want.min(reach_at(c + s) - 0.45).max(0.0);
                wanted += want;
                s += 0.1;
            }
            got / wanted.max(1e-6)
        };
        let (low, high) = (west + half + 0.5, east - half - 0.5);
        let (low, high) = (low.max(-0.75 * half).min(high), high.min(0.75 * half).max(low));
        let best = (0..=((high - low).max(0.0) / 0.1) as usize)
            .map(|k| low + 0.1 * k as f32)
            .max_by(|a, b| (share(*a) - 0.08 * a.abs()).total_cmp(&(share(*b) - 0.08 * b.abs())))
            .unwrap_or(low);
        (best, share(best))
    };
    let mut half = half.min(longest);
    let (mut moved, share) = fit(half);
    if share < 0.9 {
        half = (half / share.max(0.6)).min(longest);
        (moved, _) = fit(half);
    }
    frame.zero = (frame.zero as f32 + moved / frame.step) as usize;
    let frame = frame;
    // How far inland the county reaches behind each stretch of the shore (every tenth of a map pixel along it).
    let rooms: Vec<f32> = (0..=(2.0 * half / 0.1) as usize)
        .map(|k| {
            let s = -half + 0.1 * k as f32;
            let mut t = 0.3;
            while t < 6.0 && own(frame.at(s, t + 0.1)) {
                t += 0.1;
            }
            t
        })
        .collect();
    let room = |s: f32| -> f32 {
        let k = (((s + half) / 0.1).round().max(0.0) as usize).min(rooms.len() - 1);
        rooms[k.saturating_sub(3)..=(k + 3).min(rooms.len() - 1)].iter().copied().fold(f32::MAX, f32::min)
    };
    let stone = rgb(0.77, 0.67, 0.5);
    let pale_stone = rgb(0.84, 0.77, 0.62);
    let town = Town { frame: &frame, stone, marble: rgb(0.91, 0.88, 0.8), tiles: rgb(0.62, 0.36, 0.26) };
    let mut standing = Geometry::default();
    let mut soil = Geometry::default();
    let mut fields = Geometry::default();

    // The town's depth behind each stretch of its shore: uneven, blunt at one end and thin at the other, with a
    // quarter that bulges out; nothing at its ends.
    let lobe = (rng.range(-0.5, 0.5) * half, rng.range(0.1, 0.28) * deep);
    let blunt = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let depth = |s: f32| -> f32 {
        let across = s / half;
        if across.abs() >= 1.0 {
            return 0.0;
        }
        let power = if across * blunt > 0.0 { 3.4 } else { 1.8 };
        let outline = (1.0 - across.abs().powf(power)).sqrt();
        let uneven = 0.7 + 0.34 * smooth(s * 0.9 + 40.0, site.seed) + 0.2 * smooth(s * 2.6 + 7.0, site.seed ^ 0x51);
        ((deep * uneven + lobe.1 * (-((s - lobe.0) / 0.5).powi(2)).exp()) * outline).min(room(s) - 0.45).max(0.0)
    };
    // How much in the middle of things a place is: 1 at the harbor's middle, 0 at the town's edge.
    let heart = |s: f32, t: f32| (1.0 - (s / half).abs().max(t.max(0.0) / deep)).clamp(0.0, 1.0);
    let buildable = |p: P2| ground.buildable(site, p, WATERFRONT);

    // The streets that run from the waterfront to the gates.
    let radials = [
        (-0.56 + 0.1 * (rng.unit() - 0.5)) * half,
        (0.02 + 0.1 * (rng.unit() - 0.5)) * half,
        (0.54 + 0.1 * (rng.unit() - 0.5)) * half,
    ];
    let street = 0.08;

    // The precincts of the town's great buildings, each where it belongs if it fits there: the citadel on the
    // higher of the two stretches of the town's back between the gates' streets, the palace on the harbor, the
    // cathedral in the middle, the market, the churches and friaries toward the edges.
    let mut precincts: Vec<(Kind, Block)> = Vec::new();
    {
        let mut wants: Vec<(Kind, f32, f32, f32, f32)> = Vec::new();
        let (wide, far) = if great { (1.08, 0.76) } else { (0.8, 0.56) };
        let rise = |s: f32| ground.metres(frame.at(s, depth(s) - far / 2.0));
        let high = if rise(-0.27 * half) > rise(0.28 * half) { -0.27 * half } else { 0.28 * half };
        wants.push((Kind::Citadel, high, depth(high) - far + 0.02, wide, far));
        wants.push((Kind::Palace, -0.14 * half, 0.2, 0.62, 0.44));
        wants.push((Kind::Cathedral, 0.18 * half, 0.36 * deep, 0.86, 0.56));
        wants.push((Kind::Market, 0.44 * half, 0.2 * deep + 0.2, 0.5, 0.4));
        wants.push((Kind::Basilica, -0.42 * half, 0.36 * deep, 0.44, 0.4));
        wants.push((Kind::Friary, -0.7 * half, 0.22 * deep, 0.52, 0.42));
        if size > 5.0 {
            wants.push((Kind::Friary, 0.72 * half, 0.36 * deep, 0.52, 0.42));
        }
        if size > 9.0 {
            wants.push((Kind::Basilica, 0.3 * half, 0.7 * deep, 0.44, 0.4));
            wants.push((Kind::Friary, -0.2 * half, 0.66 * deep, 0.52, 0.42));
        }
        for (kind, middle_s, front, width, across) in wants {
            'fit: for dt in [0.0, 0.15, -0.15, 0.3] {
                for ds in [0.0, 0.15, -0.15, 0.3, -0.3, 0.6, -0.6] {
                    let (s0, t0) = (middle_s + ds - width / 2.0, front + dt);
                    let b = Block { s0, s1: s0 + width, t0, t1: t0 + across };
                    let inside = kind == Kind::Citadel || (b.t1 < depth(b.s0) + 0.02 && b.t1 < depth(b.s1) + 0.02);
                    let clear = precincts
                        .iter()
                        .all(|(_, o)| b.s1 + 0.1 < o.s0 || b.s0 - 0.1 > o.s1 || b.t1 + 0.1 < o.t0 || b.t0 - 0.1 > o.t1)
                        && radials.iter().all(|r| *r < b.s0 - 0.08 || *r > b.s1 + 0.08);
                    let on_land = town.quad(b.s0, b.s1, b.t0, b.t1).iter().all(|p| buildable(*p))
                        && buildable(frame.at(b.center()[0], b.center()[1]));
                    if inside && clear && on_land && b.t0 > 0.1 {
                        precincts.push((kind, b));
                        break 'fit;
                    }
                }
            }
        }
    }
    let citadel = precincts.iter().find(|(kind, _)| *kind == Kind::Citadel).map(|(_, b)| *b);

    // The blocks, row by row from the water; each row makes way for the streets to the gates and for the precincts
    // it meets, and the last rows are as shallow as the town's outline leaves them.
    let mut blocks: Vec<Block> = Vec::new();
    let mut t = -0.5;
    let mut row = 0;
    while t < deep * 1.6 {
        let row_depth = rng.range(0.3, 0.44);
        let mut gaps: Vec<(f32, f32)> = radials.iter().map(|r| (r - street / 2.0, r + street / 2.0)).collect();
        for (_, p) in &precincts {
            if p.t0 - 0.05 < t + row_depth && p.t1 + 0.05 > t {
                gaps.push((p.s0 - 0.06, p.s1 + 0.06));
            }
        }
        let mut s = -half + rng.range(0.0, 0.3);
        while s < half {
            let width = rng.range(0.42, 0.85);
            let mut pieces = vec![(s, s + width)];
            for (from, to) in &gaps {
                pieces = pieces
                    .into_iter()
                    .flat_map(|(a, b)| if b <= *from || a >= *to { vec![(a, b)] } else { vec![(a, *from), (*to, b)] })
                    .collect();
            }
            for (a, b) in pieces {
                if b - a < 0.14 {
                    continue;
                }
                let room = depth(a).min(depth(b)).min(depth((a + b) / 2.0)) + 0.1;
                let top = (t + row_depth).min(room);
                if top - t > 0.15 {
                    blocks.push(Block { s0: a, s1: b, t0: t, t1: top });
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

    // The walls' line: behind the town's back, and out around the citadel.
    let reach = half + 0.2;
    let wall_line = |s: f32| -> f32 {
        let own = depth(s.clamp(-half + 0.05, half - 0.05)).max(0.4) + 0.26;
        match citadel {
            Some(c) if s > c.s0 - 0.2 && s < c.s1 + 0.2 => own.max(c.t1 + 0.22),
            _ => own,
        }
    };
    // Its turns: from the water up one end, along the back from tower to tower (a pair of them at each gate), and
    // down the other end to the water.
    let mut nodes: Vec<Node> = Vec::new();
    {
        let mut stops: Vec<(f32, bool)> = vec![(-reach, false)];
        let mut s = -reach;
        while s < reach - 0.5 {
            let next = s + rng.range(0.45, 0.75);
            if let Some(r) = radials.iter().copied().find(|r| *r > s + 0.4 && *r < next + 0.4) {
                stops.push((r - 0.17, true));
                stops.push((r + 0.17, false));
                s = r + 0.17;
            } else {
                stops.push((next, false));
                s = next;
            }
        }
        stops.push((reach, false));
        if let Some(c) = citadel {
            for at in [c.s0 - 0.19, c.s1 + 0.19] {
                if stops.iter().all(|(s, _)| (s - at).abs() > 0.3) {
                    stops.push((at, false));
                }
            }
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let end = |hand: f32| -> Vec<P2> {
            let top = wall_line(hand * reach);
            let count = ((top + 0.3) / 0.55).ceil() as usize;
            (0..count)
                .map(|k| {
                    let f = k as f32 / count as f32;
                    frame.at(hand * (reach + 0.16 * (1.0 - f)), -0.3 + (top + 0.3) * f)
                })
                .collect()
        };
        nodes.extend(end(-1.0).into_iter().map(|at| Node { at, gate: false, corner: false }));
        let last = stops.len() - 1;
        for (k, (s, gate)) in stops.iter().enumerate() {
            let paired = *gate || (k > 0 && stops[k - 1].1);
            let kink = if paired || k == 0 || k == last { 0.0 } else { rng.range(0.0, 0.1) };
            let line = if paired { wall_line(if *gate { s + 0.17 } else { s - 0.17 }) } else { wall_line(*s) };
            nodes.push(Node { at: frame.at(*s, line + kink), gate: *gate, corner: k == 0 || k == last });
        }
        nodes.extend(end(1.0).into_iter().rev().map(|at| Node { at, gate: false, corner: false }));
    }
    let outline: Vec<P2> = nodes.iter().map(|n| n.at).collect();
    // How far outside the walls a point is (inside them, below zero).
    let outside = |p: P2| -> f32 {
        let d = away(&outline, p);
        if within(&outline, p) { -d } else { d }
    };

    // The villages, a way off, each on level ground of its own; and how much the land is farmed: all of it by the
    // walls and around the villages, less and less away from them, unevenly.
    let mut villages: Vec<P2> = Vec::new();
    for _ in 0..120 {
        if villages.len() >= 3 + (size / 5.0) as usize {
            break;
        }
        let p = frame.at(rng.range(-(half + 1.9), half + 1.9), rng.range(0.4, deep + 2.1));
        let d = outside(p);
        let level = [[0.0, 0.0], [0.35, 0.0], [-0.35, 0.0], [0.0, 0.35], [0.0, -0.35]]
            .iter()
            .all(|o| ground.buildable(site, add(p, *o), 0.25) && ground.grade(add(p, *o)) < 700.0);
        if (1.0..2.2).contains(&d) && level && villages.iter().all(|v| length(sub(*v, p)) > 1.2) {
            villages.push(p);
        }
    }
    let farmed = |p: P2| -> f32 {
        let mut most = 1.0 - outside(p) / belt;
        for v in &villages {
            most = most.max(0.78 - length(sub(p, *v)) / 1.1);
        }
        most + 0.5 * (smooth2(p[0] * 0.9, p[1] * 0.9, site.seed ^ 0x3a) - 0.5)
    };

    // The fields: the land cut into pieces of every shape, each against its neighbors, bending a little as land
    // does. Each is sown, fallow, meadow or vines; a hedge grows along its edge (the shader's), with a tree here
    // and there, and the fields thin out into the wild.
    {
        let (cu, cv) = (0.3, 0.44);
        let origin = frame.at(0.0, 0.0);
        let v_axis = frame.inland(0.0);
        let u_axis = turn(v_axis);
        let on_map = |g: P2| -> P2 {
            let p = add(origin, add(mul(u_axis, g[0] * cu), mul(v_axis, g[1] * cv)));
            let bend = |seed: u32| 0.3 * (smooth2(p[0] * 0.7, p[1] * 0.7, site.seed ^ seed) - 0.5);
            add(p, [bend(0x11), bend(0x29)])
        };
        let seed_at = |i: i32, j: i32| -> P2 {
            [
                i as f32 + 0.5 + 0.8 * (hash(i, j, site.seed ^ 0x61) - 0.5),
                j as f32 + 0.5 + 0.8 * (hash(i, j, site.seed ^ 0x67) - 0.5),
            ]
        };
        let shows = |p: P2| -> f32 {
            if !ground.buildable(site, p, 0.0) {
                return 0.0;
            }
            smoothstep(0.1, 0.42, farmed(p)) * (1.0 - smoothstep(600.0, 1100.0, ground.grade(p)))
        };
        let columns = ((half + belt + 1.0) / cu) as i32;
        let rows = ((deep + belt + 1.4) / cv) as i32;
        for i in -columns..columns {
            for j in -3..rows {
                let c = seed_at(i, j);
                let center = on_map(c);
                let here = farmed(center);
                let luck = hash(i, j, site.seed ^ 0x77);
                if here < 0.22
                    || outside(center) < 0.05
                    || !ground.buildable(site, center, 0.08)
                    || ground.grade(center) > 900.0
                    || (here < 0.55 && luck < 0.15)
                {
                    continue;
                }
                let mut shape: Vec<P2> = vec![
                    [c[0] - 1.6, c[1] - 1.6],
                    [c[0] + 1.6, c[1] - 1.6],
                    [c[0] + 1.6, c[1] + 1.6],
                    [c[0] - 1.6, c[1] + 1.6],
                ];
                for di in -2..=2 {
                    for dj in -2..=2 {
                        if (di, dj) != (0, 0) {
                            let other = seed_at(i + di, j + dj);
                            shape = clip(&shape, lerp(c, other, 0.5), sub(other, c));
                        }
                    }
                }
                if shape.len() < 3 {
                    continue;
                }
                let corners: Vec<P2> = shape.iter().map(|g| on_map(*g)).collect();
                let near = outside(center) < 0.5;
                let (kind, crop) = match luck {
                    l if near && l < 0.5 => (VINES, (0.5, 0.44, 0.29)),
                    l if l < 0.36 => (SOWN, (0.74, 0.65, 0.38)),
                    l if l < 0.54 => (SOWN, (0.47, 0.54, 0.28)),
                    l if l < 0.68 => (SOWN, (0.55, 0.45, 0.31)),
                    l if l < 0.84 => (MEADOW, (0.44, 0.5, 0.27)),
                    _ => (VINES, (0.5, 0.44, 0.29)),
                };
                // Its furrows along its longest side.
                let longest = (0..corners.len())
                    .map(|k| sub(corners[(k + 1) % corners.len()], corners[k]))
                    .max_by(|a, b| length(*a).total_cmp(&length(*b)))
                    .unwrap_or([1.0, 0.0]);
                let tone = 0.86 + 0.22 * hash(i, j, site.seed ^ 0x83);
                fields.field(center, &corners, shows, longest[1].atan2(longest[0]), shade(rgb_of(crop), tone), kind);
                // A tree in a hedge's corner, a few in a meadow.
                let tree = hash(i, j, site.seed ^ 0x91);
                if tree < 0.3 && shows(corners[0]) > 0.6 && outside(corners[0]) > 0.15 {
                    standing.tree(corners[0], 0.7 + tree, (tree * 40.0) as u32 % 3, luck);
                }
                if kind == MEADOW && shows(center) > 0.6 {
                    standing.tree(lerp(center, corners[1], 0.4), 0.9, 1, tree);
                }
            }
        }
    }

    // The town's own ground, under everything from the water to a little beyond its walls: trodden earth among the
    // houses, green toward the walls and outside them, thinning into the country.
    {
        let earth = rgb(0.6, 0.51, 0.37);
        let cell = 0.2;
        let edge = half + 0.6;
        let mut s = -edge;
        while s < edge {
            let (a, b) = (s, (s + cell).min(edge));
            let levels = |s: f32| -> [(f32, f32, f32); 6] {
                let w = wall_line(s.clamp(-reach, reach));
                let d = depth(s);
                let ends = 1.0 - smoothstep(reach + 0.08, edge, s.abs());
                let green = |t: f32| if t < d { 0.2 } else { 0.75 };
                [
                    (-0.7, ends, 0.1),
                    (0.3 * w, ends, green(0.3 * w)),
                    (0.6 * w, ends, green(0.6 * w)),
                    (0.85 * w, ends, green(0.85 * w)),
                    (w + 0.08, ends, 0.75),
                    (w + 0.4, 0.0, 0.7),
                ]
            };
            let (la, lb) = (levels(a), levels(b));
            for k in 0..5 {
                let corners =
                    [frame.at(a, la[k].0), frame.at(b, lb[k].0), frame.at(b, lb[k + 1].0), frame.at(a, la[k + 1].0)];
                let marks =
                    [[la[k].1, la[k].2], [lb[k].1, lb[k].2], [lb[k + 1].1, lb[k + 1].2], [la[k + 1].1, la[k + 1].2]];
                soil.lay(&corners, &marks, earth, EARTH);
            }
            s += cell;
        }
    }
    // Its streets: cobbles around every block, along the waterfront, and up each street to its gate.
    {
        let cobble = rgb(0.67, 0.58, 0.44);
        let mut s = -0.86 * half;
        while s < 0.86 * half {
            soil.lay(&town.quad(s, s + 0.2, -0.7, 0.2), &[[1.0, 0.0]], cobble, COBBLE);
            s += 0.2;
        }
        for block in &blocks {
            let Block { s0, s1, t0, t1 } = *block;
            if buildable(frame.at(block.center()[0], block.center()[1])) {
                let tone = shade(cobble, 0.94 + 0.12 * hash((s0 * 50.0) as i32, (t0 * 50.0) as i32, site.seed));
                soil.lay(&town.quad(s0 - 0.05, s1 + 0.05, t0 - 0.05, t1 + 0.05), &[[1.0, 0.0]], tone, COBBLE);
            }
        }
        for r in radials {
            let top = wall_line(r);
            let mut t = 0.0;
            while t < top {
                soil.lay(&town.quad(r - 0.05, r + 0.05, t, (t + 0.2).min(top)), &[[1.0, 0.0]], cobble, COBBLE);
                t += 0.2;
            }
        }
    }

    // A house in the town's own coordinates: its front from (s0, front) to (s1, front), its back at `back`. The
    // row that fronts the harbor stands over an arcade.
    let house = |standing: &mut Geometry, rng: &mut Rng, (s0, s1): (f32, f32), (front, back): (f32, f32)| {
        let outline = [frame.at(s0, front), frame.at(s1, front), frame.at(s1, back), frame.at(s0, back)];
        if !outline.iter().all(|p| buildable(*p)) {
            return;
        }
        let c = heart((s0 + s1) / 2.0, (front + back) / 2.0);
        let storeys = (1.6 + 4.2 * c * rng.range(0.35, 1.0) + rng.range(0.0, 1.2)).round();
        let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.05));
        let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.78, 1.1));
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
            return;
        }
        let material = if front < back && front < 0.5 { ARCADE } else { PLASTER };
        let height = STOREY * storeys + rng.range(0.0, 0.015);
        standing.hall(&outline, height, plaster, material, STOREY, tiles, rng.chance(0.12));
    };
    // A row of houses wall to wall, fronting the street at `front`.
    let terrace = |standing: &mut Geometry, rng: &mut Rng, (s0, s1): (f32, f32), (front, back): (f32, f32)| {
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
    for block in &blocks {
        let Block { s0, s1, t0, t1 } = *block;
        let (width, across) = (s1 - s0, t1 - t0);
        let land = |s: f32, t: f32| buildable(frame.at(s, t));
        // A parish church at a block's end, on its own little square.
        let mut start = s0;
        if churches > 0 && width > 0.95 && across > 0.28 && rng.chance(0.45) && land(s0, t0) && land(s0 + 0.44, t1) {
            churches -= 1;
            soil.lay(&town.quad(s0, s0 + 0.44, t0, t1), &[[1.0, 0.0]], rgb(0.79, 0.69, 0.53), PAVED);
            let plaster = rgb_of(rng.pick(&PLASTERS));
            let nave = town.deep(s0 + 0.12, s0 + 0.28, t0 + 0.05, t1 - 0.03);
            let brick = rng.chance(0.4);
            let (wall, material) = if brick { (rgb(0.74, 0.52, 0.4), BRICK) } else { (plaster, STONE) };
            standing.hall(&nave, 0.17, wall, material, STOREY, rgb_of(rng.pick(&TILES)), false);
            let bell = ngon(frame.at(s0 + 0.35, t1 - 0.09), 0.045, 4, town.square(s0));
            standing.tower(&bell, 0.34, shade(wall, 0.95), Some((0.1, town.tiles)));
            start = s0 + 0.48;
        }
        if across >= 0.36 && s1 - start >= 0.4 {
            let deep_of = 0.125;
            let inner = [
                frame.at(start + deep_of, t0 + deep_of),
                frame.at(s1 - deep_of, t0 + deep_of),
                frame.at(s1 - deep_of, t1 - deep_of),
                frame.at(start + deep_of, t1 - deep_of),
            ];
            let whole = land(start, t0) && land(s1, t0) && land(s1, t1) && land(start, t1);
            if whole && heart(block.center()[0], block.center()[1]) > 0.3 && rng.chance(0.16) {
                // A noble house: one palace around its court, with a tower at its corner.
                let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.9, 1.05));
                let tiles = shade(rgb_of(rng.pick(&TILES)), rng.range(0.9, 1.05));
                let storey = STOREY * 1.25;
                let tall = storey * rng.pick(&[3.0, 4.0]);
                standing.hall(&town.quad(start, s1, t0, t0 + deep_of), tall, plaster, PLASTER, storey, tiles, true);
                standing.hall(&town.quad(start, s1, t1 - deep_of, t1), tall, plaster, PLASTER, storey, tiles, true);
                for (a, b) in [(start, start + deep_of), (s1 - deep_of, s1)] {
                    standing.hall(
                        &town.deep(a, b, t0 + deep_of, t1 - deep_of),
                        tall * 0.92,
                        plaster,
                        PLASTER,
                        storey,
                        tiles,
                        false,
                    );
                }
                soil.lay(&inner, &[[1.0, 0.0]], rgb(0.79, 0.69, 0.53), PAVED);
                let at = frame.at(start + 0.06, t0 + 0.06);
                standing.great_tower(at, 0.055, 4, town.square(start), tall + 0.2, shade(stone, 1.02), None);
                continue;
            }
            // Houses around a courtyard.
            terrace(&mut standing, &mut rng, (start, s1), (t0, t0 + deep_of));
            terrace(&mut standing, &mut rng, (start, s1), (t1, t1 - deep_of));
            for (edge, within_block) in [(start, start + deep_of), (s1, s1 - deep_of)] {
                let outline = [
                    frame.at(edge, t0 + deep_of),
                    frame.at(edge, t1 - deep_of),
                    frame.at(within_block, t1 - deep_of),
                    frame.at(within_block, t0 + deep_of),
                ];
                if outline.iter().all(|p| buildable(*p)) {
                    let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.05));
                    let height = STOREY * (2.0 + (2.5 * heart(edge, t0)).round());
                    standing.hall(&outline, height, plaster, PLASTER, STOREY, rgb_of(rng.pick(&TILES)), false);
                }
            }
            if inner.iter().all(|p| buildable(*p)) {
                soil.lay(&inner, &[[1.0, 0.0]], shade(rgb(0.4, 0.46, 0.25), rng.range(0.85, 1.1)), GRASS);
                if rng.chance(0.6) {
                    gardens.push(lerp(inner[0], inner[2], rng.range(0.3, 0.7)));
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
        standing.tree(at, rng.range(0.7, 1.0), rng.pick(&[0, 1, 1]), rng.unit());
    }
    for (kind, b) in &precincts {
        match kind {
            Kind::Citadel => town.citadel(&mut standing, &mut soil, *b, great),
            Kind::Palace => town.palace(&mut standing, &mut soil, *b),
            Kind::Cathedral => town.cathedral(&mut standing, &mut soil, *b, &mut rng),
            Kind::Market => town.market(&mut standing, &mut soil, *b, &mut rng),
            Kind::Basilica => town.basilica(&mut standing, &mut soil, *b),
            Kind::Friary => town.friary(&mut standing, &mut soil, *b, &mut rng),
        }
    }
    // Trees where the town has left room: gardens and orchards inside the walls.
    for _ in 0..(40.0 * half) as usize {
        let (s, t) = (rng.range(-reach, reach), rng.range(0.3, deep * 1.6));
        let taken = blocks
            .iter()
            .chain(precincts.iter().map(|(_, b)| b))
            .any(|b| s > b.s0 - 0.07 && s < b.s1 + 0.07 && t > b.t0 - 0.07 && t < b.t1 + 0.07)
            || radials.iter().any(|r| (s - r).abs() < 0.1)
            || (s > arsenal.0 - 0.1 && s < arsenal.1 + 0.1 && t < 0.6);
        let p = frame.at(s, t);
        if !taken && t < wall_line(s) - 0.14 && outside(p) < -0.14 && buildable(p) {
            standing.tree(p, rng.range(0.65, 1.0), rng.pick(&[0, 1, 1, 2]), rng.unit());
        }
    }

    // The arsenal: long sheds side by side, open to the water, behind their own quay.
    {
        let mut s = arsenal.0;
        while s + 0.12 < arsenal.1 {
            let shed = town.deep(s, s + 0.11, 0.08, 0.5);
            if shed.iter().all(|p| ground.buildable(site, *p, 0.05)) {
                standing.hall(&shed, 0.07, rgb(0.76, 0.6, 0.45), BRICK, 0.2, rgb(0.6, 0.31, 0.21), false);
            }
            s += 0.125;
        }
    }

    // The walls: a great tower at every turn, the curtain between them, a gatehouse where a street leaves.
    let on_land = |p: P2| ground.shore(p) > 0.05;
    let mut gates: Vec<(P2, P2)> = Vec::new();
    {
        let center = frame.at(0.0, 0.3);
        for i in 0..nodes.len() {
            let p = nodes[i].at;
            if !on_land(p) {
                continue;
            }
            let next = nodes.get(i + 1).filter(|n| on_land(n.at));
            let along = match (next, i) {
                (Some(n), _) => unit(sub(n.at, p)),
                (None, 0) => [1.0, 0.0],
                (None, _) => unit(sub(p, nodes[i - 1].at)),
            };
            let angle = PI / 4.0 + along[1].atan2(along[0]);
            let tone = shade(stone, rng.range(0.94, 1.05));
            if nodes[i].gate || (i > 0 && nodes[i - 1].gate) {
                standing.great_tower(p, 0.1, 10, 0.0, 0.54, stone, None);
            } else if nodes[i].corner {
                standing.great_tower(p, 0.115, 10, 0.0, 0.5, tone, Some(town.tiles));
            } else if rng.chance(0.6) {
                let roof = if rng.chance(0.25) { Some(town.tiles) } else { None };
                standing.great_tower(p, 0.095, 4, angle, 0.44, tone, roof);
            } else {
                standing.great_tower(p, 0.082, 10, 0.0, 0.44, tone, None);
            }
            let Some(next) = next else { continue };
            if nodes[i].gate {
                gatehouse(&mut standing, p, next.at, 0.4, stone, Some(town.tiles));
                let mid = lerp(p, next.at, 0.5);
                let out = turn(along);
                gates.push((mid, if dot(out, sub(mid, center)) > 0.0 { out } else { mul(out, -1.0) }));
            } else {
                standing.curtain(p, next.at, 0.3, 0.09, stone);
            }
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
    // A pier (or a mole): a bank along `path`, `width` wide, standing `high` over the water.
    let bank = |standing: &mut Geometry, path: &[P2], width: f32, high: f32, color: Rgb, material: f32| {
        for pair in path.windows(2) {
            let (p, q) = (pair[0], pair[1]);
            let side = mul(unit(turn(sub(q, p))), width / 2.0);
            let stretch = [sub(p, side), sub(q, side), add(q, side), add(p, side)];
            let foot = lerp(p, q, 0.5);
            standing.walls(foot, &stretch, -0.03, high, color, material, (BAY, STOREY, 0.0), 0.7);
            standing.top(foot, &stretch, high, color, material);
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
        bank(&mut standing, &[from, end], 0.06, 0.012, rgb(0.52, 0.4, 0.29), WOOD);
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
            bank(&mut standing, &path, 0.085, 0.03, pale_stone, STONE);
            let head = path[path.len() - 1];
            standing.tower(&ngon(head, 0.07, 8, 0.0), 0.2, pale_stone, None);
            standing.tower(&ngon(head, 0.045, 8, 0.0), 0.36, pale_stone, Some((0.06, town.tiles)));
        }
    }
    // The great light on the point at the town's other end.
    {
        let at = add(frame.shore(quay_half + 0.25), mul(unit(ground.inland(frame.shore(quay_half + 0.25))), 0.12));
        if on_land(at) {
            standing.tower(&ngon(at, 0.085, 4, 0.3), 0.36, pale_stone, None);
            standing.tower(&ngon(at, 0.058, 4, 0.3), 0.66, pale_stone, None);
            standing.tower(&ngon(at, 0.03, 8, 0.0), 0.74, pale_stone, Some((0.05, town.tiles)));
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

    // The country: the villages; a road from each gate to the nearest village not yet reached (or out into the
    // fields), houses along it by the gate and cypresses farther out; windmills on the rises.
    let center = frame.at(0.0, 0.3);
    for v in &villages {
        village(&mut standing, &mut soil, ground, site, *v, unit(sub(*v, center)), &mut rng);
    }
    let mut reached: Vec<usize> = Vec::new();
    for (from, out) in &gates {
        let goal = (0..villages.len())
            .filter(|k| !reached.contains(k))
            .min_by(|a, b| length(sub(villages[*a], *from)).total_cmp(&length(sub(villages[*b], *from))));
        // Where the village's street begins.
        let end = goal.map(|k| sub(villages[k], mul(unit(sub(villages[k], center)), 0.42)));
        let mut path = vec![sub(*from, mul(*out, 0.1))];
        let mut p = *from;
        let mut way = *out;
        for k in 0..if end.is_some() { 80 } else { 22 } {
            let pull = match end {
                Some(e) => mul(unit(sub(e, p)), 0.2 + 0.012 * k as f32),
                None => [0.0, 0.0],
            };
            way = unit(add(add(way, pull), [rng.range(-0.12, 0.12), rng.range(-0.12, 0.12)]));
            p = add(p, mul(way, 0.09));
            if !ground.buildable(site, p, 0.1) {
                break;
            }
            path.push(p);
            if let (Some(e), Some(k)) = (end, goal)
                && length(sub(e, p)) < 0.14
            {
                path.push(e);
                reached.push(k);
                break;
            }
            let side = turn(way);
            if (2..9).contains(&k) {
                for hand in [-1.0, 1.0] {
                    if rng.chance(0.6) {
                        let at = add(p, mul(side, hand * 0.11));
                        let (u, v) = (mul(way, 0.06), mul(side, 0.045));
                        let outline = [
                            sub(sub(at, u), mul(v, hand)),
                            sub(add(at, u), mul(v, hand)),
                            add(add(at, u), mul(v, hand)),
                            add(sub(at, u), mul(v, hand)),
                        ];
                        if outline.iter().all(|q| ground.buildable(site, *q, 0.12) && outside(*q) > 0.16) {
                            let plaster = shade(rgb_of(rng.pick(&PLASTERS)), rng.range(0.85, 1.0));
                            let tiles = rgb_of(rng.pick(&TILES));
                            standing.hall(&outline, STOREY * 2.0, plaster, PLASTER, STOREY, tiles, false);
                        }
                    }
                }
            } else if k >= 9 && rng.chance(0.4) {
                standing.tree(add(p, mul(side, rng.pick(&[-0.08, 0.08]))), rng.range(0.7, 1.0), 0, rng.unit());
            }
        }
        let dust = rgb(0.7, 0.6, 0.44);
        for pair in path.windows(2) {
            let side = mul(unit(turn(sub(pair[1], pair[0]))), 0.03);
            let corners = [sub(pair[0], side), sub(pair[1], side), add(pair[1], side), add(pair[0], side)];
            soil.lay(&corners, &[[1.0, 0.0]], dust, ROAD);
        }
    }
    let mut mills: Vec<P2> = Vec::new();
    for _ in 0..60 {
        if mills.len() >= 2 + (size / 6.0) as usize {
            break;
        }
        let p = frame.at(rng.range(-(half + 1.0), half + 1.0), rng.range(0.4, deep + 1.3));
        let around =
            [[0.3, 0.0], [-0.3, 0.0], [0.0, 0.3], [0.0, -0.3]].iter().map(|o| ground.metres(add(p, *o))).sum::<f32>()
                / 4.0;
        if (0.35..1.2).contains(&outside(p))
            && ground.buildable(site, p, 0.2)
            && ground.metres(p) >= around
            && mills.iter().all(|m| length(sub(*m, p)) > 0.6)
            && villages.iter().all(|v| length(sub(*v, p)) > 0.6)
        {
            mills.push(p);
            windmill(&mut standing, p, unit([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)]));
        }
    }

    // The ground in the order it is drawn: the fields, then the town's own over them. Then onto the map, at the
    // size it is drawn.
    fields.append(soil);
    let mut soil = fields;
    for p in standing.positions.iter_mut().chain(soil.positions.iter_mut()) {
        let at = ground.real([p[0], p[2]]);
        *p = [at[0], p[1] * ground.scale, at[1]];
    }
    for foot in &mut standing.feet {
        let at = ground.real([foot[0], foot[1]]);
        (foot[0], foot[1]) = (at[0], at[1]);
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
    out.walls(at, &hull, -0.01, free, wood, WOOD, (BAY, STOREY, 0.0), 0.6);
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
