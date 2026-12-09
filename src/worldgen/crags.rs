//! Rock shaped in three dimensions where the land is steep. The ground's height is one number a
//! column, so on its own a cliff is a wall of steps; here bare rock on steep land is pushed in and
//! out sideways by noise in three dimensions, so cliffs, crags and the rocky sides of hills bulge
//! out in rounded masses, overhang and are cut back under, broken up rather than in bands. And
//! boulders lie about on rocky slopes.
//!
//! Only bare rock moves, and only where it's steep: grass, sand, snow, roads, rivers, the water's
//! edge and whatever's built are left as they were, so everything standing on the land or reading
//! its height stands where it did. Everything here goes by where it is in the whole landscape, so
//! the world is the same built in one go or a strip at a time.

use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether rock is shaped at all, `--set crags=off` leaving it as the height of the ground has it,
/// for comparing
static CRAGS: AtomicBool = AtomicBool::new(true);

pub fn carve_crags(on: bool) {
    CRAGS.store(on, Ordering::Relaxed);
}

/// Whether rock is shaped, and its layers laid as go with that, see Terrain::rock()
pub(super) fn carved() -> bool {
    CRAGS.load(Ordering::Relaxed)
}

/// The rock's pushed sideways by up to SWELL meters in swellings and hollows about SWELL_SIZE
/// across, with knobs and ledges KNOB meters out and KNOB_SIZE across over them, and its tops bumped
/// up and down by BUMP meters about BUMP_SIZE across
const SWELL: f32 = 1.5;
const SWELL_SIZE: f32 = 3.2;
const KNOB: f32 = 0.45;
const KNOB_SIZE: f32 = 0.9;
const BUMP: f32 = 0.2;
const BUMP_SIZE: f32 = 0.6;
/// The swellings are this much wider than they're high, so they lie a little like ledges
const SWELL_FLAT: f32 = 1.3;
/// How far the rock can reach for the height of the ground elsewhere, in meters
pub(super) const REACH: f32 = SWELL + KNOB;
/// How steep the ground is, in voxels up a voxel across, where the rock starts to be shaped, and
/// where it's shaped all it can be
const STEEP: (f32, f32) = (1.3, 2.2);
/// Gentler rocky hillsides, from about as steep as this, where the rock's shaped too, up to HILL_ROCK
/// of all it can be; and from as steep as OUTCROPS, rock standing up out of the grass in outcrops,
/// in patches about OUTCROP_SIZE meters across. There the rock only ever swells up out of the
/// ground, never cut back under it, so that where bare rock and grass lie mixed, as they do on
/// slopes like these, the one isn't cut down in slits between columns of the other.
const HILLS: (f32, f32) = (1.0, 1.45);
const OUTCROPS: (f32, f32) = (0.7, 0.95);
const HILL_ROCK: f32 = 0.8;
const OUTCROP_SIZE: f32 = 11.0;
/// How many fewer outcrops there are in the jungle, whose trees already take the most bricks of any
/// land, see memory.rs
const JUNGLE_FEWER: f32 = 0.75;
/// And lumps of rock swelling up out of it, up to LUMP meters high, about LUMP_SIZE across
const LUMP: f32 = 1.0;
const LUMP_SIZE: f32 = 2.8;
/// Where the top of shaped rock is about this flat, in voxels up a voxel across, it's a ledge or a
/// top, and moss, grass and earth gather on it, see Terrain::ledge()
pub(super) const LEDGE: f32 = 0.75;
/// How far round the steeps the land's shaped too, in meters, fading out
const SPREAD: f32 = 1.5;
/// Nothing's changed lower than this many meters above any water within REACH, so no hollow is
/// cut under the water's level beside it, nor rock pushed out into it
const ABOVE_WATER: f32 = 0.75;
/// How far round a building, or anything else that's cut into the ground, rock is left alone
const KEEP_CLEAR: f32 = 1.5;
/// The relief's grid is this many meters apart
const SPACING: f32 = 0.25;

/// The ground round a piece of the landscape on a grid SPACING meters apart, a little past the
/// piece, for shaping its rock: how high it is, how much its rock is shaped, and how low it may be
/// changed. Read bilinearly between the points of the grid, so a cliff's steps come out smooth.
pub(super) struct Relief {
    on: bool,
    /// Voxels apart
    step: i64,
    /// The first point, in steps from the corner of the whole landscape
    first: [i64; 2],
    size: [usize; 2],
    /// In voxels
    ground: Vec<f32>,
    /// 0 to 1
    rocky: Vec<f32>,
    /// How much the rock's shaped on gentler hillsides, only ever swelling up, 0 to 1, see HILLS
    gentle: Vec<f32>,
    /// In voxels, see ABOVE_WATER
    floor: Vec<f32>,
    vpm: f32,
    seed: u32,
}

/// How much bare rock a voxel column's shaped, how high its shaped ground is under it without, and
/// how low it's left alone, see Relief::column()
#[derive(Clone, Copy, Default)]
pub(super) struct Crag {
    pub rocky: f32,
    /// How much of that is for being steep, rather than on a gentler hillside, see HILLS
    pub steep: f32,
    pub floor: f32,
    /// Below the top of the ground, it's only changed under this height
    pub lip: f32,
}

impl Relief {
    pub(super) fn new(terrain: &Terrain, heights: &Heights) -> Self {
        let vpm = heights.voxels_per_meter;
        let settings = &terrain.settings;
        let step = (SPACING * vpm).round().max(1.0) as i64;
        let none = Relief { on: false, step, first: [0; 2], size: [0; 2], ground: Vec::new(), rocky: Vec::new(), gentle: Vec::new(), floor: Vec::new(), vpm, seed: settings.seed };
        // Nothing's shaped on the floating islands of the sky isles, whose undersides are shaped
        // already
        if !carved() || land_of(settings.seed) == Land::Sky {
            return none;
        }
        let reach = ((REACH * vpm) as usize).div_ceil(step as usize);
        let margin = (reach + ((SPREAD * vpm) as usize).div_ceil(step as usize)) as i64 + 4;
        let first = [0, 1].map(|i| heights.origin[i].div_euclid(step) - margin);
        let size = [0, 1].map(|i| heights.size[i].div_ceil(step as usize) + 2 * margin as usize + 2);
        let [sx, sy] = size;
        let sea = sea_level_m(settings) * vpm;

        // The ground and the water at each point, and whether it's to be left alone: a river, a
        // road, the Drowned Ring
        let mut ground = vec![0.0f32; sx * sy];
        let mut water = vec![sea; sx * sy];
        let mut keep = vec![false; sx * sy];
        let rows = sy.div_ceil(threads()).max(1);
        thread::scope(|s| {
            for (band, ((ground, water), keep)) in ground.chunks_mut(rows * sx).zip(water.chunks_mut(rows * sx)).zip(keep.chunks_mut(rows * sx)).enumerate() {
                s.spawn(move || {
                    give_way();
                    for i in 0..ground.len() {
                        let j = band * rows * sx + i;
                        let (gx, gy) = ((first[0] + (j % sx) as i64) * step, (first[1] + (j / sx) as i64) * step);
                        let (g, r) = heights.at(gx, gy);
                        ground[i] = g * vpm;
                        if r.is_finite() {
                            water[i] = (r * vpm).max(sea);
                        }
                        let (xm, ym) = (gx as f32 / vpm, gy as f32 / vpm);
                        keep[i] = r.is_finite()
                            || heights.road_at(gx, gy).is_some()
                            || terrain.arena.is_some_and(|a| a.ground_material(settings.seed, xm, ym).is_some());
                    }
                });
            }
        });
        // Round buildings, and wherever the ground's built over or cut away
        let point = |m: f32, axis: usize| ((m * vpm / step as f32).floor() as i64 - first[axis]).clamp(0, size[axis] as i64) as usize;
        let rects = terrain.features.footprints.iter().map(|f| [f[0], f[1], f[2], f[3]]).chain(terrain.features.holes.iter().copied());
        for r in rects {
            let (x0, x1) = (point(r[0] - KEEP_CLEAR, 0), point(r[2] + KEEP_CLEAR, 0) + 1);
            for y in point(r[1] - KEEP_CLEAR, 1)..(point(r[3] + KEEP_CLEAR, 1) + 1).min(sy) {
                keep[y * sx + x0..y * sx + x1.min(sx)].fill(true);
            }
        }

        // How steep it is at each point, over a few points either way, so lone steps don't count,
        // and none at all next to what's left alone, so not a column of that is changed. Gentler
        // rocky hillsides are shaped too, and others have outcrops of rock in patches, see HILLS.
        let at = |x: usize, y: usize| ground[x.min(sx - 1) + y.min(sy - 1) * sx];
        let mut steep = vec![0.0f32; sx * sy];
        let mut gentle = vec![0.0f32; sx * sy];
        let outcrops = |x: usize, y: usize| {
            let (xm, ym) = (((first[0] + x as i64) * step) as f32 / vpm, ((first[1] + y as i64) * step) as f32 / vpm);
            let patch = smoothstep(0.08, 0.38, fbm(xm / OUTCROP_SIZE, ym / OUTCROP_SIZE, 2, settings.seed ^ 0x0c7c_0001));
            // Fewer in the jungle, whose trees take the most room of all the lands already
            if patch > 0.0 { patch * (1.0 - JUNGLE_FEWER * climate(settings, xm, ym).jungle) } else { 0.0 }
        };
        for y in 2..sy - 2 {
            for x in 2..sx - 2 {
                let across = (at(x + 2, y) - at(x - 2, y)).abs().max((at(x, y + 2) - at(x, y - 2)).abs()) / (4 * step) as f32;
                let hill = smoothstep(OUTCROPS.0, OUTCROPS.1, across);
                let outcrop = if hill > 0.0 { hill * outcrops(x, y) } else { 0.0 };
                gentle[x + y * sx] = HILL_ROCK * smoothstep(HILLS.0, HILLS.1, across).max(outcrop);
                steep[x + y * sx] = smoothstep(STEEP.0, STEEP.1, across);
            }
        }
        // Spread out round the steeps, fading, so the land at a cliff's foot and along its lip is
        // shaped with it and the rock can stand out over the one and be cut back under the other
        let spread = ((SPREAD * vpm) as usize).div_ceil(step as usize);
        let mut rocky = vec![0.0f32; sx * sy];
        for y in 0..sy {
            for x in 0..sx {
                let s = steep[x + y * sx];
                if s <= 0.0 {
                    continue;
                }
                for v in y.saturating_sub(spread)..(y + spread + 1).min(sy) {
                    for u in x.saturating_sub(spread)..(x + spread + 1).min(sx) {
                        let d = ((u as f32 - x as f32).powi(2) + (v as f32 - y as f32).powi(2)).sqrt() / spread as f32;
                        let r = &mut rocky[u + v * sx];
                        *r = r.max(s * smoothstep(1.0, 0.5, d));
                    }
                }
            }
        }
        // And none at all next to what's left alone, so not a column of that is changed
        for y in 0..sy {
            for x in 0..sx {
                if (y.saturating_sub(1)..(y + 2).min(sy)).any(|y| (x.saturating_sub(1)..(x + 2).min(sx)).any(|x| keep[x + y * sx])) {
                    rocky[x + y * sx] = 0.0;
                    gentle[x + y * sx] = 0.0;
                }
            }
        }
        // The highest water within reach of each point, rows then columns
        let mut floor = water.clone();
        let mut line = vec![0.0f32; sx.max(sy)];
        for y in 0..sy {
            for x in 0..sx {
                line[x] = (x.saturating_sub(reach)..(x + reach + 1).min(sx)).map(|k| water[k + y * sx]).fold(f32::MIN, f32::max);
            }
            floor[y * sx..(y + 1) * sx].copy_from_slice(&line[..sx]);
        }
        for x in 0..sx {
            for y in 0..sy {
                line[y] = (y.saturating_sub(reach)..(y + reach + 1).min(sy)).map(|k| floor[x + k * sx]).fold(f32::MIN, f32::max);
            }
            for y in 0..sy {
                floor[x + y * sx] = line[y] + ABOVE_WATER * vpm;
            }
        }
        Relief { on: true, step, first, size, ground, rocky, gentle, floor, vpm, seed: settings.seed }
    }

    /// Where `x`, `y` in voxels of the whole landscape is between the points of the grid: the one
    /// before it each way, and how far on to the next
    fn cell(&self, x: f32, y: f32) -> (usize, f32, f32) {
        let s = self.step as f32;
        let fx = (x / s - self.first[0] as f32).clamp(0.0, (self.size[0] - 2) as f32 + 0.999);
        let fy = (y / s - self.first[1] as f32).clamp(0.0, (self.size[1] - 2) as f32 + 0.999);
        let (ix, iy) = (fx as usize, fy as usize);
        (ix + iy * self.size[0], fx - ix as f32, fy - iy as f32)
    }

    fn bilinear(&self, values: &[f32], x: f32, y: f32) -> f32 {
        let (i, tx, ty) = self.cell(x, y);
        let w = self.size[0];
        let lower = values[i] + (values[i + 1] - values[i]) * tx;
        let upper = values[i + w] + (values[i + w + 1] - values[i + w]) * tx;
        lower + (upper - lower) * ty
    }

    /// The shaped ground's height in voxels at `x`, `y` in voxels of the whole landscape
    pub(super) fn ground_at(&self, x: f32, y: f32) -> f32 {
        self.bilinear(&self.ground, x, y)
    }

    /// How the voxel column `column` is shaped: not at all unless its top is bare rock
    pub(super) fn column(&self, column: &Column) -> Crag {
        // Not under water, nor what's built or paved, nor the floating islands
        if !self.on || column.built || column.paved || column.water_top > column.height || column.under > 0 {
            return Crag::default();
        }
        let (x, y) = (column.x as f32 + 0.5, column.y as f32 + 0.5);
        let bare = matches!(column.top, STONE | ROCK);
        let steep = self.bilinear(&self.rocky, x, y);
        let rocky = steep.max(self.bilinear(&self.gentle, x, y));
        if rocky < 0.01 {
            return Crag::default();
        }
        // Where the top of the ground isn't bare rock, like the grass along a cliff's lip or at its
        // foot, the ground's left as it is, to walk on and for what grows there: rock only stands
        // up out of it. Cutting back under it left curtains of it hanging on slopes. Nor is it cut
        // back away from the steeps, see HILLS.
        let lip = if bare && steep >= 0.01 { f32::MAX } else { f32::MIN };
        Crag { rocky, steep, floor: self.bilinear(&self.floor, x, y), lip }
    }

    /// For the 8 by 8 voxel columns from `lo` in voxels of the whole landscape, if any of them could
    /// be shaped, the lowest and the highest its rock can reach, in voxels
    pub(super) fn bounds(&self, lo: [i64; 2]) -> Option<(f32, f32)> {
        if !self.on {
            return None;
        }
        let point = |v: i64, axis: usize| (v.div_euclid(self.step) - self.first[axis]).clamp(0, self.size[axis] as i64 - 1) as usize;
        let w = self.size[0];
        let near = (point(lo[1], 1)..=point(lo[1] + 8, 1) + 1).any(|y| {
            (point(lo[0], 0)..=point(lo[0] + 8, 0) + 1).any(|x| {
                let i = x.min(w - 1) + y.min(self.size[1] - 1) * w;
                self.rocky[i] > 0.0 || self.gentle[i] > 0.0
            })
        });
        if !near {
            return None;
        }
        let reach = (REACH * self.vpm) as i64 + self.step;
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for y in point(lo[1] - reach, 1)..=point(lo[1] + 8 + reach, 1) {
            for x in point(lo[0] - reach, 0)..=point(lo[0] + 8 + reach, 0) {
                let g = self.ground[x + y * w];
                low = low.min(g);
                high = high.max(g);
            }
        }
        let bump = BUMP * self.vpm + 1.0;
        Some((low - bump, high + bump + LUMP * self.vpm))
    }

    /// How far the rock's pushed at the corners of the brick from `lo` in voxels of the whole
    /// landscape, and half way between: the noise is slow enough to be read between them, see
    /// Warp::at()
    pub(super) fn warp(&self, lo: [i64; 3]) -> Warp {
        let mut at = [[0.0f32; 3]; 27];
        let v = self.vpm;
        let s = self.seed;
        for k in 0..27 {
            let o = [k % 3, k / 3 % 3, k / 9].map(|i| (i * 4) as f32);
            let p = [0, 1, 2].map(|i| (lo[i] as f32 + o[i]) / v);
            let swell = |seed: u32| noise3(p[0] / SWELL_SIZE, p[1] / SWELL_SIZE, p[2] * SWELL_FLAT / SWELL_SIZE, seed);
            let knob = |seed: u32| noise3(p[0] / KNOB_SIZE, p[1] / KNOB_SIZE, p[2] / KNOB_SIZE, seed);
            // Lumps only ever swell up, so the land's never cut down under where it was by them
            let lump = ((noise3(p[0] / LUMP_SIZE, p[1] / LUMP_SIZE, p[2] / LUMP_SIZE, s ^ 0xc4a6_0006) - 0.2) / 0.8).max(0.0);
            at[k] = [
                (SWELL * swell(s ^ 0xc4a6_0001) + KNOB * knob(s ^ 0xc4a6_0002)) * v,
                (SWELL * swell(s ^ 0xc4a6_0003) + KNOB * knob(s ^ 0xc4a6_0004)) * v,
                (BUMP * noise3(p[0] / BUMP_SIZE, p[1] / BUMP_SIZE, p[2] / BUMP_SIZE, s ^ 0xc4a6_0005) + LUMP * lump) * v,
            ];
        }
        Warp { at }
    }
}

/// How far the rock's pushed, along x and y and up, in voxels, through a brick, see Relief::warp()
pub(super) struct Warp {
    at: [[f32; 3]; 27],
}

impl Warp {
    /// At voxel `l` of the brick, read between the 27 points it's worked out at; up to 8, the first
    /// of the next brick
    pub(super) fn at(&self, l: [usize; 3]) -> [f32; 3] {
        let c = l.map(|v| (v / 4).min(1));
        let t = [0, 1, 2].map(|i| (l[i] - c[i] * 4) as f32 / 4.0);
        let mut out = [0.0; 3];
        for corner in 0..8 {
            let d = [corner & 1, corner >> 1 & 1, corner >> 2];
            let w: f32 = (0..3).map(|i| if d[i] == 1 { t[i] } else { 1.0 - t[i] }).product();
            let k = (c[0] + d[0]) + (c[1] + d[1]) * 3 + (c[2] + d[2]) * 9;
            for i in 0..3 {
                out[i] += self.at[k][i] * w;
            }
        }
        out
    }
}

/// Bare rock pushed about as the relief says: whether the voxel `z` up in `column`, voxel `l` of
/// its brick, is rock, and how high the rock's top is over it if so, in voxels. None leaves the
/// voxel as the column has it.
pub(super) fn shaped(relief: &Relief, warp: &Warp, column: &Column, crag: Crag, l: [usize; 3], z: i32) -> Option<Option<i32>> {
    if crag.rocky <= 0.0 || (z as f32) <= crag.floor {
        return None;
    }
    let [wx, wy, bump] = warp.at(l);
    let r = crag.rocky;
    let (x, y) = (column.x as f32 + 0.5, column.y as f32 + 0.5);
    let pushed = relief.ground_at(x + wx * r, y + wy * r);
    let top = column.height as f32 + (pushed - column.height as f32) * r + bump * r;
    if z <= column.height && z as f32 >= crag.lip {
        return None;
    }
    Some(((z as f32) <= top).then_some(top.floor() as i32))
}

/// How steep the top of the shaped rock is over voxel `l` of its brick in `column`, in voxels up a
/// voxel across, worked out as shaped() works out how high it is, for telling the tops of ledges,
/// knolls and crags from the faces of the rock, see LEDGE
pub(super) fn steepness(relief: &Relief, warp: &Warp, column: &Column, crag: Crag, l: [usize; 3]) -> f32 {
    let r = crag.rocky;
    let (x, y) = (column.x as f32 + 0.5, column.y as f32 + 0.5);
    // A voxel on each way, which the warp of the brick still reaches, as it's worked out to its far
    // side, see Warp::at()
    let top = |dx: usize, dy: usize| {
        let [wx, wy, bump] = warp.at([l[0] + dx, l[1] + dy, l[2]]);
        let (x, y) = (x + dx as f32, y + dy as f32);
        let g = relief.ground_at(x, y);
        g + (relief.ground_at(x + wx * r, y + wy * r) - g) * r + bump * r
    };
    let here = top(0, 0);
    (top(1, 0) - here).abs().max((top(0, 1) - here).abs())
}

/// Ravines' walls are pushed about this much less than the steeps of the land, and not at all up to
/// CANYON_CLEAR meters over their floors, fully from CANYON_FULL up, so the way along the bottom and
/// down into them stays as it was
const CANYON: f32 = 0.8;
const CANYON_CLEAR: f32 = 2.2;
const CANYON_FULL: f32 = 4.5;
/// And at most this much of the cut's half width, see crag_point()
const CANYON_ROOM: f32 = 0.3;

/// Where `p`, voxel `l` of its brick, is looked for in `shape`, a ravine's cut pushed about by
/// `warp`, see Shape::cragged()
pub(super) fn crag_point(shape: &Shape, p: Vec3, warp: &Warp, l: [usize; 3], vpm: f32) -> Vec3 {
    let lift = smoothstep(shape.floor + CANYON_CLEAR, shape.floor + CANYON_FULL, p[2]);
    if lift <= 0.0 {
        return p;
    }
    let [wx, wy, _] = warp.at(l);
    // No further out than a fraction of the cut's own half width, so a narrow ravine isn't nearly
    // shut over its floor, which then had too little of the sky's light down there
    let room = shape.flat.as_ref().map_or(1.0, |(_, half)| (CANYON_ROOM * half[1] / (CANYON * REACH)).min(1.0));
    let k = lift * CANYON * room / vpm;
    [p[0] + wx * k, p[1] + wy * k, p[2]]
}

impl Shape {
    /// Its walls standing out into it in rounded masses above head height, as the steeps of the
    /// land do, for what's cut out of the ground floored, as ravines are. Only ever out into it, so
    /// none of it is cut deeper into the rock than it was, and the rock round it needn't be looked
    /// at any further out, nor kept voxel by voxel.
    pub(super) fn cragged(mut self) -> Self {
        if carved() {
            self.pattern = Pattern::Crag;
        }
        self
    }
}

impl Terrain {
    /// Boulders lying about on a rocky slope round `x`, `y`: one to three lumps of rock sunk into it,
    /// bare but for a little moss on top
    pub(super) fn boulders(&self, x: f32, y: f32, ground: f32, slope: f32, r: u32) -> Object {
        let mut rng = Rng(r);
        let heading = rng.range(0.0, TAU);
        let along = [heading.cos(), heading.sin(), 0.0];
        let count = 1 + (rng.next() * 2.4) as usize;
        let mut lumps = Vec::new();
        for k in 0..count {
            let size = if k == 0 { rng.range(0.7, 1.5) } else { rng.range(0.4, 0.9) };
            let radii = [size * rng.range(1.0, 1.35), size * rng.range(0.75, 1.0), size * rng.range(0.6, 0.9)];
            let u = if k == 0 { 0.0 } else { rng.range(0.8, 1.6) * if k % 2 == 0 { -1.0 } else { 1.0 } };
            let v = rng.range(-0.5, 0.5);
            let (px, py) = (x + along[0] * u - along[1] * v, y + along[1] * u + along[0] * v);
            // Sunk into the slope by more of it the steeper it is, so it sits rather than perches
            let g = if k == 0 { ground } else { height_at(&self.settings, px, py).clamp(ground - 1.0, ground + 0.5) };
            let center = [px, py, g + radii[2] * rng.range(0.1, 0.35) - slope.min(1.0) * 0.3];
            let turn = rng.range(-0.6, 0.6);
            let dir = [along[0] * turn.cos() - along[1] * turn.sin(), along[0] * turn.sin() + along[1] * turn.cos(), 0.0];
            lumps.push(trees::stone(center, dir, radii, rng.range(-0.35, 0.35), (rng.next() * 50.0) as u8));
        }
        Object::new(lumps, rng.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rock_is_pushed_the_same_either_side_of_where_bricks_meet() {
        let relief = Relief { on: true, step: 4, first: [0; 2], size: [0; 2], ground: Vec::new(), rocky: Vec::new(), gentle: Vec::new(), floor: Vec::new(), vpm: 16.0, seed: 7 };
        for lo in [[0i64, 0, 640], [-8, 24, 1000], [1000, -2000, 8]] {
            let here = relief.warp(lo);
            let east = relief.warp([lo[0] + 8, lo[1], lo[2]]);
            let north = relief.warp([lo[0], lo[1] + 8, lo[2]]);
            let above = relief.warp([lo[0], lo[1], lo[2] + 8]);
            // The last points of one brick each way are the first of the next
            for a in 0..3 {
                for b in 0..3 {
                    assert_eq!(here.at[2 + a * 3 + b * 9], east.at[a * 3 + b * 9]);
                    assert_eq!(here.at[a + 6 + b * 9], north.at[a + b * 9]);
                    assert_eq!(here.at[a + b * 3 + 18], above.at[a + b * 3]);
                }
            }
            // And it's never pushed further than it may reach, nor further down than the bumps go
            for l in 0..512 {
                let w = here.at([l % 8, l / 8 % 8, l / 64]);
                assert!(w[0].abs() <= REACH * 16.0 && w[1].abs() <= REACH * 16.0 && w[2] >= -BUMP * 16.0 && w[2] <= (BUMP + LUMP) * 16.0);
            }
            // Reading on to the first voxel of the next brick gives what that brick has there
            assert_eq!(here.at([8, 3, 5]), east.at([0, 3, 5]));
        }
    }

    /// The snowy cliff over a pool west of the start, with its river, at full resolution
    fn cliff() -> (Terrain, Heights) {
        let settings = TerrainSettings { width_m: 32, height_m: 64, voxels_per_meter: 16, seed: 1, grass_tufts: false };
        let cache = RiverCache::default();
        let (origin, size) = ([-272 * 16, 152 * 16], [32 * 16, 32 * 16]);
        let mut heights = Heights::new(&settings, origin, size, 16);
        let mut terrain = Terrain::new(&settings, &heights);
        terrain.carve_rivers(&mut heights, &cache);
        terrain.place(&heights, &cache);
        (terrain, heights)
    }

    #[test]
    fn rock_is_shaped_on_the_steeps_and_left_alone_by_water_and_roads() {
        let (terrain, heights) = cliff();
        let relief = Relief::new(&terrain, &heights);
        assert!(relief.on);
        let sea = sea_level_m(&terrain.settings) * 16.0;
        let (mut shaped, mut wet) = (0, 0);
        for y in 0..relief.size[1] {
            for x in 0..relief.size[0] {
                let i = x + y * relief.size[0];
                let (gx, gy) = ((relief.first[0] + x as i64) * relief.step, (relief.first[1] + y as i64) * relief.step);
                let (g, r) = heights.at(gx, gy);
                // Nothing's changed under the water or within a little over it
                assert!(relief.floor[i] >= sea + ABOVE_WATER * 16.0 - 0.01);
                if r.is_finite() || heights.road_at(gx, gy).is_some() {
                    wet += 1;
                    assert_eq!(relief.rocky[i], 0.0, "shaped at {gx}, {gy} under a river or a road");
                    assert_eq!(relief.gentle[i], 0.0, "shaped at {gx}, {gy} under a river or a road");
                    assert!(relief.floor[i] >= r * 16.0 + ABOVE_WATER * 16.0 - 0.01);
                }
                if relief.rocky[i] > 0.5 {
                    shaped += 1;
                }
                assert!((relief.ground[i] - g * 16.0).abs() < 1e-3);
            }
        }
        assert!(wet > 0, "no river nor road to keep clear of");
        assert!(shaped > 500, "only {shaped} points of rock shaped on the cliff");
    }

    #[test]
    fn gentler_rocky_hillsides_are_shaped_and_others_have_outcrops_in_patches() {
        let (terrain, heights) = cliff();
        let relief = Relief::new(&terrain, &heights);
        let [sx, sy] = relief.size;
        let at = |x: usize, y: usize| relief.ground[x + y * sx];
        let (mut hills, mut gentler, mut outcrops) = (0, 0, 0);
        for y in 3..sy - 3 {
            for x in 3..sx - 3 {
                let across = (at(x + 2, y) - at(x - 2, y)).abs().max((at(x, y + 2) - at(x, y - 2)).abs()) / (4 * relief.step) as f32;
                let i = x + y * sx;
                // Left alone by what's kept clear, see Relief::new()
                if relief.gentle[i] == 0.0 && relief.rocky[i] == 0.0 {
                    continue;
                }
                if (1.25..1.45).contains(&across) {
                    hills += 1;
                    assert!(relief.gentle[i] > 0.3, "rock barely shaped at a slope of {across}");
                }
                if (0.85..1.0).contains(&across) {
                    gentler += 1;
                    if relief.gentle[i] > 0.3 {
                        outcrops += 1;
                    }
                }
            }
        }
        assert!(hills > 100 && gentler > 100, "only {hills} and {gentler} points of gentler hillside");
        // Outcrops on some of the gentlest, not all
        assert!(outcrops * 20 > gentler && outcrops * 20 < gentler * 19, "{outcrops} of {gentler} points of hillside with outcrops");
    }

    #[test]
    fn no_grass_grows_up_through_rock_standing_out_of_the_ground() {
        let settings = TerrainSettings { width_m: 32, height_m: 64, voxels_per_meter: 16, seed: 1, grass_tufts: false };
        let (_, world) = generate_area(&settings, [-272 * 16, 152 * 16], [32 * 16, 32 * 16], &RiverCache::default());
        let grass = world.grass.as_ref().unwrap();
        let sx = world.size[0] as usize;
        let growing = grass.iter().filter(|&&g| g >> 16 != 0).count();
        assert!(growing > 1000, "only {growing} columns of grass");
        for (j, &g) in grass.iter().enumerate() {
            if g >> 16 != 0 {
                let over = (g & 0xFFFF) as i64 / 4;
                assert!(is_passable(world.material_at((j % sx) as i64, (j / sx) as i64, over)));
            }
        }
    }

    #[test]
    fn a_ravines_walls_stand_out_into_it_by_no_more_than_a_share_of_its_width() {
        let relief = Relief { on: true, step: 4, first: [0; 2], size: [0; 2], ground: Vec::new(), rocky: Vec::new(), gentle: Vec::new(), floor: Vec::new(), vpm: 16.0, seed: 3 };
        for width in [2.0f32, 4.0, 8.0, 20.0] {
            let floor = 30.0;
            let shape = Shape::slab([10.0, 10.0, floor + 6.0], [1.0, 0.0, 0.0], 3.0, width, 12.0).floored(floor).cragged();
            let mut most = 0.0f32;
            for k in 0..40i64 {
                let lo = [k * 24, -k * 8, (floor * 16.0) as i64 + 64 + k];
                let warp = relief.warp(lo);
                for l in 0..512 {
                    let l = [l % 8, l / 8 % 8, l / 64];
                    let p = [0, 1, 2].map(|i| (lo[i] as f32 + l[i] as f32 + 0.5) / 16.0);
                    let q = crag_point(&shape, p, &warp, l, 16.0);
                    // Each way across
                    most = most.max((q[0] - p[0]).abs().max((q[1] - p[1]).abs()));
                }
            }
            assert!(most <= CANYON_ROOM * width * 0.5 + 1e-4 && most <= CANYON * REACH + 1e-4, "{width} m wide: pushed {most} m");
            assert!(most > 0.0);
        }
    }

    #[test]
    fn ledges_gather_snow_or_grass_moss_and_earth_and_never_in_the_desert() {
        let (terrain, _) = cliff();
        let column = |x: i64, ledge: u8| Column { x, y: 3 * x, ledge, moss: 0.3, ..Column::default() };
        let mut seen = [0usize; 4];
        for x in 0..4000 {
            assert_eq!(terrain.ledge(&column(x, SNOW), 0), Some(SNOW));
            assert_eq!(terrain.ledge(&column(x, AIR), 0), None);
            assert_eq!(terrain.ledge(&column(x, JUNGLE_GRASS), 2), None);
            let top = terrain.ledge(&column(x, JUNGLE_GRASS), 0);
            let under = terrain.ledge(&column(x, JUNGLE_GRASS), 1);
            // Earth under whatever grows, and nothing under bare rock
            assert_eq!(under.is_some(), top.is_some());
            assert!(under.is_none_or(|m| m == DIRT));
            seen[match top {
                None => 0,
                Some(DIRT) => 1,
                Some(MOSS) => 2,
                Some(JUNGLE_GRASS) => 3,
                Some(m) => panic!("{m} on a ledge"),
            }] += 1;
        }
        // Mostly green, some earth, and some bare
        assert!(seen.iter().all(|&n| n > 100) && seen[2] + seen[3] > 2000, "bare, earth, moss, grass: {seen:?}");
    }

    #[test]
    fn columns_under_water_paved_or_built_are_never_shaped() {
        let (terrain, heights) = cliff();
        let relief = Relief::new(&terrain, &heights);
        let warp = relief.warp([heights.origin[0], heights.origin[1], 0]);
        let mut changed = 0;
        for y in (0..heights.size[1] as i64).step_by(3) {
            for x in (0..heights.size[0] as i64).step_by(3) {
                let column = terrain.column(&heights, x, y);
                let crag = relief.column(&column);
                let left_alone = column.water_top > column.height || column.paved || column.built;
                if left_alone {
                    assert_eq!(crag.rocky, 0.0);
                }
                for z in column.height - 40..column.height + 40 {
                    let Some(rock) = shaped(&relief, &warp, &column, crag, [0, 0, (z.rem_euclid(8)) as usize], z) else {
                        continue;
                    };
                    assert!(!left_alone && z as f32 > crag.floor);
                    // Grass and snow are never cut into, only stood on
                    if !matches!(column.top, STONE | ROCK) {
                        assert!(z > column.height, "{:?} cut into at {x}, {y}, {z}", column.top);
                    }
                    if rock.is_some() != (z <= column.height) {
                        changed += 1;
                    }
                }
            }
        }
        assert!(changed > 0);
    }
}
