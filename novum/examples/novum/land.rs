//! A shard as genesis made it (examples/genesis `--export SEED`): its land, water and cover as terrain the engine
//! draws, and where its trees and small plants stand. One genesis tile is TILE px of the world; heights are
//! smoothed between tiles so the ground rolls instead of stepping.

use crate::grow::{lit_std, Sheet, LIGHT};

/// Px of the world one genesis tile is, unless LAND_TILE says otherwise (6 px ~ 36 cm; 33 px ~ 2 m).
pub const TILE: f32 = 6.0;
pub const CHUNK: usize = 32;
/// Slices of height for one unit of genesis height, and the rock under even the lowest shore.
const HS: f32 = 44.0;
const BASE: f32 = 5.0;
pub const SLICES: usize = 56;

/// What a plant at a spot lives with, 0..1 each.
pub struct Site {
    pub warm: f32,
    pub wet: f32,
    pub soil: f32,
    pub wind: f32,
    pub sun: f32,
}

pub struct Land {
    /// Px a tile is across, and slices of height for one unit of genesis height.
    pub tile: f32,
    pub hs: f32,
    pub w: usize,
    pub h: usize,
    pub seed: u32,
    pub balance: [f32; 5],
    height: Vec<f32>,
    lake: Vec<f32>,
    flags: Vec<u8>,
    pub stage: Vec<u8>,
    pub tree: Vec<u8>,
    /// The site per tile, 0..1: warmth, wetness, bare soil, wind exposure, sunlight on the slope.
    pub warm: Vec<f32>,
    pub wet: Vec<f32>,
    pub soil: Vec<f32>,
    pub wind: Vec<f32>,
    pub sun: Vec<f32>,
}

const ROCK: [[u8; 3]; 4] = [[50, 40, 58], [94, 78, 86], [146, 124, 116], [200, 178, 152]];
const SANDROCK: [[u8; 3]; 4] = [[62, 44, 54], [120, 86, 74], [178, 134, 96], [222, 186, 130]];
const BARE: [[u8; 3]; 4] = [[66, 56, 62], [118, 104, 96], [164, 150, 128], [206, 194, 164]];
const MOSS: [[u8; 3]; 4] = [[44, 60, 52], [84, 104, 64], [128, 146, 78], [176, 188, 106]];
const MEADOW: [[u8; 3]; 4] = [[26, 70, 70], [48, 120, 62], [92, 164, 60], [150, 200, 78]];
const SCRUB: [[u8; 3]; 4] = [[34, 58, 50], [66, 98, 56], [110, 138, 62], [160, 176, 86]];
const WOODS: [[u8; 3]; 4] = [[22, 48, 50], [36, 82, 56], [66, 120, 58], [112, 160, 72]];
const WATER: [[u8; 3]; 4] = [[14, 58, 96], [20, 112, 142], [48, 172, 184], [216, 246, 244]];
const STREAM: [[u8; 3]; 4] = [[18, 74, 108], [28, 132, 154], [66, 192, 196], [234, 250, 246]];

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

impl Land {
    pub fn load(path: &str) -> Result<Land, String> {
        let b = susuki::files::read(std::path::Path::new(path)).map_err(|e| format!("{path}: {e} (run cargo run --release --example genesis -- --export 7)"))?;
        if b.len() < 32 || &b[0..4] != b"SHR2" {
            return Err(format!("{path}: not a shard, or an old one (run genesis --export again)"));
        }
        let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let (w, h, seed) = (u(4) as usize, u(8) as usize, u(12));
        let balance = [f(16), f(20), f(24), f(28), f(32)];
        let z = vec![0.0; w * h];
        let env = |k: &str, d: f32| susuki::app::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        let mut l = Land { tile: env("LAND_TILE", TILE), hs: env("LAND_HS", HS), w, h, seed, balance, height: z.clone(), lake: z.clone(), flags: vec![0; w * h], stage: vec![0; w * h], tree: vec![0; w * h], warm: z.clone(), wet: z.clone(), soil: z.clone(), wind: z.clone(), sun: z };
        for i in 0..w * h {
            let o = 36 + i * 20;
            l.sun[i] = f(o + 8);
            for (k, v) in [&mut l.warm, &mut l.wet, &mut l.soil, &mut l.wind].into_iter().enumerate() {
                v[i] = b[o + 16 + k] as f32 / 255.0;
            }
            l.height[i] = f(o);
            l.lake[i] = f(o + 4);
            l.flags[i] = b[o + 12];
            l.stage[i] = b[o + 13];
            l.tree[i] = b[o + 14];
        }
        // a stream is wider than one tile: its bed takes in the tiles beside it (not lake, not the shard's rim)
        let narrow = l.flags.clone();
        for y in 1..h as i32 - 1 {
            for x in 1..w as i32 - 1 {
                let i = y as usize * w + x as usize;
                let beside = [(1, 0), (0, 1)].iter().any(|(dx, dy)| narrow[(y - dy) as usize * w + (x - dx) as usize] & 2 != 0);
                let rim = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| narrow[(y + dy) as usize * w + (x + dx) as usize] & 1 == 0);
                if beside && narrow[i] & 1 != 0 && l.lake[i] <= 0.0 && !rim {
                    l.flags[i] |= 2;
                }
            }
        }
        if susuki::app::var("LEDGES").map_or(true, |v| v != "0") {
            l.ledges();
        }
        Ok(l)
    }

    /// Smooth noise 0..1 over the tiles, one lump every `cell` tiles.
    fn lumps(&self, x: f32, y: f32, cell: f32, salt: u32) -> f32 {
        let (fx, fy) = (x / cell, y / cell);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (ux, uy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
        let at = |dx: i32, dy: i32| hash(x0 as i32 + dx, y0 as i32 + dy, self.seed.wrapping_add(salt));
        (at(0, 0) * (1.0 - ux) + at(1, 0) * ux) * (1.0 - uy) + (at(0, 1) * (1.0 - ux) + at(1, 1) * ux) * uy
    }

    /// Hard rock (Heph 2026-12-18: waterfalls, rock outcroppings "without having to curate them"): where the seed
    /// puts resistant strata the land wears down in steps, flat benches with steep risers between, so cliffs,
    /// outcrops and (where a stream crosses a riser) waterfalls have their places. Lakes and their shores are left.
    fn ledges(&mut self) {
        const STEP: f32 = 0.19;
        let old = self.height.clone();
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let i = y as usize * self.w + x as usize;
                if !self.land(i) {
                    continue;
                }
                let mut lake = false;
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        lake |= self.tile(x + dx, y + dy).is_some_and(|j| self.lake[j] > 0.0);
                    }
                }
                if lake {
                    continue;
                }
                let hard = self.lumps(x as f32, y as f32, 26.0, 41) * 0.7 + self.lumps(x as f32, y as f32, 9.0, 42) * 0.3;
                let k = ((hard - 0.36) / 0.2).clamp(0.0, 1.0);
                let k = k * k * (3.0 - 2.0 * k) * 0.92;
                let q = old[i] / STEP;
                // a stream cuts straight over the lip (a fall); elsewhere the riser is steep but has a foot
                let r = if self.flags[i] & 2 != 0 { 0.0 } else { ((q.fract() - 0.9) / 0.1).clamp(0.0, 1.0) };
                let stepped = (q.floor() + r * r * (3.0 - 2.0 * r)) * STEP;
                self.height[i] = (old[i] + (stepped - old[i]) * k).max(0.02);
            }
        }
    }

    /// Where a stream falls: it steps down at least `drop` slices to the next stream or lake tile. World px of
    /// the lip, and the drop in slices.
    pub fn falls(&self, drop: f32) -> Vec<([f32; 2], f32)> {
        let mut out = Vec::new();
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let i = y as usize * self.w + x as usize;
                if self.flags[i] & 2 == 0 {
                    continue;
                }
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let Some(j) = self.tile(x + dx, y + dy) else { continue };
                    let d = (self.height[i] - self.height[j]) * self.hs;
                    if (self.flags[j] & 2 != 0 || self.lake[j] > 0.0) && d >= drop {
                        out.push(([(x as f32 + 0.5 + dx as f32 * 0.5) * self.tile, (y as f32 + 0.5 + dy as f32 * 0.5) * self.tile], d));
                    }
                }
            }
        }
        out
    }

    /// Stones, where the land itself puts them: lining the streams (the water carries off the soil and leaves
    /// them), fallen at the foot of every riser (scree), and standing out where soil is thin on a slope. World
    /// px, size (1: the drawn rock), mossy or not.
    pub fn rocks(&self) -> Vec<([f32; 2], f32, bool)> {
        let mut out = Vec::new();
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let i = y as usize * self.w + x as usize;
                if !self.land(i) || self.lake[i] > 0.0 || self.flags[i] & 2 != 0 {
                    continue;
                }
                let (mut bank, mut above, mut slope) = (false, 0.0f32, 0.0f32);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let Some(j) = self.tile(x + dx, y + dy) else { continue };
                    if !self.land(j) {
                        continue;
                    }
                    bank |= self.flags[j] & 2 != 0;
                    above = above.max((self.height[j] - self.height[i]) * self.hs);
                    slope = slope.max(((self.height[j] - self.height[i]) * self.hs).abs());
                }
                let r = hash(x, y, self.seed + 61);
                let size = if bank && r < 0.55 {
                    0.3 + 0.35 * hash(x, y, self.seed + 62)
                } else if above >= 4.0 && r < 0.32 {
                    0.5 + 0.9 * hash(x, y, self.seed + 62).powi(2)
                } else if slope > 1.6 && self.soil[i] < 0.2 && r < 0.2 {
                    0.6 + 0.8 * hash(x, y, self.seed + 62)
                } else {
                    continue;
                };
                let p = [(x as f32 + 0.15 + 0.7 * hash(x, y, self.seed + 63)) * self.tile, (y as f32 + 0.15 + 0.7 * hash(x, y, self.seed + 64)) * self.tile];
                out.push((p, size, self.wet[i] > 0.55 || bank && r < 0.2));
            }
        }
        out
    }

    /// Lily pads on still shallow water in the sun, and reeds on the shore beside it. Pads: world px, the water's
    /// surface in slices, whether in flower. Reeds: world px.
    pub fn pond_life(&self) -> (Vec<([f32; 2], f32, u8)>, Vec<[f32; 2]>) {
        let (mut pads, mut reeds) = (Vec::new(), Vec::new());
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let i = y as usize * self.w + x as usize;
                if !self.land(i) {
                    continue;
                }
                let shore = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| self.tile(x + dx, y + dy).is_some_and(|j| self.lake[j] > 0.0));
                if self.lake[i] > 0.0 {
                    // thick in the shallows and the quiet corners, thinning toward deep open water
                    let shallow = (1.0 - self.lake[i] * self.hs / 5.0).clamp(0.15, 1.0);
                    let patch = self.lumps(x as f32, y as f32, 5.0, 71);
                    for k in 0..3 {
                        if hash(x * 3 + k, y, self.seed + 72) < 0.55 * shallow * (0.3 + patch) * self.warm[i].max(0.3) {
                            let p = [(x as f32 + hash(x * 3 + k, y, self.seed + 73)) * self.tile, (y as f32 + hash(x * 3 + k, y, self.seed + 74)) * self.tile];
                            if let Some(w) = self.water(p[0], p[1]) {
                                let flower = hash(x * 3 + k, y, self.seed + 75);
                                pads.push((p, w, if flower < 0.14 { 1 } else if flower < 0.24 { 2 } else { 0 }));
                            }
                        }
                    }
                } else if shore && self.flags[i] & 2 == 0 && hash(x, y, self.seed + 76) < 0.3 {
                    for k in 0..1 {
                        reeds.push([(x as f32 + hash(x * 2 + k, y, self.seed + 77)) * self.tile, (y as f32 + hash(x * 2 + k, y, self.seed + 78)) * self.tile]);
                    }
                }
            }
        }
        (pads, reeds)
    }

    pub fn world(&self) -> [f32; 2] {
        [self.w as f32 * self.tile, self.h as f32 * self.tile]
    }

    fn tile(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h).then(|| y as usize * self.w + x as usize)
    }

    pub fn land(&self, i: usize) -> bool {
        self.flags[i] & 1 != 0
    }

    /// The tile a world px lies in, its edges wobbled a little so cover and coast do not follow the tile grid.
    fn tile_at(&self, px: f32, py: f32) -> Option<usize> {
        let jx = (hash(px as i32, py as i32, self.seed + 3) - 0.5) * self.tile * 0.7;
        let jy = (hash(px as i32 + 77, py as i32, self.seed + 4) - 0.5) * self.tile * 0.7;
        self.tile(((px + jx) / self.tile).floor() as i32, ((py + jy) / self.tile).floor() as i32)
    }

    /// Bilinear between tile centres, over land tiles only, and the share of land there.
    fn smooth(&self, px: f32, py: f32, of: impl Fn(usize) -> f32) -> (f32, f32) {
        let (fx, fy) = (px / self.tile - 0.5, py / self.tile - 0.5);
        let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let (mut sum, mut wsum, mut land) = (0.0, 0.0, 0.0);
        for (dx, dy, w) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
            if let Some(i) = self.tile(x0 + dx, y0 + dy) {
                if self.land(i) {
                    sum += of(i) * w;
                    wsum += w;
                    land += w;
                }
            }
        }
        (if wsum > 0.0 { sum / wsum } else { 0.0 }, land)
    }

    /// The ground's top at a world px, in slices (0: the Void).
    pub fn top(&self, px: f32, py: f32) -> f32 {
        let (h, land) = self.smooth(px, py, |i| self.height[i]);
        let edge = 0.5 + (hash(px as i32, py as i32, self.seed + 9) - 0.5) * 0.25;
        if land < edge {
            return 0.0;
        }
        let mut t = BASE + h * self.hs;
        if self.stream(px, py) {
            t -= 1.0;
        }
        t
    }

    /// The water's surface at a world px, in slices, where a lake stands.
    pub fn water(&self, px: f32, py: f32) -> Option<f32> {
        let i = self.tile_at(px, py)?;
        if !self.land(i) || self.lake[i] <= 0.0 {
            return None;
        }
        let (lvl, _) = self.smooth(px, py, |j| if self.lake[j] > 0.0 { self.height[j] + self.lake[j] } else { self.height[i] + self.lake[i] });
        Some(BASE + lvl * self.hs)
    }

    pub fn stream(&self, px: f32, py: f32) -> bool {
        let (s, _) = self.smooth(px, py, |i| (self.flags[i] >> 1 & 1) as f32);
        s > 0.5
    }

    /// The site at a world px, where something could root (land, not under water or in a stream).
    pub fn site(&self, px: f32, py: f32) -> Option<Site> {
        let i = self.tile((px / self.tile).floor() as i32, (py / self.tile).floor() as i32)?;
        if !self.land(i) || self.lake[i] > 0.0 || self.stream(px, py) || self.top(px, py) <= 0.0 {
            return None;
        }
        Some(Site { warm: self.warm[i], wet: self.wet[i], soil: self.soil[i], wind: self.wind[i], sun: self.sun[i] })
    }

    /// The height one stands at: the ground, or the water over it.
    pub fn stand(&self, px: f32, py: f32) -> f32 {
        let t = self.top(px, py).floor();
        self.water(px, py).map_or(t, |w| w.floor().max(t))
    }

    fn cover(&self, px: f32, py: f32, floor: Option<&[f32]>) -> &'static [[u8; 3]; 4] {
        if self.stream(px, py) {
            return &STREAM;
        }
        // grown plants (ecology.rs): the light on the floor and the site say what covers the ground
        if let (Some(floor), Some(i)) = (floor, self.tile_at(px, py)) {
            let (l, s, w) = (floor[i], self.soil[i], self.wet[i]);
            return if l < 0.45 {
                &WOODS
            } else if s < 0.1 {
                &BARE
            } else if w > 0.7 && s < 0.35 || s < 0.16 {
                &MOSS
            } else if s < 0.28 {
                &SCRUB
            } else {
                &MEADOW
            };
        }
        match self.tile_at(px, py).map(|i| self.stage[i]) {
            Some(0) | None => &BARE,
            Some(1) => &MOSS,
            Some(2) => &MEADOW,
            Some(3) => &SCRUB,
            _ => &WOODS,
        }
    }

    /// One chunk (CHUNK px square) at chunk column cx, row cy: its ground's skin and the water on it.
    pub fn chunk(&self, cx: usize, cy: usize, floor: Option<&[f32]>) -> Option<Sheet> {
        let mut s = Sheet::new(CHUNK, CHUNK, SLICES);
        let mut any = false;
        let (ox, oy) = ((cx * CHUNK) as f32, (cy * CHUNK) as f32);
        // tops one px round the chunk too, for the normals and the walls
        let n = CHUNK + 2;
        let mut tops = vec![0f32; n * n];
        for y in 0..n {
            for x in 0..n {
                tops[y * n + x] = self.top(ox + x as f32 - 1.0 + 0.5, oy + y as f32 - 1.0 + 0.5).floor();
            }
        }
        let at = |x: i32, y: i32| tops[(y + 1) as usize * n + (x + 1) as usize];
        for ly in 0..CHUNK as i32 {
            for lx in 0..CHUNK as i32 {
                let t = at(lx, ly);
                if t <= 0.0 {
                    continue;
                }
                any = true;
                let (wx, wy) = (ox + lx as f32 + 0.5, oy + ly as f32 + 0.5);
                // the skin: from the lowest neighbour's top (a wall shows down to it) up to this top
                let low = [at(lx - 1, ly), at(lx + 1, ly), at(lx, ly - 1), at(lx, ly + 1)].iter().fold(t, |a, &b| a.min(b));
                let from = (low - 4.0).max(0.0).min(t - 1.0);
                let gx = (at(lx + 1, ly) - at(lx - 1, ly)) * 0.5;
                let gy = (at(lx, ly + 1) - at(lx, ly - 1)) * 0.5;
                let top_n = norm([-gx, -gy, 1.0]);
                let cover = self.cover(wx, wy, floor);
                for z in from as i32..t as i32 {
                    let is_top = z == t as i32 - 1;
                    // a step of a slice or two is the same turf rolling over, not a rock face
                    let (ramp, nrm) = if is_top || t - low <= 2.0 {
                        (cover, top_n)
                    } else {
                        // a wall: facing out toward the lower side, in strata
                        let wn = norm([-gx * 3.0, -gy * 3.0, 0.4]);
                        let band = ((z as f32 + 4.0 * hash(lx / 7 + cx as i32 * 9, ly / 7 + cy as i32 * 9, self.seed)) / 6.0) as i32;
                        (if band % 2 == 0 { &ROCK } else { &SANDROCK }, wn)
                    };
                    let jitter = 0.08 * (hash(wx as i32, wy as i32 * 7 + z, self.seed + 17) - 0.5);
                    s.set_lit(z, lx, ly, ramp, nrm, lit_std(nrm, LIGHT) + jitter);
                }
                if let Some(w) = self.water(wx, wy) {
                    if w > t - 1.0 {
                        let deep = ((w - t) / 4.0).clamp(0.0, 1.0);
                        let ripple = 0.1 * (hash(wx as i32 / 2, wy as i32, self.seed + 21) - 0.5);
                        s.set_lit(w as i32, lx, ly, &WATER, [0.0, 0.0, 1.0], 0.62 - 0.3 * deep + ripple);
                    }
                }
            }
        }
        any.then_some(s)
    }

    /// What grows where: (object id, world position), trees on a jittered lattice through the woods, smaller plants
    /// through meadow, scrub and moss.
    pub fn plants(&self) -> Vec<(&'static str, [f32; 2])> {
        let mut out = Vec::new();
        let world = self.world();
        let mut place = |step: f32, salt: u32, pick: &dyn Fn(u8, u8, f32) -> Option<&'static str>| {
            let mut y = step * 0.5;
            while y < world[1] {
                let mut x = step * 0.5;
                while x < world[0] {
                    let (gx, gy) = ((x / step) as i32, (y / step) as i32);
                    let p = [x + (hash(gx, gy, self.seed + salt) - 0.5) * step * 0.8, y + (hash(gx, gy, self.seed + salt + 1) - 0.5) * step * 0.8];
                    if let Some(i) = self.tile((p[0] / self.tile) as i32, (p[1] / self.tile) as i32) {
                        if self.land(i) && self.lake[i] <= 0.0 && !self.stream(p[0], p[1]) && self.top(p[0], p[1]) > 0.0 {
                            // glades: a slow field opens the cover in patches, so woods and meadow breathe
                            let glade = vnoise(p[0] / 90.0, p[1] / 90.0, self.seed + salt + 5);
                            let r = hash(gx, gy, self.seed + salt + 2);
                            if r < 1.8 * (glade - 0.12) {
                                if let Some(id) = pick(self.stage[i], self.tree[i], hash(gx, gy, self.seed + salt + 3)) {
                                    out.push((id, p));
                                }
                            }
                        }
                    }
                    x += step;
                }
                y += step;
            }
        };
        // trees: woods closed, scrub with a tree here and there
        place(29.0, 100, &|stage, tree, r| match (stage, tree) {
            (4, 2) => Some(if r < 0.6 { "grown-cypress" } else { "grown-umbrella-pine" }),
            (4, 3) => Some("grown-willow"),
            (4, _) => Some(if r < 0.5 { "grown-forest-tree" } else if r < 0.8 { "grown-birch" } else { "grown-old-shade-tree" }),
            (3, _) if r < 0.08 => Some("grown-birch"),
            _ => None,
        });
        // small plants
        place(13.0, 200, &|stage, _, r| match stage {
            2 if r < 0.22 => Some("grown-grass"),
            2 if r < 0.3 => Some("grown-daisy"),
            2 if r < 0.33 => Some("grown-lupine"),
            3 if r < 0.3 => Some("grown-fern"),
            3 if r < 0.4 => Some("grown-grass"),
            1 if r < 0.25 => Some("grown-moss"),
            4 if r < 0.1 => Some("grown-fern"),
            _ => None,
        });
        out
    }
}

fn vnoise(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(xi, yi, s) + (hash(xi + 1, yi, s) - hash(xi, yi, s)) * u;
    let b = hash(xi, yi + 1, s) + (hash(xi + 1, yi + 1, s) - hash(xi, yi + 1, s)) * u;
    a + (b - a) * v
}

impl Land {
    /// Registers the ground's ramps (for growexport, so ramps.png holds them).
    pub fn register_ramps() {
        for r in [&ROCK, &SANDROCK, &BARE, &MOSS, &MEADOW, &SCRUB, &WOODS, &WATER, &STREAM] {
            crate::grow::ramp_id(r);
        }
    }

    /// The shard as engine terrain, one cell a tile. `ramps` are the engine's (Assets::ramps), `floor` the light on the
    /// floor per tile from ecology.rs (None: open ground everywhere).
    pub fn terrain(&self, ramps: &[[[u8; 3]; 4]], floor: Option<&[f32]>) -> susuki::scene::Terrain {
        let id = |r: &[[u8; 3]; 4]| ramps.iter().position(|x| x == r).map_or(0, |i| i as u8 + 1);
        let mut height = Vec::with_capacity(self.w * self.h);
        let mut cover = Vec::with_capacity(self.w * self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                if !self.land(i) {
                    height.push([0.0, 0.0]);
                    cover.push([0, 0, 0, 0]);
                    continue;
                }
                let stream = self.flags[i] & 2 != 0;
                let top = BASE + self.height[i] * self.hs - if stream { 1.5 } else { 0.0 };
                let water = if self.lake[i] > 0.0 { BASE + (self.height[i] + self.lake[i]) * self.hs } else { 0.0 };
                height.push([top, water]);
                let (l, s, w) = (floor.map_or(1.0, |f| f[i]), self.soil[i], self.wet[i]);
                let top_ramp = if stream {
                    &STREAM
                } else if l < 0.45 {
                    &WOODS
                } else if s < 0.1 {
                    &BARE
                } else if w > 0.7 && s < 0.35 || s < 0.16 {
                    &MOSS
                } else if s < 0.28 {
                    &SCRUB
                } else {
                    &MEADOW
                };
                let wall = if (x / 3 + y / 5) % 2 == 0 { &ROCK } else { &SANDROCK };
                cover.push([id(top_ramp), id(wall), id(if stream { &STREAM } else { &WATER }), stream as u8]);
            }
        }
        susuki::scene::Terrain { cols: self.w as u32, rows: self.h as u32, cell: self.tile, height, cover }
    }
}

fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}
