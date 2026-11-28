//! The roads between the towns, as roads were made, for a whole region at once: a net of two ranks, after the user's
//! notes (15 November, at Genoa: "The main major roads must be designed to connect the major cities more importantly,
//! the other cities/towns must be connected via those roads. Roads can go through cities/towns"; 21 November: "The
//! roads must cover the entire world like a net ... I have seen that one city is connected via a road to a city close
//! to it, but it's not to another. We should have as much as possible alternatives for roads, but not directly city to
//! city, roads also can be forked").
//!
//! - **Strade maestre** (`MAESTRA`): the great roads join each great city to those no other great city stands between
//!   (Gabriel's rule: none inside the circle on the two), and pass through every town on their way.
//! - **Strade** (`STRADA`): every town to its neighbours, by the same rule over all the seats, the nearest first,
//!   unless the roads already made join the two within a detour of `ALREADY` (a search over what is built: through
//!   its junctions, not only its towns); and every town the land joins to others leaves by two ways at least, as
//!   towns did (one road is all that a town at the end of a peninsula has).
//! - Each finds the easiest way over the land, as a road does (the user, 28 November: "They naturally follow the
//!   easiest paths they could"): the cheapest on one lattice (`least_way`, exact), costed by `city::going` on the
//!   ground as it is shaded (its valleys and ridges, at its latitude), so it runs along the coast, up a valley and
//!   over its lowest pass, slants or winds up the slopes and keeps off rough ground; dearer and dearer past `PITCH`
//!   of ROAD_GRADE, never over `HIGHEST`. A link the land makes far dearer than the straight way (`DEAREST`: over a
//!   ridge no road would cross) is not made. Along a road already trodden a way costs less (`WORN`: shortest paths
//!   on a cost of the land, merged where they meet, as in Galin and others' hierarchical road networks, 2011),
//!   beside one more (`BESIDE`), so roads going the same way share it and part at forks, and none runs alongside
//!   another; out of a town each goes its own way, by its own gate.
//! - Drawn once (`Network::drawn`): the lattice's paths make a graph whose junctions are where roads meet, cross or
//!   part; its stretches are strung into strokes through the junctions (the straightest of the same rank going on),
//!   each eased into bends at its own scale (`city::natural`, `bent`) and wandering a little as roads do round a
//!   field's bound or a rise (`city::wandering`, more on broken ground), eased less up a slope, and neither where it
//!   would make the way climb steeper than it was found (`kept`: its hairpins stay); a branch's end is set on the road
//!   it leaves. Each road's own line (a town's `Link`) is pieced from the same strokes, so towns and the net agree.
//!
//! A road runs from one town's middle to the next's. Within a town's circle (`reach`), a town that is built draws its
//! own streets from its gates out to where the road leaves the circle; the network draws the rest (`lay`).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

use crate::city::{
    Geometry, Ground, HALF_WIDE, MAESTRA, P2, ROAD_GRADE, STRADA, Stretch, VICINALE, climb, dot, going, hash, lay_way,
    length, lerp, natural, smoothstep, squared, sub, town_half, unit, wandering,
};

/// The people of a great city, which the great roads join.
pub const GREAT: f32 = 50_000.0;
/// How much longer than straight a great road may go to pass through a town on its way.
const DETOUR: f32 = 1.12;
/// A town is joined to a neighbour unless the roads already made join them within this much longer than straight.
const ALREADY: f32 = 1.35;
/// The longest great road, and the farthest neighbours a road joins (map pixels).
const LONGEST: f32 = 50.0;
const NEIGHBORS: f32 = 30.0;
/// The lattice the roads are found on, in the layout's units (a town's: the map at its drawn size).
const STEP: f32 = 0.2;
/// What going along a road already trodden costs a unit of its length (off the roads at least 1.6), and what going
/// beside one, not on it, adds.
const WORN: f32 = 0.8;
const BESIDE: f32 = 0.7;
/// What a unit of a way over level ground costs at least, off the roads (`city::going`).
const OFF_ROAD: f32 = 1.6;
/// How much dearer than the straight way over level ground a way may cost before the link is left unmade (the land
/// between the two too hard: a ridge with no pass a road would take), and how far aside of its way its search looks
/// (a share of its length, and no less than `NEAR` for a road, half that for a lane).
const DEAREST: [f32; 3] = [4.0, 2.5, 2.5];
const ASIDE: f32 = 0.6;
const NEAR: f32 = 3.0;
/// The share of ROAD_GRADE past which a way's climb costs it far more (`CLIMB` times the square of how far past), so
/// that the way found climbs with room to spare.
const PITCH: f32 = 0.8;
const CLIMB: f32 = 10.0;
/// The highest a way goes (metres, on the ground as it is shaded): the Great St Bernard's height, the highest of the
/// passes the roads of 1490 took over the Alps (2,469 metres; the Septimer 2,310, the Gotthard 2,106, the Mont Cenis
/// 2,083), and a little over it. A link that would go higher is not made.
const HIGHEST: f32 = 2600.0;
/// The ground's slope (`Ground::grade`, metres a map pixel: some 2 and 10 in a hundred) below which a way is eased and
/// wanders freely, and past which it keeps closer to the line its climb needs.
const LEVEL: f32 = 70.0;
const STEEP: f32 = 350.0;
/// How long a road's long bends are, in the layout's units (some 1.8 map pixels: six kilometres of the map, as far
/// as a road between two villages), and how far it wanders from its course at most on level ground, by rank (some 300
/// and 450 metres of the map; twice that on broken ground, where `kept` lets it).
const WAVE: f32 = 1.4;
const SWING: [f32; 5] = [0.06, 0.09, 0.1, 0.1, 0.1];
/// How tight a way of each rank may turn on level ground: the reach of its easing (a Gaussian over its length, in the
/// network's units: some 1.4, 1.2 and 0.9 kilometres of the map for the great roads, the roads and the lanes; a
/// quarter of that up a slope), so a bend is never sharper than a cart could take it; up a mountain the hairpins its
/// climb needs stay (`kept`).
const BEND: [f32; 5] = [0.3, 0.25, 0.19, 0.12, 0.12];
/// How far apart the hamlets of the open country lie (`lanes`, in the network's units: some three map pixels), how
/// far from a town of the region they still lie, and how far a lane between two of them goes at most.
const HAMLET: f32 = 2.3;
const HAMLETS_REACH: f32 = 9.0;
const LANE_LONGEST: f32 = 2.6 * HAMLET;
/// How far from a stroke's end it comes back to its course (where it meets another, or a town's middle).
const SETTLE: f32 = 0.35;
/// How far back from its end a branch bends to meet the road it leaves.
const MEET: f32 = 0.6;

/// A county's seat: where it is (map pixels), its people and its county's number.
#[derive(Clone, Debug)]
pub struct Seat {
    pub at: [f32; 2],
    pub pop: f32,
    pub county: u16,
}

/// A road: its points (map pixels) from the middle of one town to the middle of the next, the seats at its ends, and
/// its rank (`MAESTRA` or `STRADA`). Roads that go the same way share their points there.
#[derive(Clone, Debug)]
pub struct Road {
    pub points: Vec<[f32; 2]>,
    pub ends: [Option<usize>; 2],
    pub rank: u8,
}

/// The roads between the seats, and the net as it is drawn: each stretch once, outside the towns that are built;
/// and what it has within each such town's circle (`inner`, by seat), drawn only while the town's own roads are not
/// (far off, or before it is built), so that the net never stops short of a town.
#[derive(Clone, Debug, Default)]
pub struct Network {
    pub roads: Vec<Road>,
    pub drawn: Vec<Stretch>,
    pub inner: Vec<(usize, Stretch)>,
}

/// How far around its seat a town of `pop` keeps its own streets, in the layout's units: past its walls and the road
/// around them (an inland town may lie off its seat, on its river's bank or its own county's land), with room for its
/// streets to reach the roads.
pub fn reach(pop: f32) -> f32 {
    1.5 * town_half(pop) + 0.9
}

/// A place on the net: a town's seat, or a cell of the lattice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Node {
    Seat(usize),
    Cell(i32, i32),
}

/// Two nodes as a link between them, the lesser first.
fn link(a: Node, b: Node) -> (Node, Node) {
    if a <= b { (a, b) } else { (b, a) }
}

type Cell = (i32, i32);

fn tread(p: P2) -> Cell {
    ((p[0] / STEP).round() as i32, (p[1] / STEP).round() as i32)
}

fn cell((i, j): Cell) -> Node {
    Node::Cell(i, j)
}

/// A road made: its nodes from one end to the other, its seats (none for a lane: `usize::MAX`) and its rank.
struct Made {
    nodes: Vec<Node>,
    ends: [usize; 2],
    rank: u8,
}

/// The net as it is made, on the network's ground (`at` and `circle` in its layout's units).
struct Net<'a> {
    ground: &'a Ground<'a>,
    at: Vec<P2>,
    circle: Vec<f32>,
    /// The seats by the cell of a coarse grid (`grid`) they stand in.
    grid: f32,
    seats_in: HashMap<Cell, Vec<usize>>,
    /// Each link between two nodes and the best rank of the roads along it; each node's neighbours, in the order
    /// they were joined.
    links: BTreeMap<(Node, Node), u8>,
    next: BTreeMap<Node, Vec<Node>>,
    /// The lattice's cells and links trodden.
    cells: HashSet<Cell>,
    trodden: HashSet<(Cell, Cell)>,
    made: Vec<Made>,
}

impl<'a> Net<'a> {
    fn place(&self, node: Node) -> P2 {
        match node {
            Node::Seat(k) => self.at[k],
            Node::Cell(i, j) => [i as f32 * STEP, j as f32 * STEP],
        }
    }

    /// The seats within `r` of `p`, in their order.
    fn around(&self, p: P2, r: f32) -> Vec<usize> {
        let cell = |v: f32| (v / self.grid).floor() as i32;
        let mut out = Vec::new();
        for i in cell(p[0] - r)..=cell(p[0] + r) {
            for j in cell(p[1] - r)..=cell(p[1] + r) {
                for &k in self.seats_in.get(&(i, j)).map_or(&[][..], |v| &v[..]) {
                    if length(sub(self.at[k], p)) <= r {
                        out.push(k);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// The way over the land from seat `a` to seat `b` on the lattice (its first and last points the seats), or none
    /// if none goes over the land; it keeps out of every other town's circle, and out of seat `shut.0`'s circle the
    /// ways its roads already leave it by (`shut.1`), so it leaves by another.
    fn find(&self, a: usize, b: usize, rank: u8, shut: Option<(usize, &[P2])>) -> Option<Vec<P2>> {
        self.search(self.at[a], self.at[b], Some([a, b]), DEAREST[rank as usize], shut).filter(|path| path.len() >= 3)
    }

    /// The way over the land from `from` to `to` on the lattice: a road's between the seats `ends` (out of every other
    /// town's circle; see `find`), or a lane's (`ends` none), which comes into a town's circle only along a road.
    fn search(
        &self,
        from: P2,
        to: P2,
        ends: Option<[usize; 2]>,
        dearest: f32,
        shut: Option<(usize, &[P2])>,
    ) -> Option<Vec<P2>> {
        let span = length(sub(to, from));
        let margin = Self::margin(from, to, ends.is_some());
        // The towns whose circles its box may reach.
        let reach = self.circle.iter().copied().fold(0.0, f32::max);
        let others: Vec<usize> = self
            .around(lerp(from, to, 0.5), 0.5 * span + 1.5 * margin + reach)
            .into_iter()
            .filter(|k| ends.is_none_or(|e| !e.contains(k)))
            .collect();
        // The ground as it is shaded, its valleys and ridges (the relief raised under it is smoothed over some seven
        // kilometres, and would let a road cross a ridge the shading shows).
        let ground = self.ground;
        let land = |p: P2| {
            let r = ground.real(p);
            ground.heights.surface_at(r[0], r[1])
        };
        // Past `PITCH` of ROAD_GRADE far dearer still, so that the way the lattice finds climbs with room to spare.
        let too_steep = |p: P2, q: P2| CLIMB * (grade(ground, p, q) / ROAD_GRADE - PITCH).max(0.0).powi(2);
        // No dearer than `DEAREST` times the straight way over level ground: a link the land makes dearer than that
        // (over a ridge with no pass a road would take, round a gulf) is not made. Looking no further aside than
        // `ASIDE` of the way (and no less than `NEAR`): a way that must go further round is not one a road takes.
        let cap = OFF_ROAD * (dearest * span + 1.0);
        let cost = |p: P2, q: P2| {
            if land(q) > HIGHEST {
                return None;
            }
            let (cp, cq) = (tread(p), tread(q));
            let worn = self.trodden.contains(&(cp.min(cq), cp.max(cq)));
            if others.iter().any(|&k| length(sub(q, self.at[k])) < self.circle[k])
                && (ends.is_some() || !(self.cells.contains(&cq) || length(sub(q, to)) < 1.5 * STEP))
            {
                return None;
            }
            if let Some((k, ways)) = shut {
                let off = sub(q, self.at[k]);
                let r = length(off);
                if r > 0.3 * self.circle[k]
                    && r < 1.25 * self.circle[k]
                    && ways.iter().any(|w| dot(unit(off), *w) > 0.77)
                {
                    return None;
                }
            }
            // Within its own towns' circles each road goes its own way, by its own gate.
            let home = ends.is_some_and(|e| e.iter().any(|&k| length(sub(q, self.at[k])) < 1.1 * self.circle[k]));
            if !home && worn {
                let m = lerp(p, q, 0.5);
                if self.ground.shore(q) < 0.06 || self.ground.shore(m) < 0.06 {
                    return None;
                }
                let ford = if self.ground.river(m) { 6.0 } else { 0.0 };
                return Some(WORN + 0.5 * climb(self.ground, p, q, &land, ROAD_GRADE) + ford + too_steep(p, q));
            }
            let beside = !home
                && !self.cells.contains(&cq)
                && (-1..=1).any(|i| (-1..=1).any(|j| self.cells.contains(&(cq.0 + i, cq.1 + j))));
            going(self.ground, p, q, false, 0, (&land, ROAD_GRADE))
                .map(|c| c + too_steep(p, q) + if beside { BESIDE } else { 0.0 })
        };
        let (path, _) = least_way(from, to, (WORN, cap, margin), cost)?;
        (path.len() >= 2).then_some(path)
    }

    /// How far aside of the way from `from` to `to` its search looks (see `search`), for its room in a round.
    fn margin(from: P2, to: P2, road: bool) -> f32 {
        (ASIDE * length(sub(to, from))).max(if road { NEAR } else { 0.5 * NEAR })
    }

    /// Whether the lattice's link from `p` to `q` is trodden.
    fn worn(&self, p: P2, q: P2) -> bool {
        let (cp, cq) = (tread(p), tread(q));
        cp != cq && self.trodden.contains(&(cp.min(cq), cp.max(cq)))
    }

    /// Makes the road `path` from seat `a` to seat `b`, of `rank`.
    fn make(&mut self, path: &[P2], a: usize, b: usize, rank: u8) {
        let mut nodes = vec![Node::Seat(a)];
        nodes.extend(path[1..path.len() - 1].iter().map(|p| cell(tread(*p))));
        nodes.push(Node::Seat(b));
        self.tread_nodes(nodes, [a, b], rank);
    }

    /// Makes the lane `path`, from lattice cell to lattice cell (the hamlets' and the roads' it meets).
    fn make_lane(&mut self, path: &[P2]) {
        let nodes: Vec<Node> = path.iter().map(|p| cell(tread(*p))).collect();
        self.tread_nodes(nodes, [usize::MAX; 2], VICINALE);
    }

    fn tread_nodes(&mut self, mut nodes: Vec<Node>, ends: [usize; 2], rank: u8) {
        nodes.dedup();
        for pair in nodes.windows(2) {
            let key = link(pair[0], pair[1]);
            let best = self.links.entry(key).or_insert(rank);
            if *best > rank {
                *best = rank;
            }
            for (x, y) in [(pair[0], pair[1]), (pair[1], pair[0])] {
                let next = self.next.entry(x).or_default();
                if !next.contains(&y) {
                    next.push(y);
                }
            }
            if let (Node::Cell(i, j), Node::Cell(u, v)) = (pair[0], pair[1]) {
                self.trodden.insert(((i, j).min((u, v)), (i, j).max((u, v))));
            }
        }
        for node in &nodes {
            if let Node::Cell(i, j) = node {
                self.cells.insert((*i, *j));
            }
        }
        self.made.push(Made { nodes, ends, rank });
    }

    /// Whether the roads made join seats `a` and `b` within `limit` of travel.
    fn joined(&self, a: usize, b: usize, limit: f32) -> bool {
        self.joins(Node::Seat(a), Node::Seat(b), limit)
    }

    /// Whether the ways made join `start` and `goal` within `limit` of travel.
    fn joins(&self, start: Node, goal: Node, limit: f32) -> bool {
        if !self.next.contains_key(&start) || !self.next.contains_key(&goal) {
            return false;
        }
        let mut best: HashMap<Node, f32> = HashMap::from([(start, 0.0)]);
        let mut open = BinaryHeap::from([Reverse((0u32, start))]);
        while let Some(Reverse((d, node))) = open.pop() {
            let d = f32::from_bits(d);
            if node == goal {
                return true;
            }
            if d > best[&node] {
                continue;
            }
            for &next in &self.next[&node] {
                let further = d + length(sub(self.place(next), self.place(node)));
                if further <= limit && best.get(&next).is_none_or(|b| further < *b) {
                    best.insert(next, further);
                    open.push(Reverse((further.to_bits(), next)));
                }
            }
        }
        false
    }

    /// The ways seat `k`'s roads leave its circle by (each the way to it from the seat), each once.
    fn ways_out(&self, k: usize) -> Vec<P2> {
        let mut out: Vec<P2> = Vec::new();
        for m in &self.made {
            let nodes: Box<dyn Iterator<Item = &Node>> = if m.ends[0] == k {
                Box::new(m.nodes.iter())
            } else if m.ends[1] == k {
                Box::new(m.nodes.iter().rev())
            } else {
                continue;
            };
            let leaves = nodes.map(|n| self.place(*n)).find(|p| length(sub(*p, self.at[k])) > self.circle[k]);
            if let Some(p) = leaves {
                let way = unit(sub(p, self.at[k]));
                if out.iter().all(|w| dot(*w, way) < 0.82) {
                    out.push(way);
                }
            }
        }
        out
    }
}

/// The land each seat stands on (seats on the same land have the same number; none for a seat off the land), read
/// from the coast field over the seats `which` takes, map pixel by map pixel.
fn lands(ground: &Ground, at: &[P2], which: &[bool]) -> Vec<Option<u32>> {
    let real: Vec<P2> = at.iter().map(|p| ground.real(*p)).collect();
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for (p, _) in real.iter().zip(which).filter(|(_, w)| **w) {
        low = [low[0].min(p[0]), low[1].min(p[1])];
        high = [high[0].max(p[0]), high[1].max(p[1])];
    }
    if low[0] > high[0] {
        return vec![None; at.len()];
    }
    let (x0, y0) = (low[0].floor() as i64 - 6, low[1].floor() as i64 - 6);
    let (w, h) = ((high[0].ceil() as i64 + 6 - x0) as usize, (high[1].ceil() as i64 + 6 - y0) as usize);
    let dry = |i: usize, j: usize| {
        ground.shore(ground.local([(x0 + i as i64) as f32 + 0.5, (y0 + j as i64) as f32 + 0.5])) > 0.0
    };
    let mut label = vec![u32::MAX; w * h];
    let mut count = 0;
    for start in 0..w * h {
        if label[start] != u32::MAX || !dry(start % w, start / w) {
            continue;
        }
        label[start] = count;
        let mut stack = vec![start];
        while let Some(c) = stack.pop() {
            let (i, j) = (c % w, c / w);
            for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (ni, nj) = (i as i64 + di, j as i64 + dj);
                if ni < 0 || nj < 0 || ni >= w as i64 || nj >= h as i64 {
                    continue;
                }
                let n = nj as usize * w + ni as usize;
                if label[n] == u32::MAX && dry(ni as usize, nj as usize) {
                    label[n] = count;
                    stack.push(n);
                }
            }
        }
        count += 1;
    }
    real.iter()
        .zip(which)
        .map(|(p, on)| {
            if !*on {
                return None;
            }
            let (i, j) = ((p[0].floor() as i64 - x0) as usize, (p[1].floor() as i64 - y0) as usize);
            // A seat on the shore may fall on a pixel of the sea: the land nearest it.
            (0i64..=3)
                .flat_map(|r| (-r..=r).flat_map(move |di| (-r..=r).map(move |dj| (di, dj))))
                .map(|(di, dj)| ((i as i64 + di) as usize, (j as i64 + dj) as usize))
                .find(|(i, j)| *i < w && *j < h && label[j * w + i] != u32::MAX)
                .map(|(i, j)| label[j * w + i])
        })
        .collect()
}

/// The roads between `seats` (on `ground`, laid out about the map's corner at a scale of its own), each with at
/// least one end at a seat `wanted`, and the net as it is drawn outside the circles of the seats `built`; towns are
/// drawn `town_scale` times their layout.
pub fn network(ground: &Ground, seats: &[Seat], wanted: &[bool], built: &[bool], town_scale: f32) -> Network {
    let n = seats.len();
    let at: Vec<P2> = seats.iter().map(|s| ground.local(s.at)).collect();
    let circle: Vec<f32> = seats.iter().map(|s| reach(s.pop) * town_scale / ground.scale).collect();
    let (longest, neighbors) = (LONGEST / ground.scale, NEIGHBORS / ground.scale);
    let gap = |a: P2, b: P2| dot(sub(a, b), sub(a, b));
    let mut net = Net {
        ground,
        at: at.clone(),
        circle: circle.clone(),
        grid: 8.0,
        seats_in: HashMap::new(),
        links: BTreeMap::new(),
        next: BTreeMap::new(),
        cells: HashSet::new(),
        trodden: HashSet::new(),
        made: Vec::new(),
    };
    for (k, p) in at.iter().enumerate() {
        let cell = ((p[0] / net.grid).floor() as i32, (p[1] / net.grid).floor() as i32);
        net.seats_in.entry(cell).or_default().push(k);
    }
    // The seats the net is made over: the region's and those near enough to it to be joined to it.
    let considered: Vec<bool> =
        (0..n).map(|k| wanted[k] || net.around(at[k], neighbors).iter().any(|&j| wanted[j])).collect();
    let land = lands(ground, &at, &considered);

    // The great roads, each leg from town to town along it; a leg two great roads share is made once.
    let great: Vec<usize> = (0..n).filter(|k| seats[*k].pop >= GREAT).collect();
    let mut legs: Vec<(usize, usize)> = Vec::new();
    for (i, &a) in great.iter().enumerate() {
        for &b in &great[i + 1..] {
            let span = length(sub(at[b], at[a]));
            if !(wanted[a] || wanted[b]) || span > longest {
                continue;
            }
            if great.iter().any(|&x| x != a && x != b && gap(at[a], at[x]) + gap(at[x], at[b]) < gap(at[a], at[b])) {
                continue;
            }
            let mut stops: Vec<usize> = net
                .around(lerp(at[a], at[b], 0.5), 0.5 * DETOUR * span)
                .into_iter()
                .filter(|&k| k != a && k != b && length(sub(at[k], at[a])) + length(sub(at[b], at[k])) < DETOUR * span)
                .collect();
            stops.sort_by(|x, y| gap(at[*x], at[a]).total_cmp(&gap(at[*y], at[a])).then(x.cmp(y)));
            stops.insert(0, a);
            stops.push(b);
            for pair in stops.windows(2) {
                let key = (pair[0].min(pair[1]), pair[0].max(pair[1]));
                if !legs.contains(&key) {
                    legs.push(key);
                }
            }
        }
    }
    // The shortest first, so the longer take to them where they go the same way.
    legs.sort_by(|x, y| gap(at[x.0], at[x.1]).total_cmp(&gap(at[y.0], at[y.1])).then(x.cmp(y)));
    let room = |a: usize, b: usize| boxed(at[a], at[b], Net::margin(at[a], at[b], true) + 2.0 * STEP);
    in_rounds(
        &mut net,
        legs,
        |&(a, b)| room(a, b),
        |_, _| true,
        |net, &(a, b)| net.find(a, b, MAESTRA, None),
        |net, &(a, b), path| net.make(&path, a, b, MAESTRA),
    );

    // Every town to its neighbours on the same land (Gabriel's rule over all the seats), the nearest first, unless
    // the roads made already join them nearly as short.
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for a in (0..n).filter(|k| considered[*k] && land[*k].is_some()) {
        for b in net.around(at[a], neighbors) {
            if b <= a || !considered[b] || !(wanted[a] || wanted[b]) || land[b] != land[a] {
                continue;
            }
            let span2 = gap(at[a], at[b]);
            let mid = lerp(at[a], at[b], 0.5);
            let between = net
                .around(mid, 0.5 * span2.sqrt())
                .into_iter()
                .any(|x| x != a && x != b && gap(at[a], at[x]) + gap(at[x], at[b]) < span2);
            if !between {
                pairs.push((span2.sqrt(), a, b));
            }
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    in_rounds(
        &mut net,
        pairs,
        |&(_, a, b)| room(a, b),
        |net, &(span, a, b)| !net.joined(a, b, ALREADY * span),
        |net, &(_, a, b)| net.find(a, b, STRADA, None),
        |net, &(_, a, b), path| net.make(&path, a, b, STRADA),
    );

    // Every town the land joins to others leaves by two ways at least: from one with fewer, a road to the nearest
    // town it is not joined to, leaving by another way.
    for k in (0..n).filter(|k| wanted[*k] && land[*k].is_some()) {
        let mut ways = net.ways_out(k);
        if ways.len() >= 2 {
            continue;
        }
        let mut others: Vec<usize> = net
            .around(at[k], neighbors)
            .into_iter()
            .filter(|&j| j != k && land[j] == land[k] && considered[j])
            .filter(|&j| !net.made.iter().any(|m| m.ends == [k, j] || m.ends == [j, k]))
            .collect();
        others.sort_by(|x, y| gap(at[*x], at[k]).total_cmp(&gap(at[*y], at[k])).then(x.cmp(y)));
        for j in others.into_iter().take(6) {
            if ways.len() >= 2 {
                break;
            }
            let Some(mut path) = net.find(k, j, STRADA, Some((k, &ways))) else { continue };
            // Found from `k`'s side, made from the lesser seat's, as the rest are.
            let (a, b) = if k < j { (k, j) } else { (j, k) };
            if a != k {
                path.reverse();
            }
            net.make(&path, a, b, STRADA);
            ways = net.ways_out(k);
        }
    }

    lanes(&mut net, wanted, &considered, &land);
    drawn_net(&net, built)
}

/// The lanes across the open country (vie vicinali), so that the roads cover the land as a net (the user, 21
/// November: "The roads must cover the entire world like a net ... We should have as much as possible alternatives
/// for roads, but not directly city to city, roads also can be forked"): a hamlet every `HAMLET` or so (on a jittered
/// grid; fewer up the slopes, none on the water or in a town's circle), within `HAMLETS_REACH` of a town of the
/// region, each joined to its neighbours among the hamlets and the towns (Gabriel's rule), the nearest first, unless
/// the ways made already join them within a detour of `ALREADY`; each hamlet by two ways at least. A lane finds its
/// way as a road does, taking to the roads where it goes their way (so it forks off a road and joins another) and
/// coming into a town's circle only along a road; one toward a town ends where it meets the road into it.
fn lanes(net: &mut Net, wanted: &[bool], considered: &[bool], land: &[Option<u32>]) {
    let ground = net.ground;
    let n = net.at.len();
    let seats: Vec<usize> = (0..n).filter(|k| considered[*k] && land[*k].is_some()).collect();
    if seats.is_empty() {
        return;
    }
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for &k in &seats {
        low = [low[0].min(net.at[k][0]), low[1].min(net.at[k][1])];
        high = [high[0].max(net.at[k][0]), high[1].max(net.at[k][1])];
    }
    let widest = net.circle.iter().copied().fold(0.0, f32::max);
    let grid = |v: f32| (v / HAMLET).floor() as i32;
    // The hamlets, by the cell of the grid they were drawn in.
    let mut spots: BTreeMap<(i32, i32), P2> = BTreeMap::new();
    for i in grid(low[0])..=grid(high[0]) {
        for j in grid(low[1])..=grid(high[1]) {
            let p = [
                (i as f32 + 0.15 + 0.7 * hash(i, j, 0x4a31)) * HAMLET,
                (j as f32 + 0.15 + 0.7 * hash(i, j, 0x4a32)) * HAMLET,
            ];
            if !net.around(p, HAMLETS_REACH).iter().any(|&k| wanted[k])
                || ground.shore(p) < 0.6
                || (0..6).any(|a| {
                    let a = std::f32::consts::TAU * a as f32 / 6.0;
                    ground.river([p[0] + 0.3 * a.cos(), p[1] + 0.3 * a.sin()])
                })
                || net.around(p, widest + 0.6).iter().any(|&k| length(sub(p, net.at[k])) < net.circle[k] + 0.6)
                || hash(i, j, 0x4a33) > 1.0 - smoothstep(250.0, 900.0, ground.grade(p))
            {
                continue;
            }
            spots.insert((i, j), net.place(cell(tread(p))));
        }
    }
    if spots.is_empty() {
        return;
    }
    let keys: Vec<(i32, i32)> = spots.keys().copied().collect();
    let at: Vec<P2> = keys.iter().map(|k| spots[k]).collect();
    let which = vec![true; at.len()];
    let hamlet_land = lands(ground, &at, &which);
    // The places joined: the hamlets (0..count) and the towns after them, by the cell of the grid they stand in.
    let count = at.len();
    let places: Vec<P2> = at.iter().copied().chain(seats.iter().map(|k| net.at[*k])).collect();
    let place = |x: usize| places[x];
    let node = |x: usize| if x < count { cell(tread(at[x])) } else { Node::Seat(seats[x - count]) };
    let land_of = |x: usize| if x < count { hamlet_land[x] } else { land[seats[x - count]] };
    let mut index: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (x, p) in places.iter().enumerate() {
        index.entry((grid(p[0]), grid(p[1]))).or_default().push(x);
    }
    // The places within `r` of `p`, in their order.
    let near = |p: P2, r: f32| -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for i in grid(p[0] - r)..=grid(p[0] + r) {
            for j in grid(p[1] - r)..=grid(p[1] + r) {
                out.extend(index.get(&(i, j)).into_iter().flatten().filter(|x| length(sub(places[**x], p)) <= r));
            }
        }
        out.sort_unstable();
        out
    };
    let gap = |a: P2, b: P2| dot(sub(a, b), sub(a, b));
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    let mut neighbours: Vec<Vec<(f32, usize)>> = vec![Vec::new(); count];
    for a in 0..count {
        for b in near(at[a], LANE_LONGEST) {
            if b == a || land_of(b) != land_of(a) || (b < count && b < a) {
                continue;
            }
            let span2 = gap(place(a), place(b));
            let mid = lerp(place(a), place(b), 0.5);
            let between = near(mid, 0.5 * span2.sqrt())
                .into_iter()
                .any(|x| x != a && x != b && gap(place(a), place(x)) + gap(place(x), place(b)) < span2);
            neighbours[a].push((span2.sqrt(), b));
            if b < count {
                neighbours[b].push((span2.sqrt(), a));
            }
            if !between {
                pairs.push((span2.sqrt(), a, b));
            }
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    // Laid in rounds: each takes the pairs next in order whose ground no earlier pair of the round shares (so a lane
    // sees every lane laid before it near it, as if laid one by one), finds their ways all at once, and makes them in
    // order.
    let lay_all = |net: &mut Net, pending: Vec<(usize, usize, f32)>| {
        in_rounds(
            net,
            pending,
            |&(a, b, _)| boxed(place(a), place(b), Net::margin(place(a), place(b), false) + 2.0 * STEP),
            |net, &(a, b, limit)| !net.joins(node(a), node(b), limit),
            |net, &(a, b, _)| net.search(place(a), place(b), None, DEAREST[VICINALE as usize], None),
            |net, &(_, b, _), mut path| {
                // Toward a town, as far as the road it meets.
                if b >= count
                    && let Some(k) = path.windows(2).position(|w| net.worn(w[0], w[1]))
                {
                    path.truncate(k + 1);
                }
                if path.len() >= 2 {
                    net.make_lane(&path);
                }
            },
        );
    };
    lay_all(net, pairs.into_iter().map(|(span, a, b)| (a, b, ALREADY * span)).collect());
    // Each hamlet by two ways at least: to the nearest it is not yet joined to closely, another way (twice over).
    for (k, list) in neighbours.iter_mut().enumerate() {
        list.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        list.retain(|(_, b)| *b != k);
    }
    for _ in 0..2 {
        let mut more: Vec<(usize, usize, f32)> = Vec::new();
        for (a, near) in neighbours.iter().enumerate() {
            let out: Vec<P2> = net
                .next
                .get(&node(a))
                .map_or(Vec::new(), |next| next.iter().map(|x| unit(sub(net.place(*x), place(a)))).collect());
            if out.len() >= 2 {
                continue;
            }
            let other = near.iter().find(|(span, b)| {
                let way = unit(sub(place(*b), place(a)));
                out.iter().all(|w| dot(*w, way) <= 0.5) && !net.joins(node(a), node(*b), 1.1 * span)
            });
            if let Some(&(span, b)) = other {
                more.push((a, b, 1.1 * span));
            }
        }
        lay_all(net, more);
    }
    // A lane that ends in nothing (at a hamlet joined but once, the land about it cut off by water or a slope) is
    // taken up, back to where it leaves another way.
    loop {
        let dead: Vec<(Node, Node)> = net
            .next
            .iter()
            .filter(|(node, next)| matches!(node, Node::Cell(..)) && next.len() == 1)
            .map(|(node, next)| (*node, next[0]))
            .filter(|(node, other)| net.links[&link(*node, *other)] == VICINALE)
            .collect();
        if dead.is_empty() {
            break;
        }
        for (node, other) in dead {
            net.links.remove(&link(node, other));
            net.next.remove(&node);
            if let Some(next) = net.next.get_mut(&other) {
                next.retain(|x| *x != node);
            }
        }
    }
}

/// The cheapest way on the lattice (the net's: a cell every `STEP`, as `Net::place` has them) from `from` to `to` by
/// `cost` (what going from one point to the next costs a unit of its length: at least `least`; `None` where no way
/// can go), if one costs no more than `cap`, looking no further than `margin` beyond the two: exact (A*, its estimate
/// `least` a unit of the straight way left, which no way undercuts). Its first and last points are `from` and `to`,
/// those between on the lattice.
fn least_way(
    from: P2,
    to: P2,
    (least, cap, margin): (f32, f32, f32),
    cost: impl Fn(P2, P2) -> Option<f32>,
) -> Option<(Vec<P2>, f32)> {
    const MOVES: [(i32, i32); 16] = [
        (1, 0),
        (0, 1),
        (-1, 0),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
        (2, 1),
        (1, 2),
        (-1, 2),
        (-2, 1),
        (-2, -1),
        (-1, -2),
        (1, -2),
        (2, -1),
    ];
    let lattice = |v: f32| (v / STEP).floor() as i32;
    let (i0, j0) = (lattice(from[0].min(to[0]) - margin), lattice(from[1].min(to[1]) - margin));
    let wide = lattice(from[0].max(to[0]) + margin) - i0 + 2;
    let high = lattice(from[1].max(to[1]) + margin) - j0 + 2;
    let point = |k: usize| [(i0 + k as i32 % wide) as f32 * STEP, (j0 + k as i32 / wide) as f32 * STEP];
    let index = |(i, j): Cell| ((j - j0).clamp(0, high - 1) * wide + (i - i0).clamp(0, wide - 1)) as usize;
    let start = index(tread(from));
    // It ends at the first cell within a step and a half of `to` (a town on the shore may stand on a cell of the
    // water): the estimate is the straight way to that ring.
    let left = |p: P2| least * (length(sub(to, p)) - 1.5 * STEP).max(0.0);
    let mut best = vec![f32::MAX; (wide * high) as usize];
    let mut came = vec![usize::MAX; best.len()];
    let mut open = BinaryHeap::new();
    best[start] = 0.0;
    open.push(Reverse((left(point(start)).to_bits(), start)));
    let mut end = None;
    while let Some(Reverse((f, k))) = open.pop() {
        let p = point(k);
        let g = best[k];
        if f32::from_bits(f) > g + left(p) + 1e-4 {
            continue;
        }
        if length(sub(to, p)) < 1.5 * STEP {
            end = Some(k);
            break;
        }
        let (i, j) = (k as i32 % wide, k as i32 / wide);
        for (di, dj) in MOVES {
            let (ni, nj) = (i + di, j + dj);
            if ni < 0 || nj < 0 || ni >= wide || nj >= high {
                continue;
            }
            let n = (nj * wide + ni) as usize;
            let q = point(n);
            let run = length(sub(q, p));
            // No cheaper than `least` a unit: if that is no better, what it costs is not looked at.
            if g + run * least >= best[n] {
                continue;
            }
            let Some(c) = cost(p, q) else { continue };
            let further = g + run * c;
            let estimate = further + left(q);
            if further < best[n] && estimate <= cap {
                best[n] = further;
                came[n] = k;
                open.push(Reverse((estimate.to_bits(), n)));
            }
        }
    }
    let end = end?;
    let mut path = Vec::new();
    let mut k = end;
    while k != usize::MAX {
        path.push(point(k));
        k = came[k];
    }
    path.reverse();
    path[0] = from;
    // Onto `to` from its own cell, or from the cell it stopped at beside it.
    let last = path.len() - 1;
    if tread(path[last]) == tread(to) && last > 0 {
        path[last] = to;
    } else {
        path.push(to);
    }
    Some((path, best[end]))
}

/// The box about `p` and `q`, `r` wider each way: [low x, low y, high x, high y].
fn boxed(p: P2, q: P2, r: f32) -> [f32; 4] {
    [p[0].min(q[0]) - r, p[1].min(q[1]) - r, p[0].max(q[0]) + r, p[1].max(q[1]) + r]
}

/// Lays the ways `pending` in their order as if one by one, but in rounds found all at once: each round takes the
/// next whose ground (`room`: the box its search looks in) no earlier one still pending shares, so each sees every
/// way laid before it near it; of those, the ones still `wanted` are found (`search`) on threads of their own, and
/// made (`make`) in order. The same every time.
fn in_rounds<T: Copy + Sync>(
    net: &mut Net,
    mut pending: Vec<T>,
    room: impl Fn(&T) -> [f32; 4],
    wanted: impl Fn(&Net, &T) -> bool,
    search: impl Fn(&Net, &T) -> Option<Vec<P2>> + Sync,
    mut make: impl FnMut(&mut Net, &T, Vec<P2>),
) {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let meet = |x: &[f32; 4], y: &[f32; 4]| x[0] < y[2] && y[0] < x[2] && x[1] < y[3] && y[1] < x[3];
    while !pending.is_empty() {
        let mut seen: Vec<[f32; 4]> = Vec::new();
        let mut round: Vec<usize> = Vec::new();
        for (k, item) in pending.iter().enumerate().take(768) {
            let r = room(item);
            if seen.iter().all(|s| !meet(s, &r)) {
                round.push(k);
            }
            seen.push(r);
            if round.len() >= 8 * threads {
                break;
            }
        }
        let chosen: Vec<T> = round.iter().map(|&k| pending[k]).filter(|item| wanted(net, item)).collect();
        let found: Vec<Option<Vec<P2>>> = {
            let net = &*net;
            let search = &search;
            let chunk = chosen.len().div_ceil(threads).max(1);
            std::thread::scope(|scope| {
                let parts: Vec<_> = chosen
                    .chunks(chunk)
                    .map(|part| scope.spawn(move || part.iter().map(|item| search(net, item)).collect::<Vec<_>>()))
                    .collect();
                parts.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
            })
        };
        for (item, path) in chosen.iter().zip(found) {
            if let Some(path) = path {
                make(net, item, path);
            }
        }
        let taken: HashSet<usize> = round.into_iter().collect();
        pending = pending.into_iter().enumerate().filter(|(k, _)| !taken.contains(k)).map(|(_, x)| x).collect();
    }
}

/// The net as it is drawn (see the module's doc): its strokes, eased and wandering, the branches set on the roads they
/// leave; each road's line pieced from them; the stretches outside the circles of the seats `built`.
fn drawn_net(net: &Net, built: &[bool]) -> Network {
    let ground = net.ground;
    // At each junction the straightest two links of the same rank go on through it; at a town every road ends.
    let mut through: HashMap<(Node, Node), Node> = HashMap::new();
    for (&node, next) in &net.next {
        if matches!(node, Node::Seat(_)) {
            continue;
        }
        if next.len() == 2 {
            through.insert((node, next[0]), next[1]);
            through.insert((node, next[1]), next[0]);
            continue;
        }
        let rank = |x: Node| net.links[&link(node, x)];
        let way = |x: Node| unit(sub(net.place(x), net.place(node)));
        let mut pairs: Vec<(u8, f32, usize, usize)> = Vec::new();
        for i in 0..next.len() {
            for j in i + 1..next.len() {
                let straight = -dot(way(next[i]), way(next[j]));
                if rank(next[i]) == rank(next[j]) && straight > 0.3 {
                    pairs.push((rank(next[i]), straight, i, j));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));
        let mut used = vec![false; next.len()];
        for (_, _, i, j) in pairs {
            if !used[i] && !used[j] {
                (used[i], used[j]) = (true, true);
                through.insert((node, next[i]), next[j]);
                through.insert((node, next[j]), next[i]);
            }
        }
    }
    // The strokes: each link once, strung on through the junctions.
    let mut strokes: Vec<Vec<Node>> = Vec::new();
    let mut stroke_of: HashMap<(Node, Node), (usize, usize)> = HashMap::new();
    for &(u, v) in net.links.keys() {
        if stroke_of.contains_key(&(u, v)) {
            continue;
        }
        let mut seen: HashSet<(Node, Node)> = HashSet::from([(u, v)]);
        let mut ahead = vec![u, v];
        while let Some(&to) = through.get(&(ahead[ahead.len() - 1], ahead[ahead.len() - 2])) {
            if !seen.insert(link(ahead[ahead.len() - 1], to)) {
                break;
            }
            ahead.push(to);
        }
        let mut behind = Vec::new();
        let (mut from, mut here) = (v, u);
        while let Some(&to) = through.get(&(here, from)) {
            if !seen.insert(link(here, to)) {
                break;
            }
            behind.push(to);
            (from, here) = (here, to);
        }
        behind.reverse();
        let nodes: Vec<Node> = behind.into_iter().chain(ahead).collect();
        for (k, pair) in nodes.windows(2).enumerate() {
            stroke_of.insert(link(pair[0], pair[1]), (strokes.len(), k));
        }
        strokes.push(nodes);
    }
    let ranks: Vec<u8> = strokes.iter().map(|s| net.links[&link(s[0], s[1])]).collect();
    let widest = net.circle.iter().copied().fold(0.0, f32::max);
    // Each eased into bends at its own scale, wandering a little (more on broken ground; never into the water, nor
    // into a town it passes by, nor steeper than the way found), square over the rivers to its bridges.
    let mut curves: Vec<Vec<P2>> = strokes
        .iter()
        .zip(&ranks)
        .map(|(nodes, &rank)| {
            let points: Vec<P2> = nodes.iter().map(|node| net.place(*node)).collect();
            // Never in the water, nor into a town it does not come into.
            let ok = |from: P2, to: P2| {
                ground.shore(to) > 0.1
                    && net.around(to, widest).into_iter().all(|k| {
                        length(sub(to, net.at[k])) > net.circle[k] || length(sub(from, net.at[k])) <= net.circle[k]
                    })
            };
            // Eased fully over level ground, less and less up a slope, where its bends are the climb's.
            let gentle = |p: P2| 1.0 - 0.75 * smoothstep(LEVEL, STEEP, ground.grade(p));
            let eased = bent(&natural(&points, 0.45 * STEP), BEND[rank as usize], ok, gentle);
            let swing = |p: P2| {
                if ground.shore(p) < 0.3 || ground.river(p) {
                    return 0.0;
                }
                let by_town = net
                    .around(p, widest + 0.6)
                    .into_iter()
                    .map(|k| smoothstep(net.circle[k], net.circle[k] + 0.6, length(sub(p, net.at[k]))))
                    .fold(1.0, f32::min);
                SWING[rank as usize] * (1.0 + smoothstep(LEVEL, STEEP, ground.grade(p))) * by_town
            };
            let wandered = wandering(&eased, (WAVE, SETTLE), 0x51ab_3e07, swing);
            squared(ground, &kept(&points, &wandered, BEND[rank as usize], |a, b| grade(ground, a, b)))
        })
        .collect();
    // Where each node of a stroke lies on its curve: the nearest point, in order along it.
    let marks: Vec<Vec<usize>> = strokes
        .iter()
        .zip(&curves)
        .map(|(nodes, curve)| {
            let mut out = Vec::with_capacity(nodes.len());
            let mut from = 0;
            for (i, node) in nodes.iter().enumerate() {
                if i == 0 || i == nodes.len() - 1 {
                    out.push(if i == 0 { 0 } else { curve.len() - 1 });
                    continue;
                }
                let p = net.place(*node);
                let mut best = (f32::MAX, from);
                for (k, q) in curve.iter().enumerate().skip(from) {
                    let d = length(sub(*q, p));
                    if d < best.0 {
                        best = (d, k);
                    } else if d > best.0 + 3.0 * STEP {
                        break;
                    }
                }
                from = best.1;
                out.push(best.1);
            }
            out
        })
        .collect();
    // A junction lies where the best road through it passes; each branch's end is set there, bending to it over its
    // last stretch.
    let mut order: Vec<usize> = (0..strokes.len()).collect();
    order.sort_by(|a, b| ranks[*a].cmp(&ranks[*b]).then(strokes[*b].len().cmp(&strokes[*a].len())).then(a.cmp(b)));
    let mut fixed: HashMap<Node, P2> = HashMap::new();
    for &s in &order {
        for (i, node) in strokes[s].iter().enumerate().take(strokes[s].len() - 1).skip(1) {
            if net.next[node].len() >= 3 {
                fixed.entry(*node).or_insert(curves[s][marks[s][i]]);
            }
        }
    }
    for s in 0..strokes.len() {
        for first in [true, false] {
            let node = if first { strokes[s][0] } else { strokes[s][strokes[s].len() - 1] };
            let Some(&to) = fixed.get(&node) else { continue };
            let curve = &mut curves[s];
            let count = curve.len();
            let end = if first { curve[0] } else { curve[count - 1] };
            let shift = sub(to, end);
            if length(shift) < 1e-6 {
                continue;
            }
            let mut gone = 0.0;
            for step in 0..count {
                let k = if first { step } else { count - 1 - step };
                if step > 0 {
                    let before = if first { k - 1 } else { k + 1 };
                    gone += length(sub(curve[k], curve[before]));
                }
                let w = 1.0 - smoothstep(0.0, MEET, gone);
                if w <= 0.0 {
                    break;
                }
                curve[k] = [curve[k][0] + shift[0] * w, curve[k][1] + shift[1] * w];
            }
        }
    }
    // Each road's line, pieced from the strokes it goes along.
    let roads: Vec<Road> = net
        .made
        .iter()
        .filter(|m| m.ends[0] != usize::MAX)
        .map(|m| {
            let mut line: Vec<P2> = Vec::new();
            let mut k = 0;
            while k + 1 < m.nodes.len() {
                let (s, i) = stroke_of[&link(m.nodes[k], m.nodes[k + 1])];
                let forward = strokes[s][i] == m.nodes[k];
                let mut j = k + 1;
                while j + 1 < m.nodes.len() {
                    let (t, e) = stroke_of[&link(m.nodes[j], m.nodes[j + 1])];
                    if t != s || (strokes[t][e] == m.nodes[j]) != forward {
                        break;
                    }
                    j += 1;
                }
                let (from, to) = if forward { (i, i + (j - k)) } else { (i + 1, i + 1 - (j - k)) };
                let (a, b) = (marks[s][from], marks[s][to]);
                let piece: Vec<P2> =
                    if a <= b { curves[s][a..=b].to_vec() } else { curves[s][b..=a].iter().rev().copied().collect() };
                for p in piece {
                    if line.last().is_none_or(|q| length(sub(*q, p)) > 1e-5) {
                        line.push(p);
                    }
                }
                k = j;
            }
            Road {
                points: line.iter().map(|p| ground.real(*p)).collect(),
                ends: [Some(m.ends[0]), Some(m.ends[1])],
                rank: m.rank,
            }
        })
        .collect();
    // As drawn: each stroke outside the circles of the towns that are built (they draw their own streets there), and
    // apart what lies within each, from the last point before it to the first after.
    let real = |points: &[P2]| -> Vec<[f32; 2]> { points.iter().map(|q| ground.real(*q)).collect() };
    let mut drawn: Vec<Stretch> = Vec::new();
    let mut inner: Vec<(usize, Stretch)> = Vec::new();
    for (curve, &rank) in curves.iter().zip(&ranks) {
        let mut piece: Vec<P2> = Vec::new();
        let mut within: Option<(usize, Vec<P2>)> = None;
        for p in curve {
            let host =
                net.around(*p, widest).into_iter().find(|&k| built[k] && length(sub(*p, net.at[k])) < net.circle[k]);
            match host {
                Some(k) => {
                    if within.as_ref().is_some_and(|(at, _)| *at != k)
                        && let Some((at, points)) = within.take()
                    {
                        inner.push((at, Stretch { points: real(&points), rank }));
                    }
                    let (_, points) = within.get_or_insert_with(|| (k, piece.last().copied().into_iter().collect()));
                    points.push(*p);
                    if piece.len() >= 2 {
                        drawn.push(Stretch { points: real(&piece), rank });
                    }
                    piece.clear();
                }
                None => {
                    if let Some((at, mut points)) = within.take() {
                        points.push(*p);
                        inner.push((at, Stretch { points: real(&points), rank }));
                    }
                    piece.push(*p);
                }
            }
        }
        if let Some((at, points)) = within.take()
            && points.len() >= 2
        {
            inner.push((at, Stretch { points: real(&points), rank }));
        }
        if piece.len() >= 2 {
            drawn.push(Stretch { points: real(&piece), rank });
        }
    }
    inner.retain(|(_, stretch)| stretch.points.len() >= 2);
    Network { roads, drawn, inner }
}

/// The grade from `a` to `b` on the ground as it is shaded (`Ground::heights`: its valleys and ridges), metres up a
/// metre along.
fn grade(ground: &Ground, a: P2, b: P2) -> f32 {
    let height = |p: P2| {
        let r = ground.real(p);
        ground.heights.surface_at(r[0], r[1])
    };
    (height(b) - height(a)).abs() / (length(sub(b, a)).max(1e-6) * ground.metres_a_unit(lerp(a, b, 0.5)))
}

/// `line` eased so that it never turns tighter than `reach` (times `gentle` there: 1 on level ground, less up a slope)
/// allows: each point the mean of those about it along the line (a Gaussian of that reach, less toward its ends, which
/// stay put), where `ok` takes the point moved (from where it was), else half way, else where it was. A bend wider
/// than the reach keeps its course, its corner rounded; zigzags narrower than it become one way through their middle
/// (`kept` gives back the hairpins a climb needs).
fn bent(line: &[P2], reach: f32, ok: impl Fn(P2, P2) -> bool, gentle: impl Fn(P2) -> f32) -> Vec<P2> {
    let mut along = vec![0.0; line.len()];
    for k in 1..line.len() {
        along[k] = along[k - 1] + length(sub(line[k], line[k - 1]));
    }
    let long = along.last().copied().unwrap_or(0.0);
    if line.len() < 3 || long < 3.0 * reach {
        return line.to_vec();
    }
    // Evenly along it, a quarter of the reach apart.
    let count = (long / (0.25 * reach)).ceil() as usize;
    let h = long / count as f32;
    let mut even = Vec::with_capacity(count + 1);
    let mut k = 0;
    for c in 0..=count {
        let s = c as f32 * h;
        while k + 2 < line.len() && along[k + 1] < s {
            k += 1;
        }
        let t = ((s - along[k]) / (along[k + 1] - along[k]).max(1e-9)).clamp(0.0, 1.0);
        even.push(lerp(line[k], line[k + 1], t));
    }
    even[count] = line[line.len() - 1];
    (0..=count)
        .map(|c| {
            let p = even[c];
            let s = c as f32 * h;
            let sigma = (reach * gentle(p)).min(s / 2.5).min((long - s) / 2.5);
            if sigma < 0.5 * h {
                return p;
            }
            let m = ((3.0 * sigma / h).ceil() as usize).min(c).min(count - c);
            let (mut sum, mut weight) = ([0.0, 0.0], 0.0);
            for (i, q) in even.iter().enumerate().take(c + m + 1).skip(c - m) {
                let d = (i as f32 - c as f32) * h;
                let w = (-0.5 * d * d / (sigma * sigma)).exp();
                sum = [sum[0] + w * q[0], sum[1] + w * q[1]];
                weight += w;
            }
            let q = [sum[0] / weight, sum[1] / weight];
            [q, lerp(p, q, 0.5)].into_iter().find(|q| ok(p, *q)).unwrap_or(p)
        })
        .collect()
}

/// `line` (eased and wandering from `found`, the way as the lattice found it) brought back toward `found` wherever it
/// climbs steeper (by `grade`) than ROAD_GRADE (and a tenth) and than `found` does there, over `reach` about it: up a
/// mountain the hairpins and the slant the climb needs stay, and a way is eased only where that costs it nothing in
/// steepness.
fn kept(found: &[P2], line: &[P2], reach: f32, grade: impl Fn(P2, P2) -> f32) -> Vec<P2> {
    if found.len() < 2 || line.len() < 3 {
        return line.to_vec();
    }
    // Each point's nearest on `found`, in order along it.
    let mut near = Vec::with_capacity(line.len());
    let mut from = 0;
    for p in line {
        let mut best = (f32::MAX, found[from], from);
        for k in from..found.len() - 1 {
            let (a, ab) = (found[k], sub(found[k + 1], found[k]));
            let t = (dot(sub(*p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
            let q = [a[0] + ab[0] * t, a[1] + ab[1] * t];
            let d = length(sub(*p, q));
            if d < best.0 {
                best = (d, q, k);
            } else if d > best.0 + 4.0 * STEP {
                break;
            }
        }
        from = best.2;
        near.push(best.1);
    }
    let last = line.len() - 1;
    near[0] = line[0];
    near[last] = line[last];
    let mut along = vec![0.0; line.len()];
    for k in 1..line.len() {
        along[k] = along[k - 1] + length(sub(line[k], line[k - 1]));
    }
    let mut keep = vec![1.0f32; line.len()];
    let mixed = |keep: &[f32]| -> Vec<P2> { (0..line.len()).map(|k| lerp(near[k], line[k], keep[k])).collect() };
    for _ in 0..6 {
        let out = mixed(&keep);
        let steep: Vec<usize> = (1..line.len())
            .filter(|&k| {
                let g = grade(out[k - 1], out[k]);
                length(sub(out[k], out[k - 1])) > 1e-4
                    && g > 1.1 * ROAD_GRADE
                    && g > 1.05 * grade(near[k - 1], near[k]) + 0.002
            })
            .collect();
        if steep.is_empty() {
            return out;
        }
        for k in steep {
            let at = 0.5 * (along[k - 1] + along[k]);
            let (low, high) = (along.partition_point(|a| *a < at - reach), along.partition_point(|a| *a <= at + reach));
            for (j, w) in keep.iter_mut().enumerate().take(high).skip(low) {
                *w = w.min(smoothstep(0.3 * reach, reach, (along[j] - at).abs()));
            }
        }
    }
    mixed(&keep)
}

/// The net as it is drawn on the ground (map pixels), each stretch as wide as the towns draw a way of its rank; towns
/// are drawn `town_scale` times their layout.
pub fn lay(ground: &Ground, drawn: &[Stretch], town_scale: f32) -> Geometry {
    let to_network = town_scale / ground.scale;
    let mut out = Geometry::default();
    for stretch in drawn {
        let line: Vec<P2> = stretch.points.iter().map(|p| ground.local(*p)).collect();
        lay_way(&mut out, &line, HALF_WIDE[stretch.rank as usize] * to_network, stretch.rank);
    }
    for p in &mut out.positions {
        let at = ground.real([p[0], p[2]]);
        (p[0], p[2]) = (at[0], at[1]);
    }
    for uv in &mut out.uvs {
        uv[0] *= ground.scale;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::VICINALE;
    use crate::heights::HeightField;

    const W: usize = 64;
    const H: usize = 64;

    /// A level map of county 1 where `dry` says there is land, the sea elsewhere (its coast field the distance to the
    /// shore, found the long way).
    fn map(dry: impl Fn(f32, f32) -> bool) -> (Vec<u8>, Vec<u8>, HeightField) {
        let land: Vec<bool> = (0..W * H).map(|i| dry((i % W) as f32 + 0.5, (i / W) as f32 + 0.5)).collect();
        let mut ids = Vec::new();
        let mut field = Vec::new();
        for i in 0..W * H {
            let (x, y) = ((i % W) as f32, (i / W) as f32);
            let nearest = (0..W * H)
                .filter(|j| land[*j] != land[i])
                .map(|j| (((j % W) as f32 - x).powi(2) + ((j / W) as f32 - y).powi(2)).sqrt())
                .fold(f32::MAX, f32::min);
            let d = if land[i] { nearest - 0.5 } else { 0.5 - nearest };
            ids.extend(u16::from(land[i]).to_le_bytes());
            field.push((128.0 + 8.0 * d.clamp(-15.0, 15.0)).round() as u8);
        }
        (ids, field, HeightField { width: W, height: H, cell: 1.0, metres: vec![40; W * H] })
    }

    fn ground(parts: &(Vec<u8>, Vec<u8>, HeightField)) -> Ground<'_> {
        Ground {
            width: W,
            height: H,
            ids: &parts.0,
            coast: &parts.1,
            zero: 128.0,
            steps: 8.0,
            heights: &parts.2,
            relief: &parts.2,
            anchor: [0.0, 0.0],
            scale: 1.3,
            wet: None,
        }
    }

    fn seat(at: [f32; 2], pop: f32) -> Seat {
        Seat { at, pop, county: 1 }
    }

    /// How far each seat keeps its own streets on the map, as the bridge has towns drawn (0.37 their layout).
    fn circles(seats: &[Seat]) -> Vec<f32> {
        seats.iter().map(|s| reach(s.pop) * 0.37).collect()
    }

    fn joins(net: &Network, a: usize, b: usize) -> Option<u8> {
        net.roads.iter().find(|r| r.ends == [Some(a), Some(b)] || r.ends == [Some(b), Some(a)]).map(|r| r.rank)
    }

    /// The ways each seat's roads leave its circle by, each once.
    fn ways_out(net: &Network, seats: &[Seat], k: usize) -> usize {
        let circle = circles(seats)[k];
        let mut out: Vec<[f32; 2]> = Vec::new();
        for road in net.roads.iter().filter(|r| r.ends.contains(&Some(k))) {
            let points: Vec<[f32; 2]> =
                if road.ends[0] == Some(k) { road.points.clone() } else { road.points.iter().rev().copied().collect() };
            if let Some(p) = points.iter().find(|p| length(sub(**p, seats[k].at)) > circle) {
                let way = unit(sub(*p, seats[k].at));
                if out.iter().all(|w| dot(*w, way) < 0.82) {
                    out.push(way);
                }
            }
        }
        out.len()
    }

    #[test]
    fn great_roads_join_the_great_cities_and_every_town_its_neighbours_the_same_every_time() {
        let parts = map(|_, y| y < 40.0);
        let ground = ground(&parts);
        // Three great cities, the third between the first two, and a lesser town south of them all.
        let seats = [
            seat([10.0, 20.0], 60_000.0),
            seat([50.0, 20.0], 60_000.0),
            seat([30.0, 8.0], 60_000.0),
            seat([30.0, 30.0], 10_000.0),
        ];
        let net = network(&ground, &seats, &[true; 4], &[true; 4], 0.37);
        // The great roads go by the third great city, not straight between the first two.
        assert_eq!(
            joins(&net, 0, 2),
            Some(MAESTRA),
            "{:?}",
            net.roads.iter().map(|r| (r.ends, r.rank)).collect::<Vec<_>>()
        );
        assert_eq!(joins(&net, 2, 1), Some(MAESTRA));
        assert_eq!(joins(&net, 0, 1), None);
        // The lesser town is joined to each of its neighbours by a road of its own (none stands between).
        for k in [0, 1, 2] {
            assert_eq!(joins(&net, 3, k), Some(STRADA), "the town is not joined to seat {k}");
        }
        // On the land, never through a town a road doesn't end at.
        let circle = circles(&seats);
        for road in &net.roads {
            for p in &road.points {
                assert!(ground.shore(ground.local(*p)) > 0.0, "a road goes into the sea at {p:?}");
                for (k, s) in seats.iter().enumerate().filter(|(k, _)| !road.ends.contains(&Some(*k))) {
                    assert!(length(sub(*p, s.at)) > 0.85 * circle[k], "a road goes through seat {k} at {p:?}");
                }
            }
        }
        // Drawn outside the towns' circles only.
        for stretch in &net.drawn {
            for p in &stretch.points {
                assert!(seats.iter().zip(&circle).all(|(s, c)| length(sub(*p, s.at)) >= *c - 1e-3));
            }
        }
        let again = network(&ground, &seats, &[true; 4], &[true; 4], 0.37);
        assert_eq!(
            net.roads.iter().map(|r| r.points.clone()).collect::<Vec<_>>(),
            again.roads.iter().map(|r| r.points.clone()).collect::<Vec<_>>()
        );
        assert_eq!(
            net.drawn.iter().map(|r| r.points.clone()).collect::<Vec<_>>(),
            again.drawn.iter().map(|r| r.points.clone()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn every_town_leaves_by_two_ways_but_at_the_end_of_a_peninsula() {
        // A broad land with a long thin peninsula running east from it, a town at its tip.
        let parts = map(|x, y| (x < 34.0 && (4.0..60.0).contains(&y)) || (x < 60.0 && (28.0..32.0).contains(&y)));
        let ground = ground(&parts);
        let seats = [
            seat([8.0, 10.0], 12_000.0),
            seat([22.0, 12.0], 8_000.0),
            seat([10.0, 30.0], 15_000.0),
            seat([24.0, 34.0], 9_000.0),
            seat([12.0, 50.0], 11_000.0),
            seat([26.0, 52.0], 7_000.0),
            seat([50.0, 30.0], 6_000.0),
        ];
        let all = [true; 7];
        let net = network(&ground, &seats, &all, &all, 0.37);
        for k in 0..6 {
            assert!(ways_out(&net, &seats, k) >= 2, "seat {k} leaves by {} way", ways_out(&net, &seats, k));
        }
        assert!(ways_out(&net, &seats, 6) >= 1, "the town at the tip is cut off");
        // Two near towns with none between are joined.
        assert!(joins(&net, 0, 1).is_some() && joins(&net, 4, 5).is_some());
    }

    #[test]
    fn roads_going_the_same_way_share_it_and_part_at_a_fork() {
        let parts = map(|_, y| y < 60.0);
        let ground = ground(&parts);
        // A town to the west, and two to the east a way apart: their roads to it go one way most of the way.
        let seats = [seat([22.0, 30.0], 20_000.0), seat([48.0, 24.0], 9_000.0), seat([48.0, 36.0], 9_000.0)];
        let net = network(&ground, &seats, &[true; 3], &[true; 3], 0.37);
        let (Some(_), Some(_)) = (joins(&net, 0, 1), joins(&net, 0, 2)) else {
            panic!("{:?}", net.roads.iter().map(|r| r.ends).collect::<Vec<_>>())
        };
        // Drawn once where they share it: far less drawn than the roads outside the towns' circles.
        let long = |points: &[[f32; 2]]| points.windows(2).map(|w| length(sub(w[1], w[0]))).sum::<f32>();
        let circle = circles(&seats);
        let roads: f32 =
            net.roads.iter().map(|r| long(&r.points) - r.ends.iter().flatten().map(|k| circle[*k]).sum::<f32>()).sum();
        let drawn: f32 = net.drawn.iter().filter(|s| s.rank <= STRADA).map(|s| long(&s.points)).sum();
        assert!(drawn < 0.85 * roads, "{drawn} drawn of {roads} of road");
    }

    #[test]
    fn lanes_cross_the_open_country_between_the_roads() {
        let parts = map(|_, y| y < 60.0);
        let ground = ground(&parts);
        // Three towns far apart on a broad plain: their roads, and between them the hamlets' lanes.
        let seats = [seat([10.0, 10.0], 20_000.0), seat([54.0, 14.0], 12_000.0), seat([28.0, 50.0], 9_000.0)];
        let net = network(&ground, &seats, &[true; 3], &[true; 3], 0.37);
        let long = |points: &[[f32; 2]]| points.windows(2).map(|w| length(sub(w[1], w[0]))).sum::<f32>();
        let lanes: Vec<&Stretch> = net.drawn.iter().filter(|s| s.rank == VICINALE).collect();
        let roads: f32 = net.drawn.iter().filter(|s| s.rank <= STRADA).map(|s| long(&s.points)).sum();
        let laned: f32 = lanes.iter().map(|s| long(&s.points)).sum();
        assert!(laned > 1.5 * roads, "{laned} of lanes against {roads} of roads");
        // No lane is a town's road: the towns' roads are only the roads.
        assert!(net.roads.iter().all(|r| r.rank <= STRADA && r.ends.iter().all(|e| e.is_some())));
        // On the land, and into no town's circle but along its roads.
        let circle = circles(&seats);
        for stretch in &lanes {
            for p in &stretch.points {
                assert!(ground.shore(ground.local(*p)) > 0.0, "a lane goes into the sea at {p:?}");
                for (k, s) in seats.iter().enumerate() {
                    assert!(length(sub(*p, s.at)) > 0.9 * circle[k], "a lane goes into seat {k}'s circle at {p:?}");
                }
            }
        }
        // Each lane's ends meet another way (a fork or a junction: on another stretch, or its own further along), or
        // a town's circle where its roads go on.
        for (k, stretch) in net.drawn.iter().enumerate().filter(|(_, s)| s.rank == VICINALE) {
            let n = stretch.points.len();
            for (end, rest) in
                [(stretch.points[0], &stretch.points[n / 2..]), (stretch.points[n - 1], &stretch.points[..n / 2])]
            {
                let meets =
                    net.drawn.iter().enumerate().any(|(j, s)| j != k && crate::city::away(&s.points, end) < 0.05)
                        || crate::city::away(rest, end) < 0.05
                        || seats.iter().zip(&circle).any(|(s, c)| (length(sub(end, s.at)) - c).abs() < 0.05);
                assert!(meets, "a lane ends in nothing at {end:?}");
            }
        }
        let again = network(&ground, &seats, &[true; 3], &[true; 3], 0.37);
        assert_eq!(
            net.drawn.iter().map(|r| r.points.clone()).collect::<Vec<_>>(),
            again.drawn.iter().map(|r| r.points.clone()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_ranks_narrow_from_the_great_roads_to_the_footpaths() {
        assert!(HALF_WIDE.windows(2).all(|w| w[0] > w[1]), "{HALF_WIDE:?}");
        // Each at least half again as wide as the next, so they read apart up close.
        assert!(HALF_WIDE.windows(2).all(|w| w[0] >= 1.4 * w[1]), "{HALF_WIDE:?}");
    }

    #[test]
    fn the_search_finds_the_cheapest_way() {
        // Rough ground and a wall with two gaps, the nearer one dear: what A* finds costs what a search over all of
        // it (Dijkstra's: no estimate) finds.
        let cost = |p: P2, q: P2| {
            let m = lerp(p, q, 0.5);
            if (m[0] - 3.0).abs() < 0.15 && !(m[1] > 1.0 && m[1] < 1.4) && !(m[1] > 4.2 && m[1] < 4.6) {
                return None;
            }
            let dear = if m[1] < 2.0 && (m[0] - 3.0).abs() < 0.4 { 6.0 } else { 0.0 };
            Some(1.0 + 2.0 * hash((m[0] * 10.0) as i32, (m[1] * 10.0) as i32, 7) + dear)
        };
        for (from, to) in [([1.0, 1.1], [5.0, 1.3]), ([0.4, 0.2], [5.6, 2.9]), ([1.2, 4.0], [4.9, 0.3])] {
            let (path, found) = least_way(from, to, (1.0, f32::MAX, 3.0), cost).expect("a way");
            let (_, all) = least_way(from, to, (0.0, f32::MAX, 3.0), cost).expect("a way");
            assert!((found - all).abs() < 1e-3 * all, "{found} against {all}");
            assert!(path[0] == from && path[path.len() - 1] == to);
            // None dearer than `cap` is taken.
            assert!(least_way(from, to, (1.0, 0.9 * all, 3.0), cost).is_none());
        }
    }

    /// A land at some 82 degrees north (a map pixel there some 650 metres across, as over the Alps a pixel is some
    /// 3.5 km: grades as steep as there with heights a fifth as tall), level but for `height` (metres).
    fn mountains(height: impl Fn(f32, f32) -> f32) -> (Vec<u8>, Vec<u8>, HeightField) {
        const WIDE: usize = 8192;
        const HIGH: usize = 128;
        let ids = [1u8, 0].repeat(WIDE * HIGH);
        let coast = vec![248u8; WIDE * HIGH];
        let metres =
            (0..WIDE * HIGH).map(|i| height((i % WIDE) as f32 + 0.5, (i / WIDE) as f32 + 0.5).round() as i16).collect();
        (ids, coast, HeightField { width: WIDE, height: HIGH, cell: 1.0, metres })
    }

    #[test]
    fn roads_cross_a_ridge_by_its_pass_and_climb_no_steeper_than_they_may() {
        // Two towns either side of a ridge 1,500 metres high, a saddle in it some way aside 1,200 metres lower.
        let parts = mountains(|x, y| {
            let ridge = (-((y - 64.0) / 4.0).powi(2)).exp();
            let saddle = 1.0 - 0.85 * (-((x - 52.0) / 4.0).powi(2)).exp();
            100.0 + 1500.0 * ridge * saddle
        });
        let ground = Ground {
            width: parts.2.width,
            height: parts.2.height,
            ids: &parts.0,
            coast: &parts.1,
            zero: 128.0,
            steps: 8.0,
            heights: &parts.2,
            relief: &parts.2,
            anchor: [0.0, 0.0],
            scale: 1.3,
            wet: None,
        };
        let seats = [seat([40.0, 50.0], 12_000.0), seat([40.0, 78.0], 10_000.0)];
        let net = network(&ground, &seats, &[true; 2], &[true; 2], 0.37);
        let Some(road) = net.roads.iter().find(|r| r.ends == [Some(0), Some(1)]) else {
            panic!("the towns are not joined: {:?}", net.roads.iter().map(|r| r.ends).collect::<Vec<_>>())
        };
        let height = |p: [f32; 2]| parts.2.surface_at(p[0], p[1]);
        let top = road.points.iter().map(|p| height(*p)).fold(0.0, f32::max);
        assert!(top < 600.0, "the road climbs to {top} m, not by the pass");
        // No stretch of a way, as drawn, steeper than ROAD_GRADE beyond a little (over some 400 metres).
        let window = 0.5;
        for stretch in &net.drawn {
            let line: Vec<P2> = stretch.points.iter().map(|p| ground.local(*p)).collect();
            let mut along = vec![0.0];
            for w in line.windows(2) {
                along.push(along[along.len() - 1] + length(sub(w[1], w[0])));
            }
            let at = |s: f32| {
                let k = along.partition_point(|a| *a < s).clamp(1, line.len() - 1);
                lerp(line[k - 1], line[k], ((s - along[k - 1]) / (along[k] - along[k - 1]).max(1e-9)).clamp(0.0, 1.0))
            };
            let long = along[along.len() - 1];
            for k in 0..(long / window).floor() as usize {
                let (a, b) = (at(k as f32 * window), at((k + 1) as f32 * window));
                let g = grade(&ground, a, b);
                assert!(g < 1.25 * ROAD_GRADE, "a way of rank {} climbs {g} at {:?}", stretch.rank, ground.real(a));
            }
        }
    }
}
