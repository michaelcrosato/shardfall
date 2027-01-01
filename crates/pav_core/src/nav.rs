//! Navigation: a walkable grid over the ground, built from what is actually there (floors to
//! stand on, walls, furniture and fixed props in the way, grown by a walker's radius), with A*
//! paths (smoothed by line of sight) and flow fields (every cell's distance to a goal, so a
//! whole pack can follow one field downhill). It knows heights: steps and ramps lead up and down
//! from the floor it starts on, a ledge doesn't. And it knows where in a cell one can stand, so
//! a door only just wider than the walker is a way through. Everything is a pure function of the
//! grid and the goal, so replays and rewind stay exact.

use std::collections::{BinaryHeap, VecDeque};

use glam::{Vec2, Vec3};

use crate::entity::BodyKind;
use crate::sim::Sim;
use crate::statics::block_flags;

/// Walkable cells on a regular grid.
#[derive(Clone, Debug, PartialEq)]
pub struct NavGrid {
    pub origin: Vec2,
    pub cell: f32,
    pub w: usize,
    pub h: usize,
    /// true = can't stand there (wall, furniture, no floor).
    pub blocked: Vec<bool>,
    /// The height of each cell's floor.
    pub floor: Vec<f32>,
    /// Which of a cell's `SUB` x `SUB` points one can stand on (bits), and the one its walkers
    /// make for (metres from the grid's origin).
    free: Vec<u32>,
    spot: Vec<Vec2>,
    /// Which of the eight neighbours one can step to (bits, as `DIRS`).
    links: Vec<u8>,
}

/// Points across a cell.
const SUB: usize = 5;
const ALL: u32 = (1 << (SUB * SUB)) - 1;
/// The highest step a walker takes (m); what is lower than the knee is no obstacle, nor what
/// begins above the head.
const STEP: f32 = 0.45;
const KNEE: f32 = 0.3;
const HEAD: f32 = 1.6;

/// Something solid: its box, and whether its top is a floor.
struct Solid {
    min: Vec3,
    max: Vec3,
    floor: bool,
}

const DIRS: [(i32, i32, f32); 8] = [
    (1, 0, 1.0),
    (-1, 0, 1.0),
    (0, 1, 1.0),
    (0, -1, 1.0),
    (1, 1, std::f32::consts::SQRT_2),
    (1, -1, std::f32::consts::SQRT_2),
    (-1, 1, std::f32::consts::SQRT_2),
    (-1, -1, std::f32::consts::SQRT_2),
];

impl NavGrid {
    /// The walkable grid of the room the scene is in (a game's level), from the height the
    /// player starts at: 0.5 m cells, walls grown by 0.35 m (a little more than a character's
    /// radius, so paths keep off them).
    pub fn for_room(sim: &Sim) -> Option<NavGrid> {
        let w = &sim.state.world;
        let r = w.rooms.get(w.current_room? as usize)?;
        let (min, max) = (Vec2::new(r.min.x, r.min.z), Vec2::new(r.max.x, r.max.z));
        Some(NavGrid::build_from(sim, sim.state.spawn.y, min, max, 0.5, 0.35, &|_| false))
    }

    /// The grid over `min..max` (ground plane) with its floor at height 0.
    /// `skip` leaves out entities that come and go (the game's kegs and totems), so the grid
    /// is the same whenever it is built; crumbled tiles count as floor for the same reason.
    pub fn build(
        sim: &Sim,
        min: Vec2,
        max: Vec2,
        cell: f32,
        radius: f32,
        skip: &dyn Fn(crate::entity::EntityId) -> bool,
    ) -> NavGrid {
        Self::build_from(sim, 0.0, min, max, cell, radius, skip)
    }

    /// The same from any height: the floor within a hand of `height`, and everything steps and
    /// ramps lead to from there. (One floor to a cell: under a bridge, what lies at `height`.
    /// For a storey of its own, build another grid.)
    pub fn build_from(
        sim: &Sim,
        height: f32,
        min: Vec2,
        max: Vec2,
        cell: f32,
        radius: f32,
        skip: &dyn Fn(crate::entity::EntityId) -> bool,
    ) -> NavGrid {
        let w = ((max.x - min.x) / cell).ceil().max(1.0) as usize;
        let h = ((max.y - min.y) / cell).ceil().max(1.0) as usize;
        let n = w * h;
        let solids = solids(sim, skip);
        // The cells a box touches.
        let cells = |lo: Vec2, hi: Vec2| {
            let at = |v: f32, o: f32, most: usize| ((v - o) / cell).clamp(0.0, most as f32);
            let (x0, x1) = (at(lo.x, min.x, w).floor() as usize, at(hi.x, min.x, w).ceil() as usize);
            let (y0, y1) = (at(lo.y, min.y, h).floor() as usize, at(hi.y, min.y, h).ceil() as usize);
            (y0..y1).flat_map(move |y| (x0..x1).map(move |x| (x, y)))
        };
        let center = |x: usize, y: usize| min + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * cell;
        let flat = |v: Vec3| Vec2::new(v.x, v.z);
        // The tops a cell's centre is over, with room for a walker to stand on them.
        let mut over: Vec<Vec<(f32, f32, bool)>> = vec![Vec::new(); n];
        for s in &solids {
            let (lo, hi) = (flat(s.min), flat(s.max));
            for (x, y) in cells(lo, hi) {
                let c = center(x, y);
                if c.cmpge(lo).all() && c.cmple(hi).all() {
                    over[y * w + x].push((s.min.y, s.max.y, s.floor));
                }
            }
        }
        let tops: Vec<Vec<f32>> = over
            .iter()
            .map(|c| {
                let room = |t: f32| c.iter().all(|(lo, hi, _)| *hi <= t + 0.02 || *lo >= t + HEAD);
                c.iter().filter(|(_, t, floor)| *floor && room(*t)).map(|(_, t, _)| *t).collect()
            })
            .collect();
        // The floor: what lies at the height asked for, and from there up and down by steps.
        let mut floor = vec![f32::NAN; n];
        let mut open = VecDeque::new();
        for i in 0..n {
            let near = tops[i].iter().copied().filter(|t| (t - height).abs() < 0.15);
            if let Some(t) = near.max_by(f32::total_cmp) {
                floor[i] = t;
                open.push_back(i);
            }
        }
        while let Some(i) = open.pop_front() {
            for (dx, dy, _) in &DIRS[..4] {
                let (x, y) = ((i % w) as i32 + dx, (i / w) as i32 + dy);
                if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let j = y as usize * w + x as usize;
                if floor[j].is_nan()
                    && let Some(t) = tops[j].iter().copied().filter(|t| (t - floor[i]).abs() <= STEP).max_by(f32::total_cmp)
                {
                    floor[j] = t;
                    open.push_back(j);
                }
            }
        }
        // What stands in the way, grown by the walker's radius. (A step's own block doesn't.)
        let mut covered = vec![0u32; n];
        for s in &solids {
            let (lo, hi) = (flat(s.min), flat(s.max));
            let walked = s.floor && cells(lo, hi).any(|(x, y)| (floor[y * w + x] - s.max.y).abs() < 0.02);
            let (lo, hi) = (lo - Vec2::splat(radius), hi + Vec2::splat(radius));
            for (x, y) in cells(lo, hi) {
                let i = y * w + x;
                let f = floor[i];
                if f.is_nan() || s.max.y < f + KNEE || s.min.y >= f + HEAD || (walked && s.max.y < f + 1.0) {
                    continue;
                }
                for k in 0..SUB * SUB {
                    let p = min + (Vec2::new(x as f32, y as f32) + point(k)) * cell;
                    if p.cmpge(lo).all() && p.cmple(hi).all() {
                        covered[i] |= 1 << k;
                    }
                }
            }
        }
        let free: Vec<u32> = covered.iter().zip(&floor).map(|(c, f)| if f.is_nan() { 0 } else { !c & ALL }).collect();
        // Where in its cell a walker stands: in the middle of what is free.
        let spot = (0..n)
            .map(|i| {
                let corner = Vec2::new((i % w) as f32, (i / w) as f32);
                let points = || (0..SUB * SUB).filter(|k| free[i] >> k & 1 == 1).map(point);
                let count = free[i].count_ones();
                let mean = if count == 0 { Vec2::splat(0.5) } else { points().sum::<Vec2>() / count as f32 };
                let best = points().min_by(|a, b| a.distance_squared(mean).total_cmp(&b.distance_squared(mean)));
                (corner + if free[i] == ALL { Vec2::splat(0.5) } else { best.unwrap_or(mean) }) * cell
            })
            .collect();
        let blocked = free.iter().map(|f| *f == 0).collect();
        let floor = floor.into_iter().map(|f| if f.is_nan() { height } else { f }).collect();
        let mut g = NavGrid { origin: min, cell, w, h, blocked, floor, free, spot, links: vec![0; n] };
        for i in 0..n {
            for (d, (dx, dy, _)) in DIRS.iter().enumerate() {
                let Some(j) = g.at((i % w) as i32 + dx, (i / w) as i32 + dy) else { continue };
                if !g.blocked[i] && !g.blocked[j] && (g.floor[i] - g.floor[j]).abs() <= STEP {
                    let whole = g.free[i] == ALL && g.free[j] == ALL;
                    if whole || g.clear(g.center(i), g.center(j)) {
                        g.links[i] |= 1 << d;
                    }
                }
            }
        }
        g
    }

    pub fn cell_of(&self, p: Vec3) -> Option<usize> {
        let x = ((p.x - self.origin.x) / self.cell).floor();
        let y = ((p.z - self.origin.y) / self.cell).floor();
        if x < 0.0 || y < 0.0 || x >= self.w as f32 || y >= self.h as f32 {
            return None;
        }
        Some(y as usize * self.w + x as usize)
    }

    /// Where in cell `i` one stands: its middle, or the middle of what is free of it.
    pub fn center(&self, i: usize) -> Vec3 {
        let c = self.origin + self.spot[i];
        Vec3::new(c.x, self.floor[i], c.y)
    }

    /// Whether a walker can stand at `p` (its height aside).
    pub fn walkable(&self, p: Vec3) -> bool {
        let Some(i) = self.cell_of(p).filter(|i| !self.blocked[*i]) else { return false };
        let at = (Vec2::new(p.x, p.z) - self.origin) / self.cell;
        let k = ((at - at.floor()) * SUB as f32).min(Vec2::splat(SUB as f32 - 1.0)).as_uvec2();
        self.free[i] >> (k.y as usize * SUB + k.x as usize) & 1 == 1
    }

    /// The nearest walkable cell to `p` (within a few cells, on its floor rather than another),
    /// for starts and goals that sit on an obstacle's margin.
    pub fn nearest_open(&self, p: Vec3) -> Option<usize> {
        let i = self.cell_of(p)?;
        let far = |j: usize| {
            let c = self.center(j);
            Vec2::new(c.x - p.x, c.z - p.z).length() + ((c.y - p.y).abs() - 1.0).max(0.0) * 3.0
        };
        if !self.blocked[i] && far(i) < self.cell {
            return Some(i);
        }
        let (cx, cy) = ((i % self.w) as i32, (i / self.w) as i32);
        for r in 1..6i32 {
            let mut best: Option<(f32, usize)> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let Some(j) = self.at(cx + dx, cy + dy) else { continue };
                    if !self.blocked[j] {
                        let d = far(j);
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, j));
                        }
                    }
                }
            }
            if let Some((_, j)) = best {
                return Some(j);
            }
        }
        (!self.blocked[i]).then_some(i)
    }

    fn at(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h).then(|| y as usize * self.w + x as usize)
    }

    /// Neighbours of a cell with step costs (no cutting corners past obstacles).
    fn neighbours(&self, i: usize) -> impl Iterator<Item = (usize, f32)> + '_ {
        let (x, y) = ((i % self.w) as i32, (i / self.w) as i32);
        DIRS.iter().enumerate().filter_map(move |(d, (dx, dy, c))| {
            let j = self.at(x + dx, y + dy)?;
            if self.blocked[j] || self.links[i] >> d & 1 == 0 {
                return None;
            }
            if *dx != 0
                && *dy != 0
                && (self.at(x + dx, y).is_none_or(|k| self.blocked[k]) || self.at(x, y + dy).is_none_or(|k| self.blocked[k]))
            {
                return None;
            }
            Some((j, *c))
        })
    }

    /// Whether a straight walk from `a` to `b` stays on open ground, with no step too high.
    pub fn clear(&self, a: Vec3, b: Vec3) -> bool {
        let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
        let n = (d.length() / (self.cell * 0.2)).ceil().max(1.0) as usize;
        let mut last = None;
        (0..=n).all(|k| {
            let p = a + d * (k as f32 / n as f32);
            let f = self.cell_of(p).map(|i| self.floor[i]);
            let step = last.zip(f).is_none_or(|(l, f): (f32, f32)| (l - f).abs() <= STEP);
            last = f;
            step && self.walkable(p)
        })
    }

    /// A* from `from` to `to`: waypoints (smoothed by line of sight), ending at `to`'s cell.
    /// None when there is no way: the goal in a wall, in deep water, on another storey, or cut
    /// off (`path_near` goes as far as one can).
    pub fn path(&self, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
        self.way(from, self.nearest_open(from)?, self.nearest_open(to)?)
    }

    /// The path to `to`, or to the nearest place to it that can be reached; and whether that
    /// is `to` itself. (No waypoints: already as near as one gets.)
    pub fn path_near(&self, from: Vec3, to: Vec3) -> (Vec<Vec3>, bool) {
        let Some(s) = self.nearest_open(from) else { return (Vec::new(), false) };
        if let Some(way) = self.nearest_open(to).and_then(|g| self.way(from, s, g)) {
            return (way, true);
        }
        let Some(reach) = self.flow(from, f32::INFINITY) else { return (Vec::new(), false) };
        let off = |i: &usize| self.center(*i).distance_squared(to);
        let best = (0..self.blocked.len()).filter(|i| reach.dist[*i].is_finite()).min_by(|a, b| off(a).total_cmp(&off(b)));
        let way = best.filter(|g| *g != s).and_then(|g| self.way(from, s, g));
        (way.unwrap_or_default(), false)
    }

    fn way(&self, from: Vec3, s: usize, g: usize) -> Option<Vec<Vec3>> {
        let goal = self.center(g);
        let hcost = |i: usize| (self.center(i) - goal).length() / self.cell;
        let mut cost = vec![f32::INFINITY; self.blocked.len()];
        let mut prev = vec![usize::MAX; self.blocked.len()];
        let mut open = BinaryHeap::new();
        cost[s] = 0.0;
        open.push(Node { f: hcost(s), i: s });
        while let Some(Node { i, .. }) = open.pop() {
            if i == g {
                break;
            }
            for (j, c) in self.neighbours(i) {
                let nc = cost[i] + c;
                if nc < cost[j] {
                    cost[j] = nc;
                    prev[j] = i;
                    open.push(Node { f: nc + hcost(j), i: j });
                }
            }
        }
        if !cost[g].is_finite() {
            return None;
        }
        let mut cells = vec![g];
        let mut at = g;
        while prev[at] != usize::MAX {
            at = prev[at];
            cells.push(at);
        }
        cells.reverse();
        // String-pulling: skip every waypoint that can be walked past in a straight line.
        let pts: Vec<Vec3> = cells.iter().map(|i| self.center(*i)).collect();
        let mut out = Vec::new();
        let mut anchor = if self.walkable(from) { from } else { self.center(s) };
        let mut k = 0;
        while k + 1 < pts.len() {
            let mut far = k + 1;
            while far + 1 < pts.len() && self.clear(anchor, pts[far + 1]) {
                far += 1;
            }
            out.push(pts[far]);
            anchor = pts[far];
            k = far;
        }
        if out.is_empty() {
            out.push(goal);
        }
        Some(out)
    }

    /// Distances (in metres) from every reachable cell within `reach` metres to `goal`.
    pub fn flow(&self, goal: Vec3, reach: f32) -> Option<FlowField> {
        let g = self.nearest_open(goal)?;
        let mut dist = vec![f32::INFINITY; self.blocked.len()];
        let mut open = BinaryHeap::new();
        dist[g] = 0.0;
        open.push(Node { f: 0.0, i: g });
        let limit = reach / self.cell;
        while let Some(Node { f, i }) = open.pop() {
            if f > dist[i] || f > limit {
                continue;
            }
            for (j, c) in self.neighbours(i) {
                let nd = dist[i] + c;
                if nd < dist[j] {
                    dist[j] = nd;
                    open.push(Node { f: nd, i: j });
                }
            }
        }
        Some(FlowField { goal: g, dist })
    }
}

/// Every cell's distance to one goal: walk downhill to get there.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowField {
    pub goal: usize,
    pub dist: Vec<f32>,
}

impl FlowField {
    /// Which way to go from `p` (None if `p` can't reach the goal): toward the lowest cell a
    /// few steps downhill, so the way bends smoothly round corners.
    pub fn dir(&self, grid: &NavGrid, p: Vec3) -> Option<Vec3> {
        let mut i = grid.nearest_open(p)?;
        if !self.dist[i].is_finite() {
            return None;
        }
        for _ in 0..3 {
            let next = grid.neighbours(i).min_by(|a, b| self.dist[a.0].total_cmp(&self.dist[b.0]))?;
            if self.dist[next.0] >= self.dist[i] {
                break;
            }
            i = next.0;
        }
        let d = grid.center(i) - p;
        let d = Vec3::new(d.x, 0.0, d.z);
        (d.length() > 1e-3).then(|| d.normalize())
    }

    /// Path length (m) from `p` to the goal, if reachable.
    pub fn distance(&self, grid: &NavGrid, p: Vec3) -> Option<f32> {
        let i = grid.cell_of(p)?;
        self.dist[i].is_finite().then(|| self.dist[i] * grid.cell)
    }
}

/// Point `k` of a cell, in cells from its corner.
fn point(k: usize) -> Vec2 {
    (Vec2::new((k % SUB) as f32, (k / SUB) as f32) + 0.5) / SUB as f32
}

/// Everything solid that stays where it is.
fn solids(sim: &Sim, skip: &dyn Fn(crate::entity::EntityId) -> bool) -> Vec<Solid> {
    let mut out = Vec::new();
    for chunk in sim.state.statics.chunks.values() {
        let blocks = chunk.blocks.iter().filter(|b| b.flags & block_flags::GHOST == 0);
        out.extend(blocks.map(|b| Solid { min: b.min, max: b.max, floor: true }));
        // Baked props: the box they collide with.
        out.extend(chunk.props.iter().filter_map(|p| p.solid_bounds()).map(|b| Solid { min: b.min, max: b.max, floor: false }));
    }
    for e in sim.state.entities.iter() {
        if e.body_kind != BodyKind::Fixed || e.character.is_some() || skip(e.id) {
            continue;
        }
        if let Some(prop) = &e.prop {
            for part in prop.parts().parts.iter().filter(|p| p.solid && prop.collide) {
                let b = crate::prop_instance::transform_bounds(part.bounds(prop.scale), e.pos, e.rot);
                out.push(Solid { min: b.min, max: b.max, floor: false });
            }
            continue;
        }
        let Some(v) = &e.visual else { continue };
        // (As it is turned: a fence across a passage shuts that, not the square it would sweep.)
        let (he, turned) = (v.shape.half_extents(), glam::Mat3::from_quat(e.rot));
        let half = turned.x_axis.abs() * he.x + turned.y_axis.abs() * he.y + turned.z_axis.abs() * he.z;
        out.push(Solid { min: e.pos - half, max: e.pos + half, floor: false });
    }
    out
}

#[derive(PartialEq)]
struct Node {
    f: f32,
    i: usize,
}

impl Eq for Node {}

impl Ord for Node {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        // Min-heap on f; ties by index so the order never depends on anything else.
        o.f.total_cmp(&self.f).then(o.i.cmp(&self.i))
    }
}

impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;
    use crate::statics::Block;

    #[test]
    fn paths_go_round_walls_and_flow_points_the_way() {
        let mut sim = Sim::new("empty", 1).unwrap();
        let st = &mut sim.state;
        // A wall across x = 0 from z = -6 to 6: the only ways round are past its ends.
        st.statics.add(&mut st.physics, Block::new(Vec3::new(-0.5, 0.0, -6.0), Vec3::new(0.5, 2.0, 6.0), Color::hex("#808080")));
        let grid = NavGrid::build(&sim, Vec2::splat(-15.0), Vec2::splat(15.0), 0.5, 0.4, &|_| false);
        let from = Vec3::new(-5.0, 0.0, 0.0);
        let to = Vec3::new(5.0, 0.0, 0.0);
        assert!(!grid.clear(from, to));
        let p = grid.path(from, to).expect("a way round");
        assert!(p.iter().any(|q| q.z.abs() > 6.0), "goes past an end of the wall: {p:?}");
        let mut at = from;
        for q in &p {
            assert!(grid.clear(at, *q), "each leg is walkable");
            at = *q;
        }
        let f = grid.flow(to, 40.0).unwrap();
        let d = f.dir(&grid, from).unwrap();
        assert!(d.z.abs() > 0.3, "flow heads for an end of the wall, not into it: {d}");
        assert!(f.distance(&grid, from).unwrap() > 12.0);
    }

    #[test]
    fn a_fence_shuts_its_own_length_only() {
        let mut sim = Sim::new("empty", 1).unwrap();
        let shape = crate::shape::Shape::Box { half: Vec3::new(2.0, 1.0, 0.1) };
        let look = crate::Visual::new(shape, Color::hex("#808080"));
        let mut fence = crate::entity::Spawn::new("fence", Vec3::new(0.0, 1.0, 0.0)).visual(look);
        fence.body = BodyKind::Fixed;
        fence.rot = glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        sim.spawn(fence);
        let grid = NavGrid::build(&sim, Vec2::splat(-6.0), Vec2::splat(6.0), 0.5, 0.35, &|_| false);
        let open = |x: f32, z: f32| grid.walkable(Vec3::new(x, 0.0, z));
        // (Turned, it stands along z.)
        assert!(!open(0.1, 1.5) && !open(0.1, -1.5) && open(1.2, 0.1) && open(-1.2, 0.1));
    }

    fn blocks(list: &[([f32; 3], [f32; 3])]) -> Sim {
        let mut sim = Sim::new("empty", 1).unwrap();
        for (min, max) in list {
            let b = Block::new(Vec3::from(*min), Vec3::from(*max), Color::hex("#808080"));
            sim.state.statics.add(&mut sim.state.physics, b);
        }
        sim
    }

    #[test]
    fn a_door_a_metre_wide_is_a_way_through_and_a_thin_wall_is_not() {
        // Wherever it falls on the grid.
        for off in [0.0, 0.1, 0.2, 0.3, 0.4] {
            let sim = blocks(&[([-0.1, 0.0, -9.0], [0.1, 2.0, off - 0.5]), ([-0.1, 0.0, off + 0.5], [0.1, 2.0, 9.0])]);
            let grid = NavGrid::build(&sim, Vec2::splat(-8.0), Vec2::splat(8.0), 0.5, 0.35, &|_| false);
            let p = grid.path(Vec3::new(-4.0, 0.0, -5.0), Vec3::new(4.0, 0.0, -5.0)).unwrap_or_else(|| panic!("closed at {off}"));
            let through = p.iter().chain([&Vec3::new(-4.0, 0.0, -5.0)]).any(|q| (q.z - off).abs() < 0.6);
            assert!(through, "through the door: {p:?}");
        }
        let sim = blocks(&[([-0.1, 0.0, -9.0], [0.1, 2.0, 9.0])]);
        let grid = NavGrid::build(&sim, Vec2::splat(-8.0), Vec2::splat(8.0), 0.5, 0.35, &|_| false);
        let to = Vec3::new(4.0, 0.0, 0.0);
        assert!(grid.path(Vec3::new(-4.0, 0.0, 0.0), to).is_none());
        let (way, there) = grid.path_near(Vec3::new(-4.0, 0.0, 3.0), to);
        assert!(!there && way.last().unwrap().x > -1.2 && way.last().unwrap().z.abs() < 0.6, "as near as one gets: {way:?}");
    }

    #[test]
    fn steps_lead_up_and_a_ledge_does_not() {
        // Four steps of 0.25 m up to a deck a metre high; its other sides are sheer.
        let mut list = vec![([4.0, 0.0, -4.0], [9.0, 1.0, 4.0])];
        list.extend((0..3).map(|k| ([1.0 + k as f32, 0.0, -1.0], [2.0 + k as f32, 0.25 * (k + 1) as f32, 1.0])));
        let sim = blocks(&list);
        let grid = NavGrid::build(&sim, Vec2::splat(-10.0), Vec2::splat(10.0), 0.5, 0.35, &|_| false);
        let p = grid.path(Vec3::new(6.0, 0.0, -7.0), Vec3::new(6.0, 1.0, 0.0)).expect("up the steps");
        assert!(p.iter().any(|q| q.x < 2.2 && q.z.abs() < 1.2), "round to the lowest step: {p:?}");
        assert!((p.last().unwrap().y - 1.0).abs() < 0.01);
        // From the deck's own height, the ground is what lies below.
        let up = NavGrid::build_from(&sim, 1.0, Vec2::splat(-10.0), Vec2::splat(10.0), 0.5, 0.35, &|_| false);
        assert!(up.walkable(Vec3::new(6.0, 1.0, 0.0)));
    }
}
