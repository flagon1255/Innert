//! What a shot or a blow can strike on a creature: a few capsules shaped and placed as it's drawn,
//! its head, its body and each of its limbs, going with its pose as it walks, strikes and flinches,
//! rather than one ball round its middle. A ball round a skeleton's middle left its head and its
//! legs sticking out of it, so a shot to the head went through, and reached out into the air at
//! its sides, so one past it struck. A shot or a blow landing on the capsules of its head is a
//! headshot, which is a critical hit, see combat.rs.
//!
//! A capsule reaches a little past what it's round, and round a broad chest or a beast's whole
//! body far enough to swallow the head beside it, so where a shot meets both a head's capsules and
//! the rest's, it's followed through the shapes themselves to see which it truly comes to first,
//! see ray_over().
//!
//! Each kind's capsules are worked out once from the shapes its frames, or its jointed pieces, are
//! made of: one round each of its bones' shapes, see fit(). What it holds, a blade, a bow, a
//! staff, isn't part of it. Dragons, avians and gargoyles are made of jointed pieces of their own,
//! and each piece's capsules are fitted round its shapes the same way, see dragons::hit_pieces()
//! and avians::hit_pieces(); the great serpents and the krakens give their own, see Animal::hull().

use std::sync::OnceLock;

use nalgebra::{UnitQuaternion, Vector3};

use super::{Animal, FRAMES, Look, Part, frame_parts};
use crate::worldgen::material::AIR;

type V = Vector3<f64>;

/// The least a capsule's radius is, in meters, so nothing's ever too thin to strike
const THINNEST: f64 = 0.06;

/// How much of the length of a fish or a shark, from its snout, is its head
const SNOUT: f64 = 0.3;

/// A capsule: the line from `a` to `b` and everything within `r` of it, in meters about a creature
/// or a piece of one, or in voxels in the world. `head` if it's the head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub a: V,
    pub b: V,
    pub r: f64,
    pub head: bool,
}

impl Capsule {
    pub fn new(a: V, b: V, r: f64, head: bool) -> Capsule {
        Capsule { a, b, r, head }
    }

    /// Placed in the world, in voxels: turned by `turn`, `k` times as big, then moved to `at`
    pub fn placed(&self, at: V, turn: UnitQuaternion<f64>, k: f64) -> Capsule {
        Capsule { a: at + turn * self.a * k, b: at + turn * self.b * k, r: self.r * k, head: self.head }
    }

    /// The point on its middle line nearest `p`
    pub fn spine_near(&self, p: V) -> V {
        let ab = self.b - self.a;
        let t = ((p - self.a).dot(&ab) / ab.norm_squared().max(1e-12)).clamp(0.0, 1.0);
        self.a + ab * t
    }

    /// How far `p` is outside it, 0 inside
    pub fn gap(&self, p: V) -> f64 {
        ((p - self.spine_near(p)).norm() - self.r).max(0.0)
    }

    /// How far along the line from `from` along `way`, of length 1, it first comes within `pad` of
    /// it: 0 if `from` is already that close
    fn met(&self, from: V, way: V, pad: f64) -> Option<f64> {
        let r = self.r + pad;
        if (from - self.spine_near(from)).norm() <= r {
            return Some(0.0);
        }
        let ball = |c: V| {
            let oc = from - c;
            let b = oc.dot(&way);
            let h = b * b - (oc.norm_squared() - r * r);
            (h >= 0.0).then(|| -b - h.sqrt()).filter(|&t| t >= 0.0)
        };
        let mut first = ball(self.a);
        if let Some(t) = ball(self.b) {
            first = Some(first.map_or(t, |f| f.min(t)));
        }
        // The round side between its ends
        let ba = self.b - self.a;
        let baba = ba.norm_squared();
        if baba > 1e-12 {
            let oa = from - self.a;
            let (bard, baoa, rdoa) = (ba.dot(&way), ba.dot(&oa), way.dot(&oa));
            let k2 = baba - bard * bard;
            if k2 > 1e-12 {
                let k1 = baba * rdoa - baoa * bard;
                let k0 = baba * oa.norm_squared() - baoa * baoa - r * r * baba;
                let h = k1 * k1 - k2 * k0;
                if h >= 0.0 {
                    let t = (-k1 - h.sqrt()) / k2;
                    let y = baoa + t * bard;
                    if t >= 0.0 && y > 0.0 && y < baba {
                        first = Some(first.map_or(t, |f| f.min(t)));
                    }
                }
            }
        }
        first
    }
}

/// Everything a shot or a blow can strike on a creature as it is now, in voxels
#[derive(Clone, Debug, Default)]
pub struct Hull {
    pub shapes: Vec<Capsule>,
}

impl Hull {
    /// How far from `from` to `to`, 0-1, the line first comes within `pad` of it, and whether
    /// what it meets there is its head
    pub fn ray(&self, from: V, to: V, pad: f64) -> Option<(f64, bool)> {
        ray_over(&self.shapes, from, to, pad, None)
    }

    /// The point of it nearest `p`, on its outside, how far that is from `p`, 0 if `p`'s inside
    /// it, and whether it's on its head
    pub fn nearest(&self, p: V) -> Option<(V, f64, bool)> {
        self.shapes
            .iter()
            .map(|c| {
                let on = c.spine_near(p);
                let out = (p - on).try_normalize(1e-9).unwrap_or_else(V::z);
                (on + out * c.r, c.gap(p), c.head)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The point of it within `reach` of `eye` nearest the line out of it along `forward`, of
    /// length 1, that's on that line or as near ahead of it as it gets: where a blow swung along
    /// it lands. How far that is from the eye, how far off the line, and whether it's its head.
    pub fn swung_at(&self, eye: V, forward: V, reach: f64) -> Option<(V, f64, f64, bool)> {
        let mut best: Option<(V, f64, f64, bool)> = None;
        for c in &self.shapes {
            // The nearest points of its middle line and of the line of the swing, out to its reach
            let (on, along) = nearest_between(c.a, c.b, eye, eye + forward * reach);
            let off = (on - along).norm();
            let at = if off > c.r { on + (along - on) / off * c.r } else { along };
            let off = (off - c.r).max(0.0);
            let far = (at - eye).norm();
            if best.is_none_or(|(_, f, o, _)| off < o - 1e-6 || (off <= o + 1e-6 && far < f)) {
                best = Some((at, far, off, c.head));
            }
        }
        best
    }
}

/// How finely, in meters, the line's followed between where it meets a creature's body and where
/// it meets its head, for which of its shapes it really comes to first, see ray_over(); and the
/// most steps it's followed in
const STEP: f64 = 0.03;
const MOST_STEPS: f64 = 96.0;
/// How many steps before the first capsule it meets a shot's followed from, see ray_over()
const BEFORE: f64 = 4.0;

/// How far, in meters, the capsules round a dragon's or an avian's piece may reach past the ball
/// round its shapes, for passing by pieces a shot comes nowhere near
const PIECE_SLACK: f64 = 0.15;

/// What of a creature's own shapes is at a point, in the units its capsules are in: Some(true) its
/// head, Some(false) the rest of it, None nothing, for telling which its line really meets first
/// where its capsules overlap, see ray_over()
type Solid<'a> = &'a dyn Fn(V) -> Option<bool>;

/// How far from `from` to `to`, 0-1, the line first comes within `pad` of any of `shapes`, and
/// whether what it meets there is a head. A capsule reaches a little past what it's round, most
/// of all round a broad chest or a beast's whole body, enough to swallow the head over it or in
/// front of it, so where the line meets both the head's capsules and the rest's, whichever it
/// meets first, it's followed from the one to the other, every `step`, through the creature's own
/// shapes, `solid`, to see which it truly comes to first. Without them, the first it meets.
fn ray_over(shapes: &[Capsule], from: V, to: V, pad: f64, solid: Option<(Solid, f64)>) -> Option<(f64, bool)> {
    let length = (to - from).norm();
    let way = (to - from).try_normalize(1e-9)?;
    // Where it first meets its body, and its head, and how far on the last capsule it meets
    // could reach
    let (mut body, mut head): (Option<f64>, Option<f64>) = (None, None);
    let mut end = 0.0f64;
    for c in shapes {
        if let Some(t) = c.met(from, way, pad).filter(|&t| t <= length) {
            let first = if c.head { &mut head } else { &mut body };
            *first = Some(first.map_or(t, |f| f.min(t)));
            end = end.max(t + 2.0 * (c.r + pad));
        }
    }
    // The head over what it's on, where they meet
    let near = match (body, head) {
        (None, None) => return None,
        (Some(b), Some(h)) if b < h - 1e-6 => (b, false),
        (_, Some(h)) => (h, true),
        (Some(b), None) => (b, false),
    };
    // Followed through its shapes from there to past the furthest capsule it meets, for which it
    // truly comes to first; none of them, and the capsule it met first only reached out past them
    let first = match solid {
        None => near,
        Some((solid, step)) => {
            let end = end.min(length);
            let step = step.max((end - near.0) / MOST_STEPS);
            // From a little before it, for a thin edge, a wing's or a frill's, sticking out of its
            // capsule in front of what the line meets
            let mut t = (near.0 - BEFORE * step).max(0.0);
            loop {
                if let Some(head) = solid(from + way * t) {
                    break (t, head);
                }
                t += step;
                if t > end {
                    break near;
                }
            }
        }
    };
    Some((first.0 / length.max(1e-9), first.1))
}

/// What of the shapes of a creature, or a piece of one, is at a point: its shapes in order, those
/// of air cutting into those after them, which of them are its head, the box round each and the
/// box round them all, and whether any of them is its head
#[derive(Clone, Default)]
pub(crate) struct Shapes {
    parts: Vec<Part>,
    head: Vec<bool>,
    boxes: Vec<([f64; 3], [f64; 3])>,
    lo: [f64; 3],
    hi: [f64; 3],
    any_head: bool,
}

impl Shapes {
    /// `parts`, what it holds left out, each of them the head if `head` says it is: those too thin
    /// thickened to a voxel, as they're drawn `res` voxels to the meter, see animals::voxelize()
    pub(crate) fn new(parts: &[Part], res: f64, head: impl Fn(&Part) -> bool) -> Shapes {
        let parts: Vec<Part> = parts.iter().map(|p| p.thickened(res)).collect();
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for part in parts.iter().filter(|p| p.material != AIR) {
            let (a, b) = part.reach();
            for i in 0..3 {
                lo[i] = lo[i].min(a[i]);
                hi[i] = hi[i].max(b[i]);
            }
        }
        let head: Vec<bool> = parts.iter().map(head).collect();
        let boxes = parts.iter().map(|p| p.reach()).collect();
        let any_head = head.iter().any(|&h| h);
        Shapes { parts, head, boxes, lo, hi, any_head }
    }

    /// The middle of the box round it and how far its corners are from that
    fn ball(&self) -> (V, f64) {
        let (lo, hi) = (V::from(self.lo), V::from(self.hi));
        ((lo + hi) * 0.5, (hi - lo).norm() * 0.5)
    }

    /// Whether `p` is in it, and if so whether in its head
    fn at(&self, p: V) -> Option<bool> {
        if (0..3).any(|i| p[i] < self.lo[i] || p[i] > self.hi[i]) {
            return None;
        }
        let p = [p.x, p.y, p.z];
        let within = |n: usize| (0..3).all(|i| p[i] >= self.boxes[n].0[i] && p[i] <= self.boxes[n].1[i]);
        let mut head = None;
        for (n, part) in self.parts.iter().enumerate() {
            if part.material == AIR || (head.is_some() && !self.head[n]) || !within(n) || !part.contains(p) {
                continue;
            }
            if (0..n).any(|c| self.parts[c].material == AIR && within(c) && self.parts[c].contains(p)) {
                continue;
            }
            // The head over what it's on, where they meet
            if self.head[n] {
                return Some(true);
            }
            if !self.any_head {
                return Some(false);
            }
            head = Some(false);
        }
        head
    }
}

/// The nearest points of the line from `a` to `b` and that from `c` to `d`, on each
fn nearest_between(a: V, b: V, c: V, d: V) -> (V, V) {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv, uw, vw) = (u.dot(&u), u.dot(&v), v.dot(&v), u.dot(&w), v.dot(&w));
    let den = uu * vv - uv * uv;
    let mut s = if den > 1e-12 { ((uv * vw - vv * uw) / den).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = if vv > 1e-12 { ((uv * s + vw) / vv).clamp(0.0, 1.0) } else { 0.0 };
    if uu > 1e-12 {
        s = ((uv * t - uw) / uu).clamp(0.0, 1.0);
    }
    if vv > 1e-12 {
        t = ((uv * s + vw) / vv).clamp(0.0, 1.0);
    }
    (a + u * s, c + v * t)
}

/// How many times as wide as it's thick a box or an ellipsoid is before it's taken as flat, as a
/// shield, a cloak or a wing is, and wrapped in a row of capsules rather than one, see bits()
const FLAT: f64 = 1.6;

/// The balls of what `part` takes up, in meters, each a point with how far round it it reaches, in
/// the bits it's to be wrapped in: one bit, the ends of a limb as wide as it is at each, the ends
/// of the three axes of an ellipsoid and a ball as wide as it's thinnest in its middle, or the
/// corners of a box; or for a flat box or ellipsoid, a bit for each of a grid of balls across it,
/// as thick as it is there, so it can be wrapped in several capsules lying across it, see wrap()
fn bits(part: &Part) -> Vec<Vec<(V, f64)>> {
    let (a, b) = (V::from(part.a), V::from(part.b));
    let flat = |half: V, middle: V, round: bool| -> Option<Vec<Vec<(V, f64)>>> {
        let mut order = [0, 1, 2];
        order.sort_by(|&i, &j| half[j].total_cmp(&half[i]));
        let [l, m, t] = order;
        if half[m] <= FLAT * half[t] {
            return None;
        }
        let step = half[t].max(half[l] / 5.0);
        let count = |h: f64| (2.0 * h / step).ceil().max(1.0) as usize + 1;
        let (nl, nm) = (count(half[l]), count(half[m]));
        let (dl, dm) = (2.0 * half[l] / (nl - 1) as f64, 2.0 * half[m] / (nm - 1) as f64);
        let gap = 0.5 * (dl * dl + dm * dm).sqrt();
        let mut out = Vec::new();
        // A row of balls along it at each step across it, each row a bit of its own
        for j in 0..nm {
            let mut row = Vec::new();
            for i in 0..nl {
                let (u, v) = (-half[l] + dl * i as f64, -half[m] + dm * j as f64);
                let q = if round { (u / half[l]).powi(2) + (v / half[m]).powi(2) } else { 0.0 };
                if q > 1.0 {
                    continue;
                }
                let thick = half[t] * (1.0 - q).max(0.0).sqrt();
                let mut p = middle;
                p[l] += u;
                p[m] += v;
                row.push((p, (thick * thick + gap * gap).sqrt()));
            }
            if !row.is_empty() {
                out.push(row);
            }
        }
        Some(out)
    };
    if part.boxed {
        let corners = (0..8).map(|c| (V::new(if c & 1 == 0 { a.x } else { b.x }, if c & 2 == 0 { a.y } else { b.y }, if c & 4 == 0 { a.z } else { b.z }), 0.0)).collect();
        return flat((b - a).abs() * 0.5, (a + b) * 0.5, false).unwrap_or_else(|| vec![corners]);
    }
    let s = V::from(part.stretch);
    if (b - a).norm() < 1e-9 {
        if s.iter().all(|&k| (k - 1.0).abs() < 1e-9) {
            return vec![vec![(a, part.ra)]];
        }
        let radii = s * part.ra;
        return flat(radii, a, true).unwrap_or_else(|| {
            let mut ends: Vec<(V, f64)> = (0..6)
                .map(|k| {
                    let mut p = a;
                    p[k / 2] += if k % 2 == 0 { -radii[k / 2] } else { radii[k / 2] };
                    (p, 0.0)
                })
                .collect();
            ends.push((a, radii.min()));
            vec![ends]
        });
    }
    vec![limb_balls(part)]
}

/// The ends of a limb, as wide as it is at each, stretched about its middle as it's drawn
fn limb_balls(part: &Part) -> Vec<(V, f64)> {
    let (a, b) = (V::from(part.a), V::from(part.b));
    let s = V::from(part.stretch);
    let middle = (a + b) * 0.5;
    let stretched = |p: V| middle + (p - middle).component_mul(&s);
    let widest = s.max();
    vec![(stretched(a), part.ra * widest), (stretched(b), part.rb * widest)]
}

/// The capsule round `balls`, each a point in meters with how far round it it reaches, just wide and
/// long enough to take them all in, along the line through them that makes it smallest: of the
/// way the two furthest apart lie, the way they're spread out most, and straight along, across
/// and up. None for none.
fn fit(balls: &[(V, f64)], head: bool) -> Option<Capsule> {
    let n = balls.len();
    if n == 0 {
        return None;
    }
    let mut ways = vec![V::x(), V::y(), V::z()];
    let (mut far, mut most) = (V::z(), -1.0);
    for i in 0..n {
        for j in i + 1..n {
            let d = (balls[j].0 - balls[i].0).norm() + balls[i].1 + balls[j].1;
            if d > most {
                most = d;
                far = (balls[j].0 - balls[i].0).try_normalize(1e-9).unwrap_or(far);
            }
        }
    }
    ways.push(far);
    // How they're spread, each by how big it is
    let weight = |r: f64| r * r * r + 1e-4;
    let total: f64 = balls.iter().map(|b| weight(b.1)).sum();
    let middle = balls.iter().map(|b| b.0 * weight(b.1)).sum::<V>() / total;
    let spread = balls.iter().fold(nalgebra::Matrix3::zeros(), |m, b| {
        let d = b.0 - middle;
        m + d * d.transpose() * weight(b.1) + nalgebra::Matrix3::identity() * b.1 * b.1 * 0.2 * weight(b.1)
    });
    let mut most_spread = far;
    for _ in 0..24 {
        most_spread = (spread * most_spread).try_normalize(1e-12).unwrap_or(most_spread);
    }
    ways.push(most_spread);
    ways.into_iter().map(|w| along_way(balls, w, head)).min_by(|a, b| bulk(a).total_cmp(&bulk(b)))
}

/// How much room capsule `c` takes up
fn bulk(c: &Capsule) -> f64 {
    c.r * c.r * ((c.b - c.a).norm() + 4.0 / 3.0 * c.r)
}

/// The capsule round `balls` lying along `way`, of length 1, its middle line through the middle of
/// them as seen along it, as narrow and as short as it can be with them all inside it
fn along_way(balls: &[(V, f64)], way: V, head: bool) -> Capsule {
    let side = if way.x.abs() < 0.9 { V::x() } else { V::y() };
    let u = (side - way * side.dot(&way)).normalize();
    let v = way.cross(&u);
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for &(p, r) in balls {
        for (k, axis) in [u, v].iter().enumerate() {
            lo[k] = lo[k].min(p.dot(axis) - r);
            hi[k] = hi[k].max(p.dot(axis) + r);
        }
    }
    let middle = u * (lo[0] + hi[0]) * 0.5 + v * (lo[1] + hi[1]) * 0.5;
    let along = |p: V| p.dot(&way);
    let off = |p: V| ((p - middle) - way * (p - middle).dot(&way)).norm();
    let r = balls.iter().map(|&(p, r)| off(p) + r).fold(THINNEST, f64::max);
    // Its ends as near together as they can be with every ball still inside them
    let (mut first, mut last) = (f64::MAX, f64::MIN);
    for &(p, pr) in balls {
        let room = ((r - pr).powi(2) - off(p).powi(2)).max(0.0).sqrt();
        first = first.min(along(p) + room);
        last = last.max(along(p) - room);
    }
    if first > last {
        (first, last) = ((first + last) * 0.5, (first + last) * 0.5);
    }
    Capsule::new(middle + way * first, middle + way * last, r, head)
}

/// How much more room a capsule round two can take up than the two did, as a share of that, for
/// them to be taken as one, see wrap()
const LOOSE: f64 = 0.2;

/// The capsules round `shapes`, the balls of each of several shapes, into `out`: one round each,
/// then the two that make the least more room taken as one capsule, again and again, while that's
/// little more than they took. So a limb's shapes and those on it come to one capsule, a body's to
/// one or a few, and a ring, a hoop or a cloak to a row of them round it or across it, as one
/// round all of it would reach well past it.
fn wrap(shapes: &[Vec<(V, f64)>], head: bool, out: &mut Vec<Capsule>) {
    let mut caps: Vec<Capsule> = shapes.iter().filter_map(|b| fit(b, head)).collect();
    let ends = |c: &Capsule| [(c.a, c.r), (c.b, c.r)];
    let joined = |x: &Capsule, y: &Capsule| {
        let both = [ends(x), ends(y)].concat();
        let c = fit(&both, head).expect("four balls");
        (bulk(&c) - bulk(x) - bulk(y), c)
    };
    let worth = |x: &Capsule, y: &Capsule, more: f64| more <= LOOSE * (bulk(x) + bulk(y)) + THINNEST.powi(3);
    // What taking each two as one would cost, kept as they're taken together
    let n = caps.len();
    let mut cost = vec![vec![f64::INFINITY; n]; n];
    for i in 0..n {
        for j in i + 1..n {
            let (more, _) = joined(&caps[i], &caps[j]);
            if worth(&caps[i], &caps[j], more) {
                cost[i][j] = more;
            }
        }
    }
    let mut alive = vec![true; n];
    loop {
        let mut best: Option<(f64, usize, usize)> = None;
        for i in 0..n {
            if !alive[i] {
                continue;
            }
            for j in i + 1..n {
                if alive[j] && cost[i][j] < best.map_or(f64::INFINITY, |b| b.0) {
                    best = Some((cost[i][j], i, j));
                }
            }
        }
        let Some((_, i, j)) = best else { break };
        caps[i] = joined(&caps[i], &caps[j]).1;
        alive[j] = false;
        for k in 0..n {
            if k != i && alive[k] {
                let (more, _) = joined(&caps[i], &caps[k]);
                let c = if worth(&caps[i], &caps[k], more) { more } else { f64::INFINITY };
                let (lo, hi) = (i.min(k), i.max(k));
                cost[lo][hi] = c;
            }
        }
    }
    out.extend(caps.into_iter().zip(alive).filter(|(_, a)| *a).map(|(c, _)| c));
}

/// The capsules round `parts`, in their meters, those of air aside, which cut into the others
/// rather than adding to them: for a jointed boss's piece, see rig::hit_pieces()
pub fn fit_parts(parts: &[Part], head: bool) -> Vec<Capsule> {
    let shapes: Vec<Vec<(V, f64)>> = parts
        .iter()
        .filter(|p| p.material != AIR)
        .flat_map(bits)
        .collect();
    let mut out = Vec::new();
    wrap(&shapes, head, &mut out);
    out
}

/// The capsules of `look` in frame `frame`, about the middle of its feet in meters, +x ahead:
/// round the shapes of each of its bones, those of its head marked, what it holds left out. A
/// look whose shapes aren't sorted into bones has no head, but for a fish or a shark, whose head
/// is the front of it, see SNOUT. With them its shapes themselves, for one with a head of its own
/// bones, to tell where a shot meets the head and where the rest, see ray_over().
fn shaped(look: Look, frame: usize) -> (Vec<Capsule>, Option<Shapes>) {
    let parts = frame_parts(look, frame);
    let baked = crate::baked::baked(look);
    let (heads, held) = if baked { (crate::baked::head_bones(look), crate::baked::held_bones(look)) } else { (&[][..], &[][..]) };
    let bones = parts.iter().map(|p| p.bone.max(p.split) as usize + 1).max().unwrap_or(1);
    let mut groups: Vec<Vec<Vec<(V, f64)>>> = vec![Vec::new(); bones];
    for part in parts.iter().filter(|p| p.material != AIR) {
        let (bone, split) = (part.bone, part.split);
        if split != 0 && split != bone && !part.boxed && part.a != part.b {
            // Its near half its bone's and its far half the other's
            let ends = limb_balls(part);
            let (m, r) = ((ends[0].0 + ends[1].0) * 0.5, (ends[0].1 + ends[1].1) * 0.5);
            groups[bone as usize].push(vec![ends[0], (m, r)]);
            groups[split as usize].push(vec![(m, r), ends[1]]);
        } else {
            groups[bone as usize].extend(bits(part));
        }
    }
    // A fish's head is the front of it, from its snout back, the rest its body
    let fish = bones == 1 && super::sealife::is_sea(look);
    if fish {
        let all: Vec<(V, f64)> = groups[0].iter().flatten().copied().collect();
        let front = all.iter().map(|b| b.0.x + b.1).fold(f64::MIN, f64::max);
        let back = all.iter().map(|b| b.0.x - b.1).fold(f64::MAX, f64::min);
        let snout = |shape: &Vec<(V, f64)>| shape.iter().map(|b| b.0.x).sum::<f64>() / shape.len() as f64 > front - SNOUT * (front - back);
        let (head, body): (Vec<_>, Vec<_>) = groups.swap_remove(0).into_iter().partition(snout);
        groups = vec![body, head];
    }
    let mut out = Vec::new();
    for (bone, shapes) in groups.iter().enumerate() {
        if !held.contains(&(bone as u8)) {
            wrap(shapes, heads.contains(&(bone as u8)) || (fish && bone == 1), &mut out);
        }
    }
    let held_part = |p: &Part| held.contains(&p.bone) || (p.split != 0 && held.contains(&p.split));
    // Thin shapes thickened to a voxel, as they're drawn
    let res = look.resolution();
    let solid = (!heads.is_empty()).then(|| Shapes::new(&parts.iter().filter(|p| !held_part(p)).copied().collect::<Vec<Part>>(), res, |p| heads.contains(&p.bone)));
    (out, solid)
}

/// The capsules of `look` in frame `frame`, see shaped(), worked out the first time they're wanted
fn frame_hull(look: Look, frame: usize) -> &'static [Capsule] {
    framed(look, frame).map_or(&[], |f| &f.0)
}

/// The capsules of `look` in frame `frame`, the middle of a ball round them all and how far it
/// reaches, in meters, and its shapes for one with a head, worked out the first time they're
/// wanted, see shaped()
type Framed = (Vec<Capsule>, V, f64, Option<Shapes>);
fn framed(look: Look, frame: usize) -> Option<&'static Framed> {
    static MADE: OnceLock<Vec<OnceLock<Framed>>> = OnceLock::new();
    let made = MADE.get_or_init(|| (0..Look::ALL.len() * FRAMES).map(|_| OnceLock::new()).collect());
    // Which of Look::ALL it is, by how it's numbered, found once rather than every time
    static PLACES: OnceLock<Vec<usize>> = OnceLock::new();
    let places = PLACES.get_or_init(|| {
        let mut out = vec![usize::MAX; Look::ALL.iter().map(|&l| l as usize + 1).max().unwrap_or(0)];
        for (k, &l) in Look::ALL.iter().enumerate() {
            out[l as usize] = k;
        }
        out
    });
    let k = places.get(look as usize).copied().filter(|&k| k != usize::MAX)?;
    let frame = frame.min(FRAMES - 1);
    Some(made[k * FRAMES + frame].get_or_init(|| {
        let (shapes, solid) = shaped(look, frame);
        let middle = shapes.iter().map(|c| c.a + c.b).sum::<V>() / (2 * shapes.len()).max(1) as f64;
        let reach = shapes.iter().map(|c| (c.a - middle).norm().max((c.b - middle).norm()) + c.r).fold(0.0, f64::max);
        (shapes, middle, reach, solid)
    }))
}

/// The capsules of jointed boss `rig` with the middle of its feet at `position`, in voxels, turned
/// by `turn`, into `out`: each of its pieces' about its joint, as rig::instances() draws them
fn jointed(rig: &crate::rig::Rig, position: V, turn: UnitQuaternion<f64>, vpm: f64, out: &mut Vec<Capsule>) {
    let s = rig.look.scale();
    for (bone, piece) in rig.bones.iter().zip(crate::rig::hit_pieces(rig.look)) {
        if bone.shown {
            out.extend(piece.iter().map(|c| c.placed(position + turn * bone.at * s * vpm, turn * bone.turn, vpm)));
        }
    }
}

/// Where a shot from `from` to `to`, in voxels, first strikes what's drawn in pieces about joints,
/// see ray_over(): `shapes` all its capsules placed, in voxels, and `pieces` each piece's joint, in
/// voxels, how it's turned and its shapes about the joint, in meters
fn ray_pieces(shapes: &[Capsule], pieces: &[(V, UnitQuaternion<f64>, &Shapes)], from: V, to: V, pad: f64, vpm: f64) -> Option<(f64, bool)> {
    // Each piece the line comes near: what brings a point in the world into its own meters about
    // its joint
    let line = Capsule::new(from, to, 0.0, false);
    let near: Vec<(nalgebra::Matrix3<f64>, V, &Shapes)> = pieces
        .iter()
        .filter(|(_, _, solid)| !solid.parts.is_empty())
        .filter_map(|&(joint, turn, solid)| {
            let (middle, reach) = solid.ball();
            (line.gap(joint + turn * middle * vpm) <= reach * vpm + pad).then(|| (turn.inverse().to_rotation_matrix().into_inner() / vpm, joint, solid))
        })
        .collect();
    let at = |p: V| {
        let mut found = None;
        for (back, joint, solid) in &near {
            match solid.at(back * (p - joint)) {
                Some(true) => return Some(true),
                Some(false) => found = Some(false),
                None => {}
            }
        }
        found
    };
    ray_over(shapes, from, to, pad, Some((&at, STEP * vpm)))
}

/// Works out every kind's capsules ahead, while the game's loading, so none's worked out in the
/// middle of a fight
pub fn make_ahead() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(&look) = Look::ALL.get(k) else { break };
                    if crate::rig::rigged(look) {
                        let _ = crate::rig::hit_pieces(look);
                        let _ = crate::rig::hit_shapes(look);
                        continue;
                    }
                    if look.is_dragon() {
                        let _ = crate::dragons::hit_pieces(look);
                        continue;
                    }
                    if look.is_winged() {
                        let _ = crate::avians::hit_pieces(look);
                        continue;
                    }
                    if look.is_great_serpent() || look.is_kraken() || crate::serpents::kind(look).is_some() {
                        continue;
                    }
                    for frame in 0..FRAMES {
                        if super::shown_in(look, frame) {
                            let _ = frame_hull(look, frame);
                        }
                    }
                }
            });
        }
    });
}

impl Animal {
    /// A ball round all of it that's drawn as it stands, in voxels, to pass by quickly what's
    /// nowhere near it: None for those drawn in jointed pieces of their own, a dragon, an avian, a
    /// great serpent or a kraken, which go about far from where they stand
    fn hit_bound(&self, vpm: f64) -> Option<(V, f64)> {
        if self.dragon.is_some() || self.winged.is_some() || self.boss.as_ref().is_some_and(|b| b.coils.is_some() || b.kraken.is_some()) {
            return None;
        }
        let [_, on, up] = self.boss.as_ref().map_or([0.0; 3], |b| b.sway());
        let ahead = V::new(self.drawn_heading.cos(), self.drawn_heading.sin(), 0.0);
        let stretch = self.stretch[0].max(self.stretch[1]).max(1.0);
        let lie = self.drape.iter().fold(0.0f64, |m, d| m.max(d.abs()));
        let reach = self.look.reach() * self.grown() * stretch * 1.15 + lie + 0.5;
        Some((self.position + (ahead * on + V::new(0.0, 0.0, up)) * vpm, reach * vpm))
    }

    /// Where a shot from `from` to `to`, in voxels, first strikes it, from 0 to 1 along the way,
    /// coming within `pad` voxels of it, and whether that's its head
    pub fn struck_along(&self, from: V, to: V, pad: f64, vpm: f64) -> Option<(f64, bool)> {
        if let Some((middle, reach)) = self.hit_bound(vpm) {
            let gap = Capsule::new(from, to, 0.0, false).gap(middle);
            if gap > reach + pad {
                return None;
            }
        }
        // Most are drawn in frames: the shot brought into the frame's own meters, so its capsules
        // are met as they're kept, none of them moved
        if self.in_frames() {
            let (frame, position, rotation, scale) = self.placement(vpm as u32);
            let k = scale * self.look.resolution();
            if let Some((shapes, middle, reach, solid)) = framed(self.look, frame).filter(|f| !f.0.is_empty()) {
                let back = rotation.inverse();
                let (from, to, pad) = (back * (from - position) / k, back * (to - position) / k, pad / k);
                if Capsule::new(from, to, 0.0, false).gap(*middle) > reach + pad {
                    return None;
                }
                let at = |p: V| solid.as_ref().and_then(|s| s.at(p));
                return ray_over(shapes, from, to, pad, solid.as_ref().map(|_| (&at as Solid, STEP * vpm / k)));
            }
        }
        // A jointed boss: each of its pieces' shapes about its joint, to tell its head from the rest
        if let Some(rig) = self.boss.as_ref().and_then(|b| b.rig.as_deref()) {
            let (position, turn) = self.rig_placement(vpm);
            let mut shapes = Vec::new();
            jointed(rig, position, turn, vpm, &mut shapes);
            if shapes.is_empty() {
                return self.hull(vpm).ray(from, to, pad);
            }
            let s = rig.look.scale();
            let pieces: Vec<(V, UnitQuaternion<f64>, &Shapes)> = rig
                .bones
                .iter()
                .zip(crate::rig::hit_shapes(rig.look))
                .filter(|(bone, _)| bone.shown)
                .map(|(bone, solid)| (position + turn * bone.at * s * vpm, turn * bone.turn, solid))
                .collect();
            return ray_pieces(&shapes, &pieces, from, to, pad, vpm);
        }
        // A dragon, an avian or a gargoyle, the same way, each of its pieces about its joint
        let placed = match (&self.dragon, &self.winged) {
            (Some(d), _) => d.hit_placed(),
            (_, Some(w)) => w.hit_placed(),
            _ => Vec::new(),
        };
        if !placed.is_empty() {
            // Only the pieces the line comes near, the ball round each piece's shapes a little
            // wider for its capsules reaching past them
            let line = Capsule::new(from, to, 0.0, false);
            let placed: Vec<_> = placed
                .into_iter()
                .filter(|&(at, turn, (_, solid))| {
                    let (middle, reach) = solid.ball();
                    !solid.parts.is_empty() && line.gap(at + turn * middle * vpm) <= (reach + PIECE_SLACK) * vpm + pad
                })
                .collect();
            let shapes: Vec<Capsule> = placed.iter().flat_map(|&(at, turn, (capsules, _))| capsules.iter().map(move |c| c.placed(at, turn, vpm))).collect();
            let pieces: Vec<(V, UnitQuaternion<f64>, &Shapes)> = placed.iter().map(|&(at, turn, (_, solid))| (at, turn, solid)).collect();
            return ray_pieces(&shapes, &pieces, from, to, pad, vpm);
        }
        self.hull(vpm).ray(from, to, pad)
    }

    /// Whether it's drawn in frames of its own shapes, see shaped(), rather than in jointed pieces
    /// or along a spine
    fn in_frames(&self) -> bool {
        self.dragon.is_none() && self.winged.is_none() && self.boss.as_ref().is_none_or(|b| b.rig.is_none() && b.coils.is_none() && b.kraken.is_none()) && crate::serpents::kind(self.look).is_none()
    }

    /// Whether it's within `within` voxels of `p` anywhere
    pub fn within(&self, p: V, within: f64, vpm: f64) -> bool {
        if let Some((middle, reach)) = self.hit_bound(vpm)
            && (p - middle).norm() > reach + within
        {
            return false;
        }
        self.hull(vpm).nearest(p).is_some_and(|(_, gap, _)| gap <= within)
    }

    /// Everything a shot or a blow can strike on it as it's drawn now, in voxels, see the top of
    /// this file: as a ball round its middle as big as its body only for what has nothing else to
    /// go by
    pub fn hull(&self, vpm: f64) -> Hull {
        let mut shapes = Vec::new();
        if let Some(dragon) = &self.dragon {
            dragon.hull(vpm, &mut shapes);
        } else if let Some(winged) = &self.winged {
            winged.hull(vpm, &mut shapes);
        } else if let Some(coils) = self.coils() {
            coils.hull(vpm, &mut shapes);
        } else if let Some(kraken) = self.kraken() {
            kraken.hull(vpm, &mut shapes);
        } else if let Some(rig) = self.boss.as_ref().and_then(|b| b.rig.as_deref()) {
            let (position, turn) = self.rig_placement(vpm);
            jointed(rig, position, turn, vpm, &mut shapes);
        } else if let (Some(kind), Some(spine)) = (crate::serpents::kind(self.look), self.spine(vpm as u32)) {
            // An ordinary serpent along its spine, as it's drawn stretched and draped, from its
            // snout, the first stretch of it its head
            let thick = kind.girth * 1.25 * self.stretch[1].max(1.0) * vpm;
            for (k, pair) in spine.windows(2).enumerate() {
                let head = k == 0;
                shapes.push(Capsule::new(pair[0], pair[1], if head { thick.max(kind.head * 0.45 * vpm) } else { thick }, head));
            }
        } else {
            let (frame, position, rotation, scale) = self.placement(vpm as u32);
            let k = scale * self.look.resolution();
            shapes.extend(frame_hull(self.look, frame).iter().map(|c| c.placed(position, rotation, k)));
        }
        if shapes.is_empty() {
            shapes.push(Capsule::new(self.center(vpm as u32), self.center(vpm as u32), self.body().1 * vpm, false));
        }
        Hull { shapes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animals::{AnimalInstance, Model, POSE_SPECIAL, POSE_STRIKE, POSE_WINDUP, shown_in};
    use crate::rig::{Doing, Moment, Rig, Stage};
    use crate::worldgen::World;
    use crate::worldgen::material::STONE;

    /// Open ground `meters` across at `vpm` voxels a meter, four meters of rock under the sky
    fn open_ground(meters: u32, vpm: u32) -> World {
        let size = [meters * vpm, meters * vpm, 64 * vpm];
        let (tx, ty) = (size[0] as usize / 4, size[1] as usize / 4);
        let mut occupancy = vec![0u128; tx * ty * (size[2] as usize / 8)];
        occupancy[..tx * ty * (4 * vpm as usize / 8)].fill(u128::MAX);
        let mut world = World::from_packed_occupancy(size, &occupancy, STONE);
        world.voxels_per_meter = vpm;
        world
    }

    /// Points every `step` meters through what `parts` draws solid, in their meters: in a shape,
    /// and not cut away by one of air before it. Those of shapes `skip` says aren't part of it
    /// left out.
    fn solid(parts: &[Part], step: f64, skip: impl Fn(&Part) -> bool) -> Vec<V> {
        let mut out = Vec::new();
        for (k, part) in parts.iter().enumerate() {
            if part.material == AIR || skip(part) {
                continue;
            }
            let (lo, hi) = part.reach();
            let n = [0, 1, 2].map(|i| ((hi[i] - lo[i]) / step).ceil().max(1.0) as usize);
            for x in 0..n[0] {
                for y in 0..n[1] {
                    for z in 0..n[2] {
                        let p = [lo[0] + (x as f64 + 0.5) * step, lo[1] + (y as f64 + 0.5) * step, lo[2] + (z as f64 + 0.5) * step];
                        if part.contains(p) && !parts[..k].iter().any(|q| q.material == AIR && q.contains(p)) {
                            out.push(V::from(p));
                        }
                    }
                }
            }
        }
        out
    }

    /// The middles of every `step`th solid voxel of each of `drawn`, in voxels, as the shader puts
    /// them: what of a creature drawn in jointed pieces is seen. `model` gives each instance's model,
    /// None for what isn't part of it, its breath or what it throws.
    fn drawn_voxels(drawn: &[AnimalInstance], model: impl Fn(u32) -> Option<&'static Model>, step: u32) -> Vec<V> {
        let mut out = Vec::new();
        for i in drawn {
            let Some(m) = model(i.model()) else { continue };
            let (at, turn, scale) = i.placed();
            let [sx, sy, sz] = m.size;
            for z in (0..sz).step_by(step as usize) {
                for y in (0..sy).step_by(step as usize) {
                    for x in (0..sx).step_by(step as usize) {
                        if m.voxels[(x + (y + z * sy) * sx) as usize] != AIR {
                            let p = V::new(x as f64 + 0.5 - sx as f64 * 0.5, y as f64 + 0.5 - sy as f64 * 0.5, z as f64 + 0.5);
                            out.push(at + turn * p * scale);
                        }
                    }
                }
            }
        }
        out
    }

    /// How much of `points` is within `slack` of `hull`, 0 to 1
    fn inside(hull: &Hull, points: &[V], slack: f64) -> f64 {
        let n = points.iter().filter(|&&p| hull.nearest(p).is_some_and(|(_, gap, _)| gap <= slack)).count();
        n as f64 / points.len().max(1) as f64
    }

    /// How far `hull` reaches past the box round `points` anywhere, in their units
    fn overreach(hull: &Hull, points: &[V]) -> f64 {
        let (mut lo, mut hi) = (V::repeat(f64::MAX), V::repeat(f64::MIN));
        for p in points {
            lo = lo.inf(p);
            hi = hi.sup(p);
        }
        let mut most = 0.0f64;
        for c in &hull.shapes {
            for p in [c.a, c.b] {
                for i in 0..3 {
                    most = most.max(lo[i] - (p[i] - c.r)).max((p[i] + c.r) - hi[i]);
                }
            }
        }
        most
    }

    /// Whether `look` is drawn in frames of its own shapes, rather than jointed pieces or a body of
    /// its own, and is a creature rather than something lying about
    fn framed(look: Look) -> bool {
        !crate::rig::rigged(look)
            && !look.is_dragon()
            && !look.is_winged()
            && !look.is_great_serpent()
            && !look.is_kraken()
            && crate::serpents::kind(look).is_none()
            && (crate::baked::baked(look) || look.build().is_some() || super::super::sealife::is_sea(look))
    }

    /// Every monster, animal and townsfolk drawn in frames, standing, walking and in each of its
    /// poses, is inside its capsules, but for a sliver, what it holds aside, and they reach hardly
    /// past it anywhere; each has a head, and the skeletons, thin as they are, a head and a body
    /// and four limbs at least
    #[test]
    fn creatures_drawn_in_frames_fit_their_capsules() {
        let mut checked = 0;
        for look in Look::ALL.into_iter().filter(|&l| framed(l)) {
            let held = if crate::baked::baked(look) { crate::baked::held_bones(look) } else { &[][..] };
            let (mut worst, mut furthest) = (1.0f64, 0.0f64);
            for frame in [0, 1, 6, 11, POSE_WINDUP, POSE_STRIKE, POSE_SPECIAL] {
                if !shown_in(look, frame) && !(crate::baked::baked(look) && frame <= POSE_SPECIAL) {
                    continue;
                }
                let parts = frame_parts(look, frame);
                let points = solid(&parts, 0.05, |p| held.contains(&p.bone) || (p.split != 0 && held.contains(&p.split)));
                if points.is_empty() {
                    continue;
                }
                let hull = Hull { shapes: frame_hull(look, frame).to_vec() };
                let share = inside(&hull, &points, 0.04);
                let over = overreach(&hull, &points);
                (worst, furthest) = (worst.min(share), furthest.max(over));
                assert!(share > 0.985, "{look:?} in frame {frame}: only {:.1}% of it is inside its capsules", share * 100.0);
                assert!(over < 0.2 + 0.1 * look.reach(), "{look:?} in frame {frame}: its capsules reach {over:.2} m past it");
                assert!(hull.shapes.iter().any(|c| c.head), "{look:?} has no head");
                checked += 1;
            }
            println!("{look:?}: {:.1}% inside, {furthest:.2} m past, {} capsules", worst * 100.0, frame_hull(look, 0).len());
        }
        assert!(checked > 150, "only {checked} frames checked");
        let skeleton = frame_hull(Look::Skeleton, 0);
        assert!(skeleton.len() >= 6 && skeleton.iter().any(|c| c.head), "{skeleton:?}");
    }

    /// Every jointed boss, standing and through every part of every move it makes, is inside its
    /// capsules, but for a sliver, what's in its hands aside, and they reach hardly past it
    #[test]
    fn jointed_bosses_fit_their_capsules() {
        for &look in &crate::rig::KINDS {
            let s = look.scale();
            let pieces = crate::rig::piece_parts(look);
            let hits = crate::rig::hit_pieces(look);
            assert!(hits.iter().flatten().any(|c| c.head), "{look:?} has no head");
            let mut rig = Rig::new(look, 3).unwrap();
            let mut moves = vec![(None, Stage::Wind)];
            for m in crate::bosses::repertoire(look) {
                for stage in [Stage::Wind, Stage::Act, Stage::Recover] {
                    moves.push((Some(m), stage));
                }
            }
            let (mut worst, mut furthest) = (1.0f64, 0.0f64);
            for (m, stage) in moves {
                for f in [0, 4, 8] {
                    let mut moment = Moment::still(look);
                    moment.dt = 1.0 / 30.0;
                    moment.engaged = true;
                    moment.doing = m.map(|m| Doing { m, stage, t: f as f64 * 0.12, len: 1.0, held: 0.0 });
                    rig.step(&moment);
                    let mut shapes = Vec::new();
                    jointed(&rig, V::zeros(), UnitQuaternion::identity(), 1.0, &mut shapes);
                    let hull = Hull { shapes };
                    let mut points = Vec::new();
                    for (p, bone) in rig.bones.iter().enumerate() {
                        if bone.shown && hits.get(p).is_some_and(|c| !c.is_empty()) {
                            let parts: Vec<Part> = pieces[p].iter().map(|q| q.scaled(s)).collect();
                            points.extend(solid(&parts, 0.06 * s.max(1.0), |_| false).into_iter().map(|q| bone.at * s + bone.turn * q));
                        }
                    }
                    worst = worst.min(inside(&hull, &points, 0.05 * s.max(1.0)));
                    furthest = furthest.max(overreach(&hull, &points));
                }
            }
            assert!(worst > 0.98, "{look:?}: only {:.1}% of it is inside its capsules", worst * 100.0);
            println!("{look:?}: {:.1}% inside, {furthest:.2} m past", worst * 100.0);
            assert!(furthest < 0.25 + 0.15 * look.reach(), "{look:?}: its capsules reach {furthest:.2} m past it");
        }
    }

    /// Each dragon, avian, gargoyle, great serpent and kraken, going about and fighting, is inside
    /// its capsules but for a little of the edges of its wings, fins and frills, which are too
    /// thin to make out, and they reach hardly past it
    #[test]
    fn creatures_of_jointed_pieces_fit_their_capsules() {
        static MODELS: OnceLock<(Vec<Model>, Vec<Model>, Vec<Model>, Vec<Model>)> = OnceLock::new();
        let (dragons, winged, krakens, serpents) = MODELS.get_or_init(|| (crate::dragons::models(), crate::avians::models(), crate::bosses::kraken::models(), crate::serpents::part_models()));
        let model = |m: u32| -> Option<&'static Model> {
            let m = m as usize;
            let from = |at: usize, of: &'static [Model], pieces: usize| (at..at + pieces).contains(&m).then(|| &of[m - at]);
            from(crate::animals::DRAGON_MODELS_AT, dragons, crate::dragons::KINDS.len() * crate::dragons::PIECES)
                .or_else(|| from(crate::animals::WINGED_MODELS_AT, winged, crate::avians::KINDS.len() * crate::avians::PIECES))
                .or_else(|| from(crate::animals::KRAKEN_MODELS_AT, krakens, krakens.len()))
                .or_else(|| from(crate::animals::ANIMAL_MODELS - crate::serpents::PART_MODELS, serpents, serpents.len()))
        };
        let vpm = 4u32;
        let v = vpm as f64;
        let world = open_ground(160, vpm);
        let dry = |_: f64, _: f64| f64::NEG_INFINITY;
        let sea = |_: f64, _: f64| 6.0 * v;
        let feet = V::new(80.0, 80.0, 4.0) * v;
        let mut looks: Vec<Look> = crate::dragons::KINDS.iter().chain(&crate::avians::KINDS).copied().collect();
        looks.extend(crate::serpents::GREATS.iter().map(|g| g.look));
        looks.extend(crate::bosses::kraken::LOOKS);
        let mut checked = 0;
        for look in looks {
            let water: &dyn Fn(f64, f64) -> f64 = if look.is_kraken() || crate::serpents::great_of(look).is_some_and(|g| g.medium == crate::serpents::Medium::Water) { &sea } else { &dry };
            let mut a = Animal::boss(look, feet + V::new(14.0, 4.0, 0.0) * v, [1, 2, -1], 5);
            if let Some(b) = a.boss.as_mut() {
                b.provoke();
            }
            let (mut worst, mut furthest, mut seen) = (1.0f64, 0.0f64, 0);
            for frame in 0..240 {
                a.update(&world, water, Some(feet), 1.0 / 30.0);
                if let Some(b) = a.boss.as_mut() {
                    b.deeds.clear();
                }
                if frame % 40 != 39 {
                    continue;
                }
                let mut drawn = Vec::new();
                if let Some(d) = &a.dragon {
                    crate::dragons::instances(&a, d, v, &mut drawn);
                } else if let Some(w) = &a.winged {
                    crate::avians::instances(&a, w, v, &mut drawn);
                } else if let Some(c) = a.coils() {
                    c.instances(v, 0, &mut drawn);
                } else if let Some(k) = a.kraken() {
                    k.instances(v, 0, &mut drawn);
                }
                let points = drawn_voxels(&drawn, model, 2);
                let hull = a.hull(v);
                if points.is_empty() || hull.shapes.len() < 2 {
                    continue;
                }
                assert!(hull.shapes.iter().any(|c| c.head), "{look:?} has no head");
                worst = worst.min(inside(&hull, &points, 0.08 * v));
                furthest = furthest.max(overreach(&hull, &points) / v);
                seen += 1;
            }
            assert!(seen > 0, "{look:?} was never drawn");
            println!("{look:?}: {:.1}% inside, {furthest:.2} m past", worst * 100.0);
            assert!(worst > 0.9, "{look:?}: only {:.1}% of it is inside its capsules", worst * 100.0);
            assert!(furthest < 0.3 + 0.1 * look.reach(), "{look:?}: its capsules reach {furthest:.2} m past it");
            checked += 1;
        }
        assert!(checked >= 38, "{checked}");
    }

    /// A shot through a skeleton's head, as it's drawn standing, strikes it there, its head; one
    /// over the top of its skull or past the side of it misses, as does one past its ribs, and one
    /// through them strikes it, not on the head. The ball round its middle that it used to be
    /// struck in missed its head altogether.
    #[test]
    fn a_shot_through_a_skeletons_head_strikes_it() {
        let vpm = 8.0;
        let at = V::new(40.0, 40.0, 4.0) * vpm;
        let mut skeleton = Animal::new(Look::Skeleton, at, 3);
        skeleton.face(0.0);
        let hull = skeleton.hull(vpm);
        // Its head and ribs as they're drawn, from its shapes
        let parts = frame_parts(Look::Skeleton, 0);
        let middle = |bone: u8| {
            let p: Vec<V> = solid(&parts, 0.03, |p| p.bone != bone);
            let (lo, hi) = p.iter().fold((V::repeat(f64::MAX), V::repeat(f64::MIN)), |(lo, hi), q| (lo.inf(q), hi.sup(q)));
            (at + (lo + hi) * 0.5 * vpm, (hi - lo) * 0.5 * vpm)
        };
        let (head, half) = middle(crate::baked::undead::HEAD);
        let (ribs, ribs_half) = middle(crate::baked::undead::TORSO);
        let across = |through: V| (through - V::new(0.0, 6.0, 0.0) * vpm, through + V::new(0.0, 6.0, 0.0) * vpm);
        let (from, to) = across(head);
        assert_eq!(hull.ray(from, to, 0.0).map(|(_, h)| h), Some(true), "a shot through its head");
        let (from, to) = across(head + V::new(0.0, 0.0, half.z + 0.2 * vpm));
        assert!(hull.ray(from, to, 0.08 * vpm).is_none(), "a shot over its head");
        let beside = head + V::new(0.0, half.y + 0.2 * vpm, half.z - 0.12 * vpm);
        assert!(hull.ray(beside - V::new(6.0 * vpm, 0.0, 0.0), beside + V::new(6.0 * vpm, 0.0, 0.0), 0.08 * vpm).is_none(), "a shot past its head");
        let (from, to) = across(ribs);
        assert_eq!(hull.ray(from, to, 0.0).map(|(_, h)| h), Some(false), "a shot through its ribs");
        assert!(ribs_half.x > 0.0);
        // In front of all of it at the height of its ribs, what it holds aside
        let held = crate::baked::held_bones(Look::Skeleton);
        let front = solid(&parts, 0.03, |p| held.contains(&p.bone)).iter().map(|p| p.x).fold(f64::MIN, f64::max);
        let ahead = V::new(at.x + (front + 0.15) * vpm, ribs.y, ribs.z);
        let (from, to) = across(ahead);
        assert!(hull.ray(from, to, 0.08 * vpm).is_none(), "a shot past its ribs");
        // The old ball round its middle
        let (from, to) = across(head);
        let (c, r) = (skeleton.center(vpm as u32), skeleton.body().1 * vpm);
        let missed = Capsule::new(from, to, 0.0, false).gap(c) > r;
        assert!(missed, "the ball round its middle reached its head after all");
    }

    /// Where shots from all round `a` strike it, beside what's drawn of it: each shot aimed through
    /// a point of what's drawn, from eyes in front of it, at its side, over it and behind it, and
    /// `truth` saying what the line comes to first, Some(true) its head, Some(false) the rest of
    /// it, None nothing. Counts, for what's seen first being the rest of it and its head, how many
    /// were struck as nothing, as the rest of it and as its head.
    fn shots_round(a: &Animal, v: f64, points: &[V], truth: &dyn Fn(V, V) -> Option<bool>, table: &mut [[usize; 3]; 2]) {
        let eyes = [V::new(0.0, -9.0, 1.6), V::new(8.0, 3.0, 1.6), V::new(-5.0, 5.0, 6.0), V::new(-12.0, -14.0, 1.2)].map(|e| a.position + e * v);
        for eye in eyes {
            for &q in points {
                let far = eye + (q - eye) * 1.5;
                if let Some(seen) = truth(eye, far) {
                    let struck = a.struck_along(eye, far, 0.0, v);
                    table[seen as usize][struck.map_or(0, |s| 1 + s.1 as usize)] += 1;
                }
            }
        }
    }

    /// Every jointed boss, as the game sets it in its lair and fighting, is struck by a shot
    /// through any of what's drawn of it, from all round, and on the head where what the shot
    /// comes to first is its head: the Bandit Warlord's head among them. Before, a broad chest's or
    /// a beast's whole body's capsule swelled over the head, and a shot at an Ironhide's, a Rime
    /// Jotun's or a Fenhulk's head was mostly taken as one at its body. The Stormbell's heart,
    /// seen only up past the thin rim of its bell, is let off.
    #[test]
    fn shots_strike_jointed_bosses_where_they_are_drawn() {
        static MODELS: OnceLock<Vec<Model>> = OnceLock::new();
        let models = MODELS.get_or_init(crate::rig::models);
        let vpm = 16u32;
        let v = vpm as f64;
        let world = open_ground(40, vpm);
        let dry = |_: f64, _: f64| f64::NEG_INFINITY;
        let feet = V::new(20.0, 20.0, 4.0) * v;
        for &look in &crate::rig::KINDS {
            let mut a = Animal::boss(look, feet + V::new(0.0, 9.0, 0.0) * v, [1, 2, -1], 5);
            if let Some(b) = a.boss.as_mut() {
                b.provoke();
            }
            let hits = crate::rig::hit_pieces(look);
            let mut table = [[0usize; 3]; 2];
            for f in 0..360 {
                a.update(&world, &dry, Some(feet), 1.0 / 30.0);
                if let Some(b) = a.boss.as_mut() {
                    b.deeds.clear();
                }
                if f % 60 != 59 {
                    continue;
                }
                let mut drawn = Vec::new();
                a.rig_instances(vpm, &mut drawn);
                // Each piece as it's drawn, and whether it's the head; what it holds left out
                let placed: Vec<(&Model, V, UnitQuaternion<f64>, f64, bool)> = drawn
                    .iter()
                    .filter_map(|i| {
                        let k = i.model() as usize - crate::animals::RIG_MODELS_AT;
                        let head = hits.get(k % crate::rig::PIECES).filter(|c| !c.is_empty())?.iter().any(|c| c.head);
                        let (at, turn, scale) = i.placed();
                        Some((models.get(k)?, at, turn, scale, head))
                    })
                    .collect();
                // The first of its voxels along a line, the head over the rest where they meet
                let truth = |from: V, to: V| -> Option<bool> {
                    let (length, step) = ((to - from).norm(), 0.3);
                    let mut d = 0.0;
                    while d < length {
                        let w = from + (to - from) * (d / length);
                        let mut seen = None;
                        for &(m, at, turn, scale, head) in &placed {
                            let q = turn.inverse() * (w - at) / scale;
                            let [sx, sy, sz] = m.size;
                            let (x, y, z) = ((q.x + sx as f64 * 0.5).floor(), (q.y + sy as f64 * 0.5).floor(), q.z.floor());
                            if x >= 0.0 && y >= 0.0 && z >= 0.0 && x < sx as f64 && y < sy as f64 && z < sz as f64 && m.voxels[(x as u32 + (y as u32 + z as u32 * sy) * sx) as usize] != AIR {
                                seen = Some(seen.unwrap_or(false) || head);
                            }
                        }
                        if seen.is_some() {
                            return seen;
                        }
                        d += step;
                    }
                    None
                };
                let mut points = Vec::new();
                for &(m, at, turn, scale, head) in &placed {
                    let all = drawn_voxels(&[AnimalInstance::new(0, at, turn, scale, 1.0, 0)], |_| Some(m), 2);
                    points.extend(all.into_iter().step_by(if head { 5 } else { 53 }));
                }
                shots_round(&a, v, &points, &truth, &mut table);
            }
            let [body, head] = table;
            println!("{look:?}: seen first its body {body:?} (struck as nothing, its body, its head), its head {head:?}");
            let (shots, missed) = (body.iter().sum::<usize>() + head.iter().sum::<usize>(), body[0] + head[0]);
            assert!(missed * 100 <= shots * 2, "{look:?}: {missed} of {shots} shots through it missed");
            assert!(body[2] * 100 <= body.iter().sum::<usize>() * 9, "{look:?}: {} of {} shots at its body taken as at its head", body[2], body.iter().sum::<usize>());
            if look != Look::Stormbell {
                assert!(head[2] * 100 >= head.iter().sum::<usize>() * 92, "{look:?}: only {} of {} shots at its head taken as at its head", head[2], head.iter().sum::<usize>());
            }
        }
    }

    /// The monsters drawn in frames with heads of their own are struck through any of their shapes
    /// and on the head where it's the head a shot comes to first, from all round, going about and
    /// fighting: the bandits and the dead and the wolves, and the Mire Lurker, the Tusker and the
    /// Bloater, whose heads were mostly taken for their bodies before
    #[test]
    fn shots_strike_framed_monsters_where_they_are_drawn() {
        let vpm = 16u32;
        let v = vpm as f64;
        let world = open_ground(40, vpm);
        let dry = |_: f64, _: f64| f64::NEG_INFINITY;
        let feet = V::new(20.0, 20.0, 4.0) * v;
        let looks: Vec<Look> = Look::ALL.into_iter().filter(|&l| framed(l) && l.is_monster() && crate::baked::baked(l) && !crate::baked::head_bones(l).is_empty()).collect();
        assert!(looks.len() >= 15 && looks.contains(&Look::Bandit) && looks.contains(&Look::Skeleton), "{looks:?}");
        for look in looks {
            let (heads, held) = (crate::baked::head_bones(look), crate::baked::held_bones(look));
            let is_held = |p: &Part| held.contains(&p.bone) || (p.split != 0 && held.contains(&p.split));
            let mut table = [[0usize; 3]; 2];
            // Three of it, each breathing and swaying in its own time, which goes by its number:
            // numbered alike however many others the tests before have made
            for id in [11, 12, 13] {
                let mut pack = crate::animals::spawn_pack(&world, &dry, &[look], feet + V::new(0.0, 9.0, 0.0) * v, 0.0, id);
                let mut a = pack.pop().expect("one of it");
                a.id = id;
                for f in 0..240 {
                    a.update(&world, &dry, Some(feet), 1.0 / 30.0);
                    if f % 60 != 59 {
                        continue;
                    }
                    let (frame, position, rotation, scale) = a.placement(vpm);
                    let k = scale * look.resolution();
                    // Its shapes as they're drawn, those too thin to be thickened to a voxel
                    let res = look.resolution();
                    let parts: Vec<Part> = frame_parts(look, frame).iter().map(|p| p.thickened(res)).collect();
                    let back = rotation.inverse();
                    // The first of its shapes along a line, in the world
                    let truth = |from: V, to: V| -> Option<bool> {
                        let length = (to - from).norm();
                        let mut d = 0.0;
                        while d < length {
                            let q = back * (from + (to - from) * (d / length) - position) / k;
                            let p = [q.x, q.y, q.z];
                            for (n, part) in parts.iter().enumerate() {
                                if part.material != AIR && !is_held(part) && part.contains(p) && !parts[..n].iter().any(|c| c.material == AIR && c.contains(p)) {
                                    return Some(heads.contains(&part.bone));
                                }
                            }
                            d += 0.25;
                        }
                        None
                    };
                    let points: Vec<V> = solid(&parts, 0.04, is_held).into_iter().step_by(13).map(|p| position + rotation * p * k).collect();
                    shots_round(&a, v, &points, &truth, &mut table);
                }
            }
            let [body, head] = table;
            println!("{look:?}: seen first its body {body:?} (struck as nothing, its body, its head), its head {head:?}");
            let (shots, missed) = (body.iter().sum::<usize>() + head.iter().sum::<usize>(), body[0] + head[0]);
            assert!(missed * 100 <= shots, "{look:?}: {missed} of {shots} shots through it missed");
            assert!(body[2] * 100 <= body.iter().sum::<usize>() * 3, "{look:?}: {} of {} shots at its body taken as at its head", body[2], body.iter().sum::<usize>());
            assert!(head[2] * 100 >= head.iter().sum::<usize>() * 95, "{look:?}: only {} of {} shots at its head taken as at its head", head[2], head.iter().sum::<usize>());
        }
    }

    /// Every demi-boss, grown a third to a half past its kind, is struck through any of what's
    /// drawn of it as big as it's drawn, placed as the instance it's drawn by has it, and on the
    /// head where it's the head a shot comes to first, from all round, going about and fighting.
    /// A shot just over the head its kind would have, through the middle of its own grown head,
    /// strikes it there, and one just over its own grown head misses.
    #[test]
    fn demi_bosses_are_struck_where_they_are_drawn_as_big_as_they_are() {
        let vpm = 16u32;
        let v = vpm as f64;
        let world = open_ground(40, vpm);
        let dry = |_: f64, _: f64| f64::NEG_INFINITY;
        let feet = V::new(20.0, 20.0, 4.0) * v;
        let (mut checked, mut over_kinds) = (0, 0);
        for (kind, demi) in crate::demis::KINDS.iter().enumerate() {
            let look = demi.look;
            assert!(framed(look) && demi.grown >= 1.2, "{look:?}");
            let baked = crate::baked::baked(look);
            let (heads, held) = if baked { (crate::baked::head_bones(look), crate::baked::held_bones(look)) } else { (&[][..], &[][..]) };
            let is_held = |p: &Part| held.contains(&p.bone) || (p.split != 0 && held.contains(&p.split));
            let mut table = [[0usize; 3]; 2];
            let mut pack = crate::animals::spawn_pack(&world, &dry, &[look], feet + V::new(0.0, 9.0, 0.0) * v, 0.0, 21);
            let mut a = pack.pop().expect("one of it");
            a.demi = Some(kind as u8);
            if let Some(b) = a.boss.as_mut() {
                b.demi = true;
                b.provoke();
                b.dig_out();
            }
            assert!((a.grown() - demi.grown).abs() < 1e-9);
            for f in 0..240 {
                a.update(&world, &dry, Some(feet), 1.0 / 30.0);
                if f % 60 != 59 {
                    continue;
                }
                // As it's drawn: where the instance puts it and how big, and the frame it shows
                let (frame, ..) = a.placement(vpm);
                let (position, rotation, scale) = a.instance(vpm).placed();
                let res = look.resolution();
                let k = scale * res;
                assert!(k > v * demi.grown * 0.97, "{look:?} drawn {:.2}× its kind", k / v);
                let parts: Vec<Part> = frame_parts(look, frame).iter().map(|p| p.thickened(res)).collect();
                let back = rotation.inverse();
                let truth = |from: V, to: V| -> Option<bool> {
                    let length = (to - from).norm();
                    let mut d = 0.0;
                    while d < length {
                        let q = back * (from + (to - from) * (d / length) - position) / k;
                        let p = [q.x, q.y, q.z];
                        for (n, part) in parts.iter().enumerate() {
                            if part.material != AIR && !is_held(part) && part.contains(p) && !parts[..n].iter().any(|c| c.material == AIR && c.contains(p)) {
                                return Some(heads.contains(&part.bone));
                            }
                        }
                        d += 0.25;
                    }
                    None
                };
                let points: Vec<V> = solid(&parts, 0.04, is_held).into_iter().step_by(13).map(|p| position + rotation * p * k).collect();
                shots_round(&a, v, &points, &truth, &mut table);
                // Across its own head, just over where the head of its kind would be, and just
                // over its own: the shapes of its head, as they're drawn, in the world
                if !heads.is_empty() {
                    let head: Vec<V> = solid(&parts, 0.03, |p| !heads.contains(&p.bone) || is_held(p)).into_iter().map(|p| position + rotation * p * k).collect();
                    let top = head.iter().map(|p| p.z).fold(f64::MIN, f64::max);
                    let middle = head.iter().sum::<V>() / head.len() as f64;
                    let kinds_top = position.z + (top - position.z) / demi.grown;
                    let sideways = rotation * V::y() * 6.0 * v;
                    let at = V::new(middle.x, middle.y, (kinds_top + 0.05 * v).max(middle.z));
                    assert!(at.z > kinds_top, "{look:?}");
                    if truth(at - sideways, at + sideways) == Some(true) {
                        let struck = a.struck_along(at - sideways, at + sideways, 0.0, v);
                        assert_eq!(struck.map(|s| s.1), Some(true), "{look:?}: a shot across its grown head, over its kind's");
                        over_kinds += 1;
                    }
                    let over = V::new(middle.x, middle.y, top + 0.3 * demi.grown * v);
                    if truth(over - sideways, over + sideways).is_none() {
                        assert!(a.struck_along(over - sideways, over + sideways, 0.0, v).is_none(), "{look:?}: a shot over its grown head");
                    }
                }
            }
            let [body, head] = table;
            println!("{look:?} grown {:.2}: seen first its body {body:?} (struck as nothing, its body, its head), its head {head:?}", demi.grown);
            let (shots, missed) = (body.iter().sum::<usize>() + head.iter().sum::<usize>(), body[0] + head[0]);
            assert!(shots > 200 && missed * 100 <= shots, "{look:?}: {missed} of {shots} shots through it missed");
            if !heads.is_empty() {
                assert!(body[2] * 100 <= body.iter().sum::<usize>() * 3, "{look:?}: {} of {} shots at its body taken as at its head", body[2], body.iter().sum::<usize>());
                assert!(head[2] * 100 >= head.iter().sum::<usize>() * 95, "{look:?}: only {} of {} shots at its head taken as at its head", head[2], head.iter().sum::<usize>());
            }
            checked += 1;
        }
        assert_eq!(checked, crate::demis::KINDS.len());
        assert!(over_kinds >= 12, "{over_kinds} shots across a grown head over its kind's");
    }

    /// A piece of a creature drawn in jointed pieces of its own, as it's drawn: its model, where it
    /// is, turned how and at what scale, in voxels, and what of it it is, BODY, HEAD or WING
    type Piece = (&'static Model, V, UnitQuaternion<f64>, f64, usize);
    const BODY: usize = 0;
    const HEAD: usize = 1;
    const WING: usize = 2;

    /// What of `pieces` a line from `from` to `to` comes to first, the head over the rest where
    /// they meet and the rest over a wing; None if it passes them all by
    fn first_drawn(pieces: &[Piece], from: V, to: V) -> Option<usize> {
        // Where along it, 0 to 1, it's in the box round each piece's model
        let mut spans = Vec::new();
        let mut step = f64::MAX;
        for (n, &(m, at, turn, scale, _)) in pieces.iter().enumerate() {
            let back = turn.inverse();
            let (o, d) = (back * (from - at) / scale, back * (to - from) / scale);
            let [sx, sy, sz] = m.size.map(f64::from);
            let (lo, hi) = (V::new(-sx * 0.5, -sy * 0.5, 0.0), V::new(sx * 0.5, sy * 0.5, sz));
            let (mut t0, mut t1) = (0.0f64, 1.0f64);
            for i in 0..3 {
                if d[i].abs() < 1e-12 {
                    if o[i] < lo[i] || o[i] > hi[i] {
                        t0 = 2.0;
                    }
                    continue;
                }
                let (a, b) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]);
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            if t0 <= t1 {
                spans.push((t0, t1, n, o, d));
                // A third of one of its voxels at a time
                step = step.min(0.33 / d.norm());
            }
        }
        let start = spans.iter().map(|s| s.0).fold(f64::MAX, f64::min);
        let end = spans.iter().map(|s| s.1).fold(f64::MIN, f64::max);
        let mut t = start;
        while t <= end {
            let mut seen: Option<usize> = None;
            for &(t0, t1, n, o, d) in &spans {
                if t < t0 || t > t1 {
                    continue;
                }
                let (m, what) = (pieces[n].0, pieces[n].4);
                let q = o + d * t;
                let [sx, sy, sz] = m.size;
                let (x, y, z) = ((q.x + sx as f64 * 0.5).floor(), (q.y + sy as f64 * 0.5).floor(), q.z.floor());
                if x >= 0.0 && y >= 0.0 && z >= 0.0 && x < sx as f64 && y < sy as f64 && z < sz as f64 && m.voxels[(x as u32 + (y as u32 + z as u32 * sy) * sx) as usize] != AIR {
                    seen = Some(match (seen, what) {
                        (Some(HEAD), _) | (_, HEAD) => HEAD,
                        (Some(BODY), _) | (_, BODY) => BODY,
                        _ => WING,
                    });
                }
            }
            if seen.is_some() {
                return seen;
            }
            t += step;
        }
        None
    }

    /// Every dragon, every avian and gargoyle and the great serpents of the air, called down out of
    /// the sky after the player as the game calls them, flying, beating their wings, diving,
    /// banking and wheeling round, are struck by a shot through any of what's drawn of them, from
    /// the ground and from all round them in the air: on the body, the wings as well, or on the
    /// head where the head's what the shot comes to first; and a shot clearly past them misses.
    /// The Sky Isles' raid bosses, the Roc, the Thunderbird and the Harpy Queen, among them; their
    /// own two, the Aeolith and the Stormbell, are jointed bosses, see above.
    #[test]
    fn shots_strike_fliers_where_they_are_drawn() {
        static MODELS: OnceLock<(Vec<Model>, Vec<Model>, Vec<Model>)> = OnceLock::new();
        let (dragons, winged, serpents) = MODELS.get_or_init(|| (crate::dragons::models(), crate::avians::models(), crate::serpents::part_models()));
        let vpm = 8u32;
        let v = vpm as f64;
        let world = open_ground(120, vpm);
        let dry = |_: f64, _: f64| f64::NEG_INFINITY;
        let feet = V::new(60.0, 60.0, 4.0) * v;
        let ground = feet.z;
        // Each piece of it as it's drawn, and what of it it is
        let pieces = |a: &Animal| -> Vec<Piece> {
            let mut drawn = Vec::new();
            if let Some(d) = &a.dragon {
                crate::dragons::instances(a, d, v, &mut drawn);
            } else if let Some(w) = &a.winged {
                crate::avians::instances(a, w, v, &mut drawn);
            } else if let Some(c) = a.coils() {
                c.instances(v, 0, &mut drawn);
            }
            drawn
                .iter()
                .filter_map(|i| {
                    let m = i.model() as usize;
                    let (at, turn, scale) = i.placed();
                    let (model, what) = if a.dragon.is_some() {
                        let k = m.checked_sub(crate::animals::DRAGON_MODELS_AT)?;
                        let p = k % crate::dragons::PIECES;
                        let what = match p {
                            crate::dragons::HEAD | crate::dragons::JAW => HEAD,
                            _ if (crate::dragons::WING..crate::dragons::WING + 4).contains(&p) => WING,
                            _ => BODY,
                        };
                        (dragons.get(k)?, what)
                    } else if a.winged.is_some() {
                        let k = m.checked_sub(crate::animals::WINGED_MODELS_AT)?;
                        let p = k % crate::avians::PIECES;
                        let what = match p {
                            crate::avians::M_HEAD | crate::avians::M_JAW | crate::avians::M_STONE_HEAD => HEAD,
                            _ if (crate::avians::WING..crate::avians::WING + 4).contains(&p) => WING,
                            _ => BODY,
                        };
                        (winged.get(k)?, what)
                    } else {
                        let k = m.checked_sub(crate::animals::ANIMAL_MODELS - crate::serpents::PART_MODELS)?;
                        (serpents.get(k)?, if k % 3 < 2 { HEAD } else { BODY })
                    };
                    Some((model, at, turn, scale, what))
                })
                .collect()
        };
        let mut looks: Vec<Look> = crate::dragons::KINDS.iter().chain(&crate::avians::KINDS).copied().collect();
        looks.extend(crate::serpents::GREATS.iter().filter(|g| g.medium == crate::serpents::Medium::Air).map(|g| g.look));
        let mut checked = 0;
        for look in looks {
            let reach = look.reach();
            let start = feet + V::new(10.0 + reach, 4.0, 6.0) * v;
            let mut a = if look.is_dragon() {
                crate::dragons::called(look, start, feet, 1, v, 5)
            } else if look.is_winged() {
                crate::avians::called(look, start, feet, 1, v, 5)
            } else {
                let mut a = Animal::boss(look, start, [1, 2, -1], 5);
                if let Some(b) = a.boss.as_mut() {
                    b.provoke();
                }
                a
            };
            // Shots through what's drawn, by what it is and what they struck, nothing, its body or
            // its head; shots clearly past it, and how many of them struck it
            let mut table = [[0usize; 3]; 3];
            let (mut past, mut past_struck) = (0usize, 0usize);
            // How often it was seen in the air, diving, banked, its wings up and down, and which
            // ways it was seen heading
            let (mut aloft, mut diving, mut banked, mut up, mut down, mut ways) = (0, 0, 0, 0, 0, 0u8);
            let mut last: Option<V> = None;
            for f in 0..900 {
                a.update(&world, &dry, Some(feet), 1.0 / 30.0);
                if let Some(b) = a.boss.as_mut() {
                    b.deeds.clear();
                }
                if f % 30 != 29 && f % 30 != 28 {
                    continue;
                }
                let placed = pieces(&a);
                let Some(&(_, middle, turn, _, _)) = placed.first() else { continue };
                if f % 30 == 28 {
                    last = Some(middle);
                    continue;
                }
                // How it's flying
                if middle.z - ground > 2.0 * v {
                    aloft += 1;
                }
                if last.is_some_and(|l| (middle.z - l.z) * 30.0 < -4.0 * v) {
                    diving += 1;
                }
                let side = turn * V::y();
                if side.z.abs() > 0.26 {
                    banked += 1;
                }
                let ahead = turn * V::x();
                ways |= 1 << (((ahead.y.atan2(ahead.x) / std::f64::consts::TAU + 1.0) * 4.0) as u32 % 4);
                if let Some(&(_, _, wing, _, _)) = placed.iter().find(|p| p.4 == WING) {
                    let lift = (wing * V::y()).dot(&(turn * V::z()));
                    if lift > 0.2 {
                        up += 1;
                    } else if lift < -0.2 {
                        down += 1;
                    }
                }
                // From the player on the ground and from all round it in the air
                let out = 6.0 + 1.5 * reach;
                let eyes = [feet + V::new(0.0, 0.0, 1.6) * v, middle + V::new(out, -out * 0.4, 2.0) * v, middle + V::new(-out * 0.7, out * 0.7, -3.0) * v, middle + V::new(3.0, -4.0, out) * v, middle + V::new(-out * 0.7, -out * 0.7, -out * 0.4) * v];
                let mut points = Vec::new();
                for &(m, at, turn, scale, what) in &placed {
                    let all = drawn_voxels(&[AnimalInstance::new(0, at, turn, scale, 1.0, 0)], |_| Some(m), 2);
                    let every = match what {
                        HEAD => 3,
                        WING => 23,
                        _ => 41,
                    };
                    points.extend(all.into_iter().step_by(every).map(|p| (p, what)));
                }
                let near: Vec<V> = placed.iter().flat_map(|&(m, at, turn, scale, _)| drawn_voxels(&[AnimalInstance::new(0, at, turn, scale, 1.0, 0)], |_| Some(m), 2)).collect();
                let clear = (0.4 + 0.05 * reach) * v;
                for eye in eyes {
                    for (n, &(q, _)) in points.iter().enumerate() {
                        let far = eye + (q - eye) * 1.5;
                        if let Some(seen) = first_drawn(&placed, eye, far) {
                            let struck = a.struck_along(eye, far, 0.0, v);
                            table[seen][struck.map_or(0, |s| 1 + s.1 as usize)] += 1;
                        }
                        // One past it, aimed a little to the side of a point of it
                        if n % 7 == 0 {
                            let w = (q - eye).normalize();
                            let across = w.cross(&V::z()).try_normalize(1e-6).unwrap_or_else(V::x);
                            let side = UnitQuaternion::from_axis_angle(&nalgebra::Unit::new_normalize(w), n as f64 * 2.4) * across;
                            let aim = q + side * (clear + 0.5 * v);
                            let line = Capsule::new(eye, eye + (aim - eye) * 1.5, 0.0, false);
                            if near.iter().all(|&p| line.gap(p) > clear) {
                                past += 1;
                                past_struck += a.struck_along(line.a, line.b, 0.0, v).is_some() as usize;
                            }
                        }
                    }
                }
            }
            let [body, head, wing] = table;
            println!(
                "{look:?}: seen first its body {body:?} (struck as nothing, its body, its head), its head {head:?}, a wing {wing:?}; {past_struck} of {past} past it struck; aloft {aloft}, diving {diving}, banked {banked}, wings up {up} down {down}, headings {ways:04b}"
            );
            let all = |r: [usize; 3]| r.iter().sum::<usize>();
            assert!(aloft >= 10, "{look:?} was in the air only {aloft} times");
            assert!(all(body) + all(head) > 0, "{look:?} was never shot at");
            let missed = body[0] + head[0] + wing[0];
            assert!(missed * 100 <= (all(body) + all(head) + all(wing)) * 2, "{look:?}: {missed} shots through it missed");
            assert!(body[2] * 100 <= all(body) * 9 && wing[2] * 100 <= all(wing) * 5, "{look:?}: shots at its body or its wings taken as at its head");
            assert!(head[2] * 100 >= all(head) * 93, "{look:?}: only {} of {} shots at its head taken as at its head", head[2], all(head));
            assert!(past_struck * 100 <= past, "{look:?}: {past_struck} of {past} shots past it struck it");
            checked += 1;
        }
        assert!(checked >= 29, "{checked}");
    }

    /// Every jointed boss, through every part of every move it makes, stays inside the ball shots
    /// are first checked against, see hit_bound(), so none is ever passed by there
    #[test]
    fn jointed_bosses_stay_inside_their_bound() {
        for &look in &crate::rig::KINDS {
            let mut rig = Rig::new(look, 3).unwrap();
            let mut moves = vec![(None, Stage::Wind)];
            for m in crate::bosses::repertoire(look) {
                for stage in [Stage::Wind, Stage::Act, Stage::Recover] {
                    moves.push((Some(m), stage));
                }
            }
            let mut furthest = 0.0f64;
            for (m, stage) in moves {
                for f in 0..10 {
                    let mut moment = Moment::still(look);
                    moment.dt = 1.0 / 30.0;
                    moment.engaged = true;
                    moment.doing = m.map(|m| Doing { m, stage, t: f as f64 * 0.1, len: 1.0, held: 0.0 });
                    rig.step(&moment);
                    let mut shapes = Vec::new();
                    jointed(&rig, V::zeros(), UnitQuaternion::identity(), 1.0, &mut shapes);
                    furthest = shapes.iter().map(|c| c.a.norm().max(c.b.norm()) + c.r).fold(furthest, f64::max);
                }
            }
            // As hit_bound() has it for one as big as it's made
            let bound = look.reach() * 1.15 + 0.5;
            assert!(furthest < bound, "{look:?} reaches {furthest:.2} m from its feet, past {bound:.2}");
        }
    }

    /// A fish is struck on the head at its snout and on its body behind
    #[test]
    fn a_fish_has_a_head_at_its_snout() {
        let hull = Hull { shapes: frame_hull(Look::Silverfin, 0).to_vec() };
        let head = hull.shapes.iter().find(|c| c.head).copied().expect("a head");
        let snout = if head.a.x > head.b.x { head.a } else { head.b };
        let tail = hull.shapes.iter().filter(|c| !c.head).flat_map(|c| [c.a, c.b]).min_by(|p, q| p.x.total_cmp(&q.x)).unwrap();
        let hit = |p: V| hull.ray(p + V::new(0.0, 0.0, 3.0), p - V::new(0.0, 0.0, 3.0), 0.0).map(|(_, h)| h);
        assert_eq!(hit(snout), Some(true));
        assert_eq!(hit(tail), Some(false));
        assert!(snout.x > tail.x + 0.1);
    }

    /// The capsule round shapes takes them all in, and a capsule's met where a line first comes to it
    #[test]
    fn capsules_are_met_where_they_are() {
        let c = Capsule::new(V::new(0.0, 0.0, 0.0), V::new(0.0, 0.0, 2.0), 0.5, false);
        let (t, _) = Hull { shapes: vec![c] }.ray(V::new(-5.0, 0.0, 1.0), V::new(5.0, 0.0, 1.0), 0.0).unwrap();
        assert!((t * 10.0 - 4.5).abs() < 1e-9, "{t}");
        let (t, _) = Hull { shapes: vec![c] }.ray(V::new(0.0, 0.0, 6.0), V::new(0.0, 0.0, -4.0), 0.0).unwrap();
        assert!((t * 10.0 - 3.5).abs() < 1e-9, "{t}");
        assert!(Hull { shapes: vec![c] }.ray(V::new(-5.0, 0.6, 1.0), V::new(5.0, 0.6, 1.0), 0.0).is_none());
        assert!(Hull { shapes: vec![c] }.ray(V::new(-5.0, 0.6, 1.0), V::new(5.0, 0.6, 1.0), 0.15).is_some());
        let fitted = fit(&[(V::new(1.0, 0.0, 0.0), 0.2), (V::new(-1.0, 0.0, 0.0), 0.3), (V::new(0.0, 0.4, 0.1), 0.1)], false).unwrap();
        for (p, r) in [(V::new(1.0, 0.0, 0.0), 0.2), (V::new(-1.0, 0.0, 0.0), 0.3), (V::new(0.0, 0.4, 0.1), 0.1)] {
            assert!((p - fitted.spine_near(p)).norm() + r <= fitted.r + 1e-9);
        }
    }

    /// What working out where shots strike costs in a busy fight: fourteen skeletons in a pack and
    /// sixty shots flying through and past them, a frame's worth, about a tenth of a millisecond,
    /// beside a hundredth for a ball round each one's middle. Run with --ignored --nocapture to see
    /// it.
    #[test]
    #[ignore]
    fn shots_at_a_pack_cost_little() {
        let vpm = 8.0;
        let world = open_ground(48, 8);
        let dry = |_: f64, _: f64| f64::NEG_INFINITY;
        let feet = V::new(24.0, 24.0, 4.0) * vpm;
        let pack = crate::animals::spawn_pack(&world, &dry, &[Look::Skeleton; 14], feet + V::new(0.0, 10.0, 0.0) * vpm, crate::animals::PACK_SPREAD, 3);
        let eye = feet + V::new(0.0, 0.0, 1.6) * vpm;
        let shots: Vec<(V, V)> = (0..60)
            .map(|k| {
                let a = (k as f64 / 60.0 - 0.5) * 0.6;
                let at = eye + V::new(a.sin(), a.cos(), -0.02 * (k % 5) as f64) * (4.0 + 0.15 * k as f64) * vpm;
                (at, at + V::new(a.sin(), a.cos(), 0.0) * 60.0 / 60.0 * vpm)
            })
            .collect();
        let frames = 2000;
        let t = std::time::Instant::now();
        let mut hits = 0;
        for _ in 0..frames {
            for &(from, to) in &shots {
                for a in &pack {
                    hits += a.struck_along(from, to, 0.08 * vpm, vpm).is_some() as usize;
                }
            }
        }
        let each = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        // Beside a ball round each one's middle, as it was
        let t = std::time::Instant::now();
        let mut balls = 0;
        for _ in 0..frames {
            for &(from, to) in &shots {
                for a in &pack {
                    balls += (Capsule::new(from, to, 0.0, false).gap(a.center(vpm as u32)) < a.body().1 * vpm * 1.1) as usize;
                }
            }
        }
        let was = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        println!("{} skeletons, {} shots: {each:.4} ms a frame, {} hits a frame; {was:.4} ms and {} hits as balls", pack.len(), shots.len(), hits / frames, balls / frames);
        assert!(each < 0.2, "{each:.4} ms a frame");
    }

    /// What working out where shots strike a jointed boss costs: sixty shots a frame at the
    /// biggest of them, every one striking it, most where its head and the rest of it meet, as
    /// the crosshair and a volley at its head would, well under a tenth of a millisecond; and the
    /// same at the biggest dragon and the biggest of the avians, flying. Run with --ignored
    /// --nocapture to see it.
    #[test]
    #[ignore]
    fn shots_at_a_jointed_boss_cost_little() {
        let vpm = 16.0;
        let world = open_ground(48, 16);
        let dry = |_: f64, _: f64| f64::NEG_INFINITY;
        let feet = V::new(24.0, 24.0, 4.0) * vpm;
        for look in [Look::Warlord, Look::Ironhide, Look::Hoarback, Look::Fenhulk, Look::Ashwing, Look::WorldpyreAncient, Look::Roc] {
            let at = feet + V::new(0.0, 12.0 + look.reach(), 0.0) * vpm;
            let mut boss = if look.is_dragon() {
                crate::dragons::called(look, at + V::new(0.0, 0.0, 6.0) * vpm, feet, 1, vpm, 5)
            } else if look.is_winged() {
                crate::avians::called(look, at + V::new(0.0, 0.0, 6.0) * vpm, feet, 1, vpm, 5)
            } else {
                Animal::boss(look, at, [1, 2, -1], 5)
            };
            boss.face(-std::f64::consts::FRAC_PI_2);
            for _ in 0..30 {
                boss.update(&world, &dry, Some(feet), 1.0 / 30.0);
            }
            let head = boss.hull(vpm).shapes.iter().filter(|c| c.head).map(|c| (c.a + c.b) * 0.5).next().unwrap();
            let eye = feet + V::new(0.0, 0.0, 1.6) * vpm;
            let shots: Vec<(V, V)> = (0..60)
                .map(|k| {
                    let aim = head + V::new((k % 8) as f64 - 3.5, 0.0, (k / 8) as f64 - 3.5) * 0.08 * vpm;
                    (eye, eye + (aim - eye) * 1.5)
                })
                .collect();
            let frames = 500;
            let t = std::time::Instant::now();
            let (mut hits, mut heads) = (0, 0);
            for _ in 0..frames {
                for &(from, to) in &shots {
                    if let Some((_, head)) = boss.struck_along(from, to, 0.08 * vpm, vpm) {
                        hits += 1;
                        heads += head as usize;
                    }
                }
            }
            let each = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
            // Beside its capsules alone, as it was
            let t = std::time::Instant::now();
            let mut was_heads = 0;
            for _ in 0..frames {
                for &(from, to) in &shots {
                    was_heads += boss.hull(vpm).ray(from, to, 0.08 * vpm).is_some_and(|s| s.1) as usize;
                }
            }
            let was = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
            println!("{look:?}, {} shots: {each:.4} ms a frame, {} hits and {} on the head a frame; {was:.4} ms and {} on the head by its capsules alone", shots.len(), hits / frames, heads / frames, was_heads / frames);
            assert!(each < 0.25, "{look:?}: {each:.4} ms a frame");
        }
    }
}
