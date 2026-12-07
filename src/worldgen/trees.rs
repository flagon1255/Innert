//! Trees, and what lies about on the forest floor under them. Crowns are built of clumps of
//! leaves, a big one in the middle of each mass of them and smaller ones bulging out all over it,
//! so their outline against the sky is lumpy, like broccoli. Each clump is solid deep inside, so
//! rays stop there, and all leaves outside that: leaf-sized bits standing out at different depths,
//! with clefts between them going into the shade, sunlit tips lighter, the deep inside darker,
//! and now and then speckled with blossom. Trunks bend a little as they go up, and flare out into
//! roots at the foot.

use super::*;

mod kinds;
pub(crate) use kinds::Species;

/// The leaves of a crown in three shades, deep inside, the body of it and the sunlit tips, and the
/// odd speckle of blossom or berries among them, AIR for none, on `bloom` leaves in 256
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Canopy {
    inner: u8,
    body: u8,
    tip: u8,
    speckle: u8,
    bloom: u8,
    /// How deep in the shade of the rest of the crown they are, from 0 for none
    shade: u8,
}

impl Canopy {
    const fn new(inner: u8, body: u8, tip: u8) -> Self {
        Canopy { inner, body, tip, speckle: AIR, bloom: 0, shade: 0 }
    }

    /// Speckled with `speckle` on `bloom` leaves in 256
    fn speckled(self, speckle: u8, bloom: f32) -> Self {
        Canopy { speckle, bloom: bloom.clamp(0.0, 255.0) as u8, ..self }
    }

    /// The same leaves in the shade of the rest of the crown, fewer of them sunlit
    fn shaded(self) -> Self {
        Canopy { shade: 1, ..self }
    }

    /// The same leaves deep in the middle of the crown, darker still
    fn deep(self) -> Self {
        Canopy { shade: 2, bloom: self.bloom / 2, ..self }
    }
}

/// Green crowns: deep, fresh and lime
const GREENS: [Canopy; 3] = [
    Canopy::new(LEAVES_DARK, LEAVES, FERN),
    Canopy::new(LEAVES_DARK, LEAVES, LEAVES_LIME),
    Canopy::new(LEAVES, FERN, LEAVES_LIME),
];
/// Crowns turned in autumn: golden, orange, red and crimson
const AUTUMN: [Canopy; 4] = [
    Canopy::new(LEAVES_ORANGE, LEAVES_YELLOW, FLOWER_YELLOW),
    Canopy::new(LEAVES_RED, LEAVES_ORANGE, LEAVES_YELLOW),
    Canopy::new(LEAVES_CRIMSON, LEAVES_RED, FLOWER_RED),
    Canopy::new(LEAVES_CRIMSON, LEAVES_RED, LEAVES_ORANGE),
];
/// Shrubs under the trees where the leaves have turned, as bright as the crowns over them or
/// brighter: scarlet, orange, golden, yellowish lime and lime
const SHRUBS: [Canopy; 5] = [
    Canopy::new(LEAVES_CRIMSON, LEAVES_RED, FLOWER_RED),
    Canopy::new(LEAVES_RED, LEAVES_ORANGE, LEAVES_YELLOW),
    Canopy::new(LEAVES_ORANGE, LEAVES_YELLOW, FLOWER_YELLOW),
    Canopy::new(LEAVES, LEAVES_LIME, FLOWER_YELLOW),
    Canopy::new(LEAVES, FERN, LEAVES_LIME),
];
/// Green crown `k` of GREENS, as assets\trees.json has it
fn greens(k: usize) -> Canopy {
    let [a, b, c] = book().greens[k];
    Canopy::new(a, b, c)
}

/// Crown `k` of those turned in autumn, AUTUMN, as assets\trees.json has it
fn autumns(k: usize) -> Canopy {
    let [a, b, c] = book().autumn[k];
    Canopy::new(a, b, c)
}

/// Shrub `k` of SHRUBS, as assets\trees.json has it
fn shrubs(k: usize) -> Canopy {
    let [a, b, c] = book().shrubs[k];
    Canopy::new(a, b, c)
}

/// Moss over the tops of rocks: dark down in it, bright green, and lighter at the tips
const MOSSY: Canopy = Canopy::new(MOSS, FERN, LEAVES_LIME);

/// Leaves stand out of a clump's surface by up to LEAF_OUT meters, and the clefts between them go
/// in up to LEAF_IN, below which it's solid
const LEAF_OUT: f32 = 0.14;
const LEAF_IN: f32 = 0.22;
/// How big a leaf is, and a sprig of them, in meters
const LEAF: f32 = 0.125;
const SPRIG: f32 = 0.3;

/// How far `p` is outside `shape`, a sphere or a capsule, in meters, below 0 inside, how deep the
/// leaves go there, and which way is out
fn outside(shape: &Shape, p: Vec3) -> (f32, f32, Vec3) {
    let d = sub(p, shape.a);
    let ab = sub(shape.b, shape.a);
    let length2 = dot(ab, ab);
    let t = if length2 > 0.0 { (dot(d, ab) / length2).clamp(0.0, 1.0) } else { 0.0 };
    let r = shape.radius_a + (shape.radius_b - shape.radius_a) * t;
    let e = sub(d, scale(ab, t));
    let length = dot(e, e).sqrt().max(1e-4);
    (length - r, LEAF_IN.min(r * 0.5), scale(e, 1.0 / length))
}

/// Which leaf `p` is on, a hash, and which sprig of leaves, from 0 to 1. Their grids are skewed,
/// so the leaves don't line up in rows.
fn leaf_at(p: Vec3) -> (u32, f32) {
    // A voxel is looked at for each of the clumps reaching it in turn, and then for which shade
    // it is, so the last one is kept
    thread_local! {
        static LAST: std::cell::Cell<(Vec3, u32, f32)> = const { std::cell::Cell::new(([f32::NAN; 3], 0, 0.0)) };
    }
    LAST.with(|last| {
        let (q, leaf, sprig) = last.get();
        if q == p {
            return (leaf, sprig);
        }
        let q = [p[0] + p[1] * 0.37, p[1] + p[2] * 0.37, p[2] + p[0] * 0.37];
        let cell = |size: f32, salt: u32| {
            let c = q.map(|v| (v / size).floor() as i32 as u32);
            hash3(c[0], c[1] ^ salt, c[2])
        };
        let found = (cell(LEAF, 0x1eaf), unit(cell(SPRIG, 0x5b71)));
        last.set((p, found.0, found.1));
        found
    })
}

/// How far out of a clump's surface `leaf` on `sprig` stands, in meters, `deep` being how deep
/// the leaves go there: some leaves stand out, others are further in, and between some there's a
/// gap going right down into the shade
fn leaf_reach(leaf: u32, sprig: f32, deep: f32) -> f32 {
    let l = unit(leaf);
    // Not on thin boughs, where they'd go right through
    if l < 0.2 && deep > 0.14 {
        return -deep;
    }
    ((sprig - 0.45) * 0.16 + (l - 0.6) * 0.3) * (deep / LEAF_IN)
}

/// Whether a leafy shape holds `p`, `depth` being as Shape::depth() works it out: everything deep
/// inside it, and the leaves round that
pub(super) fn leafy_holds(shape: &Shape, p: Vec3, depth: f32) -> bool {
    // Halfway in it's solid, as the leaves go in at most half its radius, and it's empty further
    // out than they reach even where it's thinnest
    if depth < 0.25 {
        return true;
    }
    let reach = 1.0 + LEAF_OUT / shape.radius_a.min(shape.radius_b).max(0.01);
    if depth > reach * reach {
        return false;
    }
    // For a ball, how far out it is follows from its depth, as most clumps are
    let (out, deep) = if shape.a == shape.b {
        (depth.sqrt() * shape.radius_a - shape.radius_a, LEAF_IN.min(shape.radius_a * 0.5))
    } else {
        let (out, deep, _) = outside(shape, p);
        (out, deep)
    };
    if out < -deep {
        return true;
    }
    if out > LEAF_OUT {
        return false;
    }
    let (leaf, sprig) = leaf_at(p);
    out < leaf_reach(leaf, sprig, deep)
}

/// Which shade of `canopy` the leaves at `p` of a leafy shape are: lighter the further out they
/// stand and the more they face up, darker in the clefts, each leaf a shade of its own, and some
/// of them blossom. `h` is a hash of where it is. Underneath they're only a little darker than on
/// top, as the light that comes through the leaves and down from the sky lights them there, see
/// leafScatter() in shaders\traverse.comp: the shade is the light's to make, not the leaves'.
pub(super) fn leafy(shape: &Shape, canopy: Canopy, p: Vec3, h: u32) -> u8 {
    let (out, deep, normal) = outside(shape, p);
    if out < -deep - 0.1 {
        return canopy.inner;
    }
    let (leaf, sprig) = leaf_at(p);
    if canopy.speckle != AIR && hash(leaf ^ 0xb705) & 0xFF < canopy.bloom as u32 && out > -deep * 0.5 {
        return canopy.speckle;
    }
    let outward = ((out + deep) / (deep + LEAF_OUT)).clamp(0.0, 1.0);
    let light = normal[2] * 0.4 + outward * 0.9 + (unit(leaf >> 16) - 0.5) * 0.4 + (sprig - 0.5) * 0.3 + (unit(h) - 0.5) * 0.2 - canopy.shade as f32 * 0.2;
    if light > 0.8 {
        canopy.tip
    } else if light > 0.2 {
        canopy.body
    } else {
        canopy.inner
    }
}

/// `shape`, a sphere or capsule, made of leaves
fn leafy_shape(mut shape: Shape, canopy: Canopy) -> Shape {
    shape.material = canopy.body;
    shape.accent = AIR;
    shape.ragged = false;
    shape.pattern = Pattern::Leafy(canopy);
    shape.min = shape.min.map(|v| v - LEAF_OUT);
    shape.max = shape.max.map(|v| v + LEAF_OUT);
    shape
}

/// A round clump of leaves `radius` meters round `at`
fn clump(at: Vec3, radius: f32, canopy: Canopy) -> Shape {
    leafy_shape(Shape::sphere(at, radius, canopy.body, AIR, false), canopy)
}

/// A spray of leaves on a twig reaching out of a clump from `from`, going `dir`, `length` meters:
/// a few leaves as long as a hand or two, fanned out to either side all along it and one
/// at its tip, drooping a little and mostly lying flat, so a crown's edge is clusters of leaves
/// against the sky rather than a smooth bulge, and seen from under it they're whole leaves. The
/// twig, of `bark` (AIR for none), shows between them.
fn spray(t: &mut Parts, from: Vec3, dir: Vec3, length: f32, canopy: Canopy, bark: u8, rng: &mut Rng) {
    // Out to the side or down, never straight up, where its twig would stick up like a spike
    let level = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
    let dir = if level < 0.3 {
        let a = rng.range(0.0, TAU);
        normalize([a.cos(), a.sin(), dir[2].min(0.35)])
    } else {
        normalize([dir[0], dir[1], dir[2].min(0.35 * level)])
    };
    if bark != AIR {
        t.wood.push(Shape::wood(from, add(from, scale(dir, length)), 0.035, 0.03, bark));
    }
    let mut side = cross(dir, [0.0, 0.0, 1.0]);
    if dot(side, side) < 1e-4 {
        side = [1.0, 0.0, 0.0];
    }
    let side = normalize(side);
    let leaves = 2 + (rng.next() * 2.99) as usize;
    for k in 0..=leaves {
        let last = k == leaves;
        let along = if last { 1.0 } else { 0.15 + 0.75 * (k as f32 + rng.range(0.0, 0.6)) / leaves as f32 };
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        let way = if last { dir } else { add(dir, scale(side, s * rng.range(0.6, 1.2))) };
        let way = normalize([way[0], way[1], way[2] - rng.range(0.1, 0.4)]);
        let size = rng.range(0.22, 0.32) * if last { 1.15 } else { 1.0 };
        let center = add(add(from, scale(dir, length * along)), scale(way, size * 0.45));
        let facing = normalize(add([0.0, 0.0, 1.0], scale(rng.direction(0.0), 0.5)));
        let (material, accent) = if rng.next() < 0.25 { (canopy.tip, canopy.body) } else { (canopy.body, canopy.tip) };
        t.leaves.push(Shape::leaf(center, way, facing, size, size * 0.55, material, accent));
    }
}

/// A thin branch hanging out of the underside of a crown, from the end of a limb inside the mass of
/// leaves there, the limb's last part going from `limb.0` to `limb.1`, going out `out` (level)
/// about `reach` meters: arching out and drooping more at each of its three bends, with sprays of
/// leaves along it and hanging from its tip, and never lower than `lowest`, so it's over one's
/// head; none where the limb's end isn't well over that, as it'd only stick out level. It and the limb's last part go through the solid middles of the leaves, see
/// Parts::boughs, so its wood is joined to the limb's and it comes down with the tree when felled.
#[allow(clippy::too_many_arguments)]
fn hanging(t: &mut Parts, limb: (Vec3, Vec3), out: [f32; 2], reach: f32, lowest: f32, canopy: Canopy, bark: u8, rng: &mut Rng) {
    if limb.1[2] < lowest + 1.2 {
        return;
    }
    // Never thinner than about three quarters of a voxel, so its voxels stay joined up
    let (mut p, mut r) = (limb.1, 0.075);
    t.boughs.push(Shape::wood(limb.0, limb.1, r, r, bark));
    for i in 0..3 {
        let f = i as f32 / 3.0;
        let (ahead, down) = (reach / 3.0 * (1.0 - 0.4 * f), reach / 3.0 * (0.3 + 1.2 * f));
        let w = rng.range(-0.3, 0.3);
        let next = [p[0] + (out[0] - out[1] * w) * ahead, p[1] + (out[1] + out[0] * w) * ahead, (p[2] - down).max(lowest)];
        t.boughs.push(Shape::wood(p, next, r, r * 0.8, bark));
        r = (r * 0.8).max(0.048);
        // Past the first bend, where it's out of the leaves, sprays hanging off it
        if i > 0 {
            for _ in 0..2 {
                let at = lerp3(p, next, rng.range(0.3, 1.0));
                let dir = normalize([out[0] * 0.5 + rng.range(-0.6, 0.6), out[1] * 0.5 + rng.range(-0.6, 0.6), -rng.range(0.2, 0.9)]);
                let length = rng.range(0.3, 0.5);
                if at[2] + dir[2] * length > lowest - 0.2 {
                    spray(t, at, dir, length, canopy, bark, rng);
                }
            }
        }
        p = next;
    }
    // And one hanging from its tip
    let a = rng.range(0.0, TAU);
    spray(t, p, normalize([out[0] * 0.4 + a.cos() * 0.3, out[1] * 0.4 + a.sin() * 0.3, -0.8]), (p[2] - lowest + 0.2).clamp(0.2, 0.45), canopy, bark, rng);
}

/// The pieces of a tree as it's built. Earlier shapes win where they overlap, so the solid middles
/// of its clumps of leaves go first, so all of the inside of its crown is one material, twigs and
/// limbs and the leaves of other clumps going through it and all, and needn't be stored voxel by
/// voxel. Then its wood, then its leaves. Before all of them the boughs that hang out of the
/// crown, see hanging(), which go right through it to the limbs they hang from.
#[derive(Default)]
struct Parts {
    boughs: Vec<Shape>,
    cores: Vec<Shape>,
    wood: Vec<Shape>,
    leaves: Vec<Shape>,
}

impl Parts {
    fn shapes(mut self) -> Vec<Shape> {
        self.boughs.append(&mut self.cores);
        self.boughs.append(&mut self.wood);
        self.boughs.append(&mut self.leaves);
        self.boughs
    }

    /// A clump of leaves, see clump(), with its solid middle, as deep as its leaves go and more
    fn clump(&mut self, at: Vec3, radius: f32, canopy: Canopy) {
        let solid = radius - LEAF_IN.min(radius * 0.5) - 0.1;
        if solid > 0.12 {
            self.cores.push(Shape::sphere(at, solid, canopy.inner, AIR, false));
        }
        self.leaves.push(clump(at, radius, canopy));
    }
}

/// Which kind of broad-leaved tree, see Terrain::leafy()
#[derive(Clone, Copy, PartialEq)]
enum Form {
    /// Oaks and maples of the deep woods: a stout trunk forking low into many limbs that reach
    /// far out, under a great dome of leaves much wider than it is high
    Broad,
    /// Short and sturdy, with limbs spreading wide and low into a broad dome
    Spreading,
    /// Taller, with limbs reaching up into a round crown
    Upright,
    /// Crooked, dark limbs and a flat, wide crown, all in flower
    Blossom,
}

/// Trees are scattered at most one in each TREE_CELL meter square, see Terrain::place_objects(),
/// at spots picked with TREE_SALT
pub(super) const TREE_CELL: f32 = 7.5;
pub(super) const TREE_SALT: u32 = 0x7a3e;

/// How big a willow grown from `r` is next to most, rolled on its own: from a young one to an old
/// spreading one
fn willow_size(r: u32) -> f32 {
    0.8 + 0.45 * unit(hash(r ^ 0x3172))
}

/// How far the leaves have turned at `x`, `y`: they turn in patches, warmer the higher this is
pub(super) fn autumn(settings: &TerrainSettings, x: f32, y: f32) -> f32 {
    fbm(x / 120.0, y / 120.0, 2, settings.seed.wrapping_add(6))
}

/// Whether `x`, `y` is in thick woods where the leaves have turned, for finding some to look at
pub(super) fn autumn_woods(settings: &TerrainSettings, x: f32, y: f32) -> bool {
    autumn(settings, x, y) > 0.35 && fbm(x / 80.0, y / 80.0, 3, settings.seed.wrapping_add(4)) > 0.3
}

/// The kinds of broad-leaved tree in the milder lands, see Terrain::grow_tree()
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Broad,
    Upright,
    Spreading,
    Birch,
    Blossom,
    Poplar,
    Willow,
}

impl Terrain {
    /// A tree in a garden or by a town, no bigger than most, see grow_tree()
    pub(super) fn tree(&self, x: f32, y: f32, base: f32, r: u32) -> Object {
        self.grow_tree(x, y, base, r, false)
    }

    /// A tree out in the wild: in the thick of the broad-leaved woods they grow big and spreading,
    /// their crowns meeting overhead, see grow_tree()
    pub(super) fn wild_tree(&self, x: f32, y: f32, base: f32, r: u32) -> Object {
        self.grow_tree(x, y, base, r, true)
    }

    /// How likely a tree at `x`, `y`, standing `base` meters high, is a pine: mostly they are up
    /// in the highlands, with a stand of them here and there lower down, but hardly any where the
    /// leaves have turned
    pub(super) fn pines(&self, x: f32, y: f32, base: f32) -> f32 {
        let sea_level = sea_level_m(&self.settings);
        let altitude = (base - sea_level) / (self.settings.height_m as f32 - sea_level);
        let region = fbm(x / 90.0, y / 90.0, 2, self.settings.seed.wrapping_add(8));
        let highland = smoothstep(0.36, 0.56, altitude + region * 0.2);
        let turned = smoothstep(-0.2, 0.3, autumn(&self.settings, x, y));
        let stands = smoothstep(0.3, 0.6, region) * 0.45 * (1.0 - turned);
        highland.max(stands)
    }

    /// How much `x`, `y`, `base` meters high, is in the thick of the broad-leaved woods, 0 to 1,
    /// for how thick the undergrowth is there
    pub(super) fn broadleaf_woods(&self, x: f32, y: f32, base: f32) -> f32 {
        let c = climate(&self.settings, x, y);
        let forest = smoothstep(-0.15, 0.25, fbm(x / 80.0, y / 80.0, 3, self.settings.seed.wrapping_add(4)));
        forest * (1.0 - self.pines(x, y, base)) * (1.0 - c.jungle.max(c.desert).max(c.snow) * 2.0).max(0.0)
    }

    /// Which kind of tree grows where: pines up high and in the snow, palms in the desert, giants
    /// in the jungle, willows and palms by the water, and broad-leaved woods elsewhere, mostly of
    /// great spreading oaks and maples with groves of one or the other. `wild` trees grow bigger
    /// in the thick of the woods.
    fn grow_tree(&self, x: f32, y: f32, base: f32, r: u32, wild: bool) -> Object {
        let seed = self.settings.seed;
        let mut rng = Rng(r);

        let sea_level = sea_level_m(&self.settings);
        let altitude = (base - sea_level) / (self.settings.height_m as f32 - sea_level);
        let pines = self.pines(x, y, base);
        let grove = fbm(x / 50.0, y / 50.0, 2, seed.wrapping_add(9)) * 0.5 + 0.5;
        let forest = fbm(x / 80.0, y / 80.0, 3, seed.wrapping_add(4));

        let c = climate(&self.settings, x, y);
        // Now and then one drawn by hand in MagicaVoxel instead, if any are, see hand_made()
        let land = if c.jungle > 0.5 { "jungle" } else if c.desert > 0.5 { "desert" } else if c.snow > 0.5 { "snow" } else { "woods" };
        if let Some(shapes) = hand_made(land, x, y, base, r) {
            return Object::new(shapes, rng.0);
        }
        // Now and then one of the newer kinds, from rolls of their own, see kinds.rs
        if let Some(species) = self.species(x, y, base, r, wild, &c) {
            return self.grow_species(species, x, y, base, r, wild);
        }
        if c.jungle > 0.5 {
            return Object::new(self.jungle_tree(x, y, base, &mut rng), rng.0);
        }
        if c.desert > 0.5 {
            return Object::new(self.palm(x, y, base, &mut rng), rng.0);
        }
        if c.snow > 0.5 {
            let spruce = rng.next() < 0.5;
            return Object::new(self.conifer(x, y, base, spruce, true, &mut rng), rng.0);
        }

        // Trees on a slope lean out over it a little
        let lean = self.downhill(x, y);
        let pick = rng.next();
        let shapes = if altitude > 0.55 && pick < 0.12 {
            self.broadleaf(x, y, base, 1.0, 2, DEAD_WOOD, BARE, &mut rng)
        } else if pick < pines {
            let spruce = rng.next() < 0.5;
            self.conifer(x, y, base, spruce, false, &mut rng)
        } else if base - sea_level < 2.5 {
            if c.desert + c.jungle > 0.25 && rng.next() < 0.6 { self.palm(x, y, base, &mut rng) } else { self.willow(x, y, base, willow_size(r), &mut rng) }
        } else if rng.next() < smoothstep(0.15, 0.45, c.desert) * 0.85 {
            // Towards the desert, flat-topped trees of the dry lands
            self.acacia(x, y, base, &mut rng)
        } else {
            // Mostly grown, some young, and in the thick of the woods bigger, where the leaves have
            // turned bigger still, and the odd ancient giant
            let b = book();
            let age = rng.next();
            let turned = smoothstep(-0.4, 0.4, autumn(&self.settings, x, y));
            let thick = if wild { smoothstep(-0.15, 0.3, forest) } else { 0.0 };
            let size = if age < b.young { rng.range(b.young_size[0], b.young_size[1]) } else { rng.range(b.grown_size[0], b.grown_size[1]) + (0.04 + 0.08 * turned) * thick };
            if wild && forest > 0.3 && age > 0.965 + 0.015 * turned {
                return Object::new(self.ancient(x, y, base, &mut rng), rng.0);
            }
            // Groves where oaks or maples have the upper hand, few blossoming where the leaves
            // have turned, and only now and then a poplar
            let w = &b.kinds;
            let kinds = [
                (Kind::Broad, w.broad[0] + w.broad[1] * grove),
                (Kind::Upright, w.upright[0] + w.upright[1] * grove),
                (Kind::Spreading, w.spreading),
                (Kind::Birch, w.birch),
                (Kind::Blossom, w.blossom[0] + w.blossom[1] * turned),
                (Kind::Poplar, w.poplar),
                (Kind::Willow, w.willow),
            ];
            let mut roll = rng.next() * kinds.iter().map(|k| k.1).sum::<f32>();
            let kind = kinds.iter().find(|k| {
                roll -= k.1;
                roll < 0.0
            });
            match kind.map_or(Kind::Broad, |k| k.0) {
                Kind::Broad => {
                    let canopy = self.canopy(x, y, &mut rng);
                    let size = if wild { size * (0.93 + 0.07 * turned) } else { size * 0.8 };
                    self.leafy(x, y, base, size, Form::Broad, lean, WOOD, canopy, &mut rng)
                }
                Kind::Upright => {
                    let canopy = self.canopy(x, y, &mut rng);
                    self.leafy(x, y, base, size, Form::Upright, lean, WOOD, canopy, &mut rng)
                }
                Kind::Spreading => {
                    let canopy = self.canopy(x, y, &mut rng);
                    self.leafy(x, y, base, size, Form::Spreading, lean, WOOD, canopy, &mut rng)
                }
                Kind::Birch => self.birch(x, y, base, size, &mut rng),
                Kind::Blossom => {
                    // In flower: blossom all over the leaves, rather than a cloud of pink
                    let flower = [BLOSSOM, FLOWER_PINK, FLOWER_PINK, FLOWER_WHITE][(rng.next() * 3.99) as usize];
                    let canopy = greens((rng.next() * 2.99) as usize).speckled(flower, rng.range(36.0, 56.0));
                    self.leafy(x, y, base, size * 0.85, Form::Blossom, lean, BARK_DARK, canopy, &mut rng)
                }
                Kind::Poplar => {
                    let canopy = self.canopy(x, y, &mut rng);
                    self.poplar(x, y, base, size, canopy, &mut rng)
                }
                Kind::Willow => self.willow(x, y, base, willow_size(r), &mut rng),
            }
        };
        Object::new(shapes, rng.0)
    }

    /// A tree leaning out over a river in the milder lands: a willow, or now and then a bald
    /// cypress with its knees round it, see kinds.rs
    pub(super) fn riverside_tree(&self, x: f32, y: f32, ground: f32, r: u32) -> Object {
        if unit(hash(r ^ 0xc7c5)) < 0.4 {
            return self.grow_species(Species::Cypress, x, y, ground, r, true);
        }
        let mut rng = Rng(hash(r ^ 0x3171));
        Object::new(self.willow(x, y, ground, willow_size(r), &mut rng), rng.0)
    }

    /// Which way and how far a tree at `x`, `y` leans: out over the slope it's on, a little
    fn downhill(&self, x: f32, y: f32) -> [f32; 2] {
        let h = |x: f32, y: f32| height_at(&self.settings, x, y);
        let slope = [h(x - 1.0, y) - h(x + 1.0, y), h(x, y - 1.0) - h(x, y + 1.0)].map(|d| d * 0.5);
        let steep = (slope[0] * slope[0] + slope[1] * slope[1]).sqrt();
        let lean = (steep * 0.6).min(0.35);
        if steep < 1e-3 { [0.0, 0.0] } else { [slope[0] / steep * lean, slope[1] / steep * lean] }
    }

    /// The shades of a crown. Most are green, but where the leaves have turned, in patches, most
    /// are red, crimson, orange or golden, reds the most, with bright green ones among them, and
    /// now and then one is in flower.
    fn canopy(&self, x: f32, y: f32, rng: &mut Rng) -> Canopy {
        let turned = smoothstep(-0.4, 0.4, autumn(&self.settings, x, y)) * 0.85;
        let canopy = if rng.next() < turned {
            autumns([0, 1, 2, 2, 3, 3][(rng.next() * 5.99) as usize])
        } else if rng.next() < turned * 1.5 {
            greens(1 + (rng.next() * 1.99) as usize)
        } else {
            greens((rng.next() * 2.99) as usize)
        };
        // Red ones often have pale blossom or berries among them
        let b = book();
        let flowering = if canopy.body == LEAVES_RED { b.bloom_red } else { b.bloom };
        if rng.next() < flowering {
            let speckle = if rng.next() < 0.6 { FLOWER_WHITE } else { FLOWER_PINK };
            return canopy.speckled(speckle, rng.range(b.bloom_speckles[0], b.bloom_speckles[1]));
        }
        canopy
    }

    /// A mass of leaves about `radius` meters round `at`, `flat` times as high as it's wide: a big
    /// clump in the middle, in shade, and smaller ones bulging out of it all over its top and
    /// sides, fewer underneath, so its outline is lumpy and there are clefts going deep into the
    /// shade between them. Twigs of `bark` reach out into some of them, AIR for none. Sprays of
    /// leaves reach out of most of the clumps on its top and sides and some underneath, see
    /// spray(), on twigs of `bark` too, rolled on their own so the rest grows as it always did.
    #[allow(clippy::too_many_arguments)]
    fn lobe(&self, t: &mut Parts, at: Vec3, radius: f32, flat: f32, canopy: Canopy, bark: u8, rng: &mut Rng) {
        let mut more = Rng(hash(rng.0 ^ 0x5b7a));
        let middle = radius * 0.6 * flat.max(0.65);
        if middle > LEAF_IN + 0.2 {
            t.cores.push(Shape::sphere(at, middle - LEAF_IN - 0.04, canopy.inner, AIR, false));
        }
        t.leaves.push(clump(at, middle, canopy.deep()));
        let count = (4.0 + 7.0 * (radius / 1.5).powi(2)).round() as usize;
        let spin = rng.next() * TAU;
        for k in 0..count {
            // Spread evenly over it from the top down, then jostled about
            let z = 0.95 - 1.45 * (k as f32 + 0.5) / count as f32;
            let ring = (1.0 - z * z).max(0.0).sqrt();
            let a = spin + k as f32 * 2.399_963;
            let dir = normalize(add([ring * a.cos(), ring * a.sin(), z], scale(rng.direction(0.0), 0.25)));
            let size = (radius * rng.range(0.32, 0.48) * (0.5 + 0.5 * flat)).max(0.22);
            let reach = radius - size * rng.range(0.7, 1.0);
            let center = add(at, [dir[0] * reach, dir[1] * reach, dir[2] * reach * flat]);
            // Those underneath, and some others, in the shade of the rest
            let shade = if dir[2] < -0.2 || rng.next() < 0.2 { canopy.shaded() } else { canopy };
            t.clump(center, size, shade);
            if bark != AIR && rng.next() < 0.35 {
                t.wood.push(Shape::wood(at, center, (radius * 0.04).max(0.04), 0.03, bark));
            }
            if more.next() < if dir[2] > -0.4 { 0.8 } else { 0.35 } {
                let way = normalize(add(dir, scale(more.direction(0.0), 0.35)));
                let from = add(center, [way[0] * size * 0.55, way[1] * size * 0.55, way[2] * size * 0.55 * flat]);
                let length = more.range(0.35, 0.6) * (radius / 1.5).clamp(0.6, 1.0);
                spray(t, from, way, length, shade, bark, &mut more);
            }
        }
    }

    /// A trunk from `foot` up to `top`, bending a little this way and that as it goes, `radius`
    /// thick at the foot and `taper` times that at the top, flaring out into roots at the foot
    #[allow(clippy::too_many_arguments)]
    fn trunk(&self, wood: &mut Vec<Shape>, foot: Vec3, top: Vec3, radius: f32, taper: f32, bark: (u8, u8), roots: usize, rng: &mut Rng) {
        let segments = 3;
        let wobble = (top[2] - foot[2]) * 0.05;
        let mut from = [foot[0], foot[1], foot[2] - 0.6];
        let mut r = radius;
        for i in 1..=segments {
            let t = i as f32 / segments as f32;
            let mut to = lerp3(foot, top, t);
            if i < segments {
                let a = rng.range(0.0, TAU);
                to[0] += a.cos() * wobble;
                to[1] += a.sin() * wobble;
            }
            let next = radius * (1.0 - (1.0 - taper) * t);
            wood.push(Shape::capsule(from, to, r, next, bark.0, bark.1, false));
            from = to;
            r = next;
        }
        let spin = rng.range(0.0, TAU);
        for k in 0..roots {
            let a = spin + (k as f32 + rng.range(-0.3, 0.3)) / roots as f32 * TAU;
            let out = radius * rng.range(2.0, 3.2);
            let start = [foot[0], foot[1], foot[2] + (radius * rng.range(0.8, 1.6)).min((top[2] - foot[2]) * 0.6)];
            let end = [foot[0] + a.cos() * out, foot[1] + a.sin() * out, foot[2] - 0.2];
            wood.push(Shape::capsule(start, end, radius * 0.5, radius * 0.12, bark.0, bark.1, false));
        }
    }

    /// A limb from `start` going `dir` for about `length` meters, curving up towards the light as
    /// it goes. Returns where it ends.
    #[allow(clippy::too_many_arguments)]
    fn limb(&self, wood: &mut Vec<Shape>, start: Vec3, dir: Vec3, length: f32, radius: f32, bark: (u8, u8), rng: &mut Rng) -> Vec3 {
        let elbow = add(start, scale(dir, length * 0.55));
        let mut up = add(dir, [0.0, 0.0, rng.range(0.3, 0.7)]);
        up = normalize(up);
        let end = add(elbow, scale(up, length * 0.5));
        wood.push(Shape::capsule(start, elbow, radius, radius * 0.75, bark.0, bark.1, false));
        wood.push(Shape::capsule(elbow, end, radius * 0.75, radius * 0.45, bark.0, bark.1, false));
        end
    }

    /// A broad-leaved tree, `size` times as big as most: a trunk standing clear of the leaves,
    /// splitting into limbs, each ending in a mass of leaves, with another over the top, so the
    /// crown is a cluster of them with clefts between
    #[allow(clippy::too_many_arguments)]
    fn leafy(&self, x: f32, y: f32, base: f32, size: f32, form: Form, lean: [f32; 2], bark: u8, canopy: Canopy, rng: &mut Rng) -> Vec<Shape> {
        let book = book();
        let f = match form {
            Form::Broad => &book.broad,
            Form::Spreading => &book.spreading,
            Form::Upright => &book.upright,
            Form::Blossom => &book.blossom,
        };
        let (height, spread, rise, lobe) = (rng.range(f.height[0], f.height[1]), rng.range(f.spread[0], f.spread[1]), rng.range(f.rise[0], f.rise[1]), rng.range(f.lobe[0], f.lobe[1]));
        let (height, spread, lobe) = (height * size, spread * size, lobe * size);
        let flat = f.flat;
        let radius = rng.range(f.trunk[0], f.trunk[1]) * size;
        let bark = (bark, if bark == WOOD { DEAD_WOOD } else { AIR });
        let tilt = rng.range(0.0, 0.25);
        let tilt_angle = rng.range(0.0, TAU);
        let foot = [x, y, base];
        let top = [x + (lean[0] + tilt_angle.cos() * tilt) * height, y + (lean[1] + tilt_angle.sin() * tilt) * height, base + height];

        let mut t = Parts::default();
        self.trunk(&mut t.wood, foot, top, radius, f.taper, bark, if size > 0.7 { 4 + (rng.next() * 1.99) as usize } else { 0 }, rng);

        // Broad ones fork lower into more limbs, with more masses of leaves along them, so the dome
        // is full rather than a ring of them round an empty middle
        let (limbs, low, along) = (f.limbs + (rng.next() * 2.99) as usize, f.fork, f.along);
        let spin = rng.range(0.0, TAU);
        let mut highest: f32 = top[2];
        for i in 0..limbs {
            let angle = spin + (i as f32 + rng.range(-0.25, 0.25)) / limbs as f32 * TAU;
            let dir = normalize([angle.cos(), angle.sin(), rise * rng.range(0.8, 1.2)]);
            let start = lerp3(foot, top, rng.range(low, 1.0));
            let length = spread * rng.range(0.85, 1.15);
            let end = self.limb(&mut t.wood, start, dir, length, radius * 0.6, bark, rng);
            let r = lobe * rng.range(0.85, 1.15);
            let at = add(end, [0.0, 0.0, r * 0.15]);
            highest = highest.max(at[2]);
            self.lobe(&mut t, at, r, flat, canopy, bark.0, rng);
            // Some with a branch hanging out under it, rolled on its own
            let mut hang = Rng(hash(rng.0 ^ 0x4a11));
            if hang.next() < 0.4 {
                let elbow = add(start, scale(dir, length * 0.55));
                hanging(&mut t, (elbow, end), [angle.cos(), angle.sin()], r + hang.range(0.8, 1.3), base + 2.8, canopy, bark.0, &mut hang);
            }
            // Now and then a smaller one partway along the limb
            if rng.next() < along {
                let mid = add(lerp3(start, end, rng.range(0.45, 0.65)), [0.0, 0.0, r * 0.3]);
                self.lobe(&mut t, mid, r * rng.range(0.55, 0.7), flat, canopy, bark.0, rng);
            }
        }
        if form == Form::Broad {
            // A ring of them over the middle, between the limbs and the top
            let spin = rng.range(0.0, TAU);
            for k in 0..3 {
                let a = spin + k as f32 / 3.0 * TAU;
                let r = lobe * rng.range(0.8, 0.95);
                let at = add(top, [a.cos() * spread * 0.42, a.sin() * spread * 0.42, (highest - top[2]) * 0.75 + r * 0.45]);
                t.wood.push(Shape::wood(top, at, radius * 0.45, radius * 0.25, bark.0));
                self.lobe(&mut t, at, r, flat, canopy, bark.0, rng);
            }
        }
        // Over the top, where the limbs come together
        let r = lobe * if form == Form::Blossom { 1.0 } else { rng.range(1.05, 1.3) };
        let up = if form == Form::Broad { (highest - top[2]) * 0.9 + r * 0.55 } else { (highest - top[2]) * 0.6 + r * 0.4 };
        let at = add(top, [rng.range(-0.3, 0.3) * size, rng.range(-0.3, 0.3) * size, up]);
        t.wood.push(Shape::wood(top, at, radius * 0.5, radius * 0.25, bark.0));
        self.lobe(&mut t, at, r, flat, canopy, bark.0, rng);
        t.shapes()
    }

    /// Now and then in the thick of the woods, a great old tree: a massive, mossy trunk on roots
    /// sprawling out over the ground, limbs as thick as most trees, and a huge crown
    fn ancient(&self, x: f32, y: f32, base: f32, rng: &mut Rng) -> Vec<Shape> {
        let size = rng.range(1.5, 1.85);
        let height = rng.range(3.0, 3.8) * size;
        let radius = rng.range(0.32, 0.4) * size;
        let bark = (WOOD, MOSS);
        let foot = [x, y, base];
        let top = [x + rng.range(-0.4, 0.4), y + rng.range(-0.4, 0.4), base + height];
        let mut canopy = Canopy::new(LEAVES_DARK, LEAVES_DARK, LEAVES);
        if rng.next() < 0.5 {
            canopy = canopy.speckled(FERN, 40.0);
        }
        // Where the leaves have turned, as red or golden as the rest
        if rng.next() < smoothstep(-0.2, 0.4, autumn(&self.settings, x, y)) {
            canopy = autumns([0, 2, 2, 3][(rng.next() * 3.99) as usize]);
        }

        let mut t = Parts::default();
        self.trunk(&mut t.wood, foot, top, radius, 0.6, bark, 6, rng);
        let limbs = 5 + (rng.next() * 2.99) as usize;
        let spin = rng.range(0.0, TAU);
        for i in 0..limbs {
            let angle = spin + (i as f32 + rng.range(-0.3, 0.3)) / limbs as f32 * TAU;
            let dir = normalize([angle.cos(), angle.sin(), rng.range(0.25, 0.7)]);
            let start = lerp3(foot, top, rng.range(0.65, 1.0));
            let end = self.limb(&mut t.wood, start, dir, rng.range(3.0, 4.2) * size * 0.75, radius * 0.5, bark, rng);
            let r = rng.range(1.5, 2.0) * size * 0.75;
            self.lobe(&mut t, add(end, [0.0, 0.0, r * 0.15]), r, 1.0, canopy, WOOD, rng);
        }
        let r = 2.2 * size * 0.75;
        let crown = add(top, [0.0, 0.0, r * 0.9]);
        t.wood.push(Shape::wood(top, crown, radius * 0.5, radius * 0.3, WOOD));
        self.lobe(&mut t, crown, r, 1.0, canopy, WOOD, rng);
        t.shapes()
    }

    /// Tall and slender with white bark, and small masses of light leaves close round its top half,
    /// with sky showing here and there between them
    fn birch(&self, x: f32, y: f32, base: f32, size: f32, rng: &mut Rng) -> Vec<Shape> {
        // Now and then one bent well over, rolled on its own from where the rest are rolled from
        let own = hash(rng.0 ^ 0xb1c4);
        let height = rng.range(6.0, 8.5) * size;
        let radius = rng.range(0.11, 0.16) * size.max(0.7);
        let mut top = [x + rng.range(-0.4, 0.4), y + rng.range(-0.4, 0.4), base + height];
        if unit(own) < 0.2 {
            let a = unit(own >> 16) * TAU;
            top[0] += a.cos() * height * 0.15;
            top[1] += a.sin() * height * 0.15;
        }
        let mut t = Parts::default();
        self.trunk(&mut t.wood, [x, y, base], top, radius * 1.2, 0.35, (BIRCH_BARK, BARK_DARK), if size > 0.7 { 3 } else { 0 }, rng);

        let canopy = if autumn(&self.settings, x, y) > 0.1 { autumns(0) } else { greens(2) };
        let branches = 6 + (rng.next() * 2.99) as usize;
        let spin = rng.range(0.0, TAU);
        let small = size.max(0.6);
        for i in 0..branches {
            let along = 0.45 + 0.45 * (i as f32 + rng.next()) / branches as f32;
            let angle = spin + i as f32 * 2.4;
            let dir = normalize([angle.cos(), angle.sin(), rng.range(0.6, 1.2)]);
            let start = lerp3([x, y, base], top, along);
            let length = rng.range(0.5, 0.9) * (1.3 - along * 0.6) * size;
            let end = add(start, scale(dir, length));
            t.wood.push(Shape::wood(start, end, radius * 0.4, radius * 0.2, BIRCH_BARK));
            self.lobe(&mut t, end, rng.range(0.6, 0.85) * (1.15 - along * 0.4) * small, 1.0, canopy, AIR, rng);
        }
        self.lobe(&mut t, add(top, [0.0, 0.0, 0.2]), 0.6 * small, 1.0, canopy, AIR, rng);
        t.shapes()
    }

    /// A narrow flame of leaves on a trunk: limbs sweeping steeply up all round it, each a long
    /// spray of leaves, the low ones bulging out and the high ones drawn in to the tip, so it's
    /// widest a third of the way up and its outline is streaked upwards rather than lumpy
    fn poplar(&self, x: f32, y: f32, base: f32, size: f32, canopy: Canopy, rng: &mut Rng) -> Vec<Shape> {
        let height = rng.range(7.5, 10.0) * size;
        let width = rng.range(1.0, 1.3) * size.max(0.6);
        let mut t = Parts::default();
        let top = [x + rng.range(-0.2, 0.2), y + rng.range(-0.2, 0.2), base + height * 0.8];
        self.trunk(&mut t.wood, [x, y, base], top, 0.22 * size.max(0.6), 0.4, (WOOD, DEAD_WOOD), if size > 0.7 { 4 } else { 0 }, rng);
        let bottom = base + 1.6 * size.max(0.6);
        let summit = base + height;
        let at = |z: f32| {
            let p = lerp3([x, y, base], top, ((z - base) / (height * 0.8)).min(1.0));
            [p[0], p[1], z]
        };
        // How far out it reaches `along` the way up from the bottom of the leaves to the tip
        let profile = |along: f32| width * (std::f32::consts::PI * (0.16 + 0.84 * along.clamp(0.0, 1.0))).sin().max(0.0).powf(0.65);
        let up = |along: f32| bottom + (summit - bottom) * along;
        // The middle, in shade, so no sky shows through, going nearly up to the tip
        let core = width * 0.5;
        let (low, high) = (up(0.06), up(0.9));
        t.cores.push(Shape::capsule(at(low), at(high), (core - LEAF_IN - 0.04).max(0.05), 0.05, canopy.inner, AIR, false));
        t.leaves.push(leafy_shape(Shape::capsule(at(low), at(high), core, (profile(0.9) * 0.6).max(0.22), canopy.body, AIR, false), canopy.deep()));
        let sprays = 8 + (rng.next() * 3.99) as usize;
        let spin = rng.range(0.0, TAU);
        for k in 0..sprays {
            let a = spin + k as f32 * 2.399_963;
            let out = [a.cos(), a.sin(), 0.0];
            // From low down, or partway up, to somewhere up towards the tip, its outer side
            // following the outline, and one of them right up to the tip
            let from = if k == 0 { rng.range(0.3, 0.45) } else { rng.range(0.0, 0.45) };
            let to = if k == 0 { 0.97 } else { (from + rng.range(0.45, 0.7)).min(rng.range(0.9, 0.97)) };
            let (w0, w1) = (profile(from), profile(to).max(0.3));
            let (r0, r1) = (w0 * rng.range(0.45, 0.55), (w1 * 0.5).max(0.2));
            let a0 = add(at(up(from) + r0 * 0.5), scale(out, w0 - r0));
            let a1 = add(at(up(to)), scale(out, (w1 - r1).max(0.0)));
            let shade = if from < 0.12 || rng.next() < 0.2 { canopy.shaded() } else { canopy };
            let solid = |r: f32| r - LEAF_IN.min(r * 0.5) - 0.1;
            if solid(r0) > 0.12 {
                t.cores.push(Shape::capsule(a0, a1, solid(r0), solid(r1).max(0.05), canopy.inner, AIR, false));
            }
            t.leaves.push(leafy_shape(Shape::capsule(a0, a1, r0, r1, canopy.body, AIR, false), shade));
        }
        t.shapes()
    }

    /// A thick, short trunk with limbs arching out, each ending in a mass of leaves, from which
    /// long curtains of leaves hang down nearly to the ground, `size` times as big as most
    pub(super) fn willow(&self, x: f32, y: f32, base: f32, size: f32, rng: &mut Rng) -> Vec<Shape> {
        let height = rng.range(2.4, 3.2) * size;
        let radius = rng.range(0.3, 0.42) * size.max(0.8);
        let top = [x + rng.range(-0.4, 0.4), y + rng.range(-0.4, 0.4), base + height];
        let mut t = Parts::default();
        let mut strands = Vec::new();
        self.trunk(&mut t.wood, [x, y, base], top, radius * 1.2, 0.75, (WOOD, DEAD_WOOD), 5, rng);
        let canopy = Canopy::new(LEAVES, WILLOW, LEAVES_LIME);

        let limbs = 4 + (rng.next() * 2.99) as usize;
        for i in 0..limbs {
            let angle = (i as f32 + rng.range(-0.3, 0.3)) / limbs as f32 * TAU;
            let dir = normalize([angle.cos(), angle.sin(), rng.range(0.5, 0.9)]);
            let end = add(top, scale(dir, rng.range(1.6, 2.4) * size));
            t.wood.push(Shape::wood(top, end, radius * 0.5, radius * 0.25, WOOD));
            self.lobe(&mut t, end, rng.range(0.8, 1.1) * size.max(0.8), 0.85, canopy, AIR, rng);

            // Strands hanging down from round the mass at its end, drifting outwards a little,
            // with narrow leaves along them
            for _ in 0..(7 + (rng.next() * 3.99) as usize) {
                let a = angle + rng.range(-0.9, 0.9);
                let mut point = add(lerp3(top, end, rng.range(0.7, 1.0)), [a.cos() * rng.range(0.4, 1.0), a.sin() * rng.range(0.4, 1.0), -0.4]);
                let length = rng.range(1.6, 3.0).min(point[2] - base - 0.3).max(0.5);
                let shade = if rng.next() < 0.6 { WILLOW } else { LEAVES };
                let out = [a.cos(), a.sin(), 0.0];
                for _ in 0..3 {
                    let next = add(point, [out[0] * 0.06, out[1] * 0.06, -length / 3.0]);
                    strands.push(Shape::capsule(point, next, 0.06, 0.05, shade, FERN, false));
                    let middle = lerp3(point, next, 0.5);
                    for side in [-1.0, 1.0] {
                        let across = [-out[1] * side, out[0] * side, 0.0];
                        strands.push(Shape::leaf(add(middle, scale(across, 0.07)), add(across, [0.0, 0.0, -1.5]), out, 0.32, 0.09, shade, FERN));
                    }
                    point = next;
                }
            }
        }
        t.leaves.append(&mut strands);
        t.shapes()
    }

    /// A pine: a straight trunk tapering to a spire, with whorls of branches all the way up it,
    /// each branch a bough thick with needles, lighter at their tips, longest at the bottom.
    /// Spruces are narrow, their boughs drooping, firs broader and darker with level boughs. In the
    /// snow, snow lies along the top of each bough.
    fn conifer(&self, x: f32, y: f32, base: f32, spruce: bool, snowy: bool, rng: &mut Rng) -> Vec<Shape> {
        // Rolled on their own, from where the rest are rolled from: the odd old giant, and some
        // with fresher tips
        let own = hash(rng.0 ^ 0xc0f1);
        let young = rng.next() < 0.15;
        let size = if young { rng.range(0.4, 0.6) } else { rng.range(0.85, 1.15) * if unit(own) < 0.07 { 1.3 } else { 1.0 } };
        let fresh = unit(own >> 16) < 0.3;
        let (height, crown, droop, needles) = if spruce {
            (rng.range(8.0, 13.0), rng.range(1.5, 2.0), 0.4, Canopy::new(PINE, PINE, if fresh { LEAVES } else { LEAVES_DARK }))
        } else {
            (rng.range(7.0, 11.0), rng.range(2.0, 2.7), 0.15, Canopy::new(PINE, LEAVES_DARK, if fresh { LEAVES_LIME } else { LEAVES }))
        };
        let (height, crown) = (height * size, crown * size);
        let radius = rng.range(0.18, 0.26) * size.max(0.6);
        let top = [x + rng.range(-0.2, 0.2), y + rng.range(-0.2, 0.2), base + height];
        let mut wood = Vec::new();
        self.trunk(&mut wood, [x, y, base], top, radius * 1.2, 0.25, (WOOD, BARK_DARK), if young { 0 } else { 4 }, rng);
        let (mut boughs, mut snow) = (Vec::new(), Vec::new());

        let spacing = (0.75 * size).max(0.45);
        let lowest = base + height * rng.range(0.14, 0.24);
        let spin = rng.range(0.0, TAU);
        let mut z = lowest;
        let mut i = 0;
        // Whorls closer together towards the top, so the spire is thick with needles
        while z < base + height * 0.96 {
            let t = (z - lowest) / (base + height - lowest);
            i += 1;
            let reach = (crown * (1.0 - 0.9 * t) * rng.range(0.85, 1.1)).max(0.3);
            let around = lerp3([x, y, base], top, (z - base) / height);
            let count = if reach > 1.0 { 6 } else if reach > 0.6 { 5 } else { 4 };
            for k in 0..count {
                let a = spin + i as f32 * 0.7 + (k as f32 + rng.range(-0.2, 0.2)) / count as f32 * TAU;
                let root = [around[0], around[1], z];
                let length = reach * rng.range(0.85, 1.1);
                let tip = [root[0] + a.cos() * length, root[1] + a.sin() * length, z - length * droop + 0.1];
                let thick = (length * 0.3).clamp(0.2, 0.5);
                boughs.push(leafy_shape(Shape::capsule(root, tip, thick, 0.1, needles.body, AIR, false), needles));
                if snowy {
                    let up = [0.0, 0.0, thick * 0.55];
                    snow.push(Shape::capsule(add(root, up), add(tip, [0.0, 0.0, 0.08]), thick * 0.75, 0.07, SNOW, AIR, false));
                }
            }
            z += spacing * (1.0 - 0.45 * t) + rng.range(-0.1, 0.1);
        }
        // The spire
        boughs.push(leafy_shape(Shape::capsule(top, add(top, [0.0, 0.0, 0.8 * size]), 0.16, 0.04, needles.body, AIR, false), needles));
        if snowy {
            snow.push(Shape::sphere(add(top, [0.0, 0.0, 0.2]), 0.14, SNOW, AIR, false));
        }
        wood.append(&mut boughs);
        wood.append(&mut snow);
        wood
    }

    /// A jungle giant: a tall trunk on buttress roots, a broad, flat-topped crown of glossy leaves
    /// spread wide over everything else, now and then in flower, and vines hanging down from it
    pub(super) fn jungle_tree(&self, x: f32, y: f32, base: f32, rng: &mut Rng) -> Vec<Shape> {
        let height = rng.range(9.0, 15.0);
        let radius = rng.range(0.35, 0.55);
        let spread = rng.range(3.0, 4.5);
        let top = [x + rng.range(-0.8, 0.8), y + rng.range(-0.8, 0.8), base + height];
        let mut t = Parts::default();
        self.trunk(&mut t.wood, [x, y, base], top, radius * 1.3, 0.6, (BARK_DARK, DEAD_WOOD), 0, rng);
        // Buttress roots, tall fins of wood down the foot of the trunk
        for i in 0..5 {
            let angle = i as f32 / 5.0 * TAU + rng.range(-0.4, 0.4);
            let out = rng.range(1.4, 2.0);
            let foot = [x + angle.cos() * out, y + angle.sin() * out, base - 0.3];
            for k in 0..3 {
                let up = [x, y, base + 0.8 + k as f32 * 0.5];
                t.wood.push(Shape::wood(up, lerp3(foot, [x, y, base - 0.3], k as f32 * 0.15), radius * 0.45, 0.1, BARK_DARK));
            }
        }
        let mut canopy = Canopy::new(LEAVES_DARK, LEAVES, if rng.next() < 0.4 { LEAVES_LIME } else { FERN });
        let flower = [AIR, AIR, FLOWER_RED, FLOWER_PINK, FLOWER_YELLOW][(rng.next() * 4.99) as usize];
        if flower != AIR {
            canopy = canopy.speckled(flower, rng.range(14.0, 30.0));
        }
        let around = 5 + (rng.next() * 2.99) as usize;
        let spin = rng.range(0.0, TAU);
        for i in 0..=around {
            let angle = spin + i as f32 / around as f32 * TAU + rng.range(-0.3, 0.3);
            let d = if i == around { 0.0 } else { spread * rng.range(0.7, 1.0) };
            let r = if i == around { rng.range(1.8, 2.2) } else { rng.range(1.4, 1.8) };
            let at = [top[0] + angle.cos() * d, top[1] + angle.sin() * d, top[2] + rng.range(-0.3, 0.5) - d * 0.12];
            if i < around {
                t.wood.push(Shape::wood([top[0], top[1], top[2] - 1.5], [at[0], at[1], at[2] - 0.5], 0.22, 0.1, BARK_DARK));
            }
            // Flatter than most, lying along the top of the jungle
            self.lobe(&mut t, at, r, 0.6, canopy, AIR, rng);
        }
        for _ in 0..9 {
            let angle = rng.next() * TAU;
            let d = spread * rng.range(0.5, 1.2);
            let start = [top[0] + angle.cos() * d, top[1] + angle.sin() * d, top[2] - 0.6];
            let end = [start[0] + rng.range(-0.2, 0.2), start[1] + rng.range(-0.2, 0.2), start[2] - rng.range(2.5, height * 0.6)];
            t.wood.push(Shape::capsule(start, end, 0.07, 0.04, VINE, LEAVES_DARK, false));
        }
        t.shapes()
    }

    /// A tree of the dry lands at the edge of the desert: a crooked trunk forking low into a few
    /// limbs leaning out and up, under one wide, flat crown like a parasol
    fn acacia(&self, x: f32, y: f32, base: f32, rng: &mut Rng) -> Vec<Shape> {
        let size = rng.range(0.8, 1.15);
        let radius = rng.range(0.16, 0.24) * size;
        let fork = [x + rng.range(-0.3, 0.3), y + rng.range(-0.3, 0.3), base + rng.range(1.2, 2.0) * size];
        let crown = base + rng.range(3.8, 5.0) * size;
        let mut t = Parts::default();
        self.trunk(&mut t.wood, [x, y, base], fork, radius, 0.8, (WOOD, DEAD_WOOD), 3, rng);
        let mut canopy = Canopy::new(LEAVES_DARK, LEAVES, WILLOW);
        if rng.next() < 0.25 {
            canopy = canopy.speckled(FLOWER_YELLOW, 40.0);
        }

        let limbs = 2 + (rng.next() * 1.99) as usize;
        let spin = rng.range(0.0, TAU);
        let mut ends = Vec::new();
        for i in 0..limbs {
            let angle = spin + (i as f32 + rng.range(-0.2, 0.2)) / limbs as f32 * TAU;
            let out = rng.range(1.2, 2.4) * size;
            let end = [fork[0] + angle.cos() * out, fork[1] + angle.sin() * out, crown + rng.range(-0.3, 0.3)];
            // Crooked: out one way, then up another
            let bend = angle + rng.range(-0.6, 0.6);
            let elbow = add(lerp3(fork, end, 0.5), [bend.cos() * 0.4, bend.sin() * 0.4, -0.3]);
            t.wood.push(Shape::wood(fork, elbow, radius * 0.75, radius * 0.55, WOOD));
            t.wood.push(Shape::wood(elbow, end, radius * 0.55, radius * 0.3, WOOD));
            ends.push(end);
        }
        // A wide, flat mass of leaves over each limb, and more filling out the parasol between them
        let middle = scale(ends.iter().fold([0.0; 3], |a, &e| add(a, e)), 1.0 / ends.len() as f32);
        for &end in &ends {
            self.lobe(&mut t, add(end, [0.0, 0.0, 0.3]), rng.range(1.4, 1.9) * size, 0.45, canopy, WOOD, rng);
        }
        self.lobe(&mut t, add(middle, [rng.range(-0.5, 0.5), rng.range(-0.5, 0.5), 0.45]), rng.range(1.3, 1.7) * size, 0.45, canopy, WOOD, rng);
        t.shapes()
    }

    /// A smaller tree of the jungle, growing up in the shade between the giants: a slim, crooked
    /// trunk and a few masses of glossy leaves
    pub(super) fn jungle_sapling(&self, x: f32, y: f32, base: f32, rng: &mut Rng) -> Vec<Shape> {
        let mut canopy = Canopy::new(LEAVES_DARK, LEAVES, if rng.next() < 0.5 { LEAVES_LIME } else { FERN });
        if rng.next() < 0.3 {
            canopy = canopy.speckled(FERN, 40.0);
        }
        let height = rng.range(2.5, 4.0);
        let top = [x + rng.range(-0.5, 0.5), y + rng.range(-0.5, 0.5), base + height];
        let mut t = Parts::default();
        self.trunk(&mut t.wood, [x, y, base], top, rng.range(0.1, 0.15), 0.6, (BARK_DARK, AIR), 0, rng);
        let spin = rng.range(0.0, TAU);
        let limbs = 2 + (rng.next() * 1.99) as usize;
        for i in 0..limbs {
            let angle = spin + i as f32 / limbs as f32 * TAU;
            let start = lerp3([x, y, base], top, rng.range(0.6, 0.85));
            let end = add(start, [angle.cos() * rng.range(0.7, 1.1), angle.sin() * rng.range(0.7, 1.1), rng.range(0.4, 0.9)]);
            t.wood.push(Shape::wood(start, end, 0.07, 0.04, BARK_DARK));
            self.lobe(&mut t, end, rng.range(0.7, 1.0), 0.75, canopy, AIR, rng);
        }
        self.lobe(&mut t, add(top, [0.0, 0.0, 0.3]), rng.range(0.9, 1.2), 0.75, canopy, AIR, rng);
        t.shapes()
    }

    /// A bush: a few lumpy masses of leaves huddled together, in the colors of the trees round it,
    /// dark with red berries in the woods, or covered in flowers in the meadows. In the thick of
    /// the broad-leaved woods, `woods` from 0 to 1, mostly a bigger shrub, see shrub().
    pub(super) fn bush(&self, x: f32, y: f32, ground: f32, meadow: f32, woods: f32, r: u32) -> Object {
        let mut rng = Rng(r);
        if rng.next() < woods * 0.85 {
            let shapes = self.shrub(x, y, ground, &mut rng);
            return Object::new(shapes, rng.0);
        }
        let size = rng.range(0.45, 0.9);
        let flowering = rng.next() < meadow;
        let canopy = if flowering {
            let flower = [FLOWER_BLUE, FLOWER_PINK, FLOWER_WHITE, FLOWER_YELLOW][(rng.next() * 3.99) as usize];
            greens((rng.next() * 2.99) as usize).speckled(flower, rng.range(50.0, 80.0))
        } else if rng.next() < 0.35 {
            Canopy::new(LEAVES_DARK, LEAVES, FERN).speckled(FLOWER_RED, 22.0)
        } else {
            self.canopy(x, y, &mut rng)
        };
        let mut t = Parts::default();
        for _ in 0..(2 + (rng.next() * 2.99) as usize) {
            let center = [x + rng.range(-0.7, 0.7) * size, y + rng.range(-0.7, 0.7) * size, ground + size * 0.4];
            self.lobe(&mut t, center, size * rng.range(0.6, 1.0), 1.0, canopy, AIR, &mut rng);
        }
        Object::new(t.shapes(), rng.0)
    }

    /// A shrub of the woods' undergrowth, filling the gaps between the trunks: a big mass of leaves
    /// with smaller ones round it, a little wider than high, in patches of one bright color or
    /// another where the leaves have turned, and fresh lime green elsewhere
    fn shrub(&self, x: f32, y: f32, ground: f32, rng: &mut Rng) -> Vec<Shape> {
        let size = rng.range(0.65, 1.1);
        let turned = smoothstep(-0.4, 0.4, autumn(&self.settings, x, y));
        // Patches of a color, reds the most common, with others mixed in
        let patch = unit(hash3((x / 9.0).floor() as i32 as u32, (y / 9.0).floor() as i32 as u32, self.settings.seed ^ 0x5b0b));
        let pick = if rng.next() < 0.6 { patch } else { rng.next() };
        let mut canopy = if rng.next() < turned * 0.9 {
            shrubs([0, 0, 0, 1, 1, 2, 2, 3, 4][(pick * 8.99) as usize])
        } else {
            [greens(2), shrubs(4), shrubs(3)][(pick * 2.99) as usize]
        };
        // Red ones speckled pale, like the berries and the last of the blossom on them
        if canopy.body == LEAVES_RED && rng.next() < 0.6 {
            canopy = canopy.speckled(if rng.next() < 0.5 { FLOWER_PINK } else { FLOWER_WHITE }, rng.range(18.0, 34.0));
        }
        let mut t = Parts::default();
        let lobes = 3 + (rng.next() * 2.99) as usize;
        let spin = rng.range(0.0, TAU);
        for k in 0..lobes {
            let a = spin + k as f32 * 2.4;
            let (d, r) = if k == 0 { (0.0, size * rng.range(0.85, 1.05)) } else { (size * rng.range(0.7, 1.15), size * rng.range(0.55, 0.8)) };
            self.lobe(&mut t, [x + a.cos() * d, y + a.sin() * d, ground + r * 0.5], r, 0.85, canopy, AIR, rng);
        }
        t.shapes()
    }

    /// Where the tree in the cell `cx`, `cy` of the scatter trees are placed by would stand, if
    /// there is one, in meters
    pub(super) fn tree_spot(&self, cx: i32, cy: i32) -> [f32; 2] {
        let r = hash3(cx as u32, cy as u32, self.settings.seed ^ TREE_SALT);
        [(cx as f32 + unit(r)) * TREE_CELL, (cy as f32 + unit(r >> 16)) * TREE_CELL]
    }

    /// Whether a tree could be standing within `room` meters of `x`, `y`
    pub(super) fn near_tree(&self, x: f32, y: f32, room: f32) -> bool {
        let (cx, cy) = ((x / TREE_CELL).floor() as i32, (y / TREE_CELL).floor() as i32);
        (-1..=1).any(|dy| {
            (-1..=1).any(|dx| {
                let p = self.tree_spot(cx + dx, cy + dy);
                (p[0] - x).hypot(p[1] - y) < room
            })
        })
    }

    /// Something lying on the forest floor: a fallen log, mossy and with mushrooms growing on it,
    /// sometimes with the roots it was torn up by, or the stump of a tree long gone
    pub(super) fn deadwood(&self, x: f32, y: f32, ground: f32, r: u32) -> Option<Object> {
        let mut rng = Rng(r);
        let mut s = Vec::new();
        if rng.next() < 0.6 {
            let length = rng.range(2.5, 5.0);
            let angle = rng.range(0.0, TAU);
            let along = [angle.cos(), angle.sin(), 0.0];
            let half = length * 0.5;
            // Keeps clear of standing trees all along it
            if [-half, 0.0, half].iter().any(|&d| self.near_tree(x + along[0] * d, y + along[1] * d, 1.6)) {
                return None;
            }
            let radius = rng.range(0.18, 0.32);
            let end = |d: f32| {
                let (px, py) = (x + along[0] * d, y + along[1] * d);
                [px, py, height_at(&self.settings, px, py).min(ground + 0.6) + radius * 0.4]
            };
            let (a, b) = (end(-half), end(half));
            let wood = if rng.next() < 0.5 { WOOD } else { DEAD_WOOD };
            s.push(Shape::capsule(a, b, radius, radius * 0.85, wood, BARK_DARK, false));
            // Moss along its top, and the odd bracket of mushrooms on its side
            s.push(Shape::capsule(add(a, [0.0, 0.0, radius * 0.45]), add(b, [0.0, 0.0, radius * 0.4]), radius * 0.75, radius * 0.6, MOSS, FERN, true));
            for _ in 0..(rng.next() * 3.5) as usize {
                let t = rng.range(0.15, 0.85);
                let at = lerp3(a, b, t);
                let side = if rng.next() < 0.5 { 1.0 } else { -1.0 };
                let out = [-along[1] * side, along[0] * side, 0.0];
                let cap = rng.range(0.08, 0.14);
                s.insert(0, Shape::leaf(add(at, add(scale(out, radius * 0.95), [0.0, 0.0, rng.range(-0.05, 0.1)])), out, [0.0, 0.0, 1.0], cap * 2.0, cap * 1.6, MUSHROOM_STEM, MUSHROOM_CAP));
            }
            // A broken-off branch or two
            for _ in 0..(rng.next() * 2.5) as usize {
                let at = lerp3(a, b, rng.range(0.2, 0.8));
                let dir = normalize([along[0] * 0.5 + rng.range(-0.6, 0.6), along[1] * 0.5 + rng.range(-0.6, 0.6), rng.range(0.4, 1.0)]);
                s.push(Shape::wood(at, add(at, scale(dir, rng.range(0.5, 1.0))), radius * 0.35, radius * 0.15, wood));
            }
            // Torn up by the roots, which stand up on end at its foot with earth still in them
            if rng.next() < 0.35 {
                let plate = add(a, scale(along, -radius * 0.6));
                s.push(Shape::leaf(add(plate, [0.0, 0.0, radius * 0.8]), [0.0, 0.0, 1.0], along, radius * 5.0, radius * 4.5, DIRT, WOOD));
            }
        } else {
            if self.near_tree(x, y, 1.4) {
                return None;
            }
            let radius = rng.range(0.25, 0.45);
            let height = rng.range(0.4, 0.9);
            let top = [x, y, ground + height];
            self.trunk(&mut s, [x, y, ground], top, radius, 0.9, (WOOD, MOSS), 4, &mut rng);
            // Its sawn or rotted top, paler, and mushrooms round its foot
            s.insert(0, Shape::leaf(add(top, [0.0, 0.0, 0.02]), [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], radius * 1.8, radius * 1.8, DEAD_WOOD, WOOD));
            if rng.next() < 0.5 {
                s.extend(self.mushrooms(x + radius * 1.4, y, ground, &mut rng));
            }
        }
        Some(Object::new(s, rng.0))
    }

    /// A boulder or two half sunk in the forest floor, or, `big`, an outcrop of great lumps of
    /// rock huddled together. Over the top of each lies a thick, lumpy blanket of moss, as leafy
    /// as the crowns, with tufts of grass growing out of it, and on outcrops ferns and a few
    /// flowers. `moss` in 255 is how far down their sides it creeps.
    pub(super) fn mossy_rock(&self, x: f32, y: f32, ground: f32, big: bool, moss: u8, r: u32) -> Object {
        let mut rng = Rng(r);
        let heading = rng.range(0.0, TAU);
        let along = [heading.cos(), heading.sin(), 0.0];
        let side = [-along[1], along[0], 0.0];
        // Where each lump is, how big along, across and up, and how far it's tipped up
        let mut lumps = Vec::new();
        let count = if big { 3 + (rng.next() * 2.99) as usize } else { 1 + (rng.next() * 1.7) as usize };
        let length = if big { rng.range(4.0, 6.5) } else { rng.range(1.0, 1.8) };
        for k in 0..count {
            let radii = if big {
                let tall = if k == count / 2 { rng.range(2.3, 3.0) } else { rng.range(1.6, 2.4) };
                [rng.range(1.3, 1.9), rng.range(1.1, 1.5), tall]
            } else {
                let s = if k == 0 { rng.range(1.0, 1.6) } else { rng.range(0.55, 0.9) };
                [s * rng.range(1.0, 1.3), s * rng.range(0.8, 1.0), s * rng.range(0.8, 1.05)]
            };
            let u = if count == 1 { 0.0 } else { (k as f32 / (count - 1) as f32 - 0.5) * length } + rng.range(-0.3, 0.3);
            let v = rng.range(-0.6, 0.6) * if big { 1.0 } else { 0.5 };
            let (px, py) = (x + along[0] * u + side[0] * v, y + along[1] * u + side[1] * v);
            // Sunk into the ground, most of it showing, on a slope by its lower side
            let g = if k == 0 && !big { ground } else { height_at(&self.settings, px, py).min(ground + 0.4).max(ground - 0.6) };
            let center = [px, py, g + radii[2] * rng.range(0.25, 0.45)];
            let turn = rng.range(-0.5, 0.5);
            let dir = [along[0] * turn.cos() - along[1] * turn.sin(), along[0] * turn.sin() + along[1] * turn.cos(), 0.0];
            lumps.push(stone(center, dir, radii, rng.range(-0.25, 0.25), moss));
        }

        let mut blanket = Vec::new();
        let mut plants = Vec::new();
        let mut tops = Vec::new();
        for lump in &lumps {
            let Some((axes, radii)) = lump.flat else { continue };
            let reach = lump.radius_a;
            // Clumps of moss on its top, sitting low on its lumpy surface and running together into
            // a thick carpet, about enough of them to cover what faces up
            let clumps = (radii[0] * radii[1] * 2.0 / 0.1).round().clamp(6.0, 56.0) as usize;
            let scale_of = (reach / 1.5).clamp(0.8, 1.15);
            for _ in 0..clumps {
                let z: f32 = rng.range(0.5, 1.0);
                let a = rng.range(0.0, TAU);
                let ring = (1.0 - z * z).sqrt();
                let local = [ring * a.cos() * radii[0], ring * a.sin() * radii[1], z * radii[2]];
                let offset = (0..3).fold([0.0; 3], |o, i| add(o, scale(axes[i], local[i])));
                let normal = normalize((0..3).fold([0.0; 3], |n, i| add(n, scale(axes[i], local[i] / (radii[i] * radii[i])))));
                if normal[2] < 0.74 - moss as f32 / 255.0 * 0.2 {
                    continue;
                }
                let point = add(lump.a, offset);
                let surface = add(point, scale(offset, rock_noise(point) * lump.rough / reach));
                let size = rng.range(0.3, 0.46) * scale_of;
                let shade = if normal[2] < 0.8 { MOSSY.shaded() } else { MOSSY };
                blanket.push(clump(sub(surface, scale(normal, size * 0.78)), size, shade));
                let top = add(surface, scale(normal, size * 0.2));
                if normal[2] > 0.75 {
                    tops.push(top);
                }
            }
        }
        // Grass growing out of the moss in tufts, and on outcrops a fern or two and flowers
        for (k, &top) in tops.iter().enumerate() {
            let roll = rng.next();
            if roll < 0.2 {
                for _ in 0..(5 + (rng.next() * 5.99) as usize) {
                    let lean = rng.direction(0.0);
                    let foot = add(top, [rng.range(-0.1, 0.1), rng.range(-0.1, 0.1), -0.08]);
                    let tip = add(foot, scale(normalize([lean[0] * 0.4, lean[1] * 0.4, 1.0]), rng.range(0.2, 0.45)));
                    plants.push(Shape::capsule(foot, tip, 0.035, 0.02, GRASS_BLADE, GRASS_TIP, false));
                }
            } else if roll < 0.26 {
                let color = [FLOWER_YELLOW, FLOWER_WHITE, FLOWER_PINK][k % 3];
                for _ in 0..3 {
                    let foot = add(top, [rng.range(-0.2, 0.2), rng.range(-0.2, 0.2), -0.05]);
                    let head = add(foot, [0.0, 0.0, rng.range(0.12, 0.25)]);
                    plants.push(Shape::sphere(head, 0.05, color, AIR, false));
                    plants.push(Shape::capsule(foot, head, 0.02, 0.02, GRASS_BLADE, AIR, false));
                }
            } else if big && roll > 0.97 {
                plants.extend(self.fern(top[0], top[1], top[2] - 0.1, &mut rng));
            }
        }
        lumps.append(&mut blanket);
        lumps.append(&mut plants);
        Object::new(lumps, rng.0)
    }
}

/// A lump of rock `radii` meters along, across and up from `center`, its long side going `along`
/// tipped up by `tilt`, lumpy all over, weathered as rock() says, with `moss` on its top
pub(super) fn stone(center: Vec3, along: Vec3, radii: Vec3, tilt: f32, moss: u8) -> Shape {
    let side = normalize([-along[1], along[0], 0.0]);
    let along = normalize([along[0] * tilt.cos(), along[1] * tilt.cos(), tilt.sin()]);
    let up = cross(along, side);
    let reach = radii[0].max(radii[1]).max(radii[2]);
    let rough = (0.15 + 0.12 * reach).min(0.45);
    Shape {
        a: center,
        b: center,
        radius_a: reach,
        radius_b: reach,
        flat: Some(([along, side, up], radii)),
        boxed: None,
        material: ROCK,
        accent: TEMPLE_DARK,
        ragged: false,
        placement: Placement::Above,
        pattern: Pattern::Rock(moss),
        rough: 0.0,
        floor: f32::MIN,
        min: center.map(|v| v - reach),
        max: center.map(|v| v + reach),
    }
    .roughened(rough, center[2] - reach - 1.0)
}

/// How far a rock's surface at `p` is pushed out or in, -1 to 1 of its roughness: swellings and
/// hollows about as big as a boulder, smaller knobs over them, and here and there a crack
fn rock_noise(p: Vec3) -> f32 {
    let swell = noise3(p[0] / 1.1, p[1] / 1.1, p[2] / 0.9, 0x70c4) * 0.6;
    let knobs = noise3(p[0] / 0.35, p[1] / 0.35, p[2] / 0.3, 0x4b0b) * 0.3;
    let crack = noise3(p[0] / 0.8 + p[2] * 0.3, p[1] / 0.8, p[2] / 1.6, 0xc4ac).abs();
    (swell + knobs - (0.12 - crack).max(0.0) * 6.0).clamp(-1.0, 1.0)
}

/// Whether a rock holds `p`, `depth` being as Shape::depth() works it out: everything well inside
/// it, and out to its lumpy, cracked surface, see rock_noise()
pub(super) fn rock_holds(shape: &Shape, p: Vec3, depth: f32) -> bool {
    let margin = shape.rough / shape.radius_a.max(0.1);
    let d = depth.sqrt();
    if d < 1.0 - margin {
        return true;
    }
    if d > 1.0 + margin {
        return false;
    }
    d < 1.0 + rock_noise(p) * margin
}

/// What a voxel `p` of a rock is: weathered stone, pale on its knobs, browner and darker down in
/// its hollows, darkest in the cracks, flecked with other stone, and with a film of moss over what
/// faces up, as far down its sides as `moss` in 255 says. Deep inside it's all one stone, so
/// bricks there needn't be stored voxel by voxel. `h` is a hash of where it is.
pub(super) fn rock(shape: &Shape, moss: u8, p: Vec3, voxel: f32, h: u32) -> u8 {
    let reach = shape.radius_a.max(0.1);
    let d = shape.depth(p, voxel).sqrt();
    if (1.0 - d) * reach > shape.rough + 0.2 {
        return shape.material;
    }
    let lump = rock_noise(p);
    let normal = match &shape.flat {
        Some((axes, half)) => {
            let e = sub(p, shape.a);
            normalize((0..3).fold([0.0; 3], |n, i| add(n, scale(axes[i], dot(axes[i], e) / (half[i] * half[i]).max(1e-4)))))
        }
        None => outside(shape, p).2,
    };
    let grain = unit(h >> 8);
    let up = normal[2] + lump * 0.2 + (grain - 0.5) * 0.25;
    if moss > 0 && up > 1.0 - moss as f32 / 255.0 * 0.4 {
        return if grain < 0.55 { MOSS } else { JUNGLE_GRASS };
    }
    // Faint streaks along it, as if it had been laid down in layers long ago and worn since
    let streak = ((p[2] + lump * 0.35) * 7.0).sin() * 0.1;
    let worn = lump + streak + (grain - 0.5) * 0.15;
    if worn < -0.5 {
        DEAD_WOOD
    } else if worn < -0.05 {
        shape.accent
    } else if worn > 0.3 {
        TEMPLE_STONE
    } else if grain < 0.05 {
        STONE
    } else {
        shape.material
    }
}

// What trees are grown from, as assets\trees.json has it

/// How the trees of the broad-leaved woods, their crowns and the shrubs under them are grown: each
/// number as the code had it, unless assets\trees.json says otherwise. Read again when that's
/// saved, for the strips of the world built after. Materials are ids, see assets\models\palette.txt.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TreeBook {
    /// What share of trees in each land, "woods", "jungle", "desert" and "snow", are hand-made
    /// ones from assets\models\trees\<land>\, 0 to 1: none unless it's said
    pub hand_made: std::collections::BTreeMap<String, f32>,
    /// How likely each kind of broad-leaved tree is next to the others: a broad oak or maple and an
    /// upright one more and less likely in groves, by how much, one in flower less likely where the
    /// leaves have turned
    pub kinds: KindWeights,
    /// Of the broad-leaved trees, how many are young, and how big young and grown ones are next to
    /// most
    pub young: f32,
    pub young_size: [f32; 2],
    pub grown_size: [f32; 2],
    pub broad: FormBook,
    pub spreading: FormBook,
    pub upright: FormBook,
    pub blossom: FormBook,
    /// The crowns' leaves, deep inside, the body and the tips: green ones, ones turned in autumn,
    /// and the shrubs under trees whose leaves have turned
    pub greens: [[u8; 3]; 3],
    pub autumn: [[u8; 3]; 4],
    pub shrubs: [[u8; 3]; 5],
    /// How likely a crown's in flower, a red one and the rest, and how thick the blossom is, in
    /// leaves of 256
    pub bloom_red: f32,
    pub bloom: f32,
    pub bloom_speckles: [f32; 2],
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KindWeights {
    pub broad: [f32; 2],
    pub upright: [f32; 2],
    pub spreading: f32,
    pub birch: f32,
    pub blossom: [f32; 2],
    pub poplar: f32,
    pub willow: f32,
}

/// A form of broad-leaved tree: how tall its trunk is, how far its limbs reach and how steeply they
/// rise, how big the masses of leaves at their ends are, in meters at its size, as ranges; how flat
/// its crown is; how thick its trunk is and how much it tapers; how many limbs it has at the
/// fewest, how far up the trunk they fork, from 0 to 1, and how likely a smaller mass of leaves
/// partway along each is
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FormBook {
    pub height: [f32; 2],
    pub spread: [f32; 2],
    pub rise: [f32; 2],
    pub lobe: [f32; 2],
    pub flat: f32,
    pub trunk: [f32; 2],
    pub taper: f32,
    pub limbs: usize,
    pub fork: f32,
    pub along: f32,
}

impl Default for TreeBook {
    fn default() -> Self {
        let canopy = |c: Canopy| [c.inner, c.body, c.tip];
        let form = |height, spread, rise, lobe, flat, trunk, limbs, fork, along| FormBook { height, spread, rise, lobe, flat, trunk, taper: 0.7, limbs, fork, along };
        TreeBook {
            hand_made: ["woods", "jungle", "desert", "snow"].iter().map(|l| (l.to_string(), 0.0)).collect(),
            kinds: KindWeights { broad: [0.3, 0.35], upright: [0.38, -0.25], spreading: 0.06, birch: 0.07, blossom: [0.05, -0.04], poplar: 0.03, willow: 0.02 },
            young: 0.12,
            young_size: [0.45, 0.65],
            grown_size: [0.8, 1.0],
            broad: form([2.0, 2.7], [2.9, 3.6], [0.22, 0.45], [1.45, 1.8], 0.78, [0.3, 0.4], 5, 0.7, 0.75),
            spreading: form([2.2, 3.0], [1.8, 2.6], [0.35, 0.8], [1.3, 1.7], 1.0, [0.22, 0.32], 3, 0.8, 0.4),
            upright: form([2.6, 3.4], [1.7, 2.3], [0.8, 1.2], [1.35, 1.65], 1.0, [0.22, 0.32], 3, 0.8, 0.4),
            blossom: form([1.8, 2.4], [1.8, 2.4], [0.25, 0.6], [1.0, 1.3], 0.75, [0.22, 0.32], 3, 0.8, 0.4),
            greens: GREENS.map(canopy),
            autumn: AUTUMN.map(canopy),
            shrubs: SHRUBS.map(canopy),
            bloom_red: 0.35,
            bloom: 0.12,
            bloom_speckles: [16.0, 36.0],
        }
    }
}

impl Default for KindWeights {
    fn default() -> Self {
        TreeBook::default().kinds
    }
}

impl Default for FormBook {
    fn default() -> Self {
        TreeBook::default().broad
    }
}

/// Where the trees' numbers are read from
pub fn book_path() -> std::path::PathBuf {
    crate::assets::root().parent().map_or_else(|| "trees.json".into(), |p| p.join("trees.json"))
}

/// The trees' numbers, and the hand-made trees of each land, as assets\trees.json and
/// assets\models\trees have them, read once and again after reload_trees()
struct Book {
    numbers: TreeBook,
    /// Each land's hand-made trees: the boxes each is made of, in meters from the middle of its foot
    hand: std::collections::BTreeMap<String, Vec<Vec<([f32; 3], [f32; 3], u8)>>>,
}

static BOOK: std::sync::RwLock<Option<std::sync::Arc<Book>>> = std::sync::RwLock::new(None);

/// Reads the trees' numbers and hand-made trees again as the next are grown, as when they've been
/// saved
pub fn reload_trees() {
    *BOOK.write().unwrap_or_else(|e| e.into_inner()) = None;
}

fn the_book() -> std::sync::Arc<Book> {
    if let Some(b) = BOOK.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return b.clone();
    }
    let numbers = if crate::assets::enabled() {
        std::fs::read_to_string(book_path()).ok().and_then(|t| match serde_json::from_str::<TreeBook>(&t) {
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("{}: {e}. Using the trees as the code has them.", book_path().display());
                None
            }
        })
    } else {
        None
    }
    .unwrap_or_default();
    let mut hand = std::collections::BTreeMap::new();
    for (land, share) in &numbers.hand_made {
        if *share > 0.0 {
            hand.insert(land.clone(), hand_made_trees(land));
        }
    }
    let book = std::sync::Arc::new(Book { numbers, hand });
    *BOOK.write().unwrap_or_else(|e| e.into_inner()) = Some(book.clone());
    book
}

fn book() -> TreeBookRef {
    TreeBookRef(the_book())
}

struct TreeBookRef(std::sync::Arc<Book>);

impl std::ops::Deref for TreeBookRef {
    type Target = TreeBook;
    fn deref(&self) -> &TreeBook {
        &self.0.numbers
    }
}

/// The hand-made trees of `land`, each .vox in assets\models\trees\<land>\, as boxes of a material
/// in meters from the middle of the bottom of its file, or from its pivot if a .json beside it
/// says where that is
fn hand_made_trees(land: &str) -> Vec<Vec<([f32; 3], [f32; 3], u8)>> {
    let dir = crate::assets::root().join("trees").join(land);
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut out = Vec::new();
    let mut paths: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("vox"))).collect();
    paths.sort();
    for path in paths {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Ok(file) = crate::vox::read(&bytes) else { continue };
        let g = &file.grid;
        let map = crate::assets::material_map_of(&file.palette);
        let vpm = 16.0;
        let middle = [g.size[0] as f32 * 0.5, g.size[1] as f32 * 0.5, 0.0];
        // Runs along x of one material, then those alike in rows after one another joined
        let mut boxes: Vec<([u32; 3], [u32; 3], u8)> = Vec::new();
        for z in 0..g.size[2] {
            let mut rows: Vec<(u32, u32, u32, u8, u32)> = Vec::new();
            for y in 0..g.size[1] {
                let mut x = 0;
                while x < g.size[0] {
                    let m = map[g.get([x, y, z]) as usize];
                    if m == AIR {
                        x += 1;
                        continue;
                    }
                    let start = x;
                    while x < g.size[0] && map[g.get([x, y, z]) as usize] == m {
                        x += 1;
                    }
                    if let Some(r) = rows.iter_mut().find(|r| r.0 == start && r.1 == x && r.3 == m && r.2 + r.4 == y) {
                        r.4 += 1;
                    } else {
                        rows.push((start, x, y, m, 1));
                    }
                }
            }
            boxes.extend(rows.into_iter().map(|(x0, x1, y, m, h)| ([x0, y, z], [x1, y + h, z + 1], m)));
        }
        let to_m = |v: [u32; 3]| [0, 1, 2].map(|a| (v[a] as f32 - middle[a]) / vpm);
        out.push(boxes.into_iter().map(|(lo, hi, m)| (to_m(lo), to_m(hi), m)).collect());
    }
    out
}

/// A hand-made tree for `land` at `x`, `y` on ground `base` meters high, as many in every hundred
/// of its trees as assets\trees.json says, picked by `r`; None for one grown the usual way. Rolled
/// on its own, so the trees grown the usual way are just as they would be.
fn hand_made(land: &str, x: f32, y: f32, base: f32, r: u32) -> Option<Vec<Shape>> {
    let book = the_book();
    let share = book.numbers.hand_made.get(land).copied().unwrap_or(0.0);
    if share <= 0.0 {
        return None;
    }
    let trees = book.hand.get(land).filter(|t| !t.is_empty())?;
    let pick = |salt: u32| hash(r ^ salt) as f32 / u32::MAX as f32;
    if pick(0x6a11) >= share {
        return None;
    }
    let tree = &trees[(pick(0x3c55) * trees.len() as f32) as usize % trees.len()];
    // Turned a quarter at a time, so its voxels stay on the world's
    let turn = (pick(0x51d0) * 4.0) as u32 % 4;
    let spin = |p: [f32; 3]| match turn {
        0 => p,
        1 => [-p[1], p[0], p[2]],
        2 => [-p[0], -p[1], p[2]],
        _ => [p[1], -p[0], p[2]],
    };
    Some(
        tree.iter()
            .map(|(lo, hi, m)| {
                let (a, b) = (spin(*lo), spin(*hi));
                let lo = [a[0].min(b[0]) + x, a[1].min(b[1]) + y, lo[2] + base];
                let hi = [a[0].max(b[0]) + x, a[1].max(b[1]) + y, hi[2] + base];
                Shape::block(lo, hi, *m, AIR)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Branches hanging out of crowns stay over one's head, all of their wood and nearly all of their
    /// leaves, their wood goes before every solid middle of leaves so it's joined to the limb, and
    /// the broad-leaved trees that have them grow the same every time, sprays of leaves and all
    #[test]
    fn hanging_branches_over_ones_head() {
        let canopy = GREENS[0];
        let mut hung = 0;
        for r in 0..200u32 {
            let mut rng = Rng(hash(r));
            let mut t = Parts::default();
            t.cores.push(Shape::sphere([0.0, 0.0, 6.0], 0.5, canopy.inner, AIR, false));
            let (base, lowest) = (0.0, 2.8);
            let elbow = [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(4.0, 6.0)];
            let end = add(elbow, [rng.range(0.5, 2.0), rng.range(-0.5, 0.5), rng.range(0.0, 1.0)]);
            hanging(&mut t, (elbow, end), [1.0, 0.0], rng.range(1.5, 3.5), base + lowest, canopy, WOOD, &mut rng);
            assert!(t.boughs.len() == 4 && t.boughs.iter().all(|s| s.material == WOOD));
            for s in t.boughs.iter().chain(&t.wood) {
                assert!(s.a[2].min(s.b[2]) >= lowest - 0.3, "wood {:?} to {:?} hanging under {lowest} m", s.a, s.b);
            }
            for s in &t.leaves {
                assert!(s.min[2] >= lowest - 0.7, "leaves hanging down to {} m", s.min[2]);
            }
            let shapes = t.shapes();
            assert_eq!(shapes[0].material, WOOD, "the boughs go first");
            hung += 1;
        }
        assert_eq!(hung, 200);
        let settings = TerrainSettings { width_m: 16, height_m: 64, voxels_per_meter: 4, seed: 1, grass_tufts: false };
        let (terrain, _) = generate_terrain(&settings, [0, 0], &RiverCache::default());
        for r in 0..24u32 {
            let a = terrain.wild_tree(40.0, 40.0, 30.0, r);
            let b = terrain.wild_tree(40.0, 40.0, 30.0, r);
            assert_eq!(a.shapes.len(), b.shapes.len());
            assert!(a.shapes.iter().zip(&b.shapes).all(|(p, q)| p.a == q.a && p.b == q.b && p.radius_a == q.radius_a && p.material == q.material));
        }
    }

    /// A hash of the trees, bushes, dead wood and rocks grown at many spots, every number of every
    /// shape of them: so a change to how they're grown, or to where their numbers come from, shows
    pub(crate) fn grown_hash() -> u64 {
        let settings = TerrainSettings { width_m: 64, height_m: 64, voxels_per_meter: 4, seed: 1, grass_tufts: false };
        let (terrain, _) = generate_terrain(&settings, [0, 0], &RiverCache::default());
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |v: f32| {
            h = (h ^ v.to_bits() as u64).wrapping_mul(0x0100_0000_01b3);
        };
        let mut objects = Vec::new();
        for i in 0..400u32 {
            // Spots all over the landscape, near and far, in every kind of land
            let (x, y) = ((i % 20) as f32 * 97.3 - 600.0, (i / 20) as f32 * 89.1 - 700.0);
            let base = 20.0 + (i % 7) as f32;
            let r = i.wrapping_mul(0x9e37_79b9);
            objects.push(terrain.wild_tree(x, y, base, r));
            objects.push(terrain.tree(x, y, base, r ^ 1));
            objects.push(terrain.bush(x, y, base, 0.5, 0.5, r ^ 2));
            objects.extend(terrain.deadwood(x, y, base, r ^ 3));
            objects.push(terrain.mossy_rock(x, y, base, i % 2 == 0, MOSS, r ^ 4));
        }
        for o in &objects {
            for s in &o.shapes {
                for v in s.a.iter().chain(&s.b).chain(&[s.radius_a, s.radius_b]) {
                    eat(*v);
                }
                if let Some((axes, half)) = &s.flat {
                    for v in axes.iter().flatten().chain(half) {
                        eat(*v);
                    }
                }
                if let Some(half) = &s.boxed {
                    for v in half {
                        eat(*v);
                    }
                }
                eat(s.material as f32);
                eat(s.accent as f32);
            }
        }
        h
    }

    /// The newer kinds of tree placed over a square `side` meters across round `at` of the land of
    /// `seed`, as the world's built: each, and where its foot is, in meters
    fn grown_in(seed: u32, at: [f32; 2], side: u32) -> Vec<(Species, [f32; 2])> {
        grown_with_height(seed, at, side).into_iter().map(|(s, p, _)| (s, p)).collect()
    }

    /// The same, with how high each reaches over its foot
    fn grown_with_height(seed: u32, at: [f32; 2], side: u32) -> Vec<(Species, [f32; 2], f32)> {
        let settings = TerrainSettings { width_m: 64, height_m: 64, voxels_per_meter: 2, seed, grass_tufts: false };
        let origin = at.map(|v| ((v - side as f32 * 0.5) * 2.0).floor() as i64);
        let terrain = place_for(&settings, origin, [side * 2, side * 2], &RiverCache::default());
        terrain
            .objects
            .iter()
            .filter_map(|o| {
                let (species, foot) = o.species?;
                terrain.inside(foot[0], foot[1]).then(|| (species, foot, o.max[2] - height_at(&settings, foot[0], foot[1])))
            })
            .collect()
    }

    /// Each of the newer kinds of tree grows where it belongs, and only there: the jungle's giants
    /// in the jungle, Joshua trees in the desert and baobabs at its edge, larches and snags among the
    /// pines and in the snow, oaks, beeches and maples in the milder woods, cypresses by the rivers,
    /// mangroves on the Sunken Reach's shores, the dreaming realm's in its halves and rime trees in
    /// the frozen realm
    #[test]
    fn new_kinds_grow_in_their_lands() {
        let settings = TerrainSettings { width_m: 64, height_m: 64, voxels_per_meter: 2, seed: 1, grass_tufts: false };
        let mut found: std::collections::HashMap<Species, usize> = Default::default();
        for (seed, at) in sample_spots() {
            let s = TerrainSettings { seed, ..settings };
            let land = land_of(seed);
            for (species, [x, y]) in grown_in(seed, at, 320) {
                *found.entry(species).or_default() += 1;
                let c = climate(&s, x, y);
                let fits = match species {
                    Species::Kapok | Species::Banyan => c.jungle > 0.4,
                    Species::Joshua => c.desert > 0.4,
                    Species::Baobab => c.desert > 0.05 && c.desert < 0.6,
                    Species::Rime => c.snow > 0.4,
                    Species::Snag | Species::Larch => land == Land::Normal || land == Land::Ice || land == Land::Sky,
                    Species::Mangrove => c.desert + c.jungle > 0.15 || land == Land::Water,
                    Species::Dreambloom => land == Land::Dream && dream_blood(x, y) < 0.5,
                    Species::Bloodthorn => land == Land::Dream && dream_blood(x, y) > 0.5,
                    Species::Oak | Species::Beech | Species::Maple | Species::Cypress => c.jungle.max(c.desert).max(c.snow) < 0.6 && land != Land::Dream,
                };
                assert!(fits, "a {} at {x:.0}, {y:.0} of {land:?} land, {:.2} jungle, {:.2} desert, {:.2} snow", species.name(), c.jungle, c.desert, c.snow);
            }
        }
        println!("{:?}", found);
        for species in Species::ALL {
            assert!(found.get(&species).is_some_and(|&n| n > 0), "no {} anywhere: {found:?}", species.name());
        }
    }

    /// Where one of each of the newer kinds stands, and how many there are in all, for looking at
    /// them in the game with `--set at=x,y --set view_tree=1`: `cargo test --release tree_spots --
    /// --ignored --nocapture`
    #[test]
    #[ignore]
    fn tree_spots() {
        // A few of each, the biggest first, out in the land they belong to
        let mut each: std::collections::BTreeMap<String, Vec<(f32, String)>> = Default::default();
        for (seed, at) in sample_spots() {
            for (species, [x, y], high) in grown_with_height(seed, at, 320) {
                each.entry(species.name().to_string()).or_default().push((high, format!("{seed:#x} {x:.1},{y:.1} {high:.1} m")));
            }
        }
        for (name, mut spots) in each {
            spots.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("{name} ({}): {}", spots.len(), spots.iter().take(4).map(|s| s.1.clone()).collect::<Vec<_>>().join("; "));
            // And all of them, with `TREE_SPOTS=1`
            if std::env::var("TREE_SPOTS").is_ok() {
                for (_, s) in &spots {
                    println!("spot {name}: {s}");
                }
            }
        }
    }

    /// Views of one of each of the newer kinds round `TREE_VIEWS=seed,x,y`, for `--script tour`: a
    /// grown one near there, from whichever of sixteen ways round it has the fewest other things
    /// between it and the eye, far enough off to see all of it, the eye a little up: `cargo test
    /// --release tree_views -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn tree_views() {
        let Ok(asked) = std::env::var("TREE_VIEWS") else { return };
        let n: Vec<f32> = asked.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let seed = asked.split(',').next().and_then(|s| s.trim().strip_prefix("0x").map_or_else(|| s.trim().parse().ok(), |h| u32::from_str_radix(h, 16).ok())).unwrap();
        let at = [n[n.len() - 2], n[n.len() - 1]];
        // At the game's own size of voxel, so what grows where is just as it is there
        let settings = TerrainSettings { width_m: 64, height_m: 64, voxels_per_meter: 16, seed, grass_tufts: false };
        let origin = at.map(|v| ((v - 100.0) * 16.0).floor() as i64);
        let terrain = place_for(&settings, origin, [3200, 3200], &RiverCache::default());
        let sea = sea_level_m(&settings);
        let tall = |o: &Object| o.max[2] - height_at(&settings, (o.min[0] + o.max[0]) * 0.5, (o.min[1] + o.max[1]) * 0.5) > 2.5;
        let mut views = Vec::new();
        for species in Species::ALL {
            let mut found: Vec<(&Object, [f32; 2], f32)> = terrain.objects.iter().filter_map(|o| o.species.filter(|s| s.0 == species).map(|(_, f)| (o, f, o.max[2] - height_at(&settings, f[0], f[1])))).filter(|(_, f, _)| (f[0] - at[0]).abs() < 85.0 && (f[1] - at[1]).abs() < 85.0).collect();
            if found.is_empty() {
                continue;
            }
            // Grown, not the biggest nor a sapling, standing as clear of other trees as any
            found.sort_by(|a, b| a.2.total_cmp(&b.2));
            let grown = &found[found.len() / 3..(found.len() * 5 / 6).max(found.len() / 3 + 1)];
            let crowded = |o: &Object, foot: [f32; 2], r: f32| terrain.objects.iter().filter(|p| !std::ptr::eq(*p, o) && tall(p) && p.max[0] > foot[0] - r && p.min[0] < foot[0] + r && p.max[1] > foot[1] - r && p.min[1] < foot[1] + r).count();
            let &(subject, foot, high) = grown.iter().min_by_key(|g| crowded(g.0, g.1, 9.0)).unwrap();
            let ground = height_at(&settings, foot[0], foot[1]);
            let target = [foot[0], foot[1], ground + high * 0.5];
            let far = (high * 1.3).max((subject.max[0] - subject.min[0]).max(subject.max[1] - subject.min[1]) * 1.2).max(8.0) + 3.0;
            let mut best: Option<(usize, String)> = None;
            for k in 0..16 {
                let a = k as f32 / 16.0 * TAU;
                let eye_xy = [foot[0] + a.cos() * far, foot[1] + a.sin() * far];
                let eye_ground = height_at(&settings, eye_xy[0], eye_xy[1]);
                let up = (high * 0.4).clamp(2.0, 10.0);
                let eye = [eye_xy[0], eye_xy[1], eye_ground.max(sea) + up];
                let blocked = (1..24)
                    .map(|i| lerp3(eye, target, i as f32 / 24.0))
                    .filter(|p| p[2] < height_at(&settings, p[0], p[1]) || terrain.objects.iter().any(|o| !std::ptr::eq(o, subject) && (0..3).all(|j| p[j] > o.min[j] && p[j] < o.max[j])))
                    .count()
                    + (eye_ground < sea + 0.3) as usize * 6;
                let d = sub(target, eye);
                let pitch = d[2].atan2(d[0].hypot(d[1])).to_degrees();
                // Not looking steeply up or down a slope at it
                let blocked = blocked + if pitch.abs() > 15.0 { 8 } else { 0 };
                let view = format!("{:.1},{:.1},{:.1},{:.0},{pitch:.0}", eye[0], eye[1], up, d[1].atan2(d[0]).to_degrees());
                if best.as_ref().is_none_or(|b| blocked < b.0) {
                    best = Some((blocked, view));
                }
            }
            let (blocked, view) = best.unwrap();
            println!("{}: at {:.1},{:.1}, {high:.1} m high, {blocked} of 23 blocked: {view}", species.name(), foot[0], foot[1]);
            views.push(view);
        }
        println!("tour={}", views.join(";"));
    }

    /// Squares of land to look for each kind of tree in, a seed and a middle: the jungle, the
    /// desert, its edge, the snow and the milder woods, the widest river near the start, and the
    /// realms' lands
    fn sample_spots() -> Vec<(u32, [f32; 2])> {
        let settings = TerrainSettings { width_m: 64, height_m: 64, voxels_per_meter: 2, seed: 1, grass_tufts: false };
        let mut spots: Vec<(u32, [f32; 2])> = ["jungle", "desert", "snow", "autumn", "temperate"].iter().filter_map(|k| find_climate(&settings, k, [160.0, 160.0])).map(|at| (1, at)).collect();
        // The edge of the desert, out from its middle
        let desert = find_climate(&settings, "desert", [160.0, 160.0]).unwrap();
        let edge = (1..80).map(|k| [desert[0] + k as f32 * 16.0, desert[1]]).find(|p| {
            let c = climate(&settings, p[0], p[1]);
            c.desert > 0.2 && c.desert < 0.4 && c.jungle < 0.2
        });
        spots.extend(edge.map(|e| (1, e)));
        let finder = Terrain::around(&settings, [0.0; 2], [1.0; 2]);
        spots.extend(finder.widest_river_near([112.0, 112.0], &RiverCache::default()).map(|r| (1, r)));
        // The realms': the dreaming realm's either side of its divide, the frozen realm and the
        // Sunken Reach's islands
        spots.push((0xF200_0001, [120.0, 100.0]));
        spots.push((0xF200_0001, [400.0, 100.0]));
        spots.push((0xF300_0001, [112.0, 112.0]));
        let reach = TerrainSettings { seed: 0xF400_0001, ..settings };
        let island = (0..400).map(|k| [(k % 20) as f32 * 40.0, (k / 20) as f32 * 40.0]).find(|p| height_at(&reach, p[0], p[1]) > sea_level_m(&reach) + 1.0).unwrap();
        spots.push((0xF400_0001, island));
        spots
    }

    /// The trees placed over a square are the same whichever strips round it were placed first, as
    /// the world's built a strip at a time: each by itself, from where it is
    #[test]
    fn new_kinds_grow_the_same_in_any_order() {
        let settings = TerrainSettings { width_m: 64, height_m: 64, voxels_per_meter: 2, seed: 1, grass_tufts: false };
        let at = find_climate(&settings, "autumn", [160.0, 160.0]).unwrap();
        let near = |list: Vec<(Species, [f32; 2])>| {
            let mut kept: Vec<String> = list.into_iter().filter(|(_, p)| (p[0] - at[0]).abs() < 40.0 && (p[1] - at[1]).abs() < 40.0).map(|(s, p)| format!("{s:?} {:.3} {:.3}", p[0], p[1])).collect();
            kept.sort();
            kept
        };
        let one = near(grown_in(1, at, 128));
        let left = grown_in(1, [at[0] - 40.0, at[1]], 128);
        let right = grown_in(1, [at[0] + 40.0, at[1]], 128);
        let mut both: Vec<(Species, [f32; 2])> = right.into_iter().chain(left).collect();
        both.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
        let mut two = near(both);
        two.dedup();
        assert!(!one.is_empty());
        assert_eq!(one, two);
        // And each grown twice comes out the same
        let (terrain, _) = generate_terrain(&TerrainSettings { width_m: 16, voxels_per_meter: 4, ..settings }, [0, 0], &RiverCache::default());
        for species in Species::ALL {
            let a = terrain.grow_species(species, at[0], at[1], 30.0, 77, true);
            let b = terrain.grow_species(species, at[0], at[1], 30.0, 77, true);
            assert_eq!(a.shapes.len(), b.shapes.len());
            assert!(a.shapes.iter().zip(&b.shapes).all(|(p, q)| p.a == q.a && p.b == q.b && p.radius_a == q.radius_a && p.material == q.material), "{}", species.name());
        }
    }

    /// Grows a tree with `grow` at a spot of the milder lands, in a world of its own at the game's
    /// size of voxel, fells it as the game does and takes it out of the world: how it came down, how
    /// many voxels it was, and how many of wood, leaves, blossom, moss or snow are left over a meter
    /// above its foot, hanging in the air
    fn felled(grow: &dyn Fn(&Terrain, f32, f32, f32) -> Object) -> (crate::felling::Kind, usize, usize) {
        use crate::gather::{is_trunk, tree_at};
        let settings = TerrainSettings { width_m: 32, height_m: 64, voxels_per_meter: 16, seed: 1, grass_tufts: false };
        let at = find_climate(&TerrainSettings { voxels_per_meter: 2, ..settings }, "temperate", [160.0, 160.0]).unwrap();
        let n = 24 * 16;
        let origin = at.map(|v| (((v - 12.0) * 16.0) as i64).div_euclid(8) * 8);
        let heights = Heights::new(&settings, origin, [n, n], 16);
        let mut terrain = Terrain::new(&settings, &heights);
        let (cx, cy) = (n as i64 / 2, n as i64 / 2);
        let (x, y) = ((origin[0] + cx) as f32 / 16.0 + 0.5 / 16.0, (origin[1] + cy) as f32 / 16.0 + 0.5 / 16.0);
        let column = terrain.column(&heights, cx, cy);
        let ground = (column.height + 1) as f32 / 16.0;
        let object = grow(&terrain, x, y, ground);
        let (lo, hi) = (object.min, object.max);
        // The land as it'd be with no tree, to tell what's left of the tree from what grows there
        terrain.index_objects();
        let bare = terrain.build_from(&heights, 0, settings.size()[2]);
        terrain.objects = vec![object];
        terrain.index_objects();
        let mut world = terrain.build_from(&heights, 0, settings.size()[2]);
        let foot = column.height as i64 + 1;
        let hit = (foot..foot + 48).find(|&z| is_trunk(world.material_at(cx, cy, z))).map(|z| [cx, cy, z]).expect("a trunk over its foot");
        let start = std::time::Instant::now();
        let tree = tree_at(&world, hit, &|_| false).unwrap_or_else(|| {
            let round: Vec<u8> = (hit[2] - 3..hit[2] + 3).map(|z| world.material_at(cx, cy, z)).collect();
            panic!("no tree to fell at {hit:?}, its foot at {foot}, {round:?} under and over where it was hit")
        });
        println!("  found it to fell in {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        let plan = crate::felling::plan(&world, tree, None, nalgebra::Vector3::x());
        let (kind, size) = (plan.kind, plan.size);
        for (b, list) in &plan.cut {
            let mut brick = crate::bases::read_brick(&world, *b);
            for &k in list {
                brick[k] = AIR;
            }
            world.set_brick(*b, &brick);
        }
        let to = |v: f32, i: usize| ((v * 16.0) as i64 - origin[i]).clamp(0, n as i64 - 1);
        let mut left = 0;
        let mut what: std::collections::BTreeMap<u8, (usize, i64, i64)> = Default::default();
        for vy in to(lo[1], 1)..=to(hi[1], 1) {
            for vx in to(lo[0], 0)..=to(hi[0], 0) {
                for z in foot + 16..(hi[2] * 16.0) as i64 + 2 {
                    let m = world.material_at(vx, vy, z);
                    if m != AIR && m != bare.material_at(vx, vy, z) {
                        left += 1;
                        let d = ((vx - cx).pow(2) + (vy - cy).pow(2)).isqrt();
                        let e = what.entry(m).or_insert((0, i64::MAX, 0));
                        *e = (e.0 + 1, e.1.min(z - foot), e.2.max(d));
                    }
                }
            }
        }
        if left > 0 {
            println!("  left, by material: (count, lowest over its foot, furthest out) {what:?}");
        }
        (kind, size, left)
    }

    /// Every kind of tree comes down whole when it's felled, leaves, blossom, moss and the snow on
    /// its boughs and all, the biggest of each too, and falls its own way: a Joshua tree swaying back
    /// like a palm, a snag snapping off over its stump, the grey-barked beech and kapok as any other.
    /// A stray voxel or so where the tip of a twig has parted from it is let be.
    #[test]
    fn every_kind_comes_down_whole() {
        const STRAY: usize = 3;
        use crate::felling::Kind;
        let oldest = (0..400u32).max_by(|&a, &b| kinds::age(a).total_cmp(&kinds::age(b))).unwrap();
        let mut failed = Vec::new();
        for species in Species::ALL {
            for r in [oldest, 5] {
                let (kind, size, left) = felled(&|t, x, y, g| {
                    let mut o = t.grow_species(species, x, y, g, r, true);
                    // In the snow, as larches and snags are, with snow on them
                    if matches!(species, Species::Larch | Species::Snag) {
                        let mut rng = Rng(r);
                        let shapes = if species == Species::Larch { t.larch(x, y, g, kinds::age(r), true, &mut rng) } else { t.snag(x, y, g, kinds::age(r), true, &mut rng) };
                        o = Object::new(shapes, rng.0);
                    }
                    o
                });
                let want = match species {
                    Species::Joshua => Kind::Palm,
                    Species::Snag => Kind::Dead,
                    _ => Kind::Broad,
                };
                println!("{} ({:.2}): {size} voxels, {left} left, {kind:?}", species.name(), kinds::age(r));
                if left > STRAY || kind != want {
                    failed.push(format!("{} grown from {r}: {left} voxels left hanging of {size}, coming down {kind:?}", species.name()));
                }
            }
        }
        // And the older kinds: the woods' broad-leaved trees, pines in the snow, willows, palms and
        // the jungle's giants
        let older: [(&str, &dyn Fn(&Terrain, f32, f32, f32) -> Object); 6] = [
            ("broad-leaved", &|t, x, y, g| t.wild_tree(x, y, g, 3)),
            ("broad-leaved", &|t, x, y, g| t.wild_tree(x, y, g, 11)),
            ("snowy pine", &|t, x, y, g| {
                let mut rng = Rng(9);
                Object::new(t.conifer(x, y, g, true, true, &mut rng), rng.0)
            }),
            ("willow", &|t, x, y, g| {
                let mut rng = Rng(4);
                Object::new(t.willow(x, y, g, 1.2, &mut rng), rng.0)
            }),
            ("ancient", &|t, x, y, g| {
                let mut rng = Rng(6);
                Object::new(t.ancient(x, y, g, &mut rng), rng.0)
            }),
            ("jungle giant", &|t, x, y, g| {
                let mut rng = Rng(8);
                Object::new(t.jungle_tree(x, y, g, &mut rng), rng.0)
            }),
        ];
        for (name, grow) in older {
            let (kind, size, left) = felled(grow);
            println!("{name}: {size} voxels, {left} left, {kind:?}");
            if left > STRAY {
                failed.push(format!("{name}: {left} voxels left hanging of {size}"));
            }
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }

    /// Trees grow as they always have, whatever their numbers are read from: their numbers as the
    /// code has them, and written to assets\trees.json and read back
    #[test]
    fn trees_grow_as_they_did() {
        let h = grown_hash();
        println!("trees grown: {h:016x}");
        assert_eq!(h, 0x69dd_ecc2_ac00_5ee0, "the trees grown changed");
        let book = TreeBook::default();
        let back: TreeBook = serde_json::from_str(&serde_json::to_string_pretty(&book).unwrap()).unwrap();
        assert_eq!(back, book);
        // The file the game ships with is the code's numbers
        let shipped: TreeBook = serde_json::from_str(&std::fs::read_to_string(book_path()).unwrap()).unwrap();
        assert_eq!(shipped, book, "assets\\trees.json isn't the code's numbers");
    }
}
