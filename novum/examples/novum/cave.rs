//! A cavern shard's rock, as terrain the engine can stand on: one chunk of a dark seed's land, a rock body whose top is
//! a walkable meadow and whose inside holds a hall grown like a crystal (compact growth = a hall, as the shard's own
//! coast grows), a tunnel that breaks out of the west cliff, a skylight through the roof, and a ramp down the north
//! west flank. Cut into 16 x 16 px chunks, each a sprite stack lit by its normals.
//!
//! Heights count slices (one px each at the default tilt); the world is px. The floor of the hall and the tunnel is
//! the ground itself (0).

use crate::grow::{lit_std, Sheet, LIGHT};

pub const SIZE: usize = 192;
pub const CHUNK: usize = 16;
pub const SLICES: usize = 64;
/// The roof's top, give or take its rolling.
const TOP: f32 = 54.0;
const HALL_CEIL: f32 = 44.0;
const TUNNEL_CEIL: f32 = 38.0;
pub const SKYLIGHT: [f32; 2] = [112.0, 98.0];
const SKY_R: f32 = 8.5;
/// The tunnel runs east from the cliff along this y, this many px either side.
pub const TUNNEL_Y: f32 = 112.0;
const TUNNEL_HALF: f32 = 8.0;
/// The ramp runs from the ground at RAMP_X0 up to the roof at RAMP_X1, along RAMP_Y.
pub const RAMP_Y: f32 = 54.0;
pub const RAMP_X0: f32 = 6.0;
pub const RAMP_X1: f32 = 58.0;
const RAMP_HALF: f32 = 9.0;

const ROCK: [[u8; 3]; 4] = [[50, 40, 58], [94, 78, 86], [146, 124, 116], [200, 178, 152]];
const SANDROCK: [[u8; 3]; 4] = [[62, 44, 54], [120, 86, 74], [178, 134, 96], [222, 186, 130]];
const TURF: [[u8; 3]; 4] = [[30, 70, 66], [52, 118, 64], [104, 168, 64], [176, 214, 96]];
const CAVE_FLOOR: [[u8; 3]; 4] = [[28, 28, 44], [52, 54, 70], [84, 90, 92], [124, 134, 116]];
/// What a cut through solid rock shows.
const CORE: [u8; 3] = [40, 32, 40];

fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

fn vnoise(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(xi, yi, s) + (hash(xi + 1, yi, s) - hash(xi, yi, s)) * u;
    let b = hash(xi, yi + 1, s) + (hash(xi + 1, yi + 1, s) - hash(xi, yi + 1, s)) * u;
    a + (b - a) * v
}

fn fbm(x: f32, y: f32, s: u32) -> f32 {
    (vnoise(x, y, s) + 0.5 * vnoise(x * 2.03, y * 2.03, s + 1) + 0.25 * vnoise(x * 4.1, y * 4.1, s + 2)) / 1.75
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Cave {
    /// The rock's top per column (0: no rock).
    pub top: Vec<f32>,
    /// The hollow's ceiling per column (0: no hollow), from the ground up.
    pub hollow: Vec<f32>,
    /// Open to the sky all the way down.
    pub sky: Vec<bool>,
    pub hall_cells: usize,
}

impl Cave {
    pub fn new(seed: u32) -> Cave {
        let n = SIZE;
        let centre = [100.0f32, 96.0];
        let mut top = vec![0f32; n * n];
        // the body: a warped round rock with cliffs, and the ramp's strip climbing onto it from the west
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 - centre[0], y as f32 - centre[1]);
                let ang = dy.atan2(dx);
                let r = 74.0 + 12.0 * (fbm(ang.cos() * 1.6 + 5.0, ang.sin() * 1.6 + 5.0, seed) - 0.5) * 2.0
                    + 4.0 * (fbm(x as f32 / 9.0, y as f32 / 9.0, seed + 7) - 0.5);
                let depth = r - (dx * dx + dy * dy).sqrt();
                let roll = 4.0 * (fbm(x as f32 / 22.0, y as f32 / 22.0, seed + 3) - 0.5);
                // terraced flanks: the rise from the rim is cut into ledges, each a step of rock with turf on it
                let rise = if depth > 0.0 { (TOP + roll) * smooth(0.0, 26.0, depth) } else { 0.0 };
                let step = 11.0;
                let k = (rise / step).floor();
                let f = rise / step - k;
                let mut t = if depth > 0.0 { (k + smooth(0.55, 0.95, f)) * step } else { 0.0 };
                let (fx, fy) = (x as f32, y as f32);
                let side = (fy - RAMP_Y).abs();
                if side < RAMP_HALF && fx >= RAMP_X0 && fx < RAMP_X1 {
                    // a road cut into the flank: its floor climbs evenly, the rock either side stands as its walls
                    t = (TOP + roll) * ((fx - RAMP_X0) / (RAMP_X1 - RAMP_X0)).clamp(0.0, 1.0);
                }
                top[y * n + x] = if t < 1.0 { 0.0 } else { t };
            }
        }
        // the hall: a crystal grown from a nucleus deep inside, compact (each free face grows at (neighbours+1)^2)
        let mut hall = vec![false; n * n];
        let deep = |x: usize, y: usize, top: &Vec<f32>| -> bool {
            let r = 14;
            x >= r && y >= r && x + r < n && y + r < n && (0..=8).all(|k| {
                let a = k as f32 * 0.785;
                let (sx, sy) = ((x as f32 + a.cos() * r as f32) as usize, (y as f32 + a.sin() * r as f32) as usize);
                top[sy * n + sx] > TOP - 8.0
            })
        };
        let seed_at = (106usize, 104usize);
        hall[seed_at.1 * n + seed_at.0] = true;
        let mut cells = 1;
        let mut rng = seed.wrapping_mul(2_654_435_761) | 1;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            (rng as f32) / (u32::MAX as f32)
        };
        let target = 2400;
        let mut frontier: Vec<usize> = Vec::new();
        while cells < target {
            frontier.clear();
            let mut total = 0.0;
            let mut weights = Vec::new();
            for y in 1..n - 1 {
                for x in 1..n - 1 {
                    let i = y * n + x;
                    if hall[i] || !deep(x, y, &top) {
                        continue;
                    }
                    let k = [i - 1, i + 1, i - n, i + n, i - n - 1, i - n + 1, i + n - 1, i + n + 1].iter().filter(|&&j| hall[j]).count();
                    if k == 0 {
                        continue;
                    }
                    let w = ((k + 1) as f32).powf(2.0) * (2.2 * fbm(x as f32 / 14.0, y as f32 / 14.0, seed + 11)).exp();
                    total += w;
                    frontier.push(i);
                    weights.push(total);
                }
            }
            if frontier.is_empty() {
                break;
            }
            // grow a batch of faces at once (rates as above) so the hall takes a few dozen passes, not thousands
            for _ in 0..40 {
                let pick = next() * total;
                let j = weights.partition_point(|&w| w < pick).min(frontier.len() - 1);
                if !hall[frontier[j]] {
                    hall[frontier[j]] = true;
                    cells += 1;
                }
            }
        }
        let mut hollow = vec![0f32; n * n];
        let mut sky = vec![false; n * n];
        for y in 0..n {
            for x in 0..n {
                let i = y * n + x;
                let (fx, fy) = (x as f32, y as f32);
                if hall[i] {
                    hollow[i] = HALL_CEIL + 3.0 * (fbm(fx / 7.0, fy / 7.0, seed + 5) - 0.5);
                }
                // the tunnel, from beyond the cliff to the hall, a little winding
                let wy = TUNNEL_Y + 3.0 * (fbm(fx / 16.0, 0.5, seed + 9) - 0.5) * 2.0;
                if (fy - wy).abs() < TUNNEL_HALF && fx < seed_at.0 as f32 && top[i] > 0.0 {
                    hollow[i] = hollow[i].max(TUNNEL_CEIL);
                }
                let (sx, sy) = (fx - SKYLIGHT[0], fy - SKYLIGHT[1]);
                let wob = SKY_R + 1.5 * (fbm(fx / 3.0, fy / 3.0, seed + 13) - 0.5);
                sky[i] = hall[i] && sx * sx + sy * sy < wob * wob;
            }
        }
        Cave { top, hollow, sky, hall_cells: cells }
    }

    fn at(&self, x: i32, y: i32) -> usize {
        y as usize * SIZE + x as usize
    }

    pub fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        if x < 0 || y < 0 || z < 0 || x >= SIZE as i32 || y >= SIZE as i32 {
            return false;
        }
        let i = self.at(x, y);
        let zf = z as f32;
        zf < self.top[i] && !self.sky[i] && zf >= self.hollow[i]
    }

    /// The height one stands at here: in the hollow (`under`) the floor, otherwise the rock's top.
    pub fn ground(&self, p: [f32; 2], under: bool) -> f32 {
        let (x, y) = (p[0].round() as i32, p[1].round() as i32);
        if x < 0 || y < 0 || x >= SIZE as i32 || y >= SIZE as i32 {
            return 0.0;
        }
        let i = self.at(x, y);
        if under || self.sky[i] || self.hollow[i] >= self.top[i] { 0.0 } else { self.top[i].floor() }
    }

    /// Something solid above this place at height z: the light of the sky does not reach it.
    fn roofed(&self, x: i32, y: i32, z: i32) -> bool {
        let i = self.at(x, y);
        (z as f32) < self.hollow[i] && self.top[i] > self.hollow[i]
    }

    /// The chunk at chunk column cx, row cy: None if it holds no rock.
    pub fn chunk(&self, cx: usize, cy: usize, seed: u32) -> Option<Sheet> {
        let mut s = Sheet::new(CHUNK, CHUNK, SLICES);
        let mut any = false;
        for ly in 0..CHUNK as i32 {
            for lx in 0..CHUNK as i32 {
                let (x, y) = ((cx * CHUNK) as i32 + lx, (cy * CHUNK) as i32 + ly);
                for z in 0..SLICES as i32 {
                    if !self.solid(x, y, z) {
                        continue;
                    }
                    any = true;
                    let open = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1)].iter().any(|&(a, b, c)| !self.solid(x + a, y + b, z + c))
                        || (z > 0 && !self.solid(x, y, z - 1));
                    if !open {
                        s.set(z, lx, ly, CORE);
                        continue;
                    }
                    // the normal: away from the rock round about
                    let mut nrm = [0f32; 3];
                    for dz in -2..=2i32 {
                        for dy in -2..=2i32 {
                            for dx in -2..=2i32 {
                                if (dx, dy, dz) != (0, 0, 0) && self.solid(x + dx, y + dy, (z + dz).max(0)) {
                                    let w = 1.0 / ((dx * dx + dy * dy + dz * dz) as f32);
                                    nrm[0] -= dx as f32 * w;
                                    nrm[1] -= dy as f32 * w;
                                    nrm[2] -= dz as f32 * w;
                                }
                            }
                        }
                    }
                    let l = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
                    let mut n = if l < 1e-3 { [0.0, 0.0, 1.0] } else { [nrm[0] / l, nrm[1] / l, nrm[2] / l] };
                    // rock breaks in facets: on the walls the normal is tipped by a blocky field, the same over a
                    // few px and then a jump, so the faces read as split stone and not as a smooth turned post
                    if n[2] < 0.6 {
                        let (bx, by, bz) = ((x as f32 / 5.0).floor(), (y as f32 / 5.0).floor(), (z as f32 / 4.0).floor());
                        let a = hash(bx as i32 + by as i32 * 57, bz as i32, seed + 23) - 0.5;
                        let b = hash(bx as i32 * 31 + by as i32, bz as i32, seed + 29) - 0.5;
                        n = [n[0] + a * 0.7, n[1] + a * 0.4, n[2] + b * 0.6];
                        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                        n = [n[0] / l, n[1] / l, n[2] / l];
                    }
                    let under = self.roofed(x, y, z);
                    let up_face = !self.solid(x, y, z + 1) && n[2] > 0.45;
                    let ramp = if up_face && under {
                        &CAVE_FLOOR
                    } else if up_face && z >= 4 {
                        &TURF
                    } else if ((z as f32 + 5.0 * fbm(x as f32 / 30.0, y as f32 / 30.0, seed + 31)) / 7.0) as i32 % 2 == 0 {
                        &ROCK
                    } else {
                        &SANDROCK
                    };
                    let jitter = 0.08 * (hash(x, y * 131 + z, seed + 17) - 0.5);
                    let t = lit_std(n, LIGHT) + jitter - if under { 0.32 } else { 0.0 };
                    s.set_lit(z, lx, ly, ramp, n, t);
                }
            }
        }
        any.then_some(s)
    }
}
