//! Where a shard's plants stand, grown instead of scattered: an individual-based forest model (in the line of the
//! JABOWA / SORTIE gap models) on the site maps genesis made.
//!
//! Every tree is an individual with a place, a height and an age. Each year:
//! - light: what reaches a plant is what the crowns of taller neighbours leave (asymmetric competition for light);
//! - growth: height comes faster with light and with how well the spot suits the species (its niche on warmth,
//!   wetness, soil and wind);
//! - death: a plant kept in deeper shade than its species tolerates for some years dies, as does one past its age,
//!   and a few die by chance (windthrow, blight): their gaps let light down again;
//! - seed: grown plants drop seed round themselves (a short kernel for heavy nuts, a long one for winged seed), and
//!   a little seed rain drifts in from beyond the shard for the pioneers. A seed takes only where the spot suits it,
//!   enough light reaches the ground for its kind, and no stem stands right there.
//! Small plants live and die too fast to follow one by one: they are placed at the end by the same niche and the
//! light under the final canopy. Ground cover follows the same: deep shade is forest floor, thin soil bare or mossy.

use crate::land::Land;

pub struct Species {
    pub id: &'static str,
    /// Crown radius in px at full height.
    crown: f32,
    /// Height gained a year at full light on a perfect spot (height runs 0..1).
    rate: f32,
    /// 0: needs open sky; 1: grows in deep shade.
    shade: f32,
    life: f32,
    /// Mean px a seed travels.
    reach: f32,
    /// Share of the seed rain from beyond the shard.
    rain: f32,
    /// How surely a seed that lands well takes: many light winged seeds take seldom, heavy nuts often.
    vigour: f32,
    wet: (f32, f32),
    warm: (f32, f32),
    soil_min: f32,
    wind_max: f32,
}

pub const TREES: [Species; 6] = [
    Species { id: "grown-birch", crown: 64.0, rate: 0.09, shade: 0.12, life: 70.0, reach: 70.0, rain: 0.35, vigour: 0.12, wet: (0.5, 0.35), warm: (0.4, 0.4), soil_min: 0.05, wind_max: 0.75 },
    Species { id: "grown-umbrella-pine", crown: 100.0, rate: 0.06, shade: 0.1, life: 160.0, reach: 40.0, rain: 0.2, vigour: 0.2, wet: (0.25, 0.3), warm: (0.65, 0.35), soil_min: 0.05, wind_max: 0.75 },
    Species { id: "grown-willow", crown: 60.0, rate: 0.08, shade: 0.2, life: 90.0, reach: 50.0, rain: 0.2, vigour: 0.25, wet: (0.68, 0.12), warm: (0.5, 0.45), soil_min: 0.15, wind_max: 0.55 },
    Species { id: "grown-cypress", crown: 36.0, rate: 0.04, shade: 0.35, life: 250.0, reach: 25.0, rain: 0.15, vigour: 0.3, wet: (0.3, 0.3), warm: (0.7, 0.35), soil_min: 0.12, wind_max: 0.9 },
    Species { id: "grown-forest-tree", crown: 92.0, rate: 0.035, shade: 0.5, life: 220.0, reach: 18.0, rain: 0.3, vigour: 0.45, wet: (0.55, 0.3), warm: (0.55, 0.4), soil_min: 0.3, wind_max: 0.55 },
    Species { id: "grown-old-shade-tree", crown: 108.0, rate: 0.022, shade: 0.8, life: 320.0, reach: 14.0, rain: 0.2, vigour: 0.5, wet: (0.55, 0.25), warm: (0.5, 0.35), soil_min: 0.4, wind_max: 0.45 },
];

pub struct Tree {
    pub kind: usize,
    pub pos: [f32; 2],
    /// 0..1 of the species' full height.
    pub height: f32,
    age: f32,
    stress: u8,
    /// Its number in order of taking root: a name that stays.
    pub id: u32,
}

pub struct Ecology {
    pub trees: Vec<Tree>,
    /// Grass tufts: (paint, place, turn, scale).
    pub sward: Vec<(usize, [f32; 2], f32, f32)>,
    /// (object id, place) for the small plants.
    pub herbs: Vec<(&'static str, [f32; 2])>,
    /// Light reaching the ground per tile, 0..1, under the final canopy.
    pub floor_light: Vec<f32>,
    /// Trees that ever took, and that died, over the run.
    pub born: usize,
    pub died: usize,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn bell(v: f32, (mid, width): (f32, f32)) -> f32 {
    let d = (v - mid) / width;
    (-d * d).exp()
}

/// How well a spot suits a species, 0..1.
fn suits(sp: &Species, s: &crate::land::Site) -> f32 {
    if s.soil < sp.soil_min * 0.5 || s.wind > sp.wind_max + 0.15 {
        return 0.0;
    }
    let soil = ((s.soil - sp.soil_min * 0.5) / (sp.soil_min.max(0.05))).clamp(0.0, 1.0);
    let wind = ((sp.wind_max + 0.15 - s.wind) / 0.3).clamp(0.0, 1.0);
    bell(s.wet, sp.wet) * bell(s.warm, sp.warm) * soil * wind
}

const CELL: f32 = 112.0;

struct Grid {
    cols: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
}

impl Grid {
    fn new(world: [f32; 2]) -> Grid {
        let (cols, rows) = ((world[0] / CELL) as usize + 1, (world[1] / CELL) as usize + 1);
        Grid { cols, rows, cells: vec![Vec::new(); cols * rows] }
    }
    fn fill(&mut self, trees: &[Tree]) {
        self.cells.iter_mut().for_each(|c| c.clear());
        for (i, t) in trees.iter().enumerate() {
            let (cx, cy) = ((t.pos[0] / CELL) as usize, (t.pos[1] / CELL) as usize);
            self.cells[cy.min(self.rows - 1) * self.cols + cx.min(self.cols - 1)].push(i as u32);
        }
    }
    fn near(&self, p: [f32; 2], mut f: impl FnMut(u32)) {
        let (cx, cy) = ((p[0] / CELL) as i32, (p[1] / CELL) as i32);
        for y in cy - 1..=cy + 1 {
            for x in cx - 1..=cx + 1 {
                if x >= 0 && y >= 0 && (x as usize) < self.cols && (y as usize) < self.rows {
                    self.cells[y as usize * self.cols + x as usize].iter().for_each(|&i| f(i));
                }
            }
        }
    }
}

fn crown(t: &Tree) -> f32 {
    TREES[t.kind].crown * (0.35 + 0.65 * t.height)
}

/// Light at `p` at height `h` (0..1), under the crowns of whatever stands taller nearby.
fn light_at(trees: &[Tree], grid: &Grid, p: [f32; 2], h: f32, skip: u32) -> f32 {
    let mut shade = 0.0;
    grid.near(p, |j| {
        if j == skip {
            return;
        }
        let t = &trees[j as usize];
        // only what stands about as tall or taller shades: near-equals crowd each other too (self-thinning)
        if t.height <= h - 0.05 {
            return;
        }
        let r = crown(t);
        let (dx, dy) = (t.pos[0] - p[0], t.pos[1] - p[1]);
        let d2 = dx * dx + dy * dy;
        if d2 < r * r {
            // a crown is densest at its middle; taller and fuller crowns cast deeper shade
            shade += 0.75 * (1.0 - d2 / (r * r)).sqrt() * (0.4 + 0.6 * t.height);
        }
    });
    (1.0 - shade).max(0.0)
}

pub struct Forest<'a> {
    land: &'a Land,
    pub trees: Vec<Tree>,
    pub year: u32,
    r: Rng,
    grid: Grid,
    life: f32,
    rain_species: Vec<usize>,
    rain_total: f32,
    pub born: usize,
    pub died: usize,
    /// Px of land.
    area: f32,
    took: [usize; 6],
    shaded: [usize; 6],
}

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

impl<'a> Forest<'a> {
    pub fn new(land: &'a Land) -> Forest<'a> {
        let rain_species: Vec<usize> = (0..TREES.len()).filter(|&k| TREES[k].rain > 0.0).collect();
        let rain_total: f32 = rain_species.iter().map(|&k| TREES[k].rain).sum();
        Forest {
            land,
            trees: Vec::new(),
            year: 0,
            r: Rng((land.seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
            grid: Grid::new(land.world()),
            life: land.balance[3] * 0.5 + 0.5,
            rain_species,
            rain_total,
            born: 0,
            died: 0,
            area: (0..land.w * land.h).filter(|&i| land.land(i)).count() as f32 * land.tile * land.tile,
            took: [0; 6],
            shaded: [0; 6],
        }
    }

    /// One year: seed, light, growth, death.
    pub fn step(&mut self) {
        let (land, life, world) = (self.land, self.life, self.land.world());
        let (trees, grid, r) = (&mut self.trees, &mut self.grid, &mut self.r);
        grid.fill(trees);
        // seed: from each grown tree, and a drift from beyond the shard
        let mut seeds: Vec<(usize, [f32; 2])> = Vec::new();
        for t in trees.iter().filter(|t| t.height > 0.45) {
            let n = (1.0 + 2.0 * t.height) as usize;
            for _ in 0..n {
                let d = -TREES[t.kind].reach * r.f().max(1e-4).ln();
                let a = r.f() * std::f32::consts::TAU;
                seeds.push((t.kind, [t.pos[0] + d * a.cos(), t.pos[1] + d * a.sin()]));
            }
        }
        // seed from beyond the shard: wind for the winged, birds and beasts for nuts and berries
        // per area of land: 10 to 30 a year on the first test island's 0.13 ha (360,000 px of land)
        let drift = ((10.0 + 20.0 * life) * self.area / 360_000.0).round() as usize;
        for _ in 0..drift {
            let mut pick = r.f() * self.rain_total;
            let mut kind = self.rain_species[0];
            for &k in &self.rain_species {
                kind = k;
                pick -= TREES[k].rain;
                if pick <= 0.0 {
                    break;
                }
            }
            seeds.push((kind, [r.f() * world[0], r.f() * world[1]]));
        }
        for (kind, p) in seeds {
            let Some(site) = land.site(p[0], p[1]) else { continue };
            let sp = &TREES[kind];
            let ground = light_at(trees, grid, p, 0.0, u32::MAX);
            // shade-loving seedlings take in shade, sun-loving ones need the open
            let light_ok = if ground >= 1.0 - sp.shade { 1.0 } else { (ground / (1.0 - sp.shade)).powi(3) };
            // the shard's life/death balance runs through everything that grows on it
            if r.f() > suits(sp, &site) * light_ok * sp.vigour * (0.25 + 0.75 * life) {
                continue;
            }
            // no root room right beside another stem
            let mut crowded = false;
            grid.near(p, |j| {
                let t = &trees[j as usize];
                let (dx, dy) = (t.pos[0] - p[0], t.pos[1] - p[1]);
                let room = 3.0 + 0.3 * crown(t);
                if dx * dx + dy * dy < room * room {
                    crowded = true;
                }
            });
            if !crowded {
                trees.push(Tree { kind, pos: p, height: 0.02, age: 0.0, stress: 0, id: self.born as u32 });
                self.took[kind] += 1;
                self.born += 1;
            }
        }
        grid.fill(trees);
        // light, growth, death
        let lights: Vec<f32> = (0..trees.len()).map(|i| light_at(trees, grid, trees[i].pos, trees[i].height, i as u32)).collect();
        for (t, &light) in trees.iter_mut().zip(&lights) {
            let sp = &TREES[t.kind];
            let fit = land.site(t.pos[0], t.pos[1]).as_ref().map_or(0.0, |s| suits(sp, s));
            t.height = (t.height + sp.rate * (0.25 + 0.75 * fit) * (0.5 + 0.5 * life) * light * (1.0 - t.height * 0.9)).min(1.0);
            t.age += 1.0;
            if light < (1.0 - sp.shade) * 0.45 {
                t.stress += 1;
            } else {
                t.stress = t.stress.saturating_sub(1);
            }
        }
        let before = trees.len();
        let shaded = &mut self.shaded;
        trees.retain(|t| {
            let sp = &TREES[t.kind];
            let old = t.age > sp.life * (0.8 + 0.4 * r.f());
            if t.stress > 6 {
                shaded[t.kind] += 1;
            }
            !(t.stress > 6 || old || r.f() < 0.004 + 0.01 * (1.0 - life))
        });
        self.died += before - trees.len();
        self.year += 1;
        grid.fill(trees);
    }

    /// Light on the floor per tile, under the canopy as it stands.
    pub fn floor_light(&self) -> Vec<f32> {
        let l = self.land;
        let mut out = vec![1.0; l.w * l.h];
        for y in 0..l.h {
            for x in 0..l.w {
                let p = [(x as f32 + 0.5) * l.tile, (y as f32 + 0.5) * l.tile];
                out[y * l.w + x] = light_at(&self.trees, &self.grid, p, 0.0, u32::MAX);
            }
        }
        out
    }

    /// The small plants by niche under the canopy as it stands. Each spot of a fixed lattice keeps its own draw, so
    /// from one year to the next a herb comes or goes only where the light or the site changed.
    pub fn herbs(&self) -> Vec<(&'static str, [f32; 2])> {
        let (land, life, world) = (self.land, self.life, self.land.world());
        let mut herbs = Vec::new();
        let step = 10.0;
        let (cols, rows) = ((world[0] / step) as i32, (world[1] / step) as i32);
        for gy in 0..rows {
            for gx in 0..cols {
                let p = [(gx as f32 + 0.5 + hash(gx, gy, land.seed + 41) - 0.5) * step, (gy as f32 + 0.5 + hash(gx, gy, land.seed + 42) - 0.5) * step];
                let Some(s) = land.site(p[0], p[1]) else { continue };
                let l = light_at(&self.trees, &self.grid, p, 0.0, u32::MAX);
                // each kind's fitness here; the fittest may take the spot, more surely the better it fits
                let kinds: [(&str, f32); 5] = [
                    ("grown-grass", l.powf(1.5) * (s.soil * 2.0).min(1.0) * bell(s.wet, (0.45, 0.35))),
                    ("grown-daisy", l.powi(2) * bell(s.soil, (0.6, 0.25)) * bell(s.wet, (0.45, 0.25)) * 0.8),
                    ("grown-lupine", l.powi(2) * bell(s.soil, (0.2, 0.15)) * bell(s.wet, (0.35, 0.3)) * 0.9),
                    ("grown-fern", bell(l, (0.3, 0.2)) * bell(s.wet, (0.75, 0.25)) * (s.soil * 3.0).min(1.0)),
                    ("grown-moss", bell(s.wet, (0.85, 0.25)) * (bell(l, (0.15, 0.25)) + 0.6 * bell(s.soil, (0.05, 0.1))).min(1.0) * 0.8),
                ];
                let (id, best) = kinds.iter().fold(("", 0.0f32), |a, &(k, v)| if v > a.1 { (k, v) } else { a });
                // herbs are the first to come: they spread over the bare shard in its first decades
                let arrived = ((self.year as f32 + 1.0) / 25.0).min(1.0);
                if hash(gx, gy, land.seed + 43) < best * (0.2 + 0.6 * life) * arrived {
                    herbs.push((id, p));
                }
            }
        }
        herbs
    }

    /// Grass tufts, the swaying, trodden kind (the field's `tuft`): a sward wherever the open ground suits grass,
    /// in drifts, thinning into shade, onto thin soil and toward the wet. (paint, place, turn, scale)
    pub fn sward(&self) -> Vec<(usize, [f32; 2], f32, f32)> {
        let (land, life, world) = (self.land, self.life, self.land.world());
        let arrived = ((self.year as f32 + 1.0) / 15.0).min(1.0);
        let step = 8.0;
        let mut out = Vec::new();
        let (cols, rows) = ((world[0] / step) as i32, (world[1] / step) as i32);
        for gy in 0..rows {
            for gx in 0..cols {
                let h = |k: u32| hash(gx, gy, land.seed + 60 + k);
                let p = [(gx as f32 + 0.1 + 0.8 * h(0)) * step, (gy as f32 + 0.1 + 0.8 * h(1)) * step];
                let Some(s) = land.site(p[0], p[1]) else { continue };
                let l = light_at(&self.trees, &self.grid, p, 0.0, u32::MAX);
                let drift = 0.55 * hash((p[0] / 60.0) as i32, (p[1] / 60.0) as i32, land.seed + 70) + 0.45 * hash((p[0] / 23.0) as i32, (p[1] / 23.0) as i32, land.seed + 71);
                let thick = l.powi(2) * (s.soil * 3.0).min(1.0) * bell(s.wet, (0.45, 0.3)) * (0.3 + 0.9 * drift) * (0.3 + 0.7 * life) * arrived;
                if h(2) < thick {
                    let paint = if s.wet > 0.5 { 1 } else if s.soil < 0.3 { 2 } else { 0 };
                    out.push((paint, p, h(3) * std::f32::consts::TAU, 0.9 + 0.6 * drift * h(4) + 0.2 * h(5)));
                }
            }
        }
        out
    }

    pub fn debug(&self) {
        for k in 0..TREES.len() {
            let all: Vec<&Tree> = self.trees.iter().filter(|t| t.kind == k).collect();
            let mh = all.iter().map(|t| t.height).sum::<f32>() / all.len().max(1) as f32;
            eprintln!("  {}: {} standing, mean height {mh:.2}, took {}, died of shade {}", TREES[k].id, all.len(), self.took[k], self.shaded[k]);
        }
    }
}

pub fn grow(land: &Land, years: u32) -> Ecology {
    let mut f = Forest::new(land);
    for _ in 0..years {
        f.step();
    }
    if susuki::app::var("ECO_DEBUG").is_ok() {
        f.debug();
    }
    let (floor_light, herbs, sward) = (f.floor_light(), f.herbs(), f.sward());
    Ecology { trees: f.trees, sward, herbs, floor_light, born: f.born, died: f.died }
}
