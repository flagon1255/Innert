//! Long caves: cave systems running on for hundreds of meters under the hills, at most one
//! starting in each LONG_CAVE_CELL square, and only where there's a hillside to go in from. Each
//! goes in at a mouth in the hillside, a level way in under the brow that then winds down and on
//! a long way, a trunk with branches off it, opening out into chambers along the way, a great hall
//! at its far end, and some of its branches come back up to the land at mouths of their own.
//!
//! Its floor's walked all the way: no slope along it steeper than WALKABLE, no drop. Torches burn
//! in iron brackets on its walls here and there, in pools of warm light with dark stretches
//! between, and veins of copper and iron ore show in its walls, see Placement::Vein. In some of
//! its chambers cave spiders nest or someone's made camp, a boss keeps the great hall of some, and
//! a dead end may hide a chest.
//!
//! Each system's worked out once, from where it is in the whole landscape, see system(), and
//! built into every piece of the landscape it reaches, a square of it at a time so what's looked
//! through for each brick stays short, see Terrain::long_caves().

use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, RwLock};

use super::*;

/// At most one system starts in each LONG_CAVE_CELL meter square, in LONG_CAVE_CHANCE of them
/// that have a hillside to go in at, and none of it goes further than LONG_CAVE_REACH meters
/// from its mouth
pub const LONG_CAVE_CELL: f32 = 400.0;
const LONG_CAVE_CHANCE: f32 = 0.7;
const LONG_CAVE_REACH: f32 = 380.0;
/// How far along a way each step of it goes, in meters
const STEP: f32 = 2.5;
/// The steepest its floor goes up or down, in meters for each meter along: under 20 degrees, an
/// easy walk either way
pub const WALKABLE: f32 = 0.36;
/// The least rock over its roof, in meters, but at its mouths, so no river or lake breaks in
const COVER: f32 = 6.0;
/// The lowest its floor goes, in meters over the bottom of the world
const LOWEST_FLOOR: f32 = 3.0;
/// How high a way's roof is over its floor, for its radius, lumps and all
const TALL: f32 = 1.9;
/// How many steps a level way in goes into the hillside at a mouth before it winds down, and for
/// how many it may still be shallow under the brow
const OPENING: usize = 5;
const SHALLOW: usize = 16;
/// The trunk's steps, at least and at most, and how many systems are kept worked out before
/// they're all forgotten and worked out again
const LEAST_TRUNK: usize = 120;
const KEPT: usize = 96;
/// How far apart torches are along a way, in steps, and the share of them left out, for the dark
/// stretches between pools of light
const TORCH_EVERY: usize = 9;
const TORCH_GAP: f32 = 0.3;
/// How far a torch's light reaches, in meters, and the light itself: a torch's, as on the walls of
/// the caves, half again as bright, so its pool of light carries further down a long cave's dark,
/// the same warm colour so it flickers as a torch does, see flicker() in main.rs
const TORCH_REACH: f32 = 12.0;
pub const LONG_TORCH_LIGHT: [f32; 3] = [TORCH_LIGHT[0] * 1.5, TORCH_LIGHT[1] * 1.5, TORCH_LIGHT[2] * 1.5];
/// How many steps each landing along a way goes level, see walk()
const LANDING: usize = 9;
/// The squares, in meters, each system's built in pieces of, see Piece
const PIECE: f32 = 32.0;

/// One step along a way: the middle of its floor, which way it goes on, and how far its walls are
/// out from the middle, all in meters
#[derive(Clone, Copy, Debug)]
pub(super) struct Step {
    pub at: Vec3,
    pub along: Vec3,
    pub radius: f32,
}

/// A way through a system: its steps, the way and step of it it branches off, if it does, and
/// whether it opens onto the land at its first step, and at its last
#[derive(Clone, Debug)]
pub(super) struct Way {
    pub steps: Vec<Step>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub from: Option<(usize, usize)>,
    pub mouth_first: bool,
    pub mouth_last: bool,
}

/// What's in a chamber
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Keep {
    /// Nothing but the rock and its ore
    Quiet,
    /// Cave spiders nest there
    Nest,
    /// Someone's camp by a fire, see camps\cave.rs
    Camp,
    /// At the end of a branch going nowhere, a chest
    Hoard,
    /// The great hall at the far end of the trunk, where a boss keeps its lair
    Lair,
    /// The great hall with no boss in it
    Hall,
}

/// A chamber the way opens out into: the middle of its floor, which way the way in comes from,
/// how far out its floor goes to its narrower side and how high its roof is, in meters, and
/// what's in it
#[derive(Clone, Copy, Debug)]
pub(super) struct Chamber {
    pub floor: Vec3,
    pub back: [f32; 2],
    pub wide: f32,
    pub high: f32,
    pub keep: Keep,
}

/// A square of a system, what's cut out of the ground there and then what's in the hollows and
/// round them, and where all of it is, x0, y0, x1, y1 in meters. Every piece's hollows go before
/// any piece's fittings, so the torches, rocks and ore of one are placed in the hollows of all.
pub(super) struct Piece {
    pub bounds: [f32; 4],
    pub carve: Vec<Shape>,
    pub fit: Vec<Shape>,
}

/// A long cave system, worked out: its ways, the trunk first, its chambers, the floor at each
/// of its mouths and which way is in there, its torches' lights and what else lights it, its
/// chests, sites and camps, what's built for it in pieces, where its mouths open the ground,
/// x0, y0, x1, y1 and how high the ground is there, and where all of it is
pub(super) struct System {
    pub ways: Vec<Way>,
    pub chambers: Vec<Chamber>,
    pub mouths: Vec<(Vec3, [f32; 2])>,
    pub torches: Vec<Light>,
    pub lights: Vec<Light>,
    pub props: Vec<Prop>,
    pub sites: Vec<Site>,
    pub camps: Vec<CaveCamp>,
    pub pieces: Vec<Piece>,
    pub openings: Vec<[f32; 5]>,
    pub bounds: [f32; 4],
    pub seed: u32,
}

impl System {
    /// How long all its ways are together, in meters
    pub fn length(&self) -> f32 {
        self.ways.iter().map(|w| w.steps.len().saturating_sub(1) as f32 * STEP).sum()
    }
}

/// Whether long caves are dug at all, `--set long_caves=off` leaving them out, for comparing
static DUG: AtomicBool = AtomicBool::new(true);

pub fn dig_long_caves(on: bool) {
    DUG.store(on, Ordering::Relaxed);
}

/// The systems worked out, by landscape, its height and LONG_CAVE_CELL square
type Kept = HashMap<(u32, u32, i32, i32), Option<Arc<System>>>;
static SYSTEMS: LazyLock<RwLock<Kept>> = LazyLock::new(Default::default);

/// The system starting in LONG_CAVE_CELL square `cx`, `cy`, if there's one, worked out once.
/// Where rivers are comes from `cache`, which only makes it quicker.
pub(super) fn system(settings: &TerrainSettings, cx: i32, cy: i32, cache: &RiverCache) -> Option<Arc<System>> {
    let key = (settings.seed, settings.height_m, cx, cy);
    if let Some(found) = SYSTEMS.read().ok().and_then(|s| s.get(&key).cloned()) {
        return found;
    }
    let found = trace(settings, cx, cy, cache).map(Arc::new);
    if let Ok(mut kept) = SYSTEMS.write() {
        if kept.len() > KEPT {
            kept.clear();
        }
        kept.insert(key, found.clone());
    }
    found
}

/// The systems that could reach into rectangle `r`, x0, y0, x1, y1 in meters
pub(super) fn systems_near(settings: &TerrainSettings, r: [f32; 4], cache: &RiverCache) -> Vec<Arc<System>> {
    let reach = LONG_CAVE_REACH + 20.0;
    let first = [0, 1].map(|i| ((r[i] - reach) / LONG_CAVE_CELL).floor() as i32);
    let last = [0, 1].map(|i| ((r[i + 2] + reach) / LONG_CAVE_CELL).floor() as i32);
    let mut found = Vec::new();
    for cy in first[1]..=last[1] {
        for cx in first[0]..=last[0] {
            if let Some(s) = system(settings, cx, cy, cache).filter(|s| overlaps(s.bounds, r, 0.0)) {
                found.push(s);
            }
        }
    }
    found
}

/// What's known about the land while a system's worked out: the ground, rivers' beds, what's
/// not to be gone under or opened into, and the steps of its ways so far, by 8 m square
struct Tracer<'a> {
    settings: &'a TerrainSettings,
    sea_level: f32,
    terrain: Terrain,
    cache: &'a RiverCache,
    /// x, y, surface and half its width, and which of them are in each 16 m square
    rivers: Vec<[f32; 4]>,
    river_squares: HashMap<(i32, i32), Vec<u32>>,
    /// Royal castles and fallen cities, x0, y0, x1, y1: not gone under at all
    shut: Vec<[f32; 4]>,
    /// The way and step of each step so far
    taken: HashMap<(i32, i32), Vec<(Vec3, u32, u32)>>,
    home: [f32; 2],
}

const RIVER_SQUARE: f32 = 16.0;
const TAKEN_SQUARE: f32 = 8.0;

impl Tracer<'_> {
    /// The ground at `x`, `y`, in meters, as low as a river's bed where one runs
    fn ground(&self, x: f32, y: f32) -> f32 {
        let mut g = height_at(self.settings, x, y);
        let (sx, sy) = ((x / RIVER_SQUARE).floor() as i32, (y / RIVER_SQUARE).floor() as i32);
        for dy in -1..=1 {
            for dx in -1..=1 {
                for &k in self.river_squares.get(&(sx + dx, sy + dy)).map_or(&[][..], |v| &v[..]) {
                    let [rx, ry, surface, half] = self.rivers[k as usize];
                    if (rx - x).hypot(ry - y) < half + 5.0 {
                        g = g.min(surface - 3.0);
                    }
                }
            }
        }
        g
    }

    /// Whether a river runs within `m` meters of `x`, `y`
    fn by_river(&self, x: f32, y: f32, m: f32) -> bool {
        let reach = (m / RIVER_SQUARE).ceil() as i32 + 1;
        let (sx, sy) = ((x / RIVER_SQUARE).floor() as i32, (y / RIVER_SQUARE).floor() as i32);
        (-reach..=reach).any(|dy| {
            (-reach..=reach).any(|dx| {
                self.river_squares.get(&(sx + dx, sy + dy)).is_some_and(|v| {
                    v.iter().any(|&k| {
                        let [rx, ry, _, half] = self.rivers[k as usize];
                        (rx - x).hypot(ry - y) < half + m
                    })
                })
            })
        })
    }

    /// Whether `x`, `y` is within `m` meters of a royal castle or a fallen city
    fn shut(&self, x: f32, y: f32, m: f32) -> bool {
        self.shut.iter().any(|r| overlaps(*r, [x, y, x, y], m))
    }

    /// Whether a mouth at `x`, `y` would open into something built, or by a river: a town, a
    /// dungeon's crypt, a castle or a fallen city's shaft
    fn blocked(&self, x: f32, y: f32) -> bool {
        let r = [x - 14.0, y - 14.0, x + 14.0, y + 14.0];
        if self.shut(x, y, 14.0) || self.by_river(x, y, 14.0) || height_at(self.settings, x, y) < self.sea_level + 1.5 {
            return true;
        }
        if self.terrain.towns_near(grown(r, 10.0), self.cache).iter().any(|t| overlaps(*t, r, 10.0)) {
            return true;
        }
        let cell = |v: f32| (v / DUNGEON_CELL).floor() as i32;
        (cell(r[1] - DUNGEON_REACH)..=cell(r[3] + DUNGEON_REACH)).any(|cy| {
            (cell(r[0] - DUNGEON_REACH)..=cell(r[2] + DUNGEON_REACH)).any(|cx| self.terrain.dungeon_in(cx, cy, self.cache).is_some_and(|d| d.world_rects().iter().any(|w| overlaps(*w, r, 6.0))))
        })
    }

    /// Whether any step of a way but `way`, or of `way` more than `along` steps from its
    /// `index`th, comes within `reach` meters across and `rise` up or down of `p`: for a chamber
    /// to keep clear of the other ways
    fn near_other(&self, p: Vec3, reach: f32, rise: f32, way: usize, index: usize, along: usize) -> bool {
        let n = (reach / TAKEN_SQUARE).ceil() as i32;
        let (sx, sy) = ((p[0] / TAKEN_SQUARE).floor() as i32, (p[1] / TAKEN_SQUARE).floor() as i32);
        (-n..=n).any(|dy| {
            (-n..=n).any(|dx| {
                self.taken.get(&(sx + dx, sy + dy)).is_some_and(|v| {
                    v.iter().any(|&(q, w, i)| (w as usize != way || (i as usize).abs_diff(index) > along) && (q[0] - p[0]).hypot(q[1] - p[1]) < reach && (q[2] - p[2]).abs() < rise)
                })
            })
        })
    }

    fn take(&mut self, p: Vec3, way: usize, index: usize) {
        let key = ((p[0] / TAKEN_SQUARE).floor() as i32, (p[1] / TAKEN_SQUARE).floor() as i32);
        self.taken.entry(key).or_default().push((p, way as u32, index as u32));
    }

    /// Whether a step of way `way` at `p`, its `index`th, would come too near another way, or its
    /// own further back: the way it branches off near where it does, `from`, is left out
    fn crowded(&self, p: Vec3, way: usize, index: usize, from: Option<(usize, usize)>) -> bool {
        let (sx, sy) = ((p[0] / TAKEN_SQUARE).floor() as i32, (p[1] / TAKEN_SQUARE).floor() as i32);
        (-1..=1).any(|dy| {
            (-1..=1).any(|dx| {
                self.taken.get(&(sx + dx, sy + dy)).is_some_and(|v| {
                    v.iter().any(|&(q, w, i)| {
                        let (w, i) = (w as usize, i as usize);
                        let mine = w == way && i + 8 >= index;
                        let parent = index <= 6 && from.is_some_and(|(fw, fi)| fw == w && i.abs_diff(fi) <= 10);
                        !mine && !parent && (q[0] - p[0]).hypot(q[1] - p[1]) < 9.0 && (q[2] - p[2]).abs() < 7.0
                    })
                })
            })
        })
    }
}

/// Works out the system starting in LONG_CAVE_CELL square `cx`, `cy`, if there's one: its mouth
/// in the steepest hillside in the square, if there's one steep enough, the trunk winding on from
/// there, its branches, chambers, torches, ore and what's kept in it
fn trace(settings: &TerrainSettings, cx: i32, cy: i32, cache: &RiverCache) -> Option<System> {
    let seed = settings.seed;
    if matches!(land_of(seed), Land::Sky | Land::Water | Land::Dragon) {
        return None;
    }
    let r = hash3(cx as u32, cy as u32, seed ^ 0x10ca);
    if unit(r) > LONG_CAVE_CHANCE {
        return None;
    }
    let mut rng = Rng(hash(r));
    let sea_level = sea_level_m(settings);
    let middle = [(cx as f32 + 0.5) * LONG_CAVE_CELL, (cy as f32 + 0.5) * LONG_CAVE_CELL];
    let half = LONG_CAVE_CELL * 0.5 + LONG_CAVE_REACH + 10.0;
    let area = [middle[0] - half, middle[1] - half, middle[0] + half, middle[1] + half];
    let terrain = Terrain::around(settings, [area[0], area[1]], [area[2], area[3]]);
    let shut: Vec<[f32; 4]> = terrain.castles_near(area, cache).into_iter().chain(terrain.cities_near(area, cache)).collect();
    let mut rivers = Vec::new();
    let mut river_squares: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for river in terrain.rivers_near(cache, [area[0], area[1]], [area[2], area[3]]) {
        for p in river.iter() {
            river_squares.entry(((p.x / RIVER_SQUARE).floor() as i32, (p.y / RIVER_SQUARE).floor() as i32)).or_default().push(rivers.len() as u32);
            rivers.push([p.x, p.y, p.surface, p.half_width]);
        }
    }
    let mut t = Tracer { settings, sea_level, terrain, cache, rivers, river_squares, shut, taken: HashMap::new(), home: middle };

    // The mouth, in the steepest hillside of a few spots round the middle of the square, going
    // in towards where the ground rises, the land in front of it open
    let mut spots: Vec<(f32, [f32; 2], f32)> = Vec::new();
    for _ in 0..40 {
        let (x, y) = ((cx as f32 + 0.1 + 0.8 * rng.next()) * LONG_CAVE_CELL, (cy as f32 + 0.1 + 0.8 * rng.next()) * LONG_CAVE_CELL);
        let turn = rng.next();
        let g = height_at(settings, x, y);
        if g < sea_level + 2.5 || t.shut(x, y, 14.0) {
            continue;
        }
        for d in 0..12 {
            let a = (d as f32 + turn) / 12.0 * TAU;
            let h = |m: f32| height_at(settings, x + a.cos() * m, y + a.sin() * m);
            let (up6, up12, up20, back4, back9) = (h(6.0) - g, h(12.0) - g, h(20.0) - g, h(-4.0) - g, h(-9.0) - g);
            if up6 < 2.2 || up12 < 5.0 || up20 < 6.0 || back4 > 0.4 || back9 > 0.6 {
                continue;
            }
            spots.push((up12 + 0.5 * up20, [x, y], a));
        }
    }
    spots.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (_, at, yaw) = spots.into_iter().take(6).find(|(_, at, _)| !t.blocked(at[0], at[1]))?;
    t.home = at;
    let g = height_at(settings, at[0], at[1]);
    // A little out in front, so the way in's cut cleanly into the foot of the hillside
    let start = Step { at: [at[0] - yaw.cos() * 1.5, at[1] - yaw.sin() * 1.5, g - 0.25], along: [yaw.cos(), yaw.sin(), 0.0], radius: 1.9 };

    let mut ways: Vec<Way> = Vec::new();
    let count = 220 + (rng.next() * 120.0) as usize;
    let (mut steps, _) = walk(&mut t, &mut rng, 0, start, yaw, count, None, true, None);
    // Ending on the level, where the great hall is
    steps.truncate(level_end(&steps, 30) + 1);
    if steps.len() < LEAST_TRUNK {
        return None;
    }
    ways.push(Way { steps, from: None, mouth_first: true, mouth_last: false });

    // Branches off the trunk, well apart, the first winding back up to the land at a mouth of its
    // own if it can, and some of the rest
    let trunk_len = ways[0].steps.len();
    let mut forks: Vec<usize> = Vec::new();
    let branches = 2 + (rng.next() * 2.99) as usize;
    for b in 0..branches {
        let mut k = 0;
        for _ in 0..8 {
            let c = 24 + (rng.next() * (trunk_len - 40) as f32) as usize;
            if forks.iter().all(|&f| f.abs_diff(c) >= 22) {
                k = c;
                break;
            }
        }
        let side = if rng.next() < 0.5 { -1.0 } else { 1.0 };
        let turn = rng.range(0.9, 1.5) * side;
        let length = 30 + (rng.next() * 70.0) as usize;
        let climb = (b == 0 || rng.next() < 0.35).then_some(length / 2);
        if k == 0 {
            continue;
        }
        forks.push(k);
        let s = ways[0].steps[k];
        let yaw = s.along[1].atan2(s.along[0]) + turn;
        let index = ways.len();
        let (mut steps, out) = walk(&mut t, &mut rng, index, s, yaw, length, Some((0, k)), false, climb);
        // A mouth only where it may open; else it goes no further than where it started up, so
        // nothing of it comes near the land
        let last = steps[steps.len() - 1].at;
        let mouth_last = out && !t.blocked(last[0], last[1]);
        if let Some(c) = climb.filter(|_| !mouth_last) {
            steps.truncate((c + 1).min(steps.len()));
        }
        // Going nowhere, it ends on the level, where there's a chamber
        if !mouth_last {
            steps.truncate(level_end(&steps, 12) + 1);
        }
        if steps.len() >= 12 {
            ways.push(Way { steps, from: Some((0, k)), mouth_first: false, mouth_last });
        }
    }

    // Chambers along the trunk, clear of the mouth and where the branches go off; at the ends of
    // branches going nowhere; and the great hall at the far end of the trunk
    let mut chambers: Vec<Chamber> = Vec::new();
    let mut next = 20 + (rng.next() * 12.0) as usize;
    while next + 18 < trunk_len {
        let (wide, high) = (rng.range(5.0, 8.0), rng.range(3.4, 4.8));
        // The first fairly level stretch from there with rock enough over it
        let level = |i: usize| (i - 4..=i + 4).all(|j| (ways[0].steps[j].at[2] - ways[0].steps[i].at[2]).abs() < 0.3);
        let found = (next..next + 12).filter(|&i| level(i) && forks.iter().all(|&f| f.abs_diff(i) > 6)).find_map(|i| room_for(&t, ways[0].steps[i].at, wide, high, 0, i).map(|r| (i, r)));
        if let Some((i, (wide, high))) = found.filter(|_| chambers.len() < 7) {
            let s = ways[0].steps[i];
            chambers.push(Chamber { floor: s.at, back: back(&s), wide, high, keep: Keep::Quiet });
            next = i;
        }
        next += 24 + (rng.next() * 16.0) as usize;
    }
    for (w, way) in ways.iter().enumerate().skip(1).filter(|(_, w)| !w.mouth_last) {
        let s = way.steps[way.steps.len() - 1];
        let (wide, high) = (rng.range(4.2, 6.5), rng.range(3.2, 4.2));
        let at = ahead(&s, wide);
        if rng.next() < 0.75
            && let Some((wide, high)) = room_for(&t, at, wide, high, w, way.steps.len() - 1)
        {
            chambers.push(Chamber { floor: ahead(&s, wide), back: back(&s), wide, high, keep: Keep::Hoard });
        }
    }
    let end = ways[0].steps[trunk_len - 1];
    let (wide, high) = (rng.range(10.0, 13.0), rng.range(6.0, 7.5));
    if let Some((wide, high)) = room_for(&t, ahead(&end, wide), wide, high, 0, trunk_len - 1) {
        let keep = if rng.next() < 0.55 { Keep::Lair } else { Keep::Hall };
        chambers.push(Chamber { floor: ahead(&end, wide), back: back(&end), wide, high, keep });
    }
    // Spiders nest in some of those along the trunk, and someone's made camp in others
    for c in chambers.iter_mut().filter(|c| c.keep == Keep::Quiet) {
        let roll = rng.next();
        c.keep = if roll < 0.3 { Keep::Nest } else if roll < 0.55 { Keep::Camp } else { Keep::Quiet };
    }

    Some(build(settings, &t, ways, chambers, &mut rng))
}

/// The last of `steps`, among the last `within` of them, the steps up to which for a few before
/// it are all about as high: where there's room for a chamber with a fairly flat floor. The last
/// if there's none.
fn level_end(steps: &[Step], within: usize) -> usize {
    let n = steps.len();
    (n.saturating_sub(within).max(5)..n).rev().find(|&i| (i - 5..i).all(|j| (steps[j].at[2] - steps[i].at[2]).abs() < 1.0)).unwrap_or(n - 1)
}

/// Where a chamber as wide as `wide` at the end of a way, its last step `s`, has the middle of
/// its floor: on ahead, level, so the way comes in at its floor near its side, rather than its
/// flat floor reaching back under a way that's been going down to it
fn ahead(s: &Step, wide: f32) -> Vec3 {
    let b = back(s);
    [s.at[0] - b[0] * wide * 0.8, s.at[1] - b[1] * wide * 0.8, s.at[2]]
}

/// The way back out of a chamber from step `s`, level
fn back(s: &Step) -> [f32; 2] {
    let l = s.along[0].hypot(s.along[1]).max(1e-3);
    [-s.along[0] / l, -s.along[1] / l]
}

/// How wide and high a chamber with its floor at `floor` can be, at most `wide` and `high`, with
/// rock enough over it all round: smaller if there isn't, None if there's no room at all
fn room_for(t: &Tracer, floor: Vec3, mut wide: f32, mut high: f32, way: usize, index: usize) -> Option<(f32, f32)> {
    let lowest = |wide: f32| {
        (0..9)
            .map(|k| {
                let a = k as f32 / 8.0 * TAU;
                // As far out as its longer side goes
                let r = if k == 8 { 0.0 } else { wide * 1.34 };
                t.ground(floor[0] + a.cos() * r, floor[1] + a.sin() * r)
            })
            .fold(f32::MAX, f32::min)
    };
    for _ in 0..3 {
        let reach = wide * 1.34 + 4.0;
        let clear = !t.near_other(floor, reach, high * 1.8 + 4.0, way, index, (reach / STEP) as usize + 2);
        if floor[2] + high * 1.8 + COVER * 0.6 < lowest(wide) && !t.shut(floor[0], floor[1], wide + 6.0) && clear {
            return Some((wide, high));
        }
        wide *= 0.8;
        high *= 0.85;
    }
    None
}

/// Walks way `way` on from `start` going `yaw`, `count` steps at most: winding about, its floor
/// going down or up no steeper than WALKABLE towards how deep it wants to be under the ground,
/// keeping well under it, under the land, clear of castles and fallen cities, of its other ways
/// and within LONG_CAVE_REACH of the mouth. At a mouth, `mouth`, it goes in level a few steps
/// first and may be shallow a while under the brow; after `climb` steps, if that says, it goes
/// up towards the land and out onto it downhill, and whether it did is given with its steps,
/// the first `start` itself. It ends where it can go no further.
#[allow(clippy::too_many_arguments)]
fn walk(t: &mut Tracer, rng: &mut Rng, way: usize, start: Step, mut yaw: f32, count: usize, from: Option<(usize, usize)>, mouth: bool, climb: Option<usize>) -> (Vec<Step>, bool) {
    let seed = t.settings.seed;
    let mut steps = vec![start];
    let mut cur = start;
    let mut turn = 0.0f32;
    let mut radius = start.radius;
    // Now and then a level stretch, a landing a chamber can open out on, see trace()
    let mut landing = 24 + (rng.next() * 10.0) as usize;
    for i in 1..=count {
        radius = (radius + rng.range(-0.25, 0.25)).clamp(1.7, 2.6);
        if mouth && i <= OPENING + 2 {
            radius = radius.clamp(1.8, 2.1);
        }
        turn = turn * 0.7 + rng.range(-0.12, 0.12);
        let opening = mouth && i <= OPENING;
        if i >= landing + LANDING {
            landing += 30 + (rng.next() * 16.0) as usize;
        }
        let level = i >= landing && climb.is_none();
        // A branch goes off level till it's out of the way it leaves, so it doesn't start up or
        // down inside it and come out of its wall a step higher or lower
        let leaving = from.is_some() && i <= 3;
        let climbing = climb.is_some_and(|c| i > c);
        let shallow = mouth && i <= SHALLOW || climbing;
        let tall = TALL * radius;
        // How much rock it wants over it, varying along the way
        let want_cover = (10.0 + 5.0 * noise2(i as f32 * STEP / 90.0, way as f32 * 7.3, seed ^ 0xc0e2)).clamp(7.0, 15.0);
        let from_home = [cur.at[0] - t.home[0], cur.at[1] - t.home[1]];
        let distance = from_home[0].hypot(from_home[1]).max(1e-3);
        let away = [from_home[0] / distance, from_home[1] / distance];
        // Stretching out away from the mouth, then turning back as it comes near as far as it goes
        let outward = 0.45 * (1.0 - 2.0 * smoothstep(0.6 * LONG_CAVE_REACH, 0.92 * LONG_CAVE_REACH, distance));
        let ground_here = t.ground(cur.at[0], cur.at[1]);
        let mut best: Option<(f32, f32, Vec3)> = None;
        let offsets: &[f32] = if opening { &[0.0] } else { &[0.0, -0.3, 0.3, -0.6, 0.6, -1.0, 1.0, -1.4, 1.4] };
        for &off in offsets {
            let a = if opening { yaw } else { yaw + turn + off };
            let dir = [a.cos(), a.sin()];
            let (x, y) = (cur.at[0] + dir[0] * STEP, cur.at[1] + dir[1] * STEP);
            if (x - t.home[0]).hypot(y - t.home[1]) > LONG_CAVE_REACH || t.shut(x, y, radius + 8.0) {
                continue;
            }
            let g = t.ground(x, y);
            if g < t.sea_level + 1.0 && !opening {
                continue;
            }
            let want = if opening || leaving || level && g - (cur.at[2] + tall) >= COVER {
                cur.at[2]
            } else if climbing {
                g - 0.3
            } else {
                g - tall - want_cover
            };
            let most = WALKABLE * STEP;
            let f = cur.at[2] + (want.max(LOWEST_FLOOR) - cur.at[2]).clamp(-most, most);
            if g - (f + tall) < COVER && (!shallow || !opening && t.by_river(x, y, radius + 4.0)) {
                continue;
            }
            let p = [x, y, f];
            if !opening && t.crowded(p, way, i, from) {
                continue;
            }
            let mut score = -off.abs() + outward * (dir[0] * away[0] + dir[1] * away[1]);
            if climbing {
                // Out downhill, so it comes out on a hillside rather than up through a hole
                score += 0.25 * (ground_here - g);
            }
            if best.is_none_or(|(s, ..)| score > s) {
                best = Some((score, a, p));
            }
        }
        let Some((_, a, p)) = best else {
            break;
        };
        let along = normalize(sub(p, cur.at));
        // Turned aside, it goes on that way rather than turning on as before
        if a != yaw + turn {
            turn *= 0.3;
        }
        yaw = a;
        cur = Step { at: p, along, radius };
        t.take(p, way, i);
        steps.push(cur);
        // Out on the land: on a few steps more, level, so the way out's cut cleanly
        if climbing && p[2] >= t.ground(p[0], p[1]) - 0.35 {
            for _ in 0..2 {
                let q = [cur.at[0] + yaw.cos() * STEP, cur.at[1] + yaw.sin() * STEP, cur.at[2]];
                cur = Step { at: q, along: [yaw.cos(), yaw.sin(), 0.0], radius };
                steps.push(cur);
            }
            return (steps, true);
        }
    }
    (steps, false)
}

/// What's cut out and placed for a system of `ways` and `chambers`, worked out: the hollows, the
/// torches and the rest in them, the ore in their walls, and where its mouths are
fn build(settings: &TerrainSettings, t: &Tracer, ways: Vec<Way>, chambers: Vec<Chamber>, rng: &mut Rng) -> System {
    let mut carve: Vec<Shape> = Vec::new();
    let mut fit: Vec<Shape> = Vec::new();
    let mut torches: Vec<Light> = Vec::new();
    let mut lights: Vec<Light> = Vec::new();
    let mut props: Vec<Prop> = Vec::new();
    let mut sites: Vec<Site> = Vec::new();
    let mut camps: Vec<CaveCamp> = Vec::new();
    let mut mouths: Vec<(Vec3, [f32; 2])> = Vec::new();
    let mut openings: Vec<[f32; 5]> = Vec::new();

    // The ways: lumpy walls and roof over a flat floor, as the caves' are, see Terrain::cave_in(),
    // each step's capsule cut down no lower than the floor anywhere it reaches, the step before
    // and after too; and under that a narrower, smoother one whose bottom runs along the floor
    // from one end to the other, so going up or down it's an even slope, never a ledge
    // Every step, by 8 m square, for the floors near each
    let mut by_square: HashMap<(i32, i32), Vec<Vec3>> = HashMap::new();
    for s in ways.iter().flat_map(|w| &w.steps) {
        by_square.entry(((s.at[0] / 8.0).floor() as i32, (s.at[1] / 8.0).floor() as i32)).or_default().push(s.at);
    }
    for way in &ways {
        let n = way.steps.len();
        for k in 0..n - 1 {
            let (p, q) = (way.steps[k], way.steps[k + 1]);
            // The highest floor of any way, this or another, that the flat floor would reach
            // under: where one goes off another or runs beside it, so neither's floor is cut away
            // under the other's
            let reach = 1.3 * p.radius.max(q.radius) + 0.8;
            let (lo, hi) = (p.at[2].min(q.at[2]) - 3.0, p.at[2].max(q.at[2]) + 3.0);
            let mut highest = (k.saturating_sub(1)..(k + 3).min(n)).map(|j| way.steps[j].at[2]).fold(f32::MIN, f32::max);
            let (sx, sy) = (((p.at[0] + q.at[0]) / 16.0).floor() as i32, ((p.at[1] + q.at[1]) / 16.0).floor() as i32);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    for o in by_square.get(&(sx + dx, sy + dy)).map_or(&[][..], |v| &v[..]) {
                        let ab = [q.at[0] - p.at[0], q.at[1] - p.at[1]];
                        let t = (((o[0] - p.at[0]) * ab[0] + (o[1] - p.at[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-6)).clamp(0.0, 1.0);
                        let off = (o[0] - p.at[0] - ab[0] * t).hypot(o[1] - p.at[1] - ab[1] * t);
                        if off < reach && o[2] > lo && o[2] < hi {
                            highest = highest.max(o[2]);
                        }
                    }
                }
            }
            let (a, b) = ([p.at[0], p.at[1], p.at[2] + 0.6 * p.radius], [q.at[0], q.at[1], q.at[2] + 0.6 * q.radius]);
            let tunnel = Shape::capsule(a, b, p.radius, q.radius, AIR, AIR, false).placed(Placement::Carve);
            carve.push(tunnel.roughened(0.3 * p.radius.max(q.radius), highest));
            let (u, v) = (0.8 * p.radius, 0.8 * q.radius);
            let walk = Shape::capsule([p.at[0], p.at[1], p.at[2] + u], [q.at[0], q.at[1], q.at[2] + v], u, v, AIR, AIR, false).placed(Placement::Carve);
            carve.push(walk.roughened(0.06, p.at[2].min(q.at[2]) - 0.05));
        }
    }
    // Chambers, their floors fairly flat, walls bulging and hollowed, with lobes off their sides,
    // as Terrain::cavern()'s
    for c in &chambers {
        let middle = [c.floor[0], c.floor[1], c.floor[2] + c.high * 0.8];
        let stretch = rng.range(0.75, 1.0);
        let turn = rng.next() * TAU;
        let (long, short) = (c.wide / stretch, c.wide);
        let along = c.back[1].atan2(c.back[0]);
        let bottom = c.floor[2] - 0.15;
        // Turned so it's longest along the way through it
        let axes = [[along.cos(), along.sin(), 0.0], [-along.sin(), along.cos(), 0.0], [0.0, 0.0, 1.0]];
        let mut hall = Shape::ellipsoid(middle, [long, short, c.high], AIR, AIR).placed(Placement::Carve);
        hall.flat = Some((axes, [long, short, c.high]));
        hall.min = [middle[0] - long, middle[1] - long, middle[2] - c.high];
        hall.max = [middle[0] + long, middle[1] + long, middle[2] + c.high];
        carve.push(hall.roughened(0.4 + c.high * 0.2, bottom));
        let lobes = if matches!(c.keep, Keep::Lair | Keep::Hall) { 3 } else { 2 };
        for k in 0..lobes {
            let a = turn + k as f32 * 2.1 + rng.range(-0.4, 0.4);
            let off = c.wide * rng.range(0.45, 0.65);
            let center = [middle[0] + a.cos() * off, middle[1] + a.sin() * off, middle[2] - c.high * rng.range(0.1, 0.3)];
            let w = c.wide * rng.range(0.4, 0.55);
            carve.push(Shape::ellipsoid(center, [w, w, c.high * rng.range(0.55, 0.8)], AIR, AIR).placed(Placement::Carve).roughened(0.4 + w * 0.25, bottom));
        }
    }

    // What's near a spot among the hollows, for finding the walls quickly
    let near = |p: Vec3, m: f32| -> Vec<Shape> { carve.iter().filter(|s| !s.clear_of(p, m)).copied().collect() };

    // Rocks round the sides of each chamber, up from the floor and down from the roof, leaving
    // the way through and the middle clear; what's in it; and a torch or two on its walls
    for c in &chambers {
        let great = matches!(c.keep, Keep::Lair | Keep::Hall);
        let along = c.back[1].atan2(c.back[0]);
        let hollows = near(c.floor, c.wide / 0.75 + 4.0);
        for _ in 0..if great { 12 } else { 6 } {
            let a = rng.next() * TAU;
            let r = rng.range(0.55, 0.85);
            // Not in the way through it
            let off = ((a - along).rem_euclid(PI) - FRAC_PI_2).abs();
            if off > 0.8 {
                continue;
            }
            let (x, y) = (c.floor[0] + a.cos() * c.wide * r, c.floor[1] + a.sin() * c.wide * r);
            let thick = rng.range(0.3, 0.7) * if great { 1.4 } else { 1.0 };
            let top = c.floor[2] + c.high * (0.8 + (1.0 - r * r).max(0.0).sqrt());
            if rng.next() < 0.5 {
                let tall = rng.range(0.3, 0.6) * c.high;
                fit.push(Shape::capsule([x, y, c.floor[2] - 0.5], [x, y, c.floor[2] + tall], thick, 0.06, LIMESTONE, STONE, false).placed(Placement::Inside));
            } else {
                let long = rng.range(0.25, 0.5) * c.high;
                fit.push(Shape::capsule([x, y, top + 0.5], [x, y, top - long], thick, 0.05, LIMESTONE, STONE, false).placed(Placement::Inside));
            }
        }
        // Torches either side of the way through it, on its walls
        let side = [-c.back[1], c.back[0], 0.0];
        let count = if great { 3 } else if c.keep == Keep::Camp { 1 } else { 2 };
        for k in 0..count {
            let out = match k {
                0 => side,
                1 => [-side[0], -side[1], 0.0],
                _ => [-c.back[0], -c.back[1], 0.0],
            };
            if let Some(light) = wall_torch(&hollows, c.floor, out, c.wide / 0.75 + 3.0, &mut fit) {
                torches.push(light);
            }
        }
        let facing = c.back;
        match c.keep {
            Keep::Nest => sites.push(Site { kind: "cave nest", position: c.floor, facing }),
            Keep::Lair => sites.push(Site { kind: "cavern", position: c.floor, facing }),
            Keep::Camp => {
                let spot = camps::cave::CampSpot { at: c.floor, way: c.back, folk: None, chest: true };
                if let Some(built) = camps::cave::cave_camp(settings, &hollows, &spot) {
                    fit.extend(built.shapes);
                    lights.extend(built.lights);
                    props.extend(built.props);
                    sites.push(Site { kind: CAVE_CAMP_SITE, position: built.camp.fire, facing: built.camp.way });
                    camps.push(built.camp);
                }
            }
            Keep::Hoard => {
                let a = rng.next() * TAU;
                let at = [c.floor[0] + a.cos() * c.wide * 0.4, c.floor[1] + a.sin() * c.wide * 0.4, c.floor[2]];
                if in_hollow(&hollows, [at[0], at[1], at[2] + 0.5]) {
                    props.push(Prop { kind: PropKind::Chest, position: at, heading: along, luck: 2.0 + rng.next() * 1.2 });
                }
            }
            Keep::Quiet | Keep::Hall => {}
        }
        // Crystals hanging from the middle of a great hall's roof, lighting all of it
        if great {
            let top = c.floor[2] + c.high * 1.8;
            let hang = 1.8;
            fit.push(Shape::capsule([c.floor[0], c.floor[1], top + 0.5], [c.floor[0], c.floor[1], top - hang], hang * 0.45, 0.15, CRYSTAL, AIR, false).placed(Placement::Inside));
            for _ in 0..5 {
                let a = rng.next() * TAU;
                let tip = [c.floor[0] + a.cos() * hang * 0.6, c.floor[1] + a.sin() * hang * 0.6, top - hang * rng.range(0.4, 0.8)];
                fit.push(Shape::capsule([c.floor[0], c.floor[1], top + 0.3], tip, hang * 0.22, 0.08, CRYSTAL, AIR, false).placed(Placement::Inside));
            }
            lights.push(Light { position: [c.floor[0], c.floor[1], top - hang - 0.8], color: [0.5, 0.8, 1.0], reach: 24.0 });
        }
    }

    // The mouths: two torches on stakes out on the hillside either side of the first, so it's
    // found in the dark, and where each opens the ground, so nothing grows or is built over it
    let mut outside: Vec<Shape> = Vec::new();
    let mut inside_mouths: Vec<Vec<usize>> = Vec::new();
    for way in &ways {
        // Each mouth's steps, from the land inwards, by their place along the way
        let n = way.steps.len();
        let mut ends: Vec<Vec<(usize, Step)>> = Vec::new();
        if way.mouth_first {
            ends.push(way.steps.iter().copied().enumerate().take(SHALLOW + 4).collect());
        }
        if way.mouth_last {
            ends.push(way.steps.iter().copied().enumerate().rev().take(SHALLOW + 4).collect());
        }
        let mut feet = Vec::new();
        for end in ends {
            let end_steps: Vec<Step> = end.iter().map(|e| e.1).collect();
            let (s, next) = (end_steps[0], end_steps[4.min(end.len() - 1)]);
            let into = normalize([next.at[0] - s.at[0], next.at[1] - s.at[1], 0.0]);
            // The floor where it goes into the hillside, the first step with the ground nearly as
            // high as its roof
            let (k, foot) = end.iter().take(14).find(|(_, q)| height_at(settings, q.at[0], q.at[1]) > q.at[2] + 0.8 * TALL * q.radius).copied().unwrap_or(end[0]);
            mouths.push((foot.at, [into[0], into[1]]));
            // A torch a step or two in from there
            feet.push(if k + 2 < n && end[0].0 == 0 { k + 2 } else { k.saturating_sub(2).max(1) });
            // Where its roof is out of the ground, and a little round
            let open: Vec<&Step> = end_steps.iter().filter(|q| height_at(settings, q.at[0], q.at[1]) < q.at[2] + TALL * q.radius + 1.0).collect();
            let mut r = [foot.at[0], foot.at[1], foot.at[0], foot.at[1]];
            let mut top = foot.at[2];
            for q in &open {
                r = [r[0].min(q.at[0] - q.radius), r[1].min(q.at[1] - q.radius), r[2].max(q.at[0] + q.radius), r[3].max(q.at[1] + q.radius)];
                top = top.max(height_at(settings, q.at[0], q.at[1]));
            }
            openings.push([r[0] - 1.5, r[1] - 1.5, r[2] + 1.5, r[3] + 1.5, top + 3.0]);
            // At the foot of the hillside in front of it
            if way.mouth_first {
                let side = [-into[1], into[0]];
                for k in [-1.0f32, 1.0] {
                    let (x, y) = (s.at[0] + into[0] * 0.5 + side[0] * k * 3.6, s.at[1] + into[1] * 0.5 + side[1] * k * 3.6);
                    let mut stake = Vec::new();
                    standing_torch(&mut stake, &mut lights, [x, y, height_at(settings, x, y)], 1.6);
                    outside.extend(stake);
                }
            }
        }
        inside_mouths.push(feet);
    }
    fit.extend(outside);

    // Torches on the walls along each way, on one wall then the other, a pool of light every
    // twenty meters or so with some left dark between: one just inside each mouth and where
    // each branch goes off, none where a chamber has its own
    let lit = |p: Vec3| chambers.iter().any(|c| (c.floor[0] - p[0]).hypot(c.floor[1] - p[1]) < c.wide / 0.75 + 6.0 && (c.floor[2] - p[2]).abs() < 6.0);
    for (w, way) in ways.iter().enumerate() {
        let n = way.steps.len();
        // Each step a torch might go at, and whether one must, inside a mouth
        let mut slots: Vec<(usize, bool)> = Vec::new();
        slots.extend(inside_mouths[w].iter().map(|&i| (i, true)));
        let first = inside_mouths[w].first().filter(|_| way.mouth_first).map_or(4, |&i| i + TORCH_EVERY);
        let last = inside_mouths[w].last().filter(|_| way.mouth_last).map_or(n, |&i| i.saturating_sub(4));
        let mut i = first;
        while i + 2 < last {
            if i == first || rng.next() > TORCH_GAP {
                slots.push((i, false));
            }
            i += TORCH_EVERY + (rng.next() * 3.0) as usize;
        }
        for (k, &(i, must)) in slots.iter().enumerate() {
            if lit(way.steps[i].at) && !must {
                continue;
            }
            // Where one must be, the steps either side of it and either wall, till one's found
            let tries: Vec<(usize, f32)> = if must {
                [i, i + 1, i.wrapping_sub(1), i + 2, i.wrapping_sub(2)].into_iter().filter(|&j| j < n).flat_map(|j| [(j, 1.0), (j, -1.0)]).collect()
            } else {
                vec![(i, if (k + w) % 2 == 0 { 1.0 } else { -1.0 })]
            };
            for (j, side) in tries {
                let s = way.steps[j];
                let out = normalize([-s.along[1] * side, s.along[0] * side, 0.0]);
                if let Some(light) = wall_torch(&near(s.at, 8.0), s.at, out, 5.0, &mut fit) {
                    torches.push(light);
                    break;
                }
            }
        }
    }

    // Veins of ore in the walls here and there: copper, and deep down iron as often
    let vein = |at: Vec3, out: Vec3, rng: &mut Rng, fit: &mut Vec<Shape>| {
        let hollows = near(at, 9.0);
        let from = [at[0], at[1], at[2] + rng.range(0.5, 2.0)];
        let Some(wall) = wall_out(&hollows, from, out, 7.0) else {
            return;
        };
        let deep = t.ground(at[0], at[1]) - at[2];
        let ore = if deep > 12.0 && rng.next() < 0.5 { IRON_ORE } else { COPPER_ORE };
        let middle = add(from, scale(out, wall + 0.1));
        let across = normalize([-out[1], out[0], 0.0]);
        for _ in 0..3 + (rng.next() * 4.0) as usize {
            let (u, v, w) = (rng.range(-0.6, 0.6), rng.range(-0.35, 0.35), rng.range(-0.05, 0.15));
            let p = [middle[0] + across[0] * u + out[0] * w, middle[1] + across[1] * u + out[1] * w, middle[2] + v];
            fit.push(Shape::sphere(p, rng.range(0.16, 0.32), ore, STONE, false).placed(Placement::Vein));
        }
    };
    for way in &ways {
        for i in (3..way.steps.len().saturating_sub(2)).step_by(5) {
            if rng.next() < 0.32 {
                let s = way.steps[i];
                let side = if rng.next() < 0.5 { 1.0 } else { -1.0 };
                let up = rng.range(-0.1, 0.25);
                vein(s.at, normalize([-s.along[1] * side, s.along[0] * side, up]), rng, &mut fit);
            }
        }
    }
    for c in &chambers {
        for _ in 0..2 + (rng.next() * 3.0) as usize {
            let a = rng.next() * TAU;
            vein(c.floor, [a.cos(), a.sin(), 0.0], rng, &mut fit);
        }
    }


    // In squares of PIECE meters, each shape in the one its middle is in
    let mut squares: BTreeMap<(i32, i32), (Vec<Shape>, Vec<Shape>)> = BTreeMap::new();
    let square = |s: &Shape| (((s.min[0] + s.max[0]) * 0.5 / PIECE).floor() as i32, ((s.min[1] + s.max[1]) * 0.5 / PIECE).floor() as i32);
    for s in carve {
        squares.entry(square(&s)).or_default().0.push(s);
    }
    for s in fit {
        squares.entry(square(&s)).or_default().1.push(s);
    }
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let pieces: Vec<Piece> = squares
        .into_values()
        .map(|(carve, fit)| {
            let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for s in carve.iter().chain(&fit) {
                b = [b[0].min(s.min[0]), b[1].min(s.min[1]), b[2].max(s.max[0]), b[3].max(s.max[1])];
            }
            bounds = [bounds[0].min(b[0]), bounds[1].min(b[1]), bounds[2].max(b[2]), bounds[3].max(b[3])];
            Piece { bounds: b, carve, fit }
        })
        .collect();
    System { ways, chambers, mouths, torches, lights, props, sites, camps, pieces, openings, bounds, seed: rng.0 }
}

/// A torch in an iron bracket on the wall of `hollows` out from a floor at `floor` going `out`,
/// level, within `most` meters, a torch's height over the floor: into `fit`, and its light, if
/// there's a wall there with room for its flame, as Terrain::cave_torches() puts them
fn wall_torch(hollows: &[Shape], floor: Vec3, out: Vec3, most: f32, fit: &mut Vec<Shape>) -> Option<Light> {
    let from = [floor[0], floor[1], floor[2] + 1.55];
    let wall = wall_out(hollows, from, out, most)?;
    if wall < 0.9 {
        return None;
    }
    let p = |d: f32, up: f32| [from[0] + out[0] * (wall - d), from[1] + out[1] * (wall - d), from[2] + up];
    let light = [p(0.75, 0.75), p(0.9, 0.55), p(1.0, 0.35)].into_iter().find(|&q| in_hollow(hollows, q))?;
    if !in_hollow(hollows, p(0.34, 0.7)) {
        return None;
    }
    fit.push(Shape::capsule(p(-0.3, 0.0), p(0.22, 0.0), 0.035, 0.035, DARK_STEEL, AIR, false).placed(Placement::Inside));
    fit.push(Shape::capsule(p(0.12, -0.12), p(0.32, 0.4), 0.05, 0.045, WOOD, BARK_DARK, false).placed(Placement::Inside));
    fit.push(Shape::ellipsoid(p(0.34, 0.55), [0.09, 0.09, 0.16], FLAME, AIR).placed(Placement::Inside));
    Some(Light { position: light, color: LONG_TORCH_LIGHT, reach: TORCH_REACH })
}

impl Terrain {
    /// The long cave systems reaching into this piece: what's cut out for each in the squares of
    /// it that reach in, all of them first, then what's in their hollows, so that's always in a
    /// hollow; and its torches, chests, camps and sites in the piece itself. None near a
    /// dragon's lair, which wins.
    pub(super) fn long_caves(&self, features: &mut Features, cache: &RiverCache) -> Vec<Object> {
        if !DUG.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let piece = [self.lo[0], self.lo[1], self.hi[0], self.hi[1]];
        let (mut carved, mut fitted) = (Vec::new(), Vec::new());
        for system in systems_near(&self.settings, piece, cache) {
            let b = system.bounds;
            let lairs = Terrain::around(&self.settings, [b[0], b[1]], [b[2], b[3]]).dragon_footprints();
            if lairs.iter().any(|f| overlaps(b, [f[0], f[1], f[2], f[3]], 4.0)) {
                continue;
            }
            for p in system.pieces.iter().filter(|p| overlaps(p.bounds, piece, 0.0)) {
                if !p.carve.is_empty() {
                    carved.push(Object::new(p.carve.clone(), system.seed));
                }
                if !p.fit.is_empty() {
                    fitted.push(Object::new(p.fit.clone(), system.seed ^ 0xf17));
                }
            }
            let own = |p: &[f32]| self.inside(p[0], p[1]);
            features.lights.extend(system.torches.iter().chain(&system.lights).filter(|l| own(&l.position)));
            features.props.extend(system.props.iter().filter(|p| own(&p.position)));
            features.sites.extend(system.sites.iter().filter(|s| own(&s.position)));
            features.cave_camps.extend(system.camps.iter().filter(|c| own(&c.fire)));
            for o in system.openings.iter().filter(|o| overlaps([o[0], o[1], o[2], o[3]], piece, 0.0)) {
                features.footprints.push([o[0], o[1], o[2], o[3], 0.0]);
                features.holes.push([o[0], o[1], o[2], o[3]]);
                features.recuts.push(*o);
            }
        }
        carved.extend(fitted);
        carved
    }
}

/// A long cave, for trying them out, all in meters: the floor at its first mouth and which way is
/// in there; a spot on the trunk's floor a few steps short of a torch on its wall, deep in, and
/// one a way on past it to look at; the floor of its great hall or biggest chamber and the way
/// back out of it, and how far out its floor goes; how long all its ways are together, how many
/// mouths and torches it has
#[derive(Clone, Debug)]
pub struct LongCave {
    pub mouth: [f32; 3],
    pub into: [f32; 2],
    pub inside: Option<([f32; 3], [f32; 3])>,
    pub hall: Option<([f32; 3], [f32; 2], f32)>,
    pub length: f32,
    pub mouths: usize,
    pub torches: usize,
}

impl System {
    fn summary(&self) -> LongCave {
        let trunk = &self.ways[0].steps;
        // A torch on the trunk's wall at least 60 m in, a little way back from it, looking on
        let inside = self
            .torches
            .iter()
            .filter(|l| l.color == LONG_TORCH_LIGHT)
            .filter_map(|l| trunk.iter().position(|s| (s.at[0] - l.position[0]).hypot(s.at[1] - l.position[1]) < 3.0 && (s.at[2] - l.position[2]).abs() < 4.0))
            .find(|&i| i >= 24 && i + 6 < trunk.len())
            .map(|i| (trunk[i - 3].at, trunk[i + 5].at));
        // The great hall, or failing that the widest chamber
        let great = |c: &&Chamber| matches!(c.keep, Keep::Lair | Keep::Hall);
        let hall = self.chambers.iter().max_by(|a, b| (great(a), a.wide).partial_cmp(&(great(b), b.wide)).unwrap_or(std::cmp::Ordering::Equal)).map(|c| (c.floor, c.back, c.wide));
        LongCave {
            mouth: self.mouths[0].0,
            into: self.mouths[0].1,
            inside,
            hall,
            length: self.length(),
            mouths: self.mouths.len(),
            torches: self.torches.iter().filter(|l| l.color == LONG_TORCH_LIGHT).count(),
        }
    }
}

/// The long cave whose first mouth is nearest `near`, within a couple of kilometers, for trying
/// them out
pub fn nearest_long_cave(settings: &TerrainSettings, near: [f32; 2], cache: &RiverCache) -> Option<LongCave> {
    let home = near.map(|v| (v / LONG_CAVE_CELL).floor() as i32);
    let mut best: Option<(f32, Arc<System>)> = None;
    for cy in home[1] - 3..=home[1] + 3 {
        for cx in home[0] - 3..=home[0] + 3 {
            if let Some(s) = system(settings, cx, cy, cache) {
                let m = s.mouths[0].0;
                let d = (m[0] - near[0]).hypot(m[1] - near[1]);
                if best.as_ref().is_none_or(|(b, _)| d < *b) {
                    best = Some((d, s));
                }
            }
        }
    }
    best.map(|(_, s)| s.summary())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEEDS: [u32; 3] = [1, 2, 77];

    fn settings(seed: u32) -> TerrainSettings {
        TerrainSettings { width_m: 64, height_m: 64, voxels_per_meter: 4, seed, grass_tufts: false }
    }

    /// The systems starting in the squares round the middle of the landscape, with rivers from
    /// `cache`, which is the landscape's own: rivers are kept by where they are, not by landscape
    fn systems(seed: u32, cache: &RiverCache) -> Vec<Arc<System>> {
        let s = settings(seed);
        (-2..2).flat_map(|cy| (-2..2).map(move |cx| (cx, cy))).filter_map(|(cx, cy)| system(&s, cx, cy, cache)).collect()
    }

    /// There's a long cave to find within a walk of where a game starts, in every landscape tried
    #[test]
    fn long_caves_turn_up_near_the_start() {
        for seed in SEEDS {
            let cache = RiverCache::default();
            let cave = nearest_long_cave(&settings(seed), FREE_ROAM_START, &cache).expect("a long cave");
            let d = (cave.mouth[0] - FREE_ROAM_START[0]).hypot(cave.mouth[1] - FREE_ROAM_START[1]);
            println!("seed {seed}: the nearest long cave's mouth {d:.0} m from the start, {:.0} m long, {} mouths, {} torches", cave.length, cave.mouths, cave.torches);
            assert!(d < 900.0, "seed {seed}: the nearest long cave is {d} m off");
        }
    }

    /// They run on a long way: the trunk at least 300 m along, all of it together hundreds of
    /// meters, reaching far from its mouth, with branches and chambers; and some have more than
    /// one way out
    #[test]
    fn long_caves_are_long_with_branches_and_chambers() {
        let (mut count, mut branched, mut more_mouths, mut total, mut chambers, mut reach) = (0, 0, 0, 0.0, 0, 0.0);
        for seed in SEEDS {
            for s in systems(seed, &RiverCache::default()) {
                count += 1;
                let trunk = &s.ways[0].steps;
                let length = s.length();
                total += length;
                assert!(trunk.len() >= LEAST_TRUNK && length >= 300.0, "seed {seed}: only {length} m long");
                let m = trunk[0].at;
                let far = trunk.iter().map(|q| (q.at[0] - m[0]).hypot(q.at[1] - m[1])).fold(0.0, f32::max);
                assert!(far > 80.0, "seed {seed}: it reaches only {far} m from its mouth");
                reach += far;
                chambers += s.chambers.len();
                branched += (s.ways.len() > 1) as usize;
                more_mouths += (s.mouths.len() > 1) as usize;
            }
        }
        println!("{count} long caves, {:.0} m long on average, {branched} with branches, {more_mouths} with more than one mouth, {chambers} chambers, reaching {:.0} m from their mouths on average", total / count as f32, reach / count as f32);
        assert!(count >= 6, "only {count} long caves");
        assert!(reach / count as f32 > 150.0, "on average they reach only {} m from their mouths", reach / count as f32);
        assert!(chambers * 2 >= count * 5, "{chambers} chambers in {count} long caves");
        assert!(branched * 10 >= count * 8 && more_mouths >= 2, "{branched} branched, {more_mouths} with more mouths, of {count}");
    }

    /// Every way's joined to the rest, its floor never steeper than walkable from one step to the
    /// next, never under the world, and with rock over it but at its mouths; and walking along the
    /// middle of each, a step at a time, there's room to stand and no rise or drop of the floor
    /// higher than the player steps
    #[test]
    fn long_caves_are_connected_and_walkable() {
        let mut walked = 0.0;
        for seed in SEEDS {
            let s = settings(seed);
            for system in systems(seed, &RiverCache::default()) {
                let hollows: Vec<&Shape> = system.pieces.iter().flat_map(|p| &p.carve).collect();
                for (w, way) in system.ways.iter().enumerate() {
                    match way.from {
                        Some((parent, k)) => {
                            assert!(parent < w, "a way off one that comes after it");
                            let fork = system.ways[parent].steps[k].at;
                            assert!(sub(way.steps[0].at, fork).iter().all(|v| v.abs() < 1e-3), "a branch that doesn't start on its way");
                        }
                        None => assert!(w == 0 && way.mouth_first, "a way joined to nothing"),
                    }
                    for pair in way.steps.windows(2) {
                        let run = (pair[1].at[0] - pair[0].at[0]).hypot(pair[1].at[1] - pair[0].at[1]);
                        let rise = (pair[1].at[2] - pair[0].at[2]).abs();
                        assert!(rise <= WALKABLE * run + 1e-3, "seed {seed}: a slope of {} on way {w}", rise / run);
                        assert!(pair[1].at[2] >= LOWEST_FLOOR - 1e-3);
                    }
                    // Along its middle, the floor found where the hollows end going down
                    let near: Vec<Shape> = hollows.iter().filter(|h| way.steps.iter().any(|q| !h.clear_of(q.at, 4.0))).map(|h| **h).collect();
                    let open = |p: Vec3| near.iter().any(|h| !h.clear_of(p, 0.0) && h.holds(p, h.depth(p, 1.0 / 16.0)));
                    let mut last: Option<f32> = None;
                    for pair in way.steps.windows(2) {
                        for k in 0..10 {
                            let p = lerp3(pair[0].at, pair[1].at, k as f32 / 10.0);
                            // Out on the land past a mouth there's nothing cut to find
                            if height_at(&s, p[0], p[1]) < p[2] + 2.2 {
                                last = None;
                                continue;
                            }
                            let mut z = p[2] + 1.0;
                            assert!(open([p[0], p[1], z]), "seed {seed}: way {w} shut at {p:?}");
                            while open([p[0], p[1], z - 1.0 / 16.0]) && z > p[2] - 2.0 {
                                z -= 1.0 / 16.0;
                            }
                            assert!(open([p[0], p[1], z + 1.8]), "seed {seed}: no room to stand at {p:?} on way {w}");
                            if let Some(l) = last {
                                assert!((z - l).abs() <= 0.55, "seed {seed}: a step of {} m at {p:?} on way {w}", z - l);
                            }
                            last = Some(z);
                            walked += STEP / 10.0;
                        }
                    }
                }
            }
        }
        println!("{walked:.0} m walked through long caves");
        assert!(walked > 2000.0);
    }

    /// Torches light them: one just inside every mouth, then pools of light along the ways, about
    /// twenty meters apart, with darker stretches between; each in the air of the cave, its wall
    /// close by
    #[test]
    fn long_caves_have_torches_on_their_walls() {
        let (mut lit, mut dark_stretches) = (0, 0);
        for seed in SEEDS {
            for system in systems(seed, &RiverCache::default()) {
                let hollows: Vec<Shape> = system.pieces.iter().flat_map(|p| p.carve.iter().copied()).collect();
                let walls: Vec<&Light> = system.torches.iter().filter(|l| in_hollow(&hollows, l.position)).collect();
                for t in &walls {
                    // From the torch itself, under its light
                    let at = [t.position[0], t.position[1], t.position[2] - 0.6];
                    let wall = (0..16).filter_map(|k| wall_out(&hollows, at, [(k as f32 * 0.39).cos(), (k as f32 * 0.39).sin(), 0.0], 3.0)).fold(f32::MAX, f32::min);
                    assert!(wall < 2.0, "a torch {wall} m from any wall");
                }
                lit += walls.len();
                // Near each mouth
                for (m, _) in &system.mouths {
                    assert!(system.torches.iter().any(|l| (0..3).map(|k| (l.position[k] - m[k]).powi(2)).sum::<f32>().sqrt() < 14.0), "seed {seed}: no torch by the mouth at {m:?}");
                }
                // Along the trunk, about one every twenty to thirty meters, with gaps between
                let trunk = &system.ways[0].steps;
                let along: Vec<usize> = trunk.iter().enumerate().filter(|(_, s)| walls.iter().any(|l| (s.at[0] - l.position[0]).hypot(s.at[1] - l.position[1]) < 3.5 && (s.at[2] - l.position[2]).abs() < 4.0)).map(|(i, _)| i).collect();
                let length = trunk.len() as f32 * STEP;
                let per = length / along.len().max(1) as f32;
                assert!((12.0..60.0).contains(&per), "seed {seed}: a torch every {per} m along the trunk");
                dark_stretches += along.windows(2).filter(|p| (p[1] - p[0]) as f32 * STEP > 35.0).count();
            }
        }
        println!("{lit} torches on the walls of long caves, {dark_stretches} dark stretches over 35 m");
        assert!(lit > 100 && dark_stretches > 5);
    }

    /// Built into voxels, a long cave's way in is open, its torches' flames burn in the air, and
    /// there's ore in its walls but none in its hollows
    #[test]
    fn long_caves_are_built_with_flames_and_ore_in_their_walls() {
        let s = TerrainSettings { width_m: 64, height_m: 64, voxels_per_meter: 4, seed: 1, grass_tufts: false };
        let cache = RiverCache::default();
        let cave = nearest_long_cave(&s, FREE_ROAM_START, &cache).expect("a long cave");
        let (mut flames, mut ore, mut ore_in_air) = (0, 0, 0);
        // Round its mouth, and round the first torch deep in
        let spots: Vec<[f32; 3]> = std::iter::once(cave.mouth).chain(cave.inside.map(|(a, _)| a)).collect();
        for at in spots {
            let vpm = 4.0;
            let corner = [((at[0] - 32.0) * vpm) as i64, ((at[1] - 32.0) * vpm) as i64];
            let (_, world) = generate_area(&s, corner, [256, 256], &cache);
            // The long caves' own hollows: others, as castles' rooms, may be filled again
            let area = [at[0] - 34.0, at[1] - 34.0, at[0] + 34.0, at[1] + 34.0];
            let systems = systems_near(&s, area, &cache);
            let hollows: Vec<&Shape> = systems.iter().flat_map(|s| s.pieces.iter().flat_map(|p| &p.carve)).collect();
            for z in 0..world.size[2] as i64 {
                for y in 0..256 {
                    for x in 0..256 {
                        match world.material_at(x, y, z) {
                            FLAME => flames += 1,
                            IRON_ORE | COPPER_ORE => {
                                ore += 1;
                                let p = [(corner[0] + x) as f32 / vpm + 0.125, (corner[1] + y) as f32 / vpm + 0.125, z as f32 / vpm + 0.125];
                                if hollows.iter().any(|h| !h.clear_of(p, 0.0) && h.holds(p, h.depth(p, 1.0 / vpm))) {
                                    ore_in_air += 1;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            // Standing just inside the mouth there's room
            let m = cave.mouth;
            let inside = [m[0] + cave.into[0] * 3.0, m[1] + cave.into[1] * 3.0, m[2] + 1.2];
            let v = [((inside[0] * vpm) as i64 - corner[0]), ((inside[1] * vpm) as i64 - corner[1]), (inside[2] * vpm) as i64];
            if (0..256).contains(&v[0]) && (0..256).contains(&v[1]) {
                assert!(is_passable(world.material_at(v[0], v[1], v[2])), "the way in is shut at {inside:?}");
            }
        }
        println!("{flames} flame voxels, {ore} ore voxels, {ore_in_air} of them in the hollows");
        assert!(flames > 0 && ore > 0 && ore_in_air == 0);
    }

    /// How long the world takes to build round the long cave nearest the start, 224 m across at
    /// 16 voxels a meter as the game has it, with the long caves and without, and how many bricks:
    /// `cargo test --release long_cave_takes -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn long_cave_takes() {
        let s = TerrainSettings { width_m: 224, height_m: 64, voxels_per_meter: 16, seed: 1, grass_tufts: true };
        let cache = RiverCache::default();
        leave_cores(2);
        let cave = nearest_long_cave(&s, FREE_ROAM_START, &cache).expect("a long cave");
        let middle = cave.inside.map_or(cave.mouth, |(a, _)| a);
        let origin = [0, 1].map(|i| ((middle[i] - 112.0) * 16.0) as i64);
        for (k, on) in [true, false, true, false, true, false].into_iter().enumerate() {
            dig_long_caves(on);
            let start = std::time::Instant::now();
            let (_, world) = generate_area(&s, [origin[0] + k as i64 * 16, origin[1]], [3584, 3584], &cache);
            println!("long caves {}: {:.0} ms, {} bricks", if on { "on" } else { "off" }, start.elapsed().as_secs_f64() * 1000.0, world.brick_count());
        }
        dig_long_caves(true);
    }

    /// A map of the long cave nearest the start, from over it: the land shaded by height, the sea
    /// blue, the ways coloured by how deep they are, chambers ringed, torches orange and mouths
    /// green. `LONG_CAVE_MAP=dir cargo test --release long_cave_map -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn long_cave_map() {
        let s = TerrainSettings { width_m: 64, height_m: 64, voxels_per_meter: 4, seed: 1, grass_tufts: false };
        let cache = RiverCache::default();
        let near = std::env::var("LONG_CAVE_NEAR").ok().and_then(|v| v.split_once(',').and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?]))).unwrap_or(FREE_ROAM_START);
        let home = near.map(|v: f32| (v / LONG_CAVE_CELL).floor() as i32);
        let system = (-3..=3)
            .flat_map(|dy| (-3..=3).map(move |dx| (home[0] + dx, home[1] + dy)))
            .filter_map(|(cx, cy)| system(&s, cx, cy, &cache))
            .min_by(|a, b| {
                let d = |s: &Arc<System>| (s.mouths[0].0[0] - near[0]).hypot(s.mouths[0].0[1] - near[1]);
                d(a).total_cmp(&d(b))
            })
            .expect("a long cave");
        let b = grown(system.bounds, 20.0);
        let scale = 2.0;
        let (w, h) = (((b[2] - b[0]) * scale) as u32, ((b[3] - b[1]) * scale) as u32);
        let sea = sea_level_m(&s);
        let to = |p: [f32; 2]| (((p[0] - b[0]) * scale) as i32, (h as f32 - 1.0 - (p[1] - b[1]) * scale) as i32);
        let mut image = image::RgbImage::from_fn(w, h, |x, y| {
            let (mx, my) = (b[0] + x as f32 / scale, b[1] + (h - 1 - y) as f32 / scale);
            let g = height_at(&s, mx, my);
            if g < sea {
                image::Rgb([40, 70, 120])
            } else {
                let v = (60.0 + (g - sea) * 4.0).clamp(0.0, 230.0) as u8;
                image::Rgb([v, v, (v as f32 * 0.9) as u8])
            }
        });
        let mut dot = |p: [f32; 2], r: i32, c: [u8; 3]| {
            let (cx, cy) = to(p);
            for dy in -r..=r {
                for dx in -r..=r {
                    let (x, y) = (cx + dx, cy + dy);
                    if dx * dx + dy * dy <= r * r && x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                        image.put_pixel(x as u32, y as u32, image::Rgb(c));
                    }
                }
            }
        };
        for way in &system.ways {
            for q in &way.steps {
                let deep = ((height_at(&s, q.at[0], q.at[1]) - q.at[2]) / 25.0).clamp(0.0, 1.0);
                dot([q.at[0], q.at[1]], (q.radius * scale * 0.8) as i32, [(200.0 - 150.0 * deep) as u8, (60.0 + 40.0 * deep) as u8, (90.0 + 140.0 * deep) as u8]);
            }
        }
        for c in &system.chambers {
            dot([c.floor[0], c.floor[1]], (c.wide * scale) as i32, [150, 90, 200]);
        }
        for l in &system.torches {
            dot([l.position[0], l.position[1]], 3, [255, 160, 40]);
        }
        for (m, _) in &system.mouths {
            dot([m[0], m[1]], 6, [60, 220, 80]);
        }
        let dir = std::env::var("LONG_CAVE_MAP").map_or(std::env::temp_dir(), std::path::PathBuf::from);
        let path = dir.join("long_cave_map.png");
        image.save(&path).unwrap();
        println!("{:.0} m of ways, {} mouths, {} chambers, {} torches; map in {}", system.length(), system.mouths.len(), system.chambers.len(), system.torches.len(), path.display());
    }
}
