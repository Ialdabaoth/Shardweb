//! Trees grown from biology, not drawn: a self-organizing tree model after Palubicki et al. (2009), "Self-organizing
//! tree models for image synthesis", with the Borchert-Honda allocation of resources.
//!
//! A tree is a set of internodes, each ending in a node that may carry two buds: the terminal bud, which continues
//! the shoot, and one lateral bud, which may start a branch. Every season:
//!
//! 1. Light. Every bud and leaf casts a cone of shadow downward into a voxel grid shared by all trees in a `Grove`;
//!    a bud's light is what is left of full sun in its cell (`shade`).
//! 2. Light is summed from the tips to the root: each node knows how much light its main and lateral sides gather.
//! 3. Resource. The root gets resource in proportion to the tree's whole light and hands it up the tree; at every node
//!    it is split between the main and the lateral side by apical dominance (`apical`) weighted by their light.
//! 4. Growth. A bud that got resource grows that many internodes (up to `burst`). Each new internode bends toward
//!    the least shaded neighbouring cell (`photo`) and with or against gravity (`gravi`), and gets a lateral bud
//!    turned round by the golden angle from the last one.
//! 5. Shedding. A branch that gathers too little light for its size dies and falls (`shed`).
//!
//! Limbs are as thick as the pipe model says (a branch's cross-section is the sum of its children's), and leaves
//! are drawn as sprays on the young tips. Everything is deterministic: the same species, seed and neighbours grow the
//! same tree.

use std::f32::consts::PI;

pub type V3 = [f32; 3];
pub fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn mul(a: V3, s: f32) -> V3 { [a[0] * s, a[1] * s, a[2] * s] }
pub fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn len(a: V3) -> f32 { dot(a, a).sqrt() }
pub fn unit(a: V3) -> V3 { let l = len(a); if l > 1e-6 { mul(a, 1.0 / l) } else { [0.0, 0.0, 1.0] } }
/// Turns `v` about the unit axis `k` by `a` radians (Rodrigues).
pub fn rotate(v: V3, k: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    add(add(mul(v, c), mul(cross(k, v), s)), mul(k, dot(k, v) * (1.0 - c)))
}

/// A small, stable random number source.
#[derive(Clone)]
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1) }
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn sym(&mut self) -> f32 { self.f() * 2.0 - 1.0 }
}

/// How a species' leaves look: sprays this long and wide, sagging this much, in this ramp (dark to light).
#[derive(Clone, Copy)]
pub struct Leaf {
    pub len: f32,
    pub wide: f32,
    pub droop: f32,
    /// Sprays per tip, fanned round the shoot.
    pub per_tip: usize,
    /// The least light a tip needs to keep leaves: low for shade-tolerant evergreens.
    pub sun: f32,
    /// How much a leaf's light follows the crown as one rounded form (0..1). High for a clean cel-shaded mass; low
    /// for a willow, whose strands must read one by one and never as a dome.
    pub form: f32,
    /// Seasons a shoot keeps its leaves: a few for broadleaves, many for evergreens.
    pub keep: usize,
    /// How far sprays aim along the shoot (1) or out to the sides (0), and down (negative) or up.
    pub along: f32,
    pub rise: f32,
    pub ramp: [[u8; 3]; 4],
}

/// A species is a handful of numbers.
#[derive(Clone, Copy)]
pub struct Species {
    pub name: &'static str,
    /// Px one internode is long.
    pub metamer: f32,
    /// Apical dominance, 0..1: the share of resource the main shoot takes over the lateral, light being equal.
    pub apical: f32,
    /// Resource per unit of light the root receives.
    pub alpha: f32,
    /// Radians a lateral bud stands off its shoot.
    pub angle: f32,
    /// How strongly shoots turn toward light, and toward the sky (negative: they droop), for the trunk and branches.
    pub photo: f32,
    pub gravi_trunk: f32,
    pub gravi_branch: f32,
    /// The same for twigs (branches off branches): a willow's arch up, then hang down.
    pub gravi_twig: f32,
    /// Px from the trunk's foot a crown can reach before its light fades out: the species' natural spread.
    pub reach: f32,
    /// Random wander per internode: crookedness.
    pub wander: f32,
    /// No branches start below this height (px): the clear trunk.
    pub bare: f32,
    /// The trunk's leader stops above this height (px): a crown that spreads rather than climbs.
    pub top: f32,
    /// A branch dies if it gathers less than this much light per internode.
    pub shed: f32,
    /// Internodes one bud may grow in a season.
    pub burst: usize,
    pub seasons: usize,
    /// Px across of the thinnest twig, for the pipe model.
    pub twig: f32,
    pub leaf: Leaf,
    pub bark: [[u8; 3]; 4],
}

const BARK: [[u8; 3]; 4] = [[44, 24, 34], [86, 46, 40], [134, 82, 50], [182, 126, 72]];
const GREY_BARK: [[u8; 3]; 4] = [[40, 28, 36], [80, 56, 50], [126, 96, 72], [168, 140, 104]];
const WHITE_BARK: [[u8; 3]; 4] = [[110, 106, 116], [190, 188, 186], [236, 234, 226], [255, 255, 250]];
const GREEN: [[u8; 3]; 4] = [[24, 70, 74], [44, 130, 76], [118, 196, 72], [214, 240, 120]];

/// How many times larger than `species()` gives them the game's trees are grown (Heph 2026-12-18: "trees are
/// about half the size they should be", against 48 px adults).
/// (up, across). Heph: "2.5x vertical scaling, 4x horizontal scaling".
pub const TREE_SCALE: (f32, f32) = (2.5, 4.0);

impl Species {
    /// The same tree `k` times as large: its wood k times as long and thick, so it grows to the same shape in a
    /// grove whose cells are k times as wide; its leaves less than k times larger but more to a tip, so a big
    /// tree has finer foliage and not a small tree's leaves blown up.
    pub fn scaled(self, k: f32, stout: f32) -> Species {
        // (`stout`: how many times thicker again its wood is, and wider its crown will be drawn: `Grove::widen`)
        let l = (k * stout.sqrt()).powf(0.85);
        Species {
            metamer: self.metamer * k, reach: self.reach * k, bare: self.bare * k, top: self.top * k, twig: self.twig * k * stout,
            leaf: Leaf { len: self.leaf.len * l, wide: self.leaf.wide * l, droop: self.leaf.droop * l, per_tip: (self.leaf.per_tip as f32 * k * k.sqrt() * stout * 1.5).round() as usize, ..self.leaf },
            ..self
        }
    }
}

pub fn species() -> Vec<Species> {
    let base = Species {
        name: "forest tree", metamer: 2.6, apical: 0.52, alpha: 2.0, angle: 0.75, photo: 0.35, gravi_trunk: 0.25, gravi_branch: 0.05, gravi_twig: 0.0, reach: 22.0,
        wander: 0.12, bare: 12.0, top: 99.0, shed: 0.18, burst: 3, seasons: 14, twig: 0.55,
        leaf: Leaf { len: 6.5, wide: 2.6, droop: 2.0, per_tip: 2, form: 0.65, keep: 2, sun: 0.55, along: 0.6, rise: 0.1, ramp: GREEN },
        bark: BARK,
    };
    vec![
        base,
        Species { name: "old shade tree", apical: 0.45, angle: 0.95, wander: 0.32, bare: 9.0, gravi_branch: -0.02, gravi_twig: -0.05, metamer: 3.0, reach: 23.0, bark: GREY_BARK, ..base },
        Species {
            name: "umbrella pine", apical: 0.62, angle: 1.15, gravi_branch: -0.12, gravi_twig: -0.15, bare: 30.0, top: 38.0, photo: 0.5, metamer: 3.0, reach: 22.0,
            leaf: Leaf { len: 7.5, wide: 3.0, droop: 0.8, per_tip: 2, form: 0.65, keep: 2, sun: 0.55, along: 0.4, rise: 0.0, ramp: GREEN },
            ..base
        },
        Species {
            name: "birch", apical: 0.66, angle: 0.6, gravi_trunk: 0.5, gravi_branch: 0.1, gravi_twig: -0.1, wander: 0.18, bare: 10.0, metamer: 2.4, twig: 0.45, alpha: 2.8, reach: 14.0,
            leaf: Leaf { len: 4.5, wide: 2.0, droop: 1.4, per_tip: 2, form: 0.65, keep: 2, sun: 0.55, along: 0.5, rise: 0.0, ramp: [[44, 104, 60], [96, 170, 60], [170, 218, 80], [236, 250, 150]] },
            bark: WHITE_BARK,
            ..base
        },
        Species {
            name: "willow", apical: 0.5, angle: 0.8, gravi_trunk: 0.3, gravi_branch: 0.25, gravi_twig: -0.9, photo: 0.15, wander: 0.08, bare: 14.0, metamer: 2.8, shed: 0.08, reach: 26.0,
            leaf: Leaf { len: 10.0, wide: 1.1, droop: 7.0, per_tip: 2, form: 0.15, keep: 4, sun: 0.15, along: 0.2, rise: -1.0, ramp: [[30, 80, 60], [66, 140, 64], [140, 200, 80], [220, 244, 150]] },
            ..base
        },
        Species {
            name: "cypress", apical: 0.58, angle: 0.55, gravi_trunk: 0.8, gravi_branch: 0.35, gravi_twig: 0.3, photo: 0.1, wander: 0.06, bare: 3.0, metamer: 2.0, shed: 0.0, alpha: 3.0, reach: 7.0,
            leaf: Leaf { len: 3.5, wide: 1.8, droop: 0.3, per_tip: 3, form: 0.65, keep: 99, sun: -1.0, along: 0.7, rise: 0.4, ramp: [[14, 44, 44], [26, 84, 56], [62, 140, 62], [150, 204, 92]] },
            ..base
        },
    ]
}

pub struct Node {
    pub pos: V3,
    pub parent: usize,
    pub dir: V3,
    /// Children: the shoot continued by the terminal bud, and the branch from the lateral bud.
    pub main: Option<usize>,
    pub lat: Option<usize>,
    /// The buds still waiting: the terminal one (if `main` is none) and the lateral one, with its direction.
    pub tbud: bool,
    pub lbud: Option<V3>,
    pub alive: bool,
    /// 0 on the trunk, one more on each branch off it.
    pub order: u8,
    /// The season it grew in.
    pub born: usize,
    /// The light its own buds got last season.
    pub sun: f32,
    /// Light on each side, resource arriving, internodes in the subtree, and limb radius.
    q_main: f32,
    q_lat: f32,
    v: f32,
    pub count: u32,
    pub radius: f32,
}

pub struct Tree {
    pub species: Species,
    pub nodes: Vec<Node>,
    pub root: V3,
    rng: Rng,
    /// Golden-angle counter for the lateral buds.
    spin: f32,
    pub season: usize,
}

/// The shared space trees grow in: a voxel grid of shadow, `cell` px per voxel.
pub struct Grove {
    pub size: [usize; 3],
    pub cell: f32,
    shadow: Vec<f32>,
    pub trees: Vec<Tree>,
}

const SHADOW_A: f32 = 0.3;
const SHADOW_B: f32 = 1.55;
const SHADOW_DEPTH: i32 = 7;
const FULL_SUN: f32 = 1.0;

impl Grove {
    /// A grove `size` px wide, deep and tall.
    pub fn new(size: [usize; 3], cell: f32) -> Grove {
        let g = [(size[0] as f32 / cell).ceil() as usize, (size[1] as f32 / cell).ceil() as usize, (size[2] as f32 / cell).ceil() as usize];
        Grove { size, cell, shadow: vec![0.0; g[0] * g[1] * g[2]], trees: Vec::new() }
    }

    fn dims(&self) -> [i32; 3] {
        [(self.size[0] as f32 / self.cell).ceil() as i32, (self.size[1] as f32 / self.cell).ceil() as i32, (self.size[2] as f32 / self.cell).ceil() as i32]
    }

    fn cell_of(&self, p: V3) -> Option<[i32; 3]> {
        let d = self.dims();
        let c = [(p[0] / self.cell).floor() as i32, (p[1] / self.cell).floor() as i32, (p[2] / self.cell).floor() as i32];
        (c[0] >= 0 && c[1] >= 0 && c[2] >= 0 && c[0] < d[0] && c[1] < d[1] && c[2] < d[2]).then_some(c)
    }

    fn at(&self, c: [i32; 3]) -> f32 {
        let d = self.dims();
        if c[0] < 0 || c[1] < 0 || c[2] < 0 || c[0] >= d[0] || c[1] >= d[1] {
            return 9.0; // outside the grove's sides: no room to grow
        }
        if c[2] >= d[2] {
            return 9.0;
        }
        self.shadow[((c[2] * d[1] + c[1]) * d[0] + c[0]) as usize]
    }

    /// Spreads every tree `f` times wider about the grove's middle (its wood no longer, its leaves no larger): a
    /// broad crown on a stout trunk. The grove is made as much wider.
    pub fn widen(&mut self, f: f32) {
        let mid = [self.size[0] as f32 * 0.5, self.size[1] as f32 * 0.5];
        self.size = [(self.size[0] as f32 * f).ceil() as usize, (self.size[1] as f32 * f).ceil() as usize, self.size[2]];
        let to = [self.size[0] as f32 * 0.5, self.size[1] as f32 * 0.5];
        let mv = |p: &mut V3| { p[0] = to[0] + (p[0] - mid[0]) * f; p[1] = to[1] + (p[1] - mid[1]) * f; };
        for t in &mut self.trees {
            mv(&mut t.root);
            for n in &mut t.nodes {
                mv(&mut n.pos);
            }
        }
    }

    /// Plants a tree of `species` at ground point `at`.
    pub fn plant(&mut self, species: Species, at: [f32; 2], seed: u64) {
        let root = [at[0], at[1], 0.0];
        let first = Node {
            pos: root, parent: usize::MAX, dir: [0.0, 0.0, 1.0], main: None, lat: None, tbud: true, lbud: None, alive: true, order: 0, born: 0, sun: 1.0,
            q_main: 0.0, q_lat: 0.0, v: 0.0, count: 1, radius: species.twig,
        };
        self.trees.push(Tree { species, nodes: vec![first], root, rng: Rng::new(seed), spin: 0.0, season: 0 });
    }

    /// Every bud casts shadow into the cells below it, more the nearer.
    fn cast(&mut self) {
        self.shadow.iter_mut().for_each(|s| *s = 0.0);
        let d = self.dims();
        let mut marks: Vec<[i32; 3]> = Vec::new();
        for t in &self.trees {
            for n in t.nodes.iter().filter(|n| n.alive && (n.tbud || n.lbud.is_some() || n.main.is_none())) {
                if let Some(c) = self.cell_of(n.pos) {
                    marks.push(c);
                }
            }
        }
        for c in marks {
            for q in 0..=SHADOW_DEPTH {
                let z = c[2] - q;
                if z < 0 {
                    break;
                }
                let s = SHADOW_A * SHADOW_B.powi(-q);
                for y in (c[1] - q).max(0)..=(c[1] + q).min(d[1] - 1) {
                    for x in (c[0] - q).max(0)..=(c[0] + q).min(d[0] - 1) {
                        self.shadow[((z * d[1] + y) * d[0] + x) as usize] += s;
                    }
                }
            }
        }
    }

    /// Light at a point, less the bud's own shadow.
    fn light(&self, p: V3) -> f32 {
        match self.cell_of(p) {
            Some(c) => (FULL_SUN - self.at(c) + SHADOW_A).max(0.0),
            None => 0.0,
        }
    }

    /// Which way the light is: the 26 cells round `p`, each pulling by how much less shaded it is than their mean.
    /// Where all are alike there is no pull.
    fn brightest(&self, p: V3) -> V3 {
        let Some(c) = self.cell_of(p) else { return [0.0, 0.0, 0.0] };
        let mut cells = [(0.0f32, [0.0f32; 3]); 26];
        let (mut k, mut mean) = (0, 0.0);
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let s = self.at([c[0] + dx, c[1] + dy, c[2] + dz]).min(3.0);
                    cells[k] = (s, unit([dx as f32, dy as f32, dz as f32]));
                    mean += s / 26.0;
                    k += 1;
                }
            }
        }
        let v = cells.iter().fold([0.0; 3], |v, (s, d)| add(v, mul(*d, mean - s)));
        if len(v) < 1e-3 { [0.0, 0.0, 0.0] } else { unit(v) }
    }

    /// Light at `p` for tree `k`: the grove's light, fading out past the species' reach from its trunk.
    fn light_for(&self, k: usize, p: V3) -> f32 {
        let t = &self.trees[k];
        let r = (p[0] - t.root[0]).hypot(p[1] - t.root[1]);
        self.light(p) * (1.0 - (r - t.species.reach) / 5.0).clamp(0.0, 1.0)
    }

    /// One season for every tree.
    pub fn season(&mut self) {
        self.cast();
        for k in 0..self.trees.len() {
            // light at every bud, then summed from the tips down (children come after their parents in the list)
            let n = self.trees[k].nodes.len();
            for i in (0..n).rev() {
                let (pos, tbud, lbud, alive, main, lat, lat_dir) = {
                    let nd = &self.trees[k].nodes[i];
                    (nd.pos, nd.tbud, nd.lbud.is_some(), nd.alive, nd.main, nd.lat, nd.lbud)
                };
                if !alive {
                    continue;
                }
                let t = &self.trees[k];
                let q_main = match main {
                    Some(m) if t.nodes[m].alive => t.nodes[m].q_main + t.nodes[m].q_lat,
                    _ if tbud => self.light_for(k, pos),
                    _ => 0.0,
                };
                let q_lat = match lat {
                    Some(l) if t.nodes[l].alive => t.nodes[l].q_main + t.nodes[l].q_lat,
                    _ if lbud => self.light_for(k, add(pos, mul(lat_dir.unwrap_or([0.0, 0.0, 1.0]), 1.0))),
                    _ => 0.0,
                };
                let count = 1 + main.filter(|&m| t.nodes[m].alive).map_or(0, |m| t.nodes[m].count) + lat.filter(|&l| t.nodes[l].alive).map_or(0, |l| t.nodes[l].count);
                let sun = if main.is_none() || lbud { self.light_for(k, pos) } else { 0.0 };
                let nd = &mut self.trees[k].nodes[i];
                (nd.q_main, nd.q_lat, nd.count, nd.sun) = (q_main, q_lat, count, sun);
            }
            self.shed(k);
            self.allocate(k);
            self.grow(k);
            let t = &mut self.trees[k];
            t.season += 1;
            pipe(t);
        }
    }

    /// Branches that do not pay their way in light die.
    fn shed(&mut self, k: usize) {
        let t = &mut self.trees[k];
        let n = t.nodes.len();
        for i in 1..n {
            let p = t.nodes[i].parent;
            if !t.nodes[i].alive || !t.nodes[p].alive || t.nodes[p].lat != Some(i) {
                continue;
            }
            let q = t.nodes[i].q_main + t.nodes[i].q_lat;
            if q / (t.nodes[i].count as f32) < t.species.shed && t.nodes[i].count > 2 {
                kill(t, i);
            }
        }
    }

    /// Resource from the root up, split at every node by apical dominance and light (Borchert-Honda).
    fn allocate(&mut self, k: usize) {
        let t = &mut self.trees[k];
        let lam = t.species.apical;
        let total = t.nodes[0].q_main + t.nodes[0].q_lat;
        t.nodes[0].v = t.species.alpha * total;
        for i in 0..t.nodes.len() {
            if !t.nodes[i].alive {
                continue;
            }
            let (v, qm, ql) = (t.nodes[i].v, t.nodes[i].q_main, t.nodes[i].q_lat);
            let denom = lam * qm + (1.0 - lam) * ql;
            let vm = if denom > 0.0 { v * lam * qm / denom } else { 0.0 };
            let vl = v - vm;
            if let Some(m) = t.nodes[i].main {
                t.nodes[m].v = vm;
            } else {
                t.nodes[i].q_main = vm; // a bud's share is kept here until it grows
            }
            if let Some(l) = t.nodes[i].lat {
                t.nodes[l].v = vl;
            } else {
                t.nodes[i].q_lat = vl;
            }
        }
    }

    /// Buds with resource grow shoots.
    fn grow(&mut self, k: usize) {
        let n = self.trees[k].nodes.len();
        for i in 0..n {
            if !self.trees[k].nodes[i].alive {
                continue;
            }
            let (tbud, lbud, vm, vl) = {
                let nd = &self.trees[k].nodes[i];
                (nd.tbud && nd.main.is_none(), nd.lbud.filter(|_| nd.lat.is_none()), nd.q_main, nd.q_lat)
            };
            if tbud {
                let dir = self.trees[k].nodes[i].dir;
                if let Some(c) = self.shoot(k, i, dir, vm, false) {
                    self.trees[k].nodes[i].main = Some(c);
                    self.trees[k].nodes[i].tbud = false;
                } else {
                    // a leader at the species' height stops for good, and its share goes to the branches
                    let nd = &self.trees[k].nodes[i];
                    if nd.order == 0 && nd.pos[2] + self.trees[k].species.metamer > self.trees[k].species.top {
                        self.trees[k].nodes[i].tbud = false;
                    }
                }
            }
            if let Some(dir) = lbud {
                if let Some(c) = self.shoot(k, i, dir, vl, true) {
                    self.trees[k].nodes[i].lat = Some(c);
                    self.trees[k].nodes[i].lbud = None;
                }
            }
        }
    }

    /// Grows a shoot of up to `burst` internodes from node `from`, starting along `dir`. Returns its first node.
    fn shoot(&mut self, k: usize, from: usize, dir: V3, v: f32, lateral: bool) -> Option<usize> {
        let sp = self.trees[k].species;
        let steps = (v.floor() as usize).min(sp.burst);
        if steps == 0 {
            return None;
        }
        let order = self.trees[k].nodes[from].order + lateral as u8;
        let (mut at, mut d, mut parent, mut first) = (self.trees[k].nodes[from].pos, dir, from, None);
        let season = self.trees[k].season;
        for s in 0..steps {
            let toward = self.brightest(at);
            let g = match order { 0 => sp.gravi_trunk, 1 => sp.gravi_branch, _ => sp.gravi_twig };
            let w = {
                let r = &mut self.trees[k].rng;
                [r.sym(), r.sym(), r.sym()]
            };
            let photo = if order == 0 { sp.photo * 0.3 } else { sp.photo };
            d = unit(add(add(add(d, mul(toward, photo)), [0.0, 0.0, g]), mul(w, sp.wander)));
            let next = add(at, mul(d, sp.metamer));
            // the leader stops at the species' height; nothing grows out of the grove
            if (order == 0 && next[2] > sp.top) || self.cell_of(next).is_none() {
                if s == 0 {
                    return None;
                }
                break;
            }
            // a lateral bud, turned round the shoot by the golden angle from the last, standing off it by `angle`
            let spin = {
                let t = &mut self.trees[k];
                t.spin += 2.399_963;
                t.spin
            };
            let across = unit(cross(d, if d[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] }));
            let side = rotate(across, d, spin);
            let lbud = (next[2] >= sp.bare).then(|| unit(rotate(d, unit(cross(d, side)), sp.angle)));
            let t = &mut self.trees[k];
            t.nodes.push(Node {
                pos: next, parent, dir: d, main: None, lat: None, tbud: true, lbud, alive: true, order, born: season, sun: 1.0,
                q_main: 0.0, q_lat: 0.0, v: 0.0, count: 1, radius: sp.twig,
            });
            let me = t.nodes.len() - 1;
            if first.is_none() {
                first = Some(me);
            } else {
                t.nodes[parent].main = Some(me);
                t.nodes[parent].tbud = false;
            }
            at = next;
            parent = me;
        }
        first
    }
}

fn kill(t: &mut Tree, i: usize) {
    let mut stack = vec![i];
    while let Some(j) = stack.pop() {
        t.nodes[j].alive = false;
        stack.extend(t.nodes[j].main);
        stack.extend(t.nodes[j].lat);
    }
}

const PIPE: f32 = 2.6;

/// Limb radii by the pipe model: a node's cross-section is the sum of its children's.
fn pipe(t: &mut Tree) {
    let twig = t.species.twig;
    for i in (0..t.nodes.len()).rev() {
        if !t.nodes[i].alive {
            continue;
        }
        // Leonardo's rule with the exponent measured on real trees (about 2.5) rather than 2: trunks a little slimmer
        let mut area = 0.0;
        for c in [t.nodes[i].main, t.nodes[i].lat].into_iter().flatten() {
            if t.nodes[c].alive {
                area += t.nodes[c].radius.powf(PIPE);
            }
        }
        t.nodes[i].radius = area.powf(1.0 / PIPE).max(twig);
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Into slices: the same sheet layout as tools/export.js (one row of `count` slices, each w x h).

pub struct Sheet {
    pub w: usize,
    pub h: usize,
    pub count: usize,
    /// The pixels as painted, lit by LIGHT (what a plain sheet holds, and what the engine shows with no normals).
    pub rgba: Vec<u8>,
    /// Laid out like `rgba`, for the engine's dynamic light (assets.rs `normals`): octahedral normal in r, g, the
    /// ramp's number in `ramps()` in b, and in a how much brighter or darker than its normal alone says the pixel was
    /// painted (128 + 254 x the difference; 0: no normal, as for petals painted in fixed colours).
    pub normals: Vec<u8>,
}

static RAMPS: std::sync::Mutex<Vec<[[u8; 3]; 4]>> = std::sync::Mutex::new(Vec::new());

/// The number (1-based) of a ramp in the list every sheet's normals refer to, adding it if it is new.
pub fn ramp_id(r: &[[u8; 3]; 4]) -> u8 {
    let mut all = RAMPS.lock().unwrap();
    match all.iter().position(|x| x == r) {
        Some(i) => i as u8 + 1,
        None => {
            assert!(all.len() < 254, "more than 254 colour ramps");
            all.push(*r);
            all.len() as u8
        }
    }
}

/// Every ramp so far, in number order: write them as `ramps.png`, 4 px wide, one a row.
pub fn ramps() -> Vec<[[u8; 3]; 4]> {
    RAMPS.lock().unwrap().clone()
}

/// How lit (0..1) a surface facing `n` is under `l`, before the band is picked: the light pass's `lit_amount`.
pub fn lit_std(n: V3, l: V3) -> f32 {
    0.1 + 0.85 * (dot(unit(n), l) * 0.5 + 0.5).max(0.0).powf(1.4)
}

/// A unit normal folded onto the octahedron, each axis -1..1 as 0..255.
pub fn oct(n: V3) -> [u8; 2] {
    let n = unit(n);
    let k = n[0].abs() + n[1].abs() + n[2].abs();
    let (mut x, mut y) = (n[0] / k, n[1] / k);
    if n[2] < 0.0 {
        let (ox, oy) = (x, y);
        x = (1.0 - oy.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        y = (1.0 - ox.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
    }
    [((x * 0.5 + 0.5) * 255.0).round() as u8, ((y * 0.5 + 0.5) * 255.0).round() as u8]
}

pub const LIGHT: V3 = [-0.55 / 1.01, -0.4 / 1.01, 0.73 / 1.01];

pub fn lit(n: V3) -> f32 {
    (dot(unit(n), LIGHT)).max(0.0)
}

pub fn band(r: &[[u8; 3]; 4], t: f32) -> [u8; 3] {
    r[((t.clamp(0.0, 0.999)) * 4.0) as usize]
}

impl Sheet {
    pub fn new(w: usize, h: usize, count: usize) -> Sheet {
        Sheet { w, h, count, rgba: vec![0; w * count * h * 4], normals: vec![0; w * count * h * 4] }
    }

    pub fn set(&mut self, z: i32, x: i32, y: i32, c: [u8; 3]) {
        if x < 0 || y < 0 || z < 0 || x as usize >= self.w || y as usize >= self.h || z as usize >= self.count {
            return;
        }
        let i = ((y as usize * self.w * self.count) + z as usize * self.w + x as usize) * 4;
        self.rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        self.normals[i..i + 4].copy_from_slice(&[0; 4]);
    }

    /// A pixel in `ramp`'s band for `t`, facing `n`: painted as LIGHT shows it, and relit by the engine's light.
    pub fn set_lit(&mut self, z: i32, x: i32, y: i32, ramp: &[[u8; 3]; 4], n: V3, t: f32) {
        if x < 0 || y < 0 || z < 0 || x as usize >= self.w || y as usize >= self.h || z as usize >= self.count {
            return;
        }
        let c = band(ramp, t);
        let i = ((y as usize * self.w * self.count) + z as usize * self.w + x as usize) * 4;
        self.rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        let o = oct(n);
        let bias = (128.0 + (t - lit_std(n, LIGHT)) * 254.0).round().clamp(1.0, 255.0) as u8;
        self.normals[i..i + 4].copy_from_slice(&[o[0], o[1], ramp_id(ramp), bias]);
    }

    pub fn get(&self, z: usize, x: usize, y: usize) -> Option<[u8; 3]> {
        let i = ((y * self.w * self.count) + z * self.w + x) * 4;
        (self.rgba[i + 3] > 0).then(|| [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]])
    }

    /// A tube from `a` to `b`, radius `r0` to `r1`, shaded as bark lit from the upper left.
    pub fn limb(&mut self, a: V3, b: V3, r0: f32, r1: f32, bark: &[[u8; 3]; 4], seed: u32) {
        let n = (len(sub(b, a)) * 3.0).ceil().max(2.0) as usize;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let p = add(a, mul(sub(b, a), t));
            let r = r0 + (r1 - r0) * t;
            let z = p[2].round() as i32;
            let rr = r.max(0.5);
            for y in (p[1] - rr - 1.0).floor() as i32..=(p[1] + rr + 1.0).ceil() as i32 {
                for x in (p[0] - rr - 1.0).floor() as i32..=(p[0] + rr + 1.0).ceil() as i32 {
                    let (dx, dy) = (x as f32 + 0.5 - p[0], y as f32 + 0.5 - p[1]);
                    let d = (dx * dx + dy * dy).sqrt();
                    if d > rr {
                        continue;
                    }
                    let furrow = if (hash(((dy.atan2(dx) + PI) * 3.2) as i32, z / 4, seed as i32) % 100) < 28 { -0.22 } else { 0.0 };
                    let t = (0.2 + 0.8 * lit([dx, dy, 0.25]) + furrow) * if rr < 1.4 { 0.55 } else { 1.0 };
                    self.set_lit(z, x, y, bark, [dx, dy, 0.25], t);
                }
            }
        }
    }

    /// A leaf spray: a flat, pointed, notched fan from `o` along `d` (see novum-objects.html's spray).
    /// `form`: the crown's centre and half-sizes. The light on each leaf is mostly the crown's (where the leaf sits
    /// on that rounded mass) and a little its own, so the bands sweep cleanly across the whole crown, cel-shaded,
    /// while each spray keeps its pointed outline.
    pub fn spray(&mut self, o: V3, d: V3, l: f32, wide: f32, droop: f32, ramp: &[[u8; 3]; 4], seed: u32, tilt: f32, form: (V3, V3), weight: f32) {
        let d = unit(d);
        let mut side = cross(d, [0.0, 0.0, 1.0]);
        if side[0].hypot(side[1]) < 0.1 {
            side = [1.0, 0.0, 0.0];
        }
        let side = unit(side);
        let mut face = unit(cross(side, d));
        if face[2] < 0.0 {
            face = mul(face, -1.0);
        }
        let across = unit(add(mul(side, 1.0 - tilt), mul(face, tilt)));
        let mut n = unit(cross(across, d));
        if n[2] < 0.0 {
            n = mul(n, -1.0);
        }
        let steps = (l * 3.0).ceil() as usize;
        let notch = 1.6 + (seed % 3) as f32 * 0.3;
        for i in 0..=steps {
            let u = i as f32 / steps as f32;
            let w = wide * (PI * u.powf(0.75).min(1.0)).sin().max(0.0).powf(0.9);
            let c = add(add(o, mul(d, u * l)), [0.0, 0.0, -droop * u * u]);
            let nn = unit(add(n, mul(d, -0.6 * u * droop / l.max(1.0))));
            let (fc, fr) = form;
            let rel = sub(c, fc);
            let crown = unit([rel[0] / (fr[0] * fr[0]), rel[1] / (fr[1] * fr[1]), rel[2] / (fr[2] * fr[2])]);
            // half-Lambert, so the shaded side of the crown is the ramp's second band, not black
            let nb = unit(add(mul(crown, weight), mul(nn, 1.0 - weight)));
            let t0 = 0.1 + 0.85 * (dot(nb, LIGHT) * 0.5 + 0.5).powf(1.4);
            let serr = ((u * l / notch).floor() as i32 % 2) as f32 * 0.35;
            let mut v = -w;
            while v <= w {
                let a = v.abs() / w.max(0.01);
                v += 0.4;
                if a > 1.0 - if a > 0.5 { serr } else { 0.0 } {
                    continue;
                }
                let p = add(c, mul(across, v - 0.4));
                let t = t0 + if a < 0.15 && u < 0.85 { -0.18 } else { 0.0 } + if v < 0.0 { 0.06 } else { -0.04 } + if a > 0.8 { -0.08 } else { 0.0 };
                self.set_lit(p[2].round() as i32, (p[0] - 0.5).round() as i32, (p[1] - 0.5).round() as i32, ramp, nb, t);
            }
        }
    }
}

pub fn hash(a: i32, b: i32, c: i32) -> u32 {
    let mut n = (a.wrapping_add(1).wrapping_mul(73856093)) ^ (b.wrapping_add(1).wrapping_mul(19349663)) ^ (c.wrapping_add(1).wrapping_mul(83492791));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    (n ^ (n >> 16)) as u32
}

/// Draws every tree of the grove into one sheet the grove's size: limbs, then leaves on the young tips.
pub fn draw(grove: &Grove) -> Sheet {
    let mut s = Sheet::new(grove.size[0], grove.size[1], grove.size[2]);
    for (k, t) in grove.trees.iter().enumerate() {
        let sp = &t.species;
        for (i, n) in t.nodes.iter().enumerate().skip(1) {
            if !n.alive {
                continue;
            }
            let p = &t.nodes[n.parent];
            // twigs are hidden in their leaves; drawing them only speckles the crown
            if n.radius < sp.twig * 1.6 && n.main.is_none() {
                continue;
            }
            s.limb(p.pos, n.pos, p.radius.max(n.radius) * 0.5 + 0.2, n.radius * 0.5 + 0.2, &sp.bark, (k * 1000 + i) as u32);
        }
        // the trunk's foot flares
        s.limb(t.root, add(t.root, [0.0, 0.0, 2.0]), t.nodes[0].radius * 0.5 + 1.4, t.nodes[0].radius * 0.5 + 0.4, &sp.bark, 7);
        let lf = sp.leaf;
        let leafy = |n: &Node| n.alive && n.main.is_none() && n.sun >= lf.sun && t.season.saturating_sub(n.born) <= lf.keep;
        // the crown as one form: the middle of the leafy tips and how far they spread each way
        let tips: Vec<V3> = t.nodes.iter().skip(1).filter(|n| leafy(n)).map(|n| n.pos).collect();
        let k_n = tips.len().max(1) as f32;
        let centre = mul(tips.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / k_n);
        let spread = tips.iter().fold([0.0f32; 3], |a, p| [a[0].max((p[0] - centre[0]).abs()), a[1].max((p[1] - centre[1]).abs()), a[2].max((p[2] - centre[2]).abs())]);
        let form = (centre, [spread[0].max(4.0) + lf.len * 0.5, spread[1].max(4.0) + lf.len * 0.5, spread[2].max(4.0) + lf.len * 0.5]);
        for (i, n) in t.nodes.iter().enumerate() {
            // leaves on the last two seasons' growth, where a shoot ends or a lateral bud still sleeps
            if !n.alive || t.season.saturating_sub(n.born) > lf.keep || i == 0 {
                continue;
            }
            // leaves only where a shoot ends and the light reaches: the shaded inside of a crown is bare wood
            if n.main.is_none() == false || n.sun < lf.sun {
                continue;
            }
            let tip = true;
            let per = lf.per_tip;
            for j in 0..per {
                let h = hash(i as i32, j as i32, k as i32);
                let az = j as f32 / per as f32 * 2.0 * PI + (h % 100) as f32 * 0.012;
                let out = unit([n.dir[0] * lf.along + az.cos() * (1.0 - lf.along), n.dir[1] * lf.along + az.sin() * (1.0 - lf.along), n.dir[2] * lf.along + lf.rise]);
                let l = lf.len * (0.75 + ((h >> 8) % 100) as f32 * 0.005) * if tip { 1.0 } else { 0.7 };
                // a widened tree's tips stand further apart: its sprays start scattered round the tip to close the crown
                let wide = (TREE_SCALE.1 / TREE_SCALE.0 - 1.0).max(0.0) * sp.metamer * 1.6;
                let (h2, h3) = (hash(j as i32, k as i32, i as i32), hash(k as i32, i as i32, j as i32));
                let from = if j < 2 { n.pos } else { add(n.pos, [((h2 % 200) as f32 * 0.01 - 1.0) * wide, (((h2 >> 9) % 200) as f32 * 0.01 - 1.0) * wide, ((h3 % 200) as f32 * 0.01 - 1.0) * wide * 0.45]) };
                s.spray(from, out, l, lf.wide, lf.droop * l / lf.len, &lf.ramp, h, ((h >> 16) % 25) as f32 * 0.01, form, lf.form);
            }
        }
    }
    s
}

/// The sheet seen as the game shows it: slices stacked bottom first, each one px higher, the ground squashed to
/// three quarters, with a dark outline. Returns RGBA and size.
pub fn preview(s: &Sheet, scale: usize, bg: [u8; 3]) -> (Vec<u8>, usize, usize) {
    let squash = 0.75;
    let (w, h) = (s.w + 4, (s.h as f32 * squash) as usize + s.count + 4);
    let mut img = vec![None::<[u8; 3]>; w * h];
    for z in 0..s.count {
        for y in 0..s.h {
            for x in 0..s.w {
                if let Some(c) = s.get(z, x, y) {
                    let sx = x + 2;
                    let sy = ((y as f32 * squash) as usize + s.count + 2).saturating_sub(z);
                    if sy < h {
                        img[sy * w + sx] = Some(c);
                    }
                }
            }
        }
    }
    // outline: empty pixels next to filled ones
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let c = match img[y * w + x] {
                Some(c) => c,
                None => {
                    let near = [(0i32, 1i32), (0, -1), (1, 0), (-1, 0)].iter().any(|(dx, dy)| {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h && img[ny as usize * w + nx as usize].is_some()
                    });
                    if near { [16, 14, 22] } else { bg }
                }
            };
            out[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    let (bw, bh) = (w * scale, h * scale);
    let mut big = vec![0u8; bw * bh * 4];
    for y in 0..bh {
        for x in 0..bw {
            let i = ((y / scale) * w + x / scale) * 4;
            big[(y * bw + x) * 4..(y * bw + x) * 4 + 4].copy_from_slice(&out[i..i + 4]);
        }
    }
    (big, bw, bh)
}
